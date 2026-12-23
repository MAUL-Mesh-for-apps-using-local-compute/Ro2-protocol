//! The hub's scheduler: guest scope enforcement, quota checks, lane
//! admission, and cancellable backend dispatch, per `ARCHITECTURE.md` §7.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use maul_proto::common::ErrorCode;
use maul_proto::{Error as ProtoError, Infer, V1};
use maul_quota::{QuotaDecision, QuotaTracker};
use uuid::Uuid;

use crate::backend::{Backend, BackendOutcome};
use crate::lane::{Lane, LaneScheduler};

pub struct SchedulerConfig {
    pub total_concurrency: u32,
    pub guest_concurrency: u32,
}

/// Per-request quota limits, taken from the connecting pass's facts
/// (`PassFacts::rate_per_min`/`daily_seconds`, per `PROTOCOL.md` §5).
#[derive(Debug, Clone, Copy, Default)]
pub struct QuotaLimits {
    pub rate_per_min: Option<u32>,
    pub daily_seconds: Option<u32>,
}

struct InFlight {
    cancelled: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

pub struct Scheduler<B: Backend + 'static> {
    lanes: Arc<Mutex<LaneScheduler>>,
    quota: Mutex<QuotaTracker>,
    backend: Arc<B>,
    in_flight: Mutex<HashMap<Uuid, InFlight>>,
}

fn scheduler_error(
    request_id: Uuid,
    code: ErrorCode,
    message: &str,
    retry_after_ms: Option<u64>,
) -> ProtoError {
    ProtoError {
        v: V1,
        code,
        message: message.to_string(),
        request_id: Some(request_id),
        retry_after_ms,
    }
}

/// Whether `infer`'s request body asks for tool use — not permitted on a
/// guest pass (`ARCHITECTURE.md` §7's "no tools"). `maul-pass`'s
/// `PassFacts::tools` fact carries no Datalog check of its own (see its
/// doc comment), so this scope is enforced here instead, before the
/// request ever reaches a backend.
fn requests_tools(infer: &Infer) -> bool {
    infer
        .body
        .get("tools")
        .and_then(|tools| tools.as_array())
        .is_some_and(|tools| !tools.is_empty())
}

impl<B: Backend + 'static> Scheduler<B> {
    pub fn new(config: SchedulerConfig, backend: Arc<B>) -> Self {
        Self {
            lanes: Arc::new(Mutex::new(LaneScheduler::new(
                config.total_concurrency,
                config.guest_concurrency,
            ))),
            quota: Mutex::new(QuotaTracker::new()),
            backend,
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    /// Admits and starts `infer` on a background thread, or returns an
    /// error frame immediately if the guest scope, quota, or lane
    /// concurrency rejects it. `on_delta` is called (on the background
    /// thread) for every streamed delta, and `on_finish` once, with the
    /// backend's terminal outcome.
    #[allow(clippy::too_many_arguments)]
    pub fn submit(
        &self,
        infer: Infer,
        pass_id: &str,
        lane: Lane,
        now_ms: u64,
        limits: QuotaLimits,
        mut on_delta: impl FnMut(maul_proto::Delta) + Send + 'static,
        on_finish: impl FnOnce(BackendOutcome) + Send + 'static,
    ) -> Result<Uuid, ProtoError> {
        let request_id = infer.request_id;

        if lane == Lane::Guest && requests_tools(&infer) {
            return Err(scheduler_error(
                request_id,
                ErrorCode::Unauthorized,
                "guest passes cannot request tool use",
                None,
            ));
        }

        let decision = self.quota.lock().unwrap().check_and_record(
            pass_id,
            now_ms,
            limits.rate_per_min,
            limits.daily_seconds,
        );
        if let QuotaDecision::Exceeded { retry_after_ms } = decision {
            return Err(scheduler_error(
                request_id,
                ErrorCode::QuotaExceeded,
                "quota exceeded",
                Some(retry_after_ms),
            ));
        }

        if !self.lanes.lock().unwrap().try_admit(lane) {
            return Err(scheduler_error(
                request_id,
                ErrorCode::Overloaded,
                "no scheduler capacity available",
                None,
            ));
        }

        self.in_flight
            .lock()
            .unwrap()
            .retain(|_, in_flight| !in_flight.handle.is_finished());

        let cancelled = Arc::new(AtomicBool::new(false));
        let cancelled_for_thread = Arc::clone(&cancelled);
        let backend = Arc::clone(&self.backend);
        let lanes = Arc::clone(&self.lanes);
        let handle = std::thread::spawn(move || {
            let mut emit = |delta: maul_proto::Delta| on_delta(delta);
            let outcome = backend.run(&infer, &mut emit, &cancelled_for_thread);
            lanes.lock().unwrap().release(lane);
            on_finish(outcome);
        });

        self.in_flight
            .lock()
            .unwrap()
            .insert(request_id, InFlight { cancelled, handle });
        Ok(request_id)
    }

    /// Signals cancellation to the backend running `request_id`, if any.
    /// The backend is responsible for noticing and stopping — within this
    /// gate's 200 ms bound — this call itself doesn't block on that.
    pub fn cancel(&self, request_id: Uuid) {
        if let Some(in_flight) = self.in_flight.lock().unwrap().get(&request_id) {
            in_flight.cancelled.store(true, Ordering::SeqCst);
        }
    }

    /// How many requests are running now, for presence frames.
    pub fn running(&self) -> u32 {
        self.in_flight
            .lock()
            .unwrap()
            .values()
            .filter(|in_flight| !in_flight.handle.is_finished())
            .count() as u32
    }

    pub fn is_finished(&self, request_id: Uuid) -> bool {
        self.in_flight
            .lock()
            .unwrap()
            .get(&request_id)
            .map(|in_flight| in_flight.handle.is_finished())
            .unwrap_or(true)
    }
}

//! G1.7 acceptance checks for the hub's scheduler: cancellation stops
//! backend work within 200 ms, a quota-exceeded request returns
//! `quota_exceeded` with `retry_after_ms`, and a guest pass can't exceed
//! its scopes (no tools).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use maul_hub::{Backend, BackendOutcome, Lane, QuotaLimits, Scheduler, SchedulerConfig};
use maul_proto::common::ErrorCode;
use maul_proto::{Delta, Infer, Privacy, Step, StepKind, V1};
use uuid::Uuid;

fn step() -> Step {
    Step {
        kind: StepKind::Reason,
        est_prompt_tokens: 10,
        max_output_tokens: 10,
        needs: None,
        data_locality: None,
        privacy: Privacy::DevicesOnly,
        latency_budget_ms: 5_000,
        trace_id: "t1".to_string(),
    }
}

fn infer(body: serde_json::Value) -> Infer {
    Infer {
        v: V1,
        request_id: Uuid::now_v7(),
        step: step(),
        model: "auto".to_string(),
        body,
        deadline_ms: None,
    }
}

/// A backend that spins, polling `cancelled` every 5 ms, until cancelled
/// or a (generous) 2 s safety cap elapses.
struct SlowBackend;

impl Backend for SlowBackend {
    fn run(
        &self,
        _request: &Infer,
        _emit: &mut dyn FnMut(Delta),
        cancelled: &AtomicBool,
    ) -> BackendOutcome {
        for _ in 0..400 {
            if cancelled.load(Ordering::SeqCst) {
                return BackendOutcome::Cancelled;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        BackendOutcome::Done {
            completion_tokens: 0,
            finish_reason: "stop".to_string(),
        }
    }
}

struct InstantBackend;

impl Backend for InstantBackend {
    fn run(
        &self,
        _request: &Infer,
        _emit: &mut dyn FnMut(Delta),
        _cancelled: &AtomicBool,
    ) -> BackendOutcome {
        BackendOutcome::Done {
            completion_tokens: 1,
            finish_reason: "stop".to_string(),
        }
    }
}

#[test]
fn cancel_stops_backend_work_within_200ms() {
    let scheduler = Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency: 1,
        },
        Arc::new(SlowBackend),
    );

    let request_id = scheduler
        .submit(
            infer(serde_json::json!({})),
            "owner",
            Lane::Owner,
            true,
            0,
            QuotaLimits::default(),
            |_| {},
            |_| {},
        )
        .expect("submit should be admitted");

    // Let the backend actually start spinning before cancelling it.
    std::thread::sleep(Duration::from_millis(50));
    let cancelled_at = Instant::now();
    scheduler.cancel(request_id);

    while !scheduler.is_finished(request_id) && cancelled_at.elapsed() < Duration::from_millis(200)
    {
        std::thread::sleep(Duration::from_millis(2));
    }

    assert!(
        scheduler.is_finished(request_id),
        "backend did not stop within 200ms of cancellation"
    );
    assert!(cancelled_at.elapsed() <= Duration::from_millis(200));
}

#[test]
fn quota_exceeded_returns_quota_exceeded_with_retry_after_ms() {
    let scheduler = Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency: 1,
        },
        Arc::new(InstantBackend),
    );
    let limits = QuotaLimits {
        rate_per_min: Some(1),
        daily_requests: None,
        daily_seconds: None,
    };

    scheduler
        .submit(
            infer(serde_json::json!({})),
            "owner",
            Lane::Owner,
            true,
            0,
            limits,
            |_| {},
            |_| {},
        )
        .expect("first request is within quota");

    let result = scheduler.submit(
        infer(serde_json::json!({})),
        "owner",
        Lane::Owner,
        true,
        100,
        limits,
        |_| {},
        |_| {},
    );
    match result {
        Err(err) => {
            assert_eq!(err.code, ErrorCode::QuotaExceeded);
            assert!(err.retry_after_ms.is_some());
        }
        other => panic!("expected a quota_exceeded error, got {other:?}"),
    }
}

#[test]
fn guest_pass_requesting_tools_is_rejected() {
    let scheduler = Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency: 1,
        },
        Arc::new(InstantBackend),
    );

    let with_tools = infer(serde_json::json!({ "tools": [{"type": "function"}] }));
    let result = scheduler.submit(
        with_tools,
        "guest",
        Lane::Guest,
        false,
        0,
        QuotaLimits::default(),
        |_| {},
        |_| {},
    );
    match result {
        Err(err) => assert_eq!(err.code, ErrorCode::Unauthorized),
        other => panic!("expected tool use to be rejected for a guest pass, got {other:?}"),
    }

    // The same pass, without tools, is admitted normally.
    let without_tools = infer(serde_json::json!({}));
    scheduler
        .submit(
            without_tools,
            "guest",
            Lane::Guest,
            false,
            0,
            QuotaLimits::default(),
            |_| {},
            |_| {},
        )
        .expect("guest requests without tools are admitted");
}

#[test]
fn guest_saturating_its_lane_does_not_block_the_owner_lane() {
    let scheduler = Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency: 1,
        },
        Arc::new(SlowBackend),
    );

    // Saturate the (one-slot) guest lane.
    scheduler
        .submit(
            infer(serde_json::json!({})),
            "guest",
            Lane::Guest,
            false,
            0,
            QuotaLimits::default(),
            |_| {},
            |_| {},
        )
        .expect("first guest request is admitted");
    let second_guest = scheduler.submit(
        infer(serde_json::json!({})),
        "guest",
        Lane::Guest,
        false,
        0,
        QuotaLimits::default(),
        |_| {},
        |_| {},
    );
    assert!(second_guest.is_err(), "guest lane is already at its cap");

    // The owner lane still has its 3 reserved slots regardless.
    for _ in 0..3 {
        scheduler
            .submit(
                infer(serde_json::json!({})),
                "owner",
                Lane::Owner,
                true,
                0,
                QuotaLimits::default(),
                |_| {},
                |_| {},
            )
            .expect("owner's reserved slots are never denied by guest traffic");
    }
}

//! G7.3: what the scheduler itself adds, with a backend that answers at once.

use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use maul_hub::{Backend, BackendOutcome, Lane, QuotaLimits, Scheduler, SchedulerConfig};
use maul_proto::{Delta, Infer, Privacy, Step, StepKind, V1};

struct Instantly;

impl Backend for Instantly {
    fn run(&self, _: &Infer, emit: &mut dyn FnMut(Delta), _: &AtomicBool) -> BackendOutcome {
        emit(Delta::default());
        BackendOutcome::Done {
            completion_tokens: 1,
            finish_reason: "stop".to_string(),
        }
    }
}

#[test]
fn scheduling_overhead_p95_is_under_5ms() {
    let scheduler = Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency: 1,
        },
        Arc::new(Instantly),
    );
    let mut samples: Vec<Duration> = (0..2_000)
        .map(|n| {
            let infer = Infer {
                v: V1,
                request_id: uuid::Uuid::now_v7(),
                step: Step {
                    kind: StepKind::Other,
                    est_prompt_tokens: 1,
                    max_output_tokens: 1,
                    needs: None,
                    data_locality: None,
                    privacy: Privacy::DevicesOnly,
                    latency_budget_ms: 1_000,
                    trace_id: "overhead".to_string(),
                },
                model: "auto".to_string(),
                body: serde_json::json!({"messages": []}),
                deadline_ms: None,
            };
            let (tx, rx) = mpsc::channel();
            let started = Instant::now();
            scheduler
                .submit(
                    infer,
                    "device",
                    Lane::Owner,
                    true,
                    n,
                    QuotaLimits::default(),
                    |_| {},
                    move |_| {
                        let _ = tx.send(started.elapsed());
                    },
                )
                .expect("admitted");
            rx.recv().expect("finished")
        })
        .collect();
    samples.sort();
    let p95 = samples[samples.len() * 95 / 100];
    println!("p50 {:?}, p95 {p95:?}", samples[samples.len() / 2]);
    assert!(p95 < Duration::from_millis(5), "{p95:?}");
}

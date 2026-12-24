//! G1.5 acceptance check (`GATES.md`): a 10-device scenario with 5% packet
//! loss runs 1,000 requests deterministically.

use maul_proto::{Infer, Message, Privacy, Step, StepKind, V1};
use maul_sim::{Delivery, DeviceId, NetworkConfig, ScriptedBackend, SimMesh};
use uuid::Uuid;

const SEED: u64 = 42;
const REQUEST_COUNT: u32 = 1000;
const DEVICE_COUNT: u32 = 10;

fn infer_request(index: u32) -> Message {
    Message::Infer(Infer {
        v: V1,
        request_id: Uuid::from_u128(index as u128),
        step: Step {
            kind: StepKind::Summarize,
            est_prompt_tokens: 100,
            max_output_tokens: 50,
            needs: None,
            data_locality: None,
            privacy: Privacy::DevicesOnly,
            latency_budget_ms: 2000,
            trace_id: format!("trace-{index}"),
        },
        model: "auto".to_string(),
        body: serde_json::json!({ "stream": true }),
        deadline_ms: None,
    })
}

/// Builds the 10-device, 5%-loss scenario and runs `REQUEST_COUNT`
/// requests from device 0 (the client) cycling through devices 1..=9
/// (each running a `ScriptedBackend`), returning the full delivery trace.
fn run_scenario() -> (Vec<Delivery>, maul_sim::NetworkStats) {
    let config = NetworkConfig {
        resend_ticks: None,
        loss_rate: 0.05,
        latency_ticks: (1, 5),
    };
    let mut mesh = SimMesh::new(SEED, config);

    let client = mesh.register_device();
    assert_eq!(client, DeviceId(0));
    let mut backends = Vec::new();
    for i in 1..DEVICE_COUNT {
        let device = mesh.register_device();
        mesh.register_backend(device, ScriptedBackend::new(format!("sim-model-{i}")));
        backends.push(device);
    }

    for i in 0..REQUEST_COUNT {
        let target = backends[(i as usize) % backends.len()];
        mesh.send(client, target, infer_request(i))
            .expect("client and target are registered devices");
    }
    mesh.run_until_idle();

    (mesh.trace().to_vec(), mesh.stats().clone())
}

#[test]
fn ten_device_scenario_runs_1000_requests_deterministically() {
    let (trace_a, stats_a) = run_scenario();
    let (trace_b, stats_b) = run_scenario();

    assert_eq!(
        trace_a, trace_b,
        "same seed must replay an identical delivery trace"
    );
    assert_eq!(stats_a, stats_b);

    // Every request plus its backend's chunk+done reply counts as network
    // traffic; roughly 5% of it should have been dropped — generous bounds
    // since this is a sampled rate, not an exact one.
    assert!(stats_a.sent >= u64::from(REQUEST_COUNT));
    let drop_rate = stats_a.dropped as f64 / stats_a.sent as f64;
    assert!(
        (0.02..=0.08).contains(&drop_rate),
        "drop rate {drop_rate} outside expected range for a 5% configured loss rate"
    );

    // Every delivered `infer` reached one of the 9 backend devices, and
    // every delivered `done`/`error` reached back at the client.
    for delivery in &trace_a {
        match &delivery.message {
            Message::Infer(_) => assert_eq!(delivery.from, DeviceId(0)),
            Message::Done(_) | Message::Error(_) | Message::Chunk(_) => {
                assert_eq!(delivery.to, DeviceId(0))
            }
            other => panic!("unexpected message in trace: {other:?}"),
        }
    }
}

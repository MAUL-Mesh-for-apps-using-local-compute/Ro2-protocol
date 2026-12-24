//! `maul-sim`-backed acceptance check for G1.7: `execute()` falls back for
//! each failure type (backend error, disconnect, timeout) and succeeds once
//! a healthy target is reached.

use std::collections::HashMap;

use maul_client::{execute, AttemptOutcome, ClientError, Transport};
use maul_proto::common::ErrorCode;
use maul_proto::{Infer, Message, NetworkPath, Privacy, Step, StepKind, Thermal, V1};
use maul_router::{Capabilities, HubHealth, Policy, Target};
use maul_sim::{DeviceId, NetworkConfig, ScriptedBackend, SimMesh};
use uuid::Uuid;

/// Bridges `maul_client::Transport` to a `maul_sim::SimMesh`: sends the
/// step as an `infer` to the target's mapped device, drains the mesh, and
/// classifies whatever (if anything) came back to the client.
///
/// `extra_latency_ms` models a target's own generation latency (not a wire
/// delay `maul-sim`'s single, mesh-wide `NetworkConfig` can represent per
/// device) — added to the measured network time-to-first-token before
/// comparing against the step's `latency_budget_ms`, so one mesh can still
/// exercise a "too slow" target alongside a fast one.
struct SimTransport<'a> {
    mesh: &'a mut SimMesh,
    client: DeviceId,
    devices: HashMap<String, DeviceId>,
    extra_latency_ms: HashMap<DeviceId, u64>,
}

impl Transport for SimTransport<'_> {
    fn attempt(&mut self, target: &Target, step: &Step) -> AttemptOutcome {
        let Some(&device) = self.devices.get(&target.label()) else {
            return AttemptOutcome::Disconnected;
        };

        let start = self.mesh.clock();
        let infer = Message::Infer(Infer {
            v: V1,
            request_id: Uuid::now_v7(),
            step: step.clone(),
            model: "auto".to_string(),
            body: serde_json::json!({}),
            deadline_ms: None,
        });
        if self.mesh.send(self.client, device, infer).is_err() {
            return AttemptOutcome::Disconnected;
        }

        let before = self.mesh.trace().len();
        self.mesh.run_until_idle();
        let Some(delivery) = self.mesh.trace()[before..]
            .iter()
            .find(|delivery| delivery.to == self.client)
        else {
            return AttemptOutcome::Disconnected;
        };

        match &delivery.message {
            Message::Error(err) => AttemptOutcome::Error(err.code),
            Message::Chunk(_) => {
                let extra = self.extra_latency_ms.get(&device).copied().unwrap_or(0);
                let ttft_ms = (delivery.at - start) + extra;
                if ttft_ms > u64::from(step.latency_budget_ms) {
                    AttemptOutcome::TimedOut
                } else {
                    AttemptOutcome::FirstToken { ttft_ms }
                }
            }
            _ => AttemptOutcome::Disconnected,
        }
    }
}

fn step() -> Step {
    Step {
        kind: StepKind::Reason,
        est_prompt_tokens: 100,
        max_output_tokens: 100,
        needs: None,
        data_locality: None,
        privacy: Privacy::DevicesOnly,
        latency_budget_ms: 500,
        trace_id: "t1".to_string(),
    }
}

fn caps() -> Capabilities {
    Capabilities {
        supports: Vec::new(),
        context_window: 8_000,
        model_size_params: 7_000_000_000,
    }
}

fn healthy_health() -> HubHealth {
    HubHealth {
        presence_stale: false,
        thermal: Thermal::Nominal,
        queue_depth: 0,
        quota_exceeded: false,
        network_path: NetworkPath::Lan,
        on_power: true,
        recent_p50_latency_ms: 10,
    }
}

fn hub(device: &str) -> Target {
    Target::Hub {
        device: device.to_string(),
        model: "m1".to_string(),
        capabilities: caps(),
        health: healthy_health(),
    }
}

#[test]
fn falls_back_from_backend_error_to_a_healthy_hub() {
    let mut mesh = SimMesh::new(1, NetworkConfig::default());
    let client = mesh.register_device();
    let failing = mesh.register_device();
    let healthy = mesh.register_device();
    mesh.register_backend(failing, ScriptedBackend::new("m1").with_error_rate(1.0));
    mesh.register_backend(healthy, ScriptedBackend::new("m1"));

    let targets = vec![hub("failing"), hub("healthy")];
    let devices = HashMap::from([
        (hub("failing").label(), failing),
        (hub("healthy").label(), healthy),
    ]);
    let mut transport = SimTransport {
        mesh: &mut mesh,
        client,
        devices,
        extra_latency_ms: HashMap::new(),
    };

    let (trace, outcome) = execute(&step(), &Policy::default(), &targets, &mut transport);

    assert_eq!(trace.attempts.len(), 2);
    assert_eq!(
        trace.attempts[0].outcome,
        AttemptOutcome::Error(ErrorCode::ModelUnavailable)
    );
    assert!(matches!(
        trace.attempts[1].outcome,
        AttemptOutcome::FirstToken { .. }
    ));
    assert_eq!(outcome.unwrap().target, hub("healthy"));
}

#[test]
fn falls_back_from_a_disconnect_to_a_healthy_hub() {
    let mut mesh = SimMesh::new(2, NetworkConfig::default());
    let client = mesh.register_device();
    let unreachable = mesh.register_device();
    let healthy = mesh.register_device();
    mesh.register_backend(healthy, ScriptedBackend::new("m1"));
    mesh.partition(client, unreachable);

    let targets = vec![hub("unreachable"), hub("healthy")];
    let devices = HashMap::from([
        (hub("unreachable").label(), unreachable),
        (hub("healthy").label(), healthy),
    ]);
    let mut transport = SimTransport {
        mesh: &mut mesh,
        client,
        devices,
        extra_latency_ms: HashMap::new(),
    };

    let (trace, outcome) = execute(&step(), &Policy::default(), &targets, &mut transport);

    assert_eq!(trace.attempts.len(), 2);
    assert_eq!(trace.attempts[0].outcome, AttemptOutcome::Disconnected);
    assert!(matches!(
        trace.attempts[1].outcome,
        AttemptOutcome::FirstToken { .. }
    ));
    assert_eq!(outcome.unwrap().target, hub("healthy"));
}

#[test]
fn falls_back_from_a_timeout_to_a_healthy_hub() {
    let mut mesh = SimMesh::new(3, NetworkConfig::default());
    let client = mesh.register_device();
    let slow = mesh.register_device();
    let healthy = mesh.register_device();
    mesh.register_backend(slow, ScriptedBackend::new("m1"));
    mesh.register_backend(healthy, ScriptedBackend::new("m1"));

    let targets = vec![hub("slow"), hub("healthy")];
    let devices = HashMap::from([
        (hub("slow").label(), slow),
        (hub("healthy").label(), healthy),
    ]);
    let mut transport = SimTransport {
        mesh: &mut mesh,
        client,
        devices,
        extra_latency_ms: HashMap::from([(slow, 10_000)]),
    };

    let (trace, outcome) = execute(&step(), &Policy::default(), &targets, &mut transport);

    assert_eq!(trace.attempts.len(), 2);
    assert_eq!(trace.attempts[0].outcome, AttemptOutcome::TimedOut);
    assert!(matches!(
        trace.attempts[1].outcome,
        AttemptOutcome::FirstToken { .. }
    ));
    assert_eq!(outcome.unwrap().target, hub("healthy"));
}

#[test]
fn unauthorized_surfaces_immediately_without_trying_the_next_target() {
    let mut mesh = SimMesh::new(4, NetworkConfig::default());
    let client = mesh.register_device();
    let unauthorized_device = mesh.register_device();
    let healthy = mesh.register_device();
    mesh.register_backend(unauthorized_device, UnauthorizedBackend);
    mesh.register_backend(healthy, ScriptedBackend::new("m1"));

    let targets = vec![hub("unauthorized"), hub("healthy")];
    let devices = HashMap::from([
        (hub("unauthorized").label(), unauthorized_device),
        (hub("healthy").label(), healthy),
    ]);
    let mut transport = SimTransport {
        mesh: &mut mesh,
        client,
        devices,
        extra_latency_ms: HashMap::new(),
    };

    let (trace, outcome) = execute(&step(), &Policy::default(), &targets, &mut transport);

    assert_eq!(trace.attempts.len(), 1);
    assert_eq!(outcome, Err(ClientError::Unauthorized));
}

#[test]
fn exhausts_every_target_and_returns_exhausted() {
    let mut mesh = SimMesh::new(5, NetworkConfig::default());
    let client = mesh.register_device();
    let failing_a = mesh.register_device();
    let failing_b = mesh.register_device();
    mesh.register_backend(failing_a, ScriptedBackend::new("m1").with_error_rate(1.0));
    mesh.register_backend(failing_b, ScriptedBackend::new("m1").with_error_rate(1.0));

    let targets = vec![hub("failing_a"), hub("failing_b")];
    let devices = HashMap::from([
        (hub("failing_a").label(), failing_a),
        (hub("failing_b").label(), failing_b),
    ]);
    let mut transport = SimTransport {
        mesh: &mut mesh,
        client,
        devices,
        extra_latency_ms: HashMap::new(),
    };

    let (trace, outcome) = execute(&step(), &Policy::default(), &targets, &mut transport);

    assert_eq!(trace.attempts.len(), 2);
    assert_eq!(outcome, Err(ClientError::Exhausted));
}

struct UnauthorizedBackend;

impl maul_sim::FakeBackend for UnauthorizedBackend {
    fn handle(&mut self, _rng: &mut rand_chacha::ChaCha8Rng, request: &Message) -> Vec<Message> {
        let Message::Infer(infer) = request else {
            return Vec::new();
        };
        vec![Message::Error(maul_proto::Error {
            v: V1,
            code: ErrorCode::Unauthorized,
            message: "simulated unauthorized".to_string(),
            request_id: Some(infer.request_id),
            retry_after_ms: None,
        })]
    }
}

/// G7.2: three hubs, 5% packet loss, and one hub cut off at a time.
#[test]
fn fallback_succeeds_over_99_percent_under_loss_and_partitions() {
    const REQUESTS: usize = 3_000;
    let config = NetworkConfig {
        loss_rate: 0.05,
        // QUIC sends lost data again (RFC 9000 §13.3); see ADR 0018.
        resend_ticks: Some(200),
        ..NetworkConfig::default()
    };
    let mut mesh = SimMesh::new(72, config);
    let client = mesh.register_device();
    let names = ["a", "b", "c"];
    let ids = names.map(|_| mesh.register_device());
    for id in ids {
        mesh.register_backend(id, ScriptedBackend::new("m1"));
    }
    let targets: Vec<Target> = names.iter().map(|name| hub(name)).collect();

    let mut succeeded = 0;
    for request in 0..REQUESTS {
        // Every 100 requests a different hub drops off the network.
        let cut = ids[(request / 100) % ids.len()];
        for id in ids {
            mesh.heal(client, id);
        }
        mesh.partition(client, cut);
        let mut transport = SimTransport {
            mesh: &mut mesh,
            client,
            devices: targets.iter().map(Target::label).zip(ids).collect(),
            extra_latency_ms: HashMap::new(),
        };
        let (_, outcome) = execute(&step(), &Policy::default(), &targets, &mut transport);
        succeeded += usize::from(outcome.is_ok());
    }
    println!("{succeeded}/{REQUESTS} succeeded");
    assert!(succeeded * 100 > REQUESTS * 99, "{succeeded}/{REQUESTS}");
}

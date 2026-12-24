//! G2.1 acceptance checks for the `llama-server` backend adapter. Needs a
//! real `llama-server` binary and a tiny GGUF model on disk, so this test
//! target is feature-gated (`required-features = ["llama-integration"]` in
//! `Cargo.toml`) and not part of the default `cargo test --workspace` run.
//! Run it with:
//!
//! ```text
//! RO2_LLAMA_SERVER=/path/to/llama-server \
//! RO2_LLAMA_MODEL=/path/to/tiny-model.gguf \
//! cargo test -p maul-hub --features llama-integration --test llama_backend
//! ```

use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use maul_hub::{Backend, BackendOutcome, LlamaBackend, LlamaConfig};
use maul_proto::{Infer, Privacy, Step, StepKind, V1};
use uuid::Uuid;

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn backend(port: u16) -> Option<LlamaBackend> {
    let binary_path = env_path("RO2_LLAMA_SERVER")?;
    let model_path = env_path("RO2_LLAMA_MODEL")?;
    Some(LlamaBackend::new(LlamaConfig {
        binary_path,
        model_path,
        port,
        context_tokens: 2_048,
        parallel: 1,
        startup_timeout: Duration::from_secs(30),
    }))
}

fn infer() -> Infer {
    Infer {
        v: V1,
        request_id: Uuid::now_v7(),
        step: Step {
            kind: StepKind::Other,
            est_prompt_tokens: 5,
            max_output_tokens: 16,
            needs: None,
            data_locality: None,
            privacy: Privacy::DevicesOnly,
            latency_budget_ms: 30_000,
            trace_id: "g2.1".to_string(),
        },
        model: "auto".to_string(),
        body: serde_json::json!({
            "model": "auto",
            "messages": [{"role": "user", "content": "Say OK and nothing else."}],
            "max_tokens": 8,
        }),
        deadline_ms: None,
    }
}

#[test]
fn streams_tokens_then_survives_a_kill_and_auto_restarts() {
    let Some(backend) = backend(8751) else {
        eprintln!(
            "skipping: set RO2_LLAMA_SERVER and RO2_LLAMA_MODEL to run this integration test"
        );
        return;
    };

    assert!(backend.start(), "llama-server did not become healthy");

    let cancelled = AtomicBool::new(false);
    let mut deltas = Vec::new();
    let outcome = backend.run(&infer(), &mut |delta| deltas.push(delta), &cancelled);
    assert!(
        matches!(outcome, BackendOutcome::Done { .. }),
        "expected a Done outcome, got {outcome:?}"
    );
    assert!(!deltas.is_empty(), "expected at least one streamed delta");

    // Kill the process out from under the backend; the very next request
    // must fail fast with `model_unavailable` rather than hang.
    backend.kill_for_test();
    let immediate = backend.run(&infer(), &mut |_| {}, &cancelled);
    assert!(
        matches!(
            immediate,
            BackendOutcome::Error(maul_proto::common::ErrorCode::ModelUnavailable, _)
        ),
        "expected model_unavailable right after a kill, got {immediate:?}"
    );

    // The backend restarts itself in the background; poll until a request
    // succeeds again.
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let outcome = backend.run(&infer(), &mut |_| {}, &cancelled);
        if matches!(outcome, BackendOutcome::Done { .. }) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "backend did not auto-restart within 30s (last outcome: {outcome:?})"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
fn binds_only_to_loopback() {
    let Some(backend) = backend(8752) else {
        eprintln!(
            "skipping: set RO2_LLAMA_SERVER and RO2_LLAMA_MODEL to run this integration test"
        );
        return;
    };
    assert!(backend.start(), "llama-server did not become healthy");

    // 127.0.0.1 must be reachable.
    assert!(TcpStream::connect_timeout(
        &SocketAddr::new([127, 0, 0, 1].into(), 8752),
        Duration::from_millis(500)
    )
    .is_ok());

    // Whatever non-loopback address this machine would use to reach the
    // internet must NOT be able to reach the same port — `llama-server`
    // must never bind beyond 127.0.0.1. Skipped if no such address can be
    // determined (e.g. no network interface in a sandboxed CI runner).
    if let Some(lan_ip) = local_lan_ipv4() {
        let result = TcpStream::connect_timeout(
            &SocketAddr::new(lan_ip.into(), 8752),
            Duration::from_millis(500),
        );
        assert!(
            result.is_err(),
            "llama-server must not be reachable on the LAN address {lan_ip}"
        );
    }
}

/// The local IPv4 address this machine would use to reach the internet,
/// found without sending any packets (a UDP "connect" just consults the
/// routing table). `None` if the machine has no such route.
fn local_lan_ipv4() -> Option<std::net::Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if ip != std::net::Ipv4Addr::LOCALHOST => Some(ip),
        _ => None,
    }
}

//! `maul_client`'s connections to a real hub, as the SDKs use them.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use maul_client::remote::{pair, Identity, KnownHub, Session};
use maul_proto::{Infer, Platform, Privacy, Step, StepKind, V1};

const MAUL: &str = env!("CARGO_BIN_EXE_maul");

struct Hub(std::process::Child, std::path::PathBuf);

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

fn start_hub() -> (Hub, String) {
    let home = std::env::temp_dir().join(format!("maul-sessions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let maul = |args: &[&str]| {
        let mut command = Command::new(MAUL);
        command.arg("--home").arg(&home).args(args);
        command.stdin(Stdio::null()).stdout(Stdio::null());
        command
    };
    assert!(maul(&["init"]).status().unwrap().success());
    let hub = Hub(
        maul(&["hub", "start", "--yes"]).spawn().unwrap(),
        home.clone(),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match std::fs::read_to_string(home.join("pairing-link")) {
            Ok(link) if !link.is_empty() => return (hub, link),
            _ => assert!(Instant::now() < deadline, "no pairing link"),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

async fn ask(identity: &Identity, hub: &KnownHub, keep_session: bool) -> String {
    let session = Session::connect(identity, hub).await.unwrap();
    let request_id = uuid::Uuid::now_v7();
    let request = Infer {
        v: V1,
        request_id,
        step: Step {
            kind: StepKind::Other,
            est_prompt_tokens: 1,
            max_output_tokens: 8,
            needs: None,
            data_locality: None,
            privacy: Privacy::DevicesOnly,
            latency_budget_ms: 5_000,
            trace_id: "sessions".to_string(),
        },
        model: "auto".to_string(),
        body: serde_json::json!({"messages": [{"role": "user", "content": "hi"}]}),
        deadline_ms: None,
    };
    let mut reply = session.infer(request).await.unwrap();
    let kept = keep_session.then_some(session);
    let mut text = String::new();
    while let Some(delta) = reply.next().await.unwrap() {
        text += delta.content.as_deref().unwrap_or_default();
    }
    drop(kept);
    text
}

#[tokio::test(flavor = "multi_thread")]
async fn replies_survive_a_dropped_session_and_run_concurrently() {
    let (_hub, link) = start_hub();
    let mut identity = Identity::generate("Test", Platform::Linux);
    let hub = pair(&mut identity, &link).await.unwrap();
    let limit = Duration::from_secs(30);

    let alone = tokio::time::timeout(limit, ask(&identity, &hub, false)).await;
    assert_eq!(alone.expect("reply hung"), "echo: hi");

    let both = tokio::time::timeout(limit, async {
        tokio::join!(ask(&identity, &hub, true), ask(&identity, &hub, true))
    })
    .await
    .expect("concurrent replies hung");
    assert_eq!(both, ("echo: hi".to_string(), "echo: hi".to_string()));
}

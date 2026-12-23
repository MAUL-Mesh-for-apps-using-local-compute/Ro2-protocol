//! End-to-end checks against the real `maul` binary.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use maul_net::{NetConfig, NetConnection, NetEndpoint};
use maul_proto::{ErrorCode, Infer, Message, PresenceSub, Privacy, Step, StepKind, V1};

const MAUL: &str = env!("CARGO_BIN_EXE_maul");

struct Hub(Child);

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn maul(home: &Path, args: &[&str]) -> std::process::Output {
    Command::new(MAUL)
        .arg("--home")
        .arg(home)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run maul")
}

fn temp_home(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("maul-e2e-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn wait_for(path: &Path) -> Vec<u8> {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match std::fs::read(path) {
            Ok(bytes) if !bytes.is_empty() => return bytes,
            _ => assert!(Instant::now() < deadline, "{path:?} never appeared"),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A peer that has never paired and never sends `hello`.
async fn stranger(node_id: &str, addr: &str) -> (NetEndpoint, NetConnection) {
    let endpoint = NetEndpoint::bind(NetConfig {
        secret_key: iroh::SecretKey::generate(),
        relay_mode: iroh::RelayMode::Disabled,
        max_idle_timeout: None,
    })
    .await
    .unwrap();
    let addr =
        iroh::EndpointAddr::new(node_id.parse().unwrap()).with_ip_addr(addr.parse().unwrap());
    let connection = endpoint.connect(addr).await.unwrap();
    (endpoint, connection)
}

async fn first_reply(connection: &NetConnection, message: Message) -> Message {
    let mut stream = connection.open_stream().await.unwrap();
    stream.send(&message).await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), stream.recv())
        .await
        .expect("hub did not reply")
        .unwrap()
}

#[test]
fn requests_without_a_hello_are_refused_even_after_a_device_has_paired() {
    let hub_home = temp_home("auth-hub");
    let device_home = temp_home("auth-device");
    assert!(maul(&hub_home, &["init"]).status.success());
    assert!(maul(&device_home, &["init"]).status.success());
    let _hub = Hub(Command::new(MAUL)
        .arg("--home")
        .arg(&hub_home)
        .args(["hub", "start"])
        .stdout(Stdio::null())
        .spawn()
        .unwrap());
    let announce_path = hub_home.join("hub-announce.json");
    let announce: serde_json::Value = serde_json::from_slice(&wait_for(&announce_path)).unwrap();
    let paired = maul(
        &device_home,
        &["pair", "--announce", announce_path.to_str().unwrap()],
    );
    assert!(paired.status.success(), "{paired:?}");

    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let (_endpoint, connection) = stranger(
            announce["node_id"].as_str().unwrap(),
            announce["addr"].as_str().unwrap(),
        )
        .await;
        let infer = Message::Infer(Infer {
            v: V1,
            request_id: uuid::Uuid::now_v7(),
            step: Step {
                kind: StepKind::Other,
                est_prompt_tokens: 1,
                max_output_tokens: 8,
                needs: None,
                data_locality: None,
                privacy: Privacy::DevicesOnly,
                latency_budget_ms: 1_000,
                trace_id: "stranger".to_string(),
            },
            model: "auto".to_string(),
            body: serde_json::json!({"messages": [{"role": "user", "content": "hi"}]}),
            deadline_ms: None,
        });
        let presence = Message::PresenceSub(PresenceSub {
            v: V1,
            interval_ms: None,
        });
        for request in [infer, presence] {
            match first_reply(&connection, request).await {
                Message::Error(error) => assert_eq!(error.code, ErrorCode::Unauthorized),
                other => panic!("stranger was served: {other:?}"),
            }
        }
    });
}

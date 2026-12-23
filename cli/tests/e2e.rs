//! End-to-end checks against the real `maul` binary.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use maul_net::{NetConfig, NetConnection, NetEndpoint};
use maul_proto::{
    ErrorCode, Infer, Message, PairingLink, PresenceSub, Privacy, Step, StepKind, V1,
};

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
        relay_only: false,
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

/// A running hub and the pairing link it printed.
fn start_hub(home: &Path, args: &[&str]) -> (Hub, PairingLink) {
    assert!(maul(home, &["init"]).status.success());
    let hub = Hub(Command::new(MAUL)
        .arg("--home")
        .arg(home)
        .args(["hub", "start"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap());
    let link = String::from_utf8(wait_for(&home.join("pairing-link"))).unwrap();
    (hub, link.parse().unwrap())
}

#[test]
fn pairing_works_once_and_the_code_cannot_be_reused() {
    let (hub_home, first, second) = (
        temp_home("pair-hub"),
        temp_home("pair-first"),
        temp_home("pair-second"),
    );
    let (_hub, link) = start_hub(&hub_home, &["--yes"]);
    assert!(maul(&first, &["init"]).status.success());
    assert!(maul(&second, &["init"]).status.success());

    let paired = maul(&first, &["pair", &link.to_string()]);
    assert!(paired.status.success(), "{paired:?}");
    let reused = maul(&second, &["pair", &link.to_string()]);
    assert!(!reused.status.success(), "{reused:?}");

    let chat = maul(&first, &["chat", "hello"]);
    assert_eq!(String::from_utf8_lossy(&chat.stdout), "echo: hello\n");
}

#[test]
fn a_hub_nobody_is_watching_refuses_to_pair() {
    let (hub_home, device) = (temp_home("deny-hub"), temp_home("deny-device"));
    let (_hub, link) = start_hub(&hub_home, &[]);
    assert!(maul(&device, &["init"]).status.success());
    let denied = maul(&device, &["pair", &link.to_string()]);
    assert!(!denied.status.success(), "{denied:?}");
    assert!(String::from_utf8_lossy(&denied.stderr).contains("not approved"));
}

#[test]
fn requests_without_a_hello_are_refused_even_after_a_device_has_paired() {
    let (hub_home, device) = (temp_home("auth-hub"), temp_home("auth-device"));
    let (_hub, link) = start_hub(&hub_home, &["--yes"]);
    assert!(maul(&device, &["init"]).status.success());
    let paired = maul(&device, &["pair", &link.to_string()]);
    assert!(paired.status.success(), "{paired:?}");

    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let (_endpoint, connection) = stranger(&link.node_id, &link.addrs[0]).await;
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

#[test]
fn a_revoked_device_is_refused() {
    let (hub_home, device) = (temp_home("revoke-hub"), temp_home("revoke-device"));
    let (_hub, link) = start_hub(&hub_home, &["--yes"]);
    assert!(maul(&device, &["init"]).status.success());
    assert!(maul(&device, &["pair", &link.to_string()]).status.success());
    assert!(maul(&device, &["chat", "before"]).status.success());

    let listed = maul(&hub_home, &["hub", "devices"]);
    let listed = String::from_utf8_lossy(&listed.stdout).to_string();
    let device_id = listed.split_whitespace().next().expect("a paired device");
    let revoked = maul(&hub_home, &["hub", "revoke", device_id]);
    assert!(revoked.status.success(), "{revoked:?}");

    let after = maul(&device, &["chat", "after"]);
    assert!(!after.status.success(), "{after:?}");
    assert!(!maul(&hub_home, &["hub", "revoke", "d_nobody"])
        .status
        .success());
}

/// Regression: a second connection from the same identity, while the first is
/// open, used to hang. `conformance` holds two.
#[test]
fn conformance_finishes_against_a_live_hub() {
    let (hub_home, device) = (temp_home("conf-hub"), temp_home("conf-device"));
    let (_hub, link) = start_hub(&hub_home, &["--yes"]);
    assert!(maul(&device, &["init"]).status.success());
    assert!(maul(&device, &["pair", &link.to_string()]).status.success());

    let mut conformance = Command::new(MAUL)
        .arg("--home")
        .arg(&device)
        .arg("conformance")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(40);
    let status = loop {
        if let Some(status) = conformance.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = conformance.kill();
            panic!("conformance hung");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(status.success(), "{status}");
}

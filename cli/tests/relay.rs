//! Pairing and chat with direct paths off, through a relay run by the test.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use maul_proto::PairingLink;

const MAUL: &str = env!("CARGO_BIN_EXE_maul");

struct Hub(std::process::Child);

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn maul(home: &Path, args: &[&str]) -> Output {
    Command::new(MAUL)
        .arg("--home")
        .arg(home)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run maul")
}

#[test]
fn pairs_and_chats_through_a_relay_only() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut config = ServerConfig::default();
    config.relay = Some(RelayConfig::new(SocketAddr::from((Ipv4Addr::LOCALHOST, 0))));
    let relay = runtime.block_on(Server::spawn(config)).unwrap();
    let url = format!("http://{}", relay.http_addr().unwrap());

    let base = std::env::temp_dir().join(format!("maul-relay-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (hub_home, device) = (base.join("hub"), base.join("device"));
    assert!(maul(&hub_home, &["init"]).status.success());
    assert!(maul(&device, &["init"]).status.success());

    let _hub = Hub(Command::new(MAUL)
        .arg("--home")
        .arg(&hub_home)
        .args(["hub", "start", "--yes", "--relay", &url, "--relay-only"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap());
    let deadline = Instant::now() + Duration::from_secs(30);
    let link = loop {
        match std::fs::read_to_string(hub_home.join("pairing-link")) {
            Ok(link) if !link.is_empty() => break link,
            _ => assert!(Instant::now() < deadline, "no pairing link"),
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let parsed: PairingLink = link.parse().unwrap();
    assert!(parsed.addrs.is_empty(), "{link}");
    assert!(parsed.relay.is_some(), "{link}");

    let paired = maul(&device, &["pair", &link]);
    assert!(paired.status.success(), "{paired:?}");
    let chat = maul(&device, &["chat", "over the relay"]);
    assert_eq!(
        String::from_utf8_lossy(&chat.stdout),
        "echo: over the relay\n",
        "{chat:?}"
    );
    let _ = std::fs::remove_dir_all(&base);
}

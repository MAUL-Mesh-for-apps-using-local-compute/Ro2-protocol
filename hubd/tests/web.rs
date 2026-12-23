//! The daemon end to end: a device pairs after "Allow" on the web page, chats,
//! and is refused after "Revoke".

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const HUBD: &str = env!("CARGO_BIN_EXE_maul-hubd");

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        match std::fs::read_to_string(path) {
            Ok(text) if !text.is_empty() => return text,
            _ => assert!(Instant::now() < deadline, "{path:?} never appeared"),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn send(address: &str, method: &str, path: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\n\
         Content-Type: application/x-www-form-urlencoded\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

/// The CLI, built by the same workspace test run.
fn maul() -> PathBuf {
    Path::new(HUBD).with_file_name(format!("maul{}", std::env::consts::EXE_SUFFIX))
}

#[test]
fn pairing_is_approved_and_revoked_on_the_web_page() {
    assert!(Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "maul"])
        .status()
        .unwrap()
        .success());
    let base = std::env::temp_dir().join(format!("maul-hubd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let (hub_home, device) = (base.join("hub"), base.join("device"));
    let config = base.join("hubd.json");
    std::fs::write(
        &config,
        serde_json::json!({"home": hub_home, "name": "Daemon"}).to_string(),
    )
    .unwrap();
    let run = |args: &[&str]| {
        let mut command = Command::new(maul());
        command.arg("--home").arg(&device).args(args);
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        command.stderr(Stdio::piped());
        command
    };

    let _hubd = Kill(
        Command::new(HUBD)
            .arg(&config)
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let url = wait_for(&hub_home.join("web-url"));
    let (address, token) = url
        .trim()
        .strip_prefix("http://")
        .and_then(|rest| rest.split_once("/?token="))
        .unwrap();
    assert!(address.starts_with("127.0.0.1:"), "{address}");
    let link = wait_for(&hub_home.join("pairing-link"));

    assert!(send(address, "GET", "/", "").starts_with("HTTP/1.1 401"));
    assert!(send(address, "POST", "/revoke", "token=guess&device_id=x").starts_with("HTTP/1.1 401"));

    assert!(run(&["init", "--name", "<script>x</script>"])
        .status()
        .unwrap()
        .success());
    let pairing = run(&["pair", &link]).spawn().unwrap();

    let page_path = format!("/?token={token}");
    let deadline = Instant::now() + Duration::from_secs(20);
    let page = loop {
        let page = send(address, "GET", &page_path, "");
        if page.contains("<h2>Allow") {
            break page;
        }
        assert!(Instant::now() < deadline, "no request shown: {page}");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(!page.contains("<script>"), "{page}");
    let device_id = page
        .split("name=device_id value=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    send(
        address,
        "POST",
        "/answer",
        &format!("token={token}&device_id={device_id}&allow=true"),
    );
    let paired = pairing.wait_with_output().unwrap();
    assert!(paired.status.success(), "{paired:?}");

    let chat = run(&["chat", "hi"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&chat.stdout), "echo: hi\n");
    assert!(run(&["conformance"]).status().unwrap().success());

    send(
        address,
        "POST",
        "/revoke",
        &format!("token={token}&device_id={device_id}"),
    );
    assert!(!run(&["chat", "again"]).status().unwrap().success());
    let _ = std::fs::remove_dir_all(&base);
}

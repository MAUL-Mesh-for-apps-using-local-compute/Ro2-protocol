//! The daemon end to end: a device pairs after "Allow" on the web page, chats,
//! and is refused after "Revoke". Then the same through the JSON API.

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

/// Calls the JSON API and returns the status code and body.
fn api(
    address: &str,
    token: &str,
    method: &str,
    path: &str,
    body: &serde_json::Value,
) -> (u16, serde_json::Value) {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let body = body.to_string();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let status = response.split(' ').nth(1).unwrap().parse().unwrap();
    let body = response.split_once("\r\n\r\n").unwrap().1;
    (status, serde_json::from_str(body).unwrap_or_default())
}

#[test]
fn a_program_runs_the_hub_through_the_json_api() {
    use serde_json::{json, Value};
    assert!(Command::new(env!("CARGO"))
        .args(["build", "-q", "-p", "maul"])
        .status()
        .unwrap()
        .success());
    let base = std::env::temp_dir().join(format!("maul-hubd-api-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let hub_home = base.join("hub");
    let config = base.join("hubd.json");
    std::fs::write(
        &config,
        json!({"home": hub_home, "name": "Daemon", "exit_with_stdin": true}).to_string(),
    )
    .unwrap();
    let mut hubd = Kill(
        Command::new(HUBD)
            .arg(&config)
            .stdin(Stdio::piped())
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
    let call = |method: &str, path: &str, body: Value| api(address, token, method, path, &body);
    let status_when = |ready: &dyn Fn(&Value) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let (code, status) = call("GET", "/api/status", Value::Null);
            assert_eq!(code, 200);
            if ready(&status) {
                return status;
            }
            assert!(Instant::now() < deadline, "{status}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    status_when(&|s| s["ready"] == true);

    for (method, path) in [
        ("GET", "/api/status"),
        ("POST", "/api/invite"),
        ("POST", "/api/answer"),
        ("POST", "/api/revoke"),
    ] {
        assert_eq!(api(address, "guess", method, path, &json!({})).0, 401);
    }
    let bad = json!({"guest": {"name": "Asha", "requests_per_day": 5, "days": 0}});
    assert_eq!(call("POST", "/api/invite", bad).0, 400);
    let gone = json!({"device_id": "x", "allow": true});
    assert_eq!(call("POST", "/api/answer", gone).0, 404);
    assert_eq!(
        call("POST", "/api/revoke", json!({"device_id": "x"})).0,
        404
    );

    // One guest and one of the owner's own devices, each from a fresh link.
    let guest = json!({"guest": {"name": "Asha", "requests_per_day": 5, "days": 7}});
    for (home, invite, guest_name) in [
        ("guest", guest, json!("Asha")),
        ("own", json!({}), Value::Null),
    ] {
        let run = |args: &[&str]| {
            let mut command = Command::new(maul());
            command.arg("--home").arg(base.join(home)).args(args);
            command.stdin(Stdio::null()).stdout(Stdio::piped());
            command.stderr(Stdio::piped());
            command
        };
        assert!(run(&["init", "--name", home]).status().unwrap().success());
        let (code, invited) = call("POST", "/api/invite", invite);
        assert_eq!(code, 200, "{invited}");
        let pairing = run(&["pair", invited["link"].as_str().unwrap()])
            .spawn()
            .unwrap();
        let status = status_when(&|s| !s["request"].is_null());
        assert_eq!(status["request"]["name"], home);
        assert_eq!(status["request"]["guest"], guest_name);
        let device_id = &status["request"]["device_id"];
        let answer = json!({"device_id": device_id, "allow": true});
        assert_eq!(call("POST", "/api/answer", answer).0, 200);
        let paired = pairing.wait_with_output().unwrap();
        assert!(paired.status.success(), "{paired:?}");
        let chat = run(&["chat", "hi"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&chat.stdout), "echo: hi\n");

        let find = |s: &Value| {
            let devices = s["devices"].as_array().unwrap();
            devices
                .iter()
                .find(|d| &d["device_id"] == device_id)
                .cloned()
        };
        let status = status_when(&|s| find(s).is_some());
        let device = find(&status).unwrap();
        assert_eq!(device["guest"]["name"], guest_name);
        if home == "guest" {
            assert_eq!(device["guest"]["daily_requests"], 5);
            status_when(&|s| find(s).unwrap()["usage"]["requests"] == 1);
            let revoke = json!({"device_id": device_id});
            assert_eq!(call("POST", "/api/revoke", revoke).0, 200);
            assert_eq!(
                find(&call("GET", "/api/status", Value::Null).1).unwrap()["revoked"],
                true
            );
            assert!(!run(&["chat", "again"]).status().unwrap().success());
        }
    }

    // The hub ends with the program that started it.
    drop(hubd.0.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(20);
    while hubd.0.try_wait().unwrap().is_none() {
        assert!(Instant::now() < deadline, "the hub outlived its parent");
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(&base);
}

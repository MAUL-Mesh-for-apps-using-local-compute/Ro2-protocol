//! The hub's local OpenAI-compatible endpoint, over real HTTP.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MAUL: &str = env!("CARGO_BIN_EXE_maul");

struct Hub(std::process::Child, std::path::PathBuf);

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

fn wait_for(path: &std::path::Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match std::fs::read_to_string(path) {
            Ok(text) if text.ends_with('\n') => return text,
            _ => assert!(Instant::now() < deadline, "{path:?} never appeared"),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Sends one request and returns the whole response.
fn send(address: &str, method: &str, path: &str, token: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn local_endpoint_needs_the_token_and_answers_like_openai() {
    let home = std::env::temp_dir().join(format!("maul-http-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let run = |args: &[&str]| {
        let mut command = Command::new(MAUL);
        command.arg("--home").arg(&home).args(args);
        command.stdin(Stdio::null()).stdout(Stdio::null());
        command
    };
    assert!(run(&["init"]).status().unwrap().success());
    let hub = Hub(
        run(&["hub", "start", "--http-port", "0"]).spawn().unwrap(),
        home.clone(),
    );

    // Two lines: the base URL, then the token.
    let file = wait_for(&home.join("local-endpoint"));
    let (url, token) = file.trim_end().split_once('\n').unwrap();
    let address = url
        .strip_prefix("http://")
        .and_then(|rest| rest.strip_suffix("/v1"))
        .unwrap();
    assert!(address.starts_with("127.0.0.1:"), "{address}");

    let chat = "/v1/chat/completions";
    let ask = r#"{"model":"auto","messages":[{"role":"user","content":"hi"}]}"#;
    for wrong in ["", "nope"] {
        let response = send(address, "POST", chat, wrong, ask);
        assert!(response.starts_with("HTTP/1.1 401"), "{response}");
    }

    let models = send(address, "GET", "/v1/models", token, "");
    assert!(models.contains(r#""id":"reference-model""#), "{models}");

    let whole = send(address, "POST", chat, token, ask);
    assert!(whole.starts_with("HTTP/1.1 200"), "{whole}");
    assert!(whole.contains(r#""content":"echo: hi""#), "{whole}");

    let streamed = send(
        address,
        "POST",
        chat,
        token,
        r#"{"stream":true,"messages":[{"role":"user","content":"hi"}]}"#,
    );
    assert!(streamed.contains(r#""content":"echo: hi""#), "{streamed}");
    assert!(streamed.contains(r#""finish_reason":"stop""#), "{streamed}");
    assert!(streamed.contains("data: [DONE]"), "{streamed}");

    let unknown = send(
        address,
        "POST",
        chat,
        token,
        r#"{"model":"x","messages":[]}"#,
    );
    assert!(unknown.starts_with("HTTP/1.1 404"), "{unknown}");

    // The same token after a restart, so tools keep working.
    drop(hub);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("local-endpoint"), &file).unwrap();
    assert!(run(&["init"]).status().unwrap().success());
    let _hub = Hub(
        run(&["hub", "start", "--http-port", "0"]).spawn().unwrap(),
        home.clone(),
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let (url, kept) = loop {
        let again = wait_for(&home.join("local-endpoint"));
        if let Some((url, kept)) = again.trim_end().split_once('\n') {
            if again != file {
                break (url.to_string(), kept.to_string());
            }
        }
        assert!(std::time::Instant::now() < deadline, "not restarted");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(kept, token);
    let address = url.trim_start_matches("http://").trim_end_matches("/v1");
    let models = send(address, "GET", "/v1/models", token, "");
    assert!(models.starts_with("HTTP/1.1 200"), "{models}");
}

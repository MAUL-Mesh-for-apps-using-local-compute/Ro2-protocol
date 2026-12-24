//! `maul hub start --model` against stand-ins for `llama-server`.
#![cfg(unix)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

const MAUL: &str = env!("CARGO_BIN_EXE_maul");

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("maul-llama-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn script(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("fake-llama-server");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn maul(home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(MAUL);
    command.arg("--home").arg(home).args(args);
    command.stdin(Stdio::null());
    command
}

fn run(home: &Path, args: &[&str]) -> Output {
    maul(home, args).output().unwrap()
}

fn until<T>(mut ready: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_model_server_that_exits_is_reported_without_a_panic() {
    let home = scratch("exits");
    let server = script(&home, "exit 1");
    assert!(run(&home, &["init"]).status.success());
    let server = server.to_str().unwrap();
    let output = run(
        &home,
        &[
            "hub",
            "start",
            "--model",
            "m.gguf",
            "--llama-server",
            server,
        ],
    );
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(errors.contains("llama-server did not start"), "{errors}");
    assert!(!errors.contains("panicked"), "{errors}");
    std::fs::remove_dir_all(&home).unwrap();
}

/// Answers as `llama-server` would; what it does with a chat depends on the
/// words in the prompt.
fn answer(stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut head = String::new();
    let mut length = 0;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
        if line == "\r\n" {
            break;
        }
        head.push_str(&line);
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let body = String::from_utf8_lossy(&body);

    let mut stream = stream;
    let mut reply = |status: &str, text: &str| {
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\nConnection: close\r\n\r\n{text}"
        );
    };
    let word = "data: {\"choices\":[{\"delta\":{\"content\":\"word\"}}]}\n\n";
    let end = "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
    if head.starts_with("GET /v1/models") {
        reply("200 OK", r#"{"data":[{"id":"tiny:1b"},{"id":"other:7b"}]}"#);
    } else if body.contains("which model") {
        let asked: serde_json::Value = serde_json::from_str(&body).unwrap();
        let word = word.replace("word", asked["model"].as_str().unwrap());
        reply("200 OK", &format!("{word}{end}"));
    } else if head.starts_with("GET /health") {
        reply("200 OK", "");
    } else if body.contains("too long") {
        reply(
            "400 Bad Request",
            r#"{"error":{"type":"exceed_context_size_error"}}"#,
        );
    } else if body.contains("cut off") {
        reply("200 OK", word);
    } else {
        // Longer than the HTTP client's default limit.
        std::thread::sleep(Duration::from_secs(35));
        reply("200 OK", &format!("{word}{end}"));
    }
}

/// Sends a chat to the hub's local API and returns the whole response.
fn post_local(home: &Path, message: &str) -> String {
    let file = std::fs::read_to_string(home.join("local-endpoint")).unwrap();
    let (url, token) = file.trim_end().split_once('\n').unwrap();
    let address = url.trim_start_matches("http://").trim_end_matches("/v1");
    let body = format!(r#"{{"messages":[{{"role":"user","content":"{message}"}}]}}"#);
    let mut stream = TcpStream::connect(address).unwrap();
    write!(
        stream,
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {address}\r\n\
         Authorization: Bearer {token}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

struct Hub(Child, PathBuf);

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        // The stand-in process the hub leaves behind.
        if let Ok(pid) = std::fs::read_to_string(self.1.join("fake-llama-server.pid")) {
            let _ = Command::new("kill").arg(pid.trim()).status();
        }
    }
}

#[test]
fn a_paired_device_gets_slow_replies_whole_and_failures_as_errors() {
    let home = scratch("serves");
    let guest = scratch("serves-guest");
    let server = script(
        &home,
        "echo $$ > \"$0.pid\"\necho \"$@\" > \"$0.args\"\nexec sleep 300",
    );
    assert!(run(&home, &["init"]).status.success());
    assert!(run(&guest, &["init"]).status.success());

    let log = std::fs::File::create(home.join("hub.log")).unwrap();
    let server = server.to_str().unwrap();
    let _hub = Hub(
        maul(
            &home,
            &[
                "hub",
                "start",
                "--yes",
                "--http-port",
                "0",
                "--model",
                "tiny.gguf",
                "--llama-server",
                server,
            ],
        )
        .stdout(log)
        .spawn()
        .unwrap(),
        home.clone(),
    );

    let args = until(|| {
        std::fs::read_to_string(home.join("fake-llama-server.args"))
            .ok()
            .filter(|args| args.ends_with('\n'))
    });
    let port: u16 = args
        .split_whitespace()
        .skip_while(|arg| *arg != "--port")
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || answer(stream));
        }
    });

    let link = until(|| {
        let text = std::fs::read_to_string(home.join("hub.log")).unwrap();
        let link = text.split("maul pair '").nth(1)?.split('\'').next()?;
        Some(link.to_string())
    });
    assert!(run(&guest, &["pair", &link]).status.success());

    let chat = |message: &str| {
        let output = run(&guest, &["chat", message]);
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8_lossy(&text).into_owned(),
        )
    };
    let (ok, text) = chat("too long");
    assert!(!ok && text.contains("longer than"), "{text}");
    let response = post_local(&home, "too long");
    assert!(response.starts_with("HTTP/1.1 400"), "{response}");
    let (ok, text) = chat("cut off");
    assert!(!ok && text.contains("mid-reply"), "{text}");
    let (ok, text) = chat("slow");
    assert!(ok && text.contains("word"), "{text}");

    std::fs::remove_dir_all(&home).unwrap();
    std::fs::remove_dir_all(&guest).unwrap();
}

#[test]
fn an_engine_already_running_here_answers_with_the_chosen_model() {
    let home = scratch("engine");
    let guest = scratch("engine-guest");
    assert!(run(&home, &["init"]).status.success());
    assert!(run(&guest, &["init"]).status.success());
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || answer(stream));
        }
    });

    for (url, options, expected) in [
        (url.as_str(), &[][..], "tiny:1b, other:7b"),
        ("http://192.0.2.1/v1", &[][..], "must be on this machine"),
        (url.as_str(), &["--engine-model", "nope"][..], "no model"),
    ] {
        let args = [&["hub", "start", "--engine-url", url][..], options].concat();
        let output = run(&home, &args);
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && errors.contains(expected),
            "{errors}"
        );
        assert!(!errors.contains("panicked"), "{errors}");
    }

    let log = std::fs::File::create(home.join("hub.log")).unwrap();
    let _hub = Hub(
        maul(
            &home,
            &[
                "hub",
                "start",
                "--yes",
                "--engine-url",
                &url,
                "--engine-model",
                "tiny:1b",
            ],
        )
        // Must be ignored: prompts stay on this machine.
        .env("http_proxy", "http://192.0.2.1:9")
        .stdout(log)
        .spawn()
        .unwrap(),
        home.clone(),
    );
    let link = until(|| {
        let text = std::fs::read_to_string(home.join("hub.log")).unwrap();
        let link = text.split("maul pair '").nth(1)?.split('\'').next()?;
        Some(link.to_string())
    });
    assert!(run(&guest, &["pair", &link]).status.success());
    let output = run(&guest, &["chat", "which model"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && text.contains("tiny:1b"),
        "{text}"
    );

    std::fs::remove_dir_all(&home).unwrap();
    std::fs::remove_dir_all(&guest).unwrap();
}

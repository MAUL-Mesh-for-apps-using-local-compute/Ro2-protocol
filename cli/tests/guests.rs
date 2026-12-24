//! Guests on a real hub: invited, limited, waiting their turn and cut off.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use maul_client::remote::{pair, Identity, KnownHub, RemoteError, Session};
use maul_proto::{ErrorCode, Infer, Platform, Privacy, Step, StepKind, V1};

const MAUL: &str = env!("CARGO_BIN_EXE_maul");

struct Hub(Child);

impl Drop for Hub {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("maul-guests-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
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

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn start_hub(home: &Path, options: &[&str]) -> Hub {
    assert!(run(home, &["init"]).status.success());
    let link = home.join("pairing-link");
    let _ = std::fs::remove_file(&link);
    let hub = maul(home, &["hub", "start", "--yes", "--no-advertise"])
        .args(options)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let hub = Hub(hub);
    let deadline = Instant::now() + Duration::from_secs(20);
    while std::fs::read_to_string(&link).map_or(true, |l| l.is_empty()) {
        assert!(Instant::now() < deadline, "the hub did not start");
        std::thread::sleep(Duration::from_millis(50));
    }
    hub
}

fn invite(home: &Path, args: &[&str]) -> String {
    let output = run(home, &[&["hub", "invite"][..], args].concat());
    assert!(output.status.success(), "{output:?}");
    let text = text(&output);
    let link = text.split("maul pair '").nth(1).unwrap();
    link.split('\'').next().unwrap().to_string()
}

/// A model server that says "word" every 100 ms: 5 times, or for a minute if
/// the prompt asks for a long reply.
fn slow_engine() -> String {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || answer(stream));
        }
    });
    url
}

fn answer(mut stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let (mut first, mut length) = (String::new(), 0);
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
        if first.is_empty() {
            first = line;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    let ok = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n";
    if first.starts_with("GET") {
        let models = r#"{"data":[{"id":"slow"}]}"#;
        let _ = write!(stream, "{ok}{models}");
        return;
    }
    let long = String::from_utf8_lossy(&body).contains("long");
    let _ = write!(stream, "{ok}");
    for _ in 0..if long { 600 } else { 5 } {
        let word = r#"data: {"choices":[{"delta":{"content":"word "}}]}"#;
        if write!(stream, "{word}\n\n").is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let end = r#"data: {"choices":[{"delta":{},"finish_reason":"stop"}]}"#;
    let _ = write!(stream, "{end}\n\ndata: [DONE]\n\n");
}

async fn guest(home: &Path, args: &[&str]) -> (Identity, KnownHub) {
    let mut identity = Identity::generate("Guest", Platform::Linux);
    let hub = pair(&mut identity, &invite(home, args)).await.unwrap();
    (identity, hub)
}

/// Asks once; the text received, and the error if it ended in one.
async fn ask(
    (identity, hub): &(Identity, KnownHub),
    body: serde_json::Value,
) -> (String, Option<RemoteError>) {
    let session = match Session::connect(identity, hub).await {
        Ok(session) => session,
        Err(error) => return (String::new(), Some(error)),
    };
    let request = Infer {
        v: V1,
        request_id: uuid::Uuid::now_v7(),
        step: Step {
            kind: StepKind::Other,
            est_prompt_tokens: 1,
            max_output_tokens: 8,
            needs: None,
            data_locality: None,
            privacy: Privacy::DevicesOnly,
            latency_budget_ms: 5_000,
            trace_id: "guests".to_string(),
        },
        model: "auto".to_string(),
        body,
        deadline_ms: None,
    };
    let mut reply = session.infer(request).await.unwrap();
    let mut text = String::new();
    loop {
        match reply.next().await {
            Ok(Some(delta)) => text += delta.content.as_deref().unwrap_or_default(),
            Ok(None) => return (text, None),
            Err(error) => return (text, Some(error)),
        }
    }
}

fn says(words: &str) -> serde_json::Value {
    serde_json::json!({"messages": [{"role": "user", "content": words}]})
}

fn code(error: &Option<RemoteError>) -> Option<ErrorCode> {
    match error {
        Some(RemoteError::Refused(error)) => Some(error.code),
        _ => None,
    }
}

#[test]
fn a_guest_is_held_to_the_daily_limit_even_after_a_restart() {
    let (home, device) = (scratch("limit"), scratch("limit-guest"));
    let hub = start_hub(&home, &[]);
    assert!(run(&device, &["init", "--name", "Impostor"])
        .status
        .success());
    let link = invite(&home, &["Asha", "--requests-per-day", "2", "--days", "3"]);
    assert!(run(&device, &["pair", &link]).status.success());
    let reused = scratch("limit-reused");
    assert!(run(&reused, &["init"]).status.success());
    assert!(!run(&reused, &["pair", &link]).status.success());

    for _ in 0..2 {
        assert!(run(&device, &["chat", "hi"]).status.success());
    }
    let refused = run(&device, &["chat", "hi"]);
    let error = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success() && error.contains("quota"),
        "{error}"
    );

    drop(hub);
    let _hub = start_hub(&home, &[]);
    assert!(!run(&device, &["chat", "hi"]).status.success());

    // The owner's name for them, not the device's own.
    let listed = text(&run(&home, &["hub", "devices"]));
    assert!(
        listed.contains("Asha") && !listed.contains("Impostor"),
        "{listed}"
    );
    assert!(listed.contains("today 2 of 2 requests"), "{listed}");
    let usage = std::fs::read_to_string(home.join("usage.json")).unwrap();
    assert!(!usage.contains("hi"), "counts only: {usage}");
}

#[tokio::test(flavor = "multi_thread")]
async fn guests_take_turns_get_tools_only_if_allowed_and_can_be_cut_off_mid_reply() {
    let home = scratch("turns");
    let engine = slow_engine();
    let _hub = start_hub(&home, &["--engine-url", &engine]);
    let first = guest(&home, &["First"]).await;
    let second = guest(&home, &["Second", "--tools"]).await;

    let ((one, no_error), (two, nor_here)) =
        tokio::join!(ask(&first, says("short")), ask(&second, says("short")));
    assert!(
        no_error.is_none() && nor_here.is_none(),
        "{no_error:?} {nor_here:?}"
    );
    assert_eq!((one, two), ("word ".repeat(5), "word ".repeat(5)));

    let mut with_tools = says("short");
    with_tools["tools"] = serde_json::json!([{"type": "function"}]);
    let (_, error) = ask(&first, with_tools.clone()).await;
    assert_eq!(code(&error), Some(ErrorCode::Unauthorized), "{error:?}");
    let (heard, error) = ask(&second, with_tools).await;
    assert!(error.is_none() && !heard.is_empty(), "{error:?}");

    let device_id = first.0.device_id.clone();
    let revoke_home = home.clone();
    let revoke = tokio::task::spawn_blocking(move || {
        std::thread::sleep(Duration::from_millis(1_500));
        run(&revoke_home, &["hub", "revoke", &device_id])
    });
    let started = Instant::now();
    let (heard, error) = ask(&first, says("a long reply")).await;
    assert!(revoke.await.unwrap().status.success());
    assert!(!heard.is_empty());
    assert_eq!(code(&error), Some(ErrorCode::PassRevoked), "{error:?}");
    assert!(started.elapsed() < Duration::from_secs(10));

    // The slot is free again, and only the first guest lost access.
    let (_, error) = ask(&second, says("short")).await;
    assert!(error.is_none(), "{error:?}");
    let (_, error) = ask(&first, says("short")).await;
    assert!(error.is_some());
}

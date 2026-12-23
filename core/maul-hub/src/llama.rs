//! `llama-server` backend adapter, per `ARCHITECTURE.md` §7 and
//! `GATES.md`'s G2.1: spawns `llama-server` on loopback, health-checks it,
//! restarts it (with backoff) if it dies, and maps its OpenAI-compatible
//! streaming responses onto [`Backend`].
//!
//! This module never links `llama.cpp` into this binary — it shells out to
//! the `llama-server` executable (MIT-licensed, installed separately,
//! e.g. via `brew install llama.cpp`) and speaks HTTP to it on loopback,
//! so this crate's own dependency tree and licence surface are unaffected
//! by which backend binary a deployment points at.

use std::io::BufRead;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use maul_proto::common::ErrorCode;
use maul_proto::{Delta, Infer};

use crate::backend::{Backend, BackendOutcome};

#[derive(Debug, Clone)]
pub struct LlamaConfig {
    /// Path to the `llama-server` executable.
    pub binary_path: PathBuf,
    /// Path to a GGUF model file.
    pub model_path: PathBuf,
    pub port: u16,
    /// How long [`LlamaBackend::start`] waits for `/health` before giving
    /// up, and the per-attempt ceiling a background restart also uses.
    pub startup_timeout: Duration,
}

struct ManagedProcess {
    child: Child,
}

/// Killing the process on drop means a backend that goes out of scope (or
/// gets replaced by a fresh spawn) never leaves an orphaned `llama-server`
/// bound to the port.
impl Drop for ManagedProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Inner {
    config: LlamaConfig,
    process: Mutex<Option<ManagedProcess>>,
    restarting: AtomicBool,
    client: reqwest::blocking::Client,
}

/// A `llama-server` backend. Cheap to clone — every clone shares the same
/// managed process and HTTP client.
#[derive(Clone)]
pub struct LlamaBackend(Arc<Inner>);

impl LlamaBackend {
    pub fn new(config: LlamaConfig) -> Self {
        Self(Arc::new(Inner {
            config,
            process: Mutex::new(None),
            restarting: AtomicBool::new(false),
            client: reqwest::blocking::Client::new(),
        }))
    }

    fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.0.config.port)
    }

    fn health_check(&self) -> bool {
        self.0
            .client
            .get(format!("{}/health", self.base_url()))
            .timeout(Duration::from_secs(2))
            .send()
            .map(|response| response.status().is_success())
            .unwrap_or(false)
    }

    fn is_alive(&self) -> bool {
        let mut guard = self.0.process.lock().unwrap();
        match guard.as_mut() {
            Some(managed) => matches!(managed.child.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Spawns `llama-server` (binding only to `127.0.0.1`, never a
    /// non-loopback address) and blocks until `/health` succeeds or
    /// `startup_timeout` elapses.
    fn spawn_and_wait_healthy(&self) -> bool {
        {
            let mut guard = self.0.process.lock().unwrap();
            *guard = None; // drop (and kill) any stale handle first
            let child = Command::new(&self.0.config.binary_path)
                .arg("-m")
                .arg(&self.0.config.model_path)
                .arg("--host")
                .arg("127.0.0.1")
                .arg("--port")
                .arg(self.0.config.port.to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            match child {
                Ok(child) => *guard = Some(ManagedProcess { child }),
                Err(error) => {
                    tracing::warn!(%error, "failed to spawn llama-server");
                    return false;
                }
            }
        }

        let deadline = Instant::now() + self.0.config.startup_timeout;
        while Instant::now() < deadline {
            if self.health_check() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    /// Starts the backend and blocks until it's healthy. Call this once
    /// at hub startup; [`Backend::run`] never blocks waiting for a cold
    /// start — if the process has since died, it returns
    /// `model_unavailable` immediately and triggers a restart in the
    /// background instead.
    pub fn start(&self) -> bool {
        self.spawn_and_wait_healthy()
    }

    /// Triggers a background respawn with exponential backoff, unless one
    /// is already in flight.
    fn trigger_restart(&self) {
        if self.0.restarting.swap(true, Ordering::SeqCst) {
            return;
        }
        let backend = self.clone();
        std::thread::spawn(move || {
            let mut backoff = Duration::from_millis(200);
            for _ in 0..5 {
                if backend.spawn_and_wait_healthy() {
                    break;
                }
                std::thread::sleep(backoff);
                backoff = (backoff * 2).min(Duration::from_secs(5));
            }
            backend.0.restarting.store(false, Ordering::SeqCst);
        });
    }

    /// Kills the managed process, for tests that need to simulate a
    /// backend crash.
    pub fn kill_for_test(&self) {
        self.0.process.lock().unwrap().take();
    }
}

impl Backend for LlamaBackend {
    fn run(
        &self,
        request: &Infer,
        emit: &mut dyn FnMut(Delta),
        cancelled: &AtomicBool,
    ) -> BackendOutcome {
        if !self.is_alive() {
            self.trigger_restart();
            return BackendOutcome::Error(
                ErrorCode::ModelUnavailable,
                "llama-server is not currently running".to_string(),
            );
        }

        let mut body = request.body.clone();
        if let Some(object) = body.as_object_mut() {
            object.insert("stream".to_string(), serde_json::Value::Bool(true));
        }

        let response = match self
            .0
            .client
            .post(format!("{}/v1/chat/completions", self.base_url()))
            .json(&body)
            .send()
        {
            Ok(response) if response.status().is_success() => response,
            Ok(response) => {
                return BackendOutcome::Error(
                    ErrorCode::ModelUnavailable,
                    format!("llama-server returned {}", response.status()),
                );
            }
            Err(error) => {
                return BackendOutcome::Error(
                    ErrorCode::ModelUnavailable,
                    format!("llama-server request failed: {error}"),
                );
            }
        };

        let mut reader = std::io::BufReader::new(response);
        let mut completion_tokens: u64 = 0;
        let mut finish_reason = "stop".to_string();
        let mut line = String::new();
        loop {
            if cancelled.load(Ordering::SeqCst) {
                return BackendOutcome::Cancelled;
            }
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {}
                Err(_) => break,
            }
            let Some(data) = line.trim().strip_prefix("data: ") else {
                continue;
            };
            if data == "[DONE]" {
                break;
            }
            let Ok(chunk) = serde_json::from_str::<serde_json::Value>(data) else {
                continue;
            };
            let Some(choice) = chunk.get("choices").and_then(|c| c.get(0)) else {
                continue;
            };
            if let Some(delta) = choice.get("delta").and_then(map_delta) {
                // Each content or reasoning delta is one generated token.
                if delta.content.is_some() || delta.reasoning.is_some() {
                    completion_tokens += 1;
                }
                emit(delta);
            }
            if let Some(reason) = choice.get("finish_reason").and_then(|r| r.as_str()) {
                finish_reason = reason.to_string();
            }
        }

        BackendOutcome::Done {
            completion_tokens,
            finish_reason,
        }
    }
}

/// Maps one OpenAI streaming `delta` object, or `None` if it carries nothing.
/// Thinking models stream their thoughts as `reasoning_content`.
fn map_delta(delta: &serde_json::Value) -> Option<Delta> {
    let text = |key: &str| delta.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let mapped = Delta {
        content: text("content"),
        tool_calls: delta.get("tool_calls").and_then(|t| t.as_array()).cloned(),
        reasoning: text("reasoning_content"),
    };
    (mapped.content.is_some() || mapped.tool_calls.is_some() || mapped.reasoning.is_some())
        .then_some(mapped)
}

#[cfg(test)]
mod tests {
    use super::map_delta;
    use serde_json::json;

    #[test]
    fn reasoning_content_is_forwarded_as_reasoning() {
        let delta = map_delta(&json!({"reasoning_content": "hmm"})).unwrap();
        assert_eq!(delta.reasoning.as_deref(), Some("hmm"));
        assert_eq!(delta.content, None);
    }

    #[test]
    fn content_and_tool_calls_pass_through_and_empty_deltas_are_dropped() {
        let delta = map_delta(&json!({"content": "hi", "tool_calls": [{"index": 0}]})).unwrap();
        assert_eq!(delta.content.as_deref(), Some("hi"));
        assert_eq!(delta.tool_calls, Some(vec![json!({"index": 0})]));
        assert!(map_delta(&json!({"role": "assistant", "content": null})).is_none());
    }
}

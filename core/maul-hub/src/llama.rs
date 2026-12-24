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

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use maul_proto::common::ErrorCode;
use maul_proto::{Delta, Infer};

use crate::backend::{Backend, BackendOutcome};
use crate::openai::{chat, client};

#[derive(Debug, Clone)]
pub struct LlamaConfig {
    /// Path to the `llama-server` executable.
    pub binary_path: PathBuf,
    /// Path to a GGUF model file.
    pub model_path: PathBuf,
    /// The loopback port; 0 picks a free one.
    pub port: u16,
    /// Tokens of context each request is guaranteed. Memory use grows with
    /// this times `parallel`.
    pub context_tokens: u32,
    /// Requests generated at once; others wait their turn.
    pub parallel: u32,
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

fn free_port() -> Option<u16> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).ok()?;
    Some(listener.local_addr().ok()?.port())
}

/// A `llama-server` backend. Cheap to clone — every clone shares the same
/// managed process and HTTP client.
#[derive(Clone)]
pub struct LlamaBackend(Arc<Inner>);

impl LlamaBackend {
    pub fn new(mut config: LlamaConfig) -> Self {
        if config.port == 0 {
            // Never a fixed port: whatever already listens there would be
            // taken for our own server.
            config.port = free_port().unwrap_or(0);
        }
        Self(Arc::new(Inner {
            config,
            process: Mutex::new(None),
            restarting: AtomicBool::new(false),
            client: client(),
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
                // Without these the server picks its own sizes, and the
                // context the hub advertises is not guaranteed.
                .arg("--ctx-size")
                .arg(
                    self.0
                        .config
                        .context_tokens
                        .saturating_mul(self.0.config.parallel)
                        .to_string(),
                )
                .arg("--parallel")
                .arg(self.0.config.parallel.to_string())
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
            // A server that exited (bad model, no memory) will not recover
            // by waiting.
            if !self.is_alive() {
                tracing::warn!("llama-server exited while starting");
                return false;
            }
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

        chat(
            &self.0.client,
            &format!("{}/v1", self.base_url()),
            None,
            request.body.clone(),
            emit,
            cancelled,
        )
    }
}

#[cfg(all(test, unix))]
mod process_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn passes_its_limits_and_gives_up_as_soon_as_the_server_exits() {
        let dir = std::env::temp_dir().join(format!("ro2-fake-llama-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Stands in for llama-server: records its arguments, then exits.
        let binary_path = dir.join("fake-llama-server");
        std::fs::write(
            &binary_path,
            "#!/bin/sh\necho \"$@\" > \"$0.args\"\nexit 1\n",
        )
        .unwrap();
        std::fs::set_permissions(&binary_path, std::fs::Permissions::from_mode(0o755)).unwrap();

        let backend = LlamaBackend::new(LlamaConfig {
            binary_path,
            model_path: dir.join("model.gguf"),
            port: 0,
            context_tokens: 2_048,
            parallel: 3,
            startup_timeout: Duration::from_secs(120),
        });
        let started = Instant::now();
        assert!(!backend.start());
        assert!(started.elapsed() < Duration::from_secs(60));

        let args = std::fs::read_to_string(dir.join("fake-llama-server.args")).unwrap();
        assert!(args.contains("--host 127.0.0.1"), "{args}");
        assert!(args.contains("--ctx-size 6144 --parallel 3"), "{args}");
        assert!(!args.contains("--port 0 "), "{args}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

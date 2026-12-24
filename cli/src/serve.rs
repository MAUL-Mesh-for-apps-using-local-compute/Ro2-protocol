//! `maul serve`: the hub's local OpenAI-compatible endpoint, on a paired
//! device. Requests arriving on loopback are sent over the mesh to the hub,
//! so programs that only speak HTTP (or Node) can use it.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use maul_client::remote::{Dialer, KnownHub, RemoteError, Session};
use maul_hub::{Backend, BackendOutcome, Scheduler, SchedulerConfig};
use maul_proto::common::ErrorCode;
use maul_proto::{Delta, Infer};
use tokio::runtime::Handle;

use crate::http;
use crate::store::{Identity, Store};

struct Forward {
    identity: Identity,
    hub: KnownHub,
    runtime: Handle,
    dialer: Dialer,
}

impl Forward {
    async fn run(
        &self,
        request: &Infer,
        emit: &mut dyn FnMut(Delta),
    ) -> Result<BackendOutcome, RemoteError> {
        let session = self.dialer.connect(&self.identity, &self.hub).await?;
        let mut reply = session.infer(request.clone()).await?;
        while let Some(delta) = reply.next().await? {
            emit(delta);
        }
        let done = reply.done();
        Ok(BackendOutcome::Done {
            completion_tokens: done.map_or(0, |d| d.usage.completion_tokens),
            finish_reason: done.map_or_else(|| "stop".to_string(), |d| d.finish_reason.clone()),
        })
    }
}

impl Backend for Forward {
    // Runs on the scheduler's own thread, so blocking here is fine.
    fn run(
        &self,
        request: &Infer,
        emit: &mut dyn FnMut(Delta),
        cancelled: &AtomicBool,
    ) -> BackendOutcome {
        self.runtime.block_on(async {
            tokio::select! {
                result = Forward::run(self, request, emit) => match result {
                    Ok(outcome) => outcome,
                    Err(RemoteError::Refused(error)) => {
                        BackendOutcome::Error(error.code, error.message)
                    }
                    Err(error) => {
                        BackendOutcome::Error(ErrorCode::ModelUnavailable, error.to_string())
                    }
                },
                // Dropping the stream makes the hub stop generating.
                () = until(cancelled) => BackendOutcome::Cancelled,
            }
        })
    }
}

async fn until(cancelled: &AtomicBool) {
    while !cancelled.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Serves until interrupted, or until stdin closes if asked to, so that a
/// parent process can never leave it behind.
pub async fn cmd_serve(store: &Store, port: u16, until_stdin_closes: bool) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let hub = store.load_hub()?;
    // Fail now, with a clear message, if the hub cannot be reached.
    let session = Session::connect(&identity, &hub).await?;
    let model: Arc<str> = session
        .hello
        .capabilities
        .models
        .first()
        .map_or("auto", |model| model.id.as_str())
        .into();

    let scheduler = Arc::new(Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency: 1,
        },
        Arc::new(Box::new(Forward {
            identity,
            hub,
            runtime: Handle::current(),
            dialer: Dialer::default(),
        }) as Box<dyn Backend>),
    ));
    let listener = http::bind(port).await?;
    let url = format!("http://{}/v1", listener.local_addr()?);
    let token = data_encoding::HEXLOWER.encode(&iroh::SecretKey::generate().to_bytes());
    let path = store.dir().join("local-endpoint");
    store.write_private(&path, format!("{url}\n{token}\n").as_bytes())?;
    println!("Local API: {url} (token in {})", path.display());

    let api = http::Api {
        scheduler,
        model,
        token: token.into(),
        // The hub applies the real limits to this device.
        rate_per_min: u32::MAX,
    };
    let server = http::serve(listener, api);
    if !until_stdin_closes {
        return Ok(server.await?);
    }
    let (closed_tx, closed) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let mut buffer = [0; 64];
        while matches!(std::io::stdin().read(&mut buffer), Ok(n) if n > 0) {}
        let _ = closed_tx.send(());
    });
    tokio::select! {
        result = server => Ok(result?),
        _ = closed => Ok(()),
    }
}

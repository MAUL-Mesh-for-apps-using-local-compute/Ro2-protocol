//! Pluggable inference backends for the hub's scheduler, per
//! `ARCHITECTURE.md` §7. This crate ships no concrete backend beyond its
//! own tests — the `llama-server` adapter is G2.1's job — only the trait
//! the scheduler drives.

use std::sync::atomic::AtomicBool;

use maul_proto::common::ErrorCode;
use maul_proto::{Delta, Infer};

/// What a backend produced for one request.
#[derive(Debug, Clone, PartialEq)]
pub enum BackendOutcome {
    Done {
        completion_tokens: u64,
        finish_reason: String,
    },
    Error(ErrorCode, String),
    Cancelled,
}

/// Something the scheduler can run a request against. `&self`, not
/// `&mut self`, so one backend instance can be shared (behind an `Arc`)
/// across concurrently running requests — matching a real backend like
/// `llama-server`, reached over its own HTTP client.
///
/// Implementations must poll `cancelled` often enough to return within
/// this gate's 200 ms cancellation bound once it is set.
pub trait Backend: Send + Sync {
    fn run(
        &self,
        request: &Infer,
        emit: &mut dyn FnMut(Delta),
        cancelled: &AtomicBool,
    ) -> BackendOutcome;
}

/// Lets a caller pick a concrete backend at runtime (e.g. the CLI's hub
/// command, choosing between `LlamaBackend` and a trivial echo backend
/// depending on whether `--model` was given) while `Scheduler<B>` still
/// only needs to know about one concrete, `Sized` `B`.
impl Backend for Box<dyn Backend> {
    fn run(
        &self,
        request: &Infer,
        emit: &mut dyn FnMut(Delta),
        cancelled: &AtomicBool,
    ) -> BackendOutcome {
        (**self).run(request, emit, cancelled)
    }
}

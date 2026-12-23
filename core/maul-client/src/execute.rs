//! Executes a step's placement chain: tries the targets `maul_router::place`
//! returns, in order, falling back on error/timeout/disconnect, per
//! `ARCHITECTURE.md` §6 ("Execution").

use maul_proto::common::ErrorCode;
use maul_proto::Step;
use maul_router::{place, Policy, Target};

use crate::error::ClientError;

/// What came back from trying one target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptOutcome {
    /// A first token arrived within the step's `latency_budget_ms`.
    FirstToken { ttft_ms: u64 },
    /// The target returned an error frame.
    Error(ErrorCode),
    /// The connection dropped before any reply arrived.
    Disconnected,
    /// No first token arrived within `latency_budget_ms`.
    TimedOut,
}

/// One target the client tried, and what happened.
#[derive(Debug, Clone, PartialEq)]
pub struct AttemptRecord {
    pub target: Target,
    pub outcome: AttemptOutcome,
}

/// Every target tried for one `execute()` call, in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExecutionTrace {
    pub attempts: Vec<AttemptRecord>,
}

/// The target that produced a first token, and how long it took.
#[derive(Debug, Clone, PartialEq)]
pub struct Success {
    pub target: Target,
    pub ttft_ms: u64,
}

/// Something the client can try a target against. Implemented over a real
/// transport (`maul-net`) outside this crate; implemented over `maul-sim`
/// in this crate's own tests.
pub trait Transport {
    fn attempt(&mut self, target: &Target, step: &Step) -> AttemptOutcome;
}

/// Executes `step`: calls `maul_router::place` for the ordered target list,
/// then tries each target against `transport` until one succeeds,
/// `unauthorized` surfaces, or every target is exhausted.
///
/// Per `ARCHITECTURE.md` §6, the client moves on after any error other
/// than `unauthorized`, a disconnect, or no first token within the step's
/// `latency_budget_ms` — `unauthorized` surfaces immediately, since trying
/// another target under the same pass would just fail identically.
pub fn execute(
    step: &Step,
    policy: &Policy,
    mesh: &[Target],
    transport: &mut impl Transport,
) -> (ExecutionTrace, Result<Success, ClientError>) {
    let targets = place(step, policy, mesh);
    let mut trace = ExecutionTrace::default();

    for target in targets {
        let outcome = transport.attempt(&target, step);
        trace.attempts.push(AttemptRecord {
            target: target.clone(),
            outcome,
        });
        match outcome {
            AttemptOutcome::FirstToken { ttft_ms } => {
                return (trace, Ok(Success { target, ttft_ms }));
            }
            AttemptOutcome::Error(ErrorCode::Unauthorized) => {
                return (trace, Err(ClientError::Unauthorized));
            }
            AttemptOutcome::Error(_) | AttemptOutcome::Disconnected | AttemptOutcome::TimedOut => {}
        }
    }

    (trace, Err(ClientError::Exhausted))
}

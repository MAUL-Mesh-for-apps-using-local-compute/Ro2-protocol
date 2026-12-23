//! Apprentice runtime: placement execution and fallback, per
//! `ARCHITECTURE.md` §6 ("Execution") and `GATES.md`'s G1.7.

pub mod error;
pub mod execute;

pub use error::ClientError;
pub use execute::{execute, AttemptOutcome, AttemptRecord, ExecutionTrace, Success, Transport};

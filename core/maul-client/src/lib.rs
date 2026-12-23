//! Apprentice runtime: placement execution and fallback, per
//! `ARCHITECTURE.md` §6 ("Execution") and `GATES.md`'s G1.7.

pub mod error;
pub mod execute;
pub mod remote;
pub mod rfc3339;

pub use error::ClientError;
pub use execute::{execute, AttemptOutcome, AttemptRecord, ExecutionTrace, Success, Transport};

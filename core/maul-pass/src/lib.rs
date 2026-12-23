//! Biscuit-backed passes and revocation, per `PROTOCOL.md` §5.

pub mod error;
pub mod facts;
#[cfg(test)]
mod matrix;
pub mod pass;
pub mod revocation;

pub use error::PassError;
pub use facts::{PassFacts, PassKind, Tools};
pub use pass::{attenuate, authorize, issue, AuthorizationRequest, Operation};
pub use revocation::{sign_revocation, verify_revocation, RevocationStore};

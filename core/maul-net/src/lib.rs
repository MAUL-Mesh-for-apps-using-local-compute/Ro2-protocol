//! iroh transport wrapper for Rule of Two, per `PROTOCOL.md` §1 and
//! `ARCHITECTURE.md` §5.

pub mod endpoint;
pub mod error;

pub use endpoint::{MessageStream, NetConfig, NetConnection, NetEndpoint, ALPN};
pub use error::NetError;

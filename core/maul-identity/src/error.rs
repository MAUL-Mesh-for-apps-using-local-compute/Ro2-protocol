//! Error types for device identity, certificates and the owner root.

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IdentityError {
    #[error("hardware signature is invalid")]
    InvalidHwSignature,
    #[error("owner signature is invalid")]
    InvalidOwnerSignature,
    #[error("device certificate's iroh_node_id does not match the connection's remote node id")]
    NodeIdMismatch,
    #[error("malformed {0} field")]
    MalformedField(&'static str),
    #[error("recovery code is invalid or corrupted")]
    InvalidRecoveryCode,
}

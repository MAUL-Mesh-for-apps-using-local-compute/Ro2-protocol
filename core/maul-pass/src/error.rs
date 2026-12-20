//! Error types for passes, authorization and revocation.

#[derive(Debug, thiserror::Error)]
pub enum PassError {
    #[error("pass token is malformed or its signature is invalid: {0}")]
    InvalidToken(String),
    #[error("pass is not authorized for this request: {0}")]
    NotAuthorized(String),
    #[error("pass facts are invalid: {0}")]
    InvalidFacts(&'static str),
}

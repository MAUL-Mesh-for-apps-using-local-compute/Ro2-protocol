//! Client-side errors that can't be resolved by falling back to the next
//! target, per `ARCHITECTURE.md` §6's execution rules.

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClientError {
    /// `unauthorized` surfaces immediately rather than falling back —
    /// trying another target under the same pass would just fail the
    /// same way.
    #[error("request unauthorized")]
    Unauthorized,
    /// Every target `place()` returned was tried and none produced a
    /// first token.
    #[error("no target succeeded")]
    Exhausted,
}

//! Step placement router, per `ARCHITECTURE.md` §6's v1 rules.

pub mod place;
pub mod trace;
pub mod types;
pub mod verify;

pub use place::{place, place_with_trace};
pub use trace::{Outcome, PlacementTrace, TraceEntry};
pub use types::{Capabilities, HubHealth, Policy, Target};

#[cfg(test)]
mod matrix;

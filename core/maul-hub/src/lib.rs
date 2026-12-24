//! Hub (master) runtime: scheduler, backends, quotas, per
//! `ARCHITECTURE.md` §7 and `GATES.md`'s G1.7.

pub mod backend;
pub mod engine;
pub mod lane;
pub mod llama;
mod openai;
pub mod pairing;
pub mod scheduler;

pub use backend::{Backend, BackendOutcome};
pub use engine::{EngineBackend, EngineError};
pub use lane::{Lane, LaneScheduler};
pub use llama::{LlamaBackend, LlamaConfig};
pub use maul_quota::{QuotaLimits, Usage};
pub use pairing::{random_code, PairingAttempt, PairingError, PairingHost, CODE_TTL_MS};
pub use scheduler::{Scheduler, SchedulerConfig};

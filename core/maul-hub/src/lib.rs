//! Hub (master) runtime: scheduler, backends, quotas, per
//! `ARCHITECTURE.md` §7 and `GATES.md`'s G1.7.

pub mod backend;
pub mod lane;
pub mod scheduler;

pub use backend::{Backend, BackendOutcome};
pub use lane::{Lane, LaneScheduler};
pub use scheduler::{QuotaLimits, Scheduler, SchedulerConfig};

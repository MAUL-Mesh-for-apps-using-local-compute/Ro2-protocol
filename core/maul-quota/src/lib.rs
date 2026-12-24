//! Quota and rate-limit accounting, per `ARCHITECTURE.md` §7 and
//! `PROTOCOL.md` §5's `rate_per_min`/`daily_requests`/`daily_seconds` pass facts.

pub mod tracker;

pub use tracker::{QuotaDecision, QuotaLimits, QuotaTracker, Usage, DAY_MS};

//! Per-pass quota accounting against a pass's own `rate_per_min` /
//! `daily_seconds` facts (`PROTOCOL.md` §5), used by `maul-hub`'s
//! scheduler.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

const WINDOW_MS: u64 = 60_000;

/// One day. Daily limits reset at midnight UTC.
pub const DAY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaDecision {
    Allowed,
    Exceeded { retry_after_ms: u64 },
}

/// What a pass allows; `None` is unlimited (`PROTOCOL.md` §5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QuotaLimits {
    pub rate_per_min: Option<u32>,
    pub daily_requests: Option<u32>,
    pub daily_seconds: Option<u32>,
}

/// What a pass has used. Days are UTC. Holds counts only, never content.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    /// The day the next three fields count, in days since 1970-01-01.
    pub day: u64,
    pub requests: u32,
    pub seconds: f64,
    pub tokens: u64,
    pub total_requests: u64,
    pub total_tokens: u64,
}

impl Usage {
    /// The same usage as seen at `now_ms`: on a new day, nothing is used yet.
    ///
    /// ```
    /// let used = maul_quota::Usage { day: 0, requests: 5, ..Default::default() };
    /// assert_eq!(used.at(1_000).requests, 5);
    /// assert_eq!(used.at(maul_quota::DAY_MS).requests, 0);
    /// ```
    pub fn at(mut self, now_ms: u64) -> Self {
        let today = now_ms / DAY_MS;
        if self.day != today {
            self.day = today;
            self.requests = 0;
            self.seconds = 0.0;
            self.tokens = 0;
        }
        self
    }
}

#[derive(Debug, Default, Clone)]
struct Entry {
    /// Timestamps (ms) of requests admitted within the current rate
    /// window; pruned to the window on every check.
    request_times_ms: Vec<u64>,
    usage: Usage,
}

/// Tracks request-rate and daily usage per pass ID. Takes `now_ms`
/// (milliseconds since 1970) explicitly on every call rather than reading
/// the system clock, so callers — and tests — fully control time, matching
/// `maul-pass`'s `AuthorizationRequest::now` convention.
#[derive(Debug, Default)]
pub struct QuotaTracker {
    entries: HashMap<String, Entry>,
}

impl QuotaTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Continues from usage saved earlier, so a restart does not reset it.
    pub fn restore(usage: HashMap<String, Usage>) -> Self {
        Self {
            entries: usage
                .into_iter()
                .map(|(pass_id, usage)| {
                    let request_times_ms = Vec::new();
                    (
                        pass_id,
                        Entry {
                            request_times_ms,
                            usage,
                        },
                    )
                })
                .collect(),
        }
    }

    /// Every pass's usage, to save.
    pub fn snapshot(&self) -> HashMap<String, Usage> {
        self.entries
            .iter()
            .map(|(pass_id, entry)| (pass_id.clone(), entry.usage))
            .collect()
    }

    /// Checks `pass_id` against `limits` as of `now_ms`. Admits and records
    /// the request if allowed.
    pub fn check_and_record(
        &mut self,
        pass_id: &str,
        now_ms: u64,
        limits: QuotaLimits,
    ) -> QuotaDecision {
        let entry = self.entries.entry(pass_id.to_string()).or_default();
        entry.usage = entry.usage.at(now_ms);

        let used_up = limits
            .daily_seconds
            .is_some_and(|limit| entry.usage.seconds >= f64::from(limit))
            || limits
                .daily_requests
                .is_some_and(|limit| entry.usage.requests >= limit);
        if used_up {
            return QuotaDecision::Exceeded {
                retry_after_ms: DAY_MS - now_ms % DAY_MS,
            };
        }

        if let Some(rate_per_min) = limits.rate_per_min {
            entry
                .request_times_ms
                .retain(|&t| now_ms.saturating_sub(t) < WINDOW_MS);
            if entry.request_times_ms.len() >= rate_per_min as usize {
                let oldest = entry.request_times_ms.first().copied().unwrap_or(now_ms);
                let retry_after_ms = WINDOW_MS.saturating_sub(now_ms.saturating_sub(oldest));
                return QuotaDecision::Exceeded { retry_after_ms };
            }
            entry.request_times_ms.push(now_ms);
        }

        entry.usage.requests = entry.usage.requests.saturating_add(1);
        entry.usage.total_requests += 1;
        QuotaDecision::Allowed
    }

    /// Records what a finished request cost.
    pub fn record_usage(&mut self, pass_id: &str, now_ms: u64, seconds: f64, tokens: u64) {
        let entry = self.entries.entry(pass_id.to_string()).or_default();
        entry.usage = entry.usage.at(now_ms);
        entry.usage.seconds += seconds;
        entry.usage.tokens += tokens;
        entry.usage.total_tokens += tokens;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(limit: u32) -> QuotaLimits {
        QuotaLimits {
            rate_per_min: Some(limit),
            ..Default::default()
        }
    }

    fn seconds(limit: u32) -> QuotaLimits {
        QuotaLimits {
            daily_seconds: Some(limit),
            ..Default::default()
        }
    }

    #[test]
    fn daily_requests_run_out_survive_a_restart_and_return_the_next_day() {
        let limits = QuotaLimits {
            daily_requests: Some(2),
            ..Default::default()
        };
        let noon = 3 * DAY_MS + DAY_MS / 2;
        let mut tracker = QuotaTracker::new();
        for _ in 0..2 {
            assert_eq!(
                tracker.check_and_record("p1", noon, limits),
                QuotaDecision::Allowed
            );
        }
        tracker.record_usage("p1", noon, 1.5, 7);
        let mut tracker = QuotaTracker::restore(tracker.snapshot());
        assert_eq!(
            tracker.check_and_record("p1", noon, limits),
            QuotaDecision::Exceeded {
                retry_after_ms: DAY_MS / 2
            }
        );
        assert_eq!(
            tracker.check_and_record("p1", 4 * DAY_MS, limits),
            QuotaDecision::Allowed
        );
        let used = tracker.snapshot()["p1"];
        assert_eq!((used.requests, used.total_requests), (1, 3));
        assert_eq!((used.tokens, used.total_tokens), (0, 7));
    }

    #[test]
    fn unlimited_pass_is_always_allowed() {
        let mut tracker = QuotaTracker::new();
        for i in 0..1000 {
            assert_eq!(
                tracker.check_and_record("p1", i, QuotaLimits::default()),
                QuotaDecision::Allowed
            );
        }
    }

    #[test]
    fn rate_limit_rejects_once_exceeded_within_the_window() {
        let mut tracker = QuotaTracker::new();
        assert_eq!(
            tracker.check_and_record("p1", 0, rate(2)),
            QuotaDecision::Allowed
        );
        assert_eq!(
            tracker.check_and_record("p1", 100, rate(2)),
            QuotaDecision::Allowed
        );
        let decision = tracker.check_and_record("p1", 200, rate(2));
        assert!(matches!(decision, QuotaDecision::Exceeded { .. }));
    }

    #[test]
    fn rate_limit_recovers_once_the_window_rolls_over() {
        let mut tracker = QuotaTracker::new();
        tracker.check_and_record("p1", 0, rate(1));
        assert!(matches!(
            tracker.check_and_record("p1", 100, rate(1)),
            QuotaDecision::Exceeded { .. }
        ));
        assert_eq!(
            tracker.check_and_record("p1", WINDOW_MS + 1, rate(1)),
            QuotaDecision::Allowed
        );
    }

    #[test]
    fn daily_seconds_limit_rejects_once_used_up() {
        let mut tracker = QuotaTracker::new();
        tracker.record_usage("p1", 0, 59.0, 0);
        assert_eq!(
            tracker.check_and_record("p1", 0, seconds(60)),
            QuotaDecision::Allowed
        );
        tracker.record_usage("p1", 0, 1.0, 0);
        assert!(matches!(
            tracker.check_and_record("p1", 1, seconds(60)),
            QuotaDecision::Exceeded { .. }
        ));
    }

    #[test]
    fn different_passes_are_tracked_independently() {
        let mut tracker = QuotaTracker::new();
        tracker.check_and_record("p1", 0, rate(1));
        assert_eq!(
            tracker.check_and_record("p2", 0, rate(1)),
            QuotaDecision::Allowed
        );
    }
}

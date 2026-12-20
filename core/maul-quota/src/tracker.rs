//! Per-pass quota accounting against a pass's own `rate_per_min` /
//! `daily_seconds` facts (`PROTOCOL.md` §5), used by `maul-hub`'s
//! scheduler.

use std::collections::HashMap;

const WINDOW_MS: u64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaDecision {
    Allowed,
    Exceeded { retry_after_ms: u64 },
}

#[derive(Debug, Default, Clone)]
struct Usage {
    /// Timestamps (ms) of requests admitted within the current rate
    /// window; pruned to the window on every check.
    request_times_ms: Vec<u64>,
    daily_seconds_used: f64,
}

/// Tracks request-rate and daily-time usage per pass ID. Takes `now_ms`
/// explicitly on every call rather than reading the system clock, so
/// callers — and tests — fully control time, matching `maul-pass`'s
/// `AuthorizationRequest::now` convention.
#[derive(Debug, Default)]
pub struct QuotaTracker {
    usage: HashMap<String, Usage>,
}

impl QuotaTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Checks `pass_id` against `rate_per_min`/`daily_seconds` (either
    /// `None` means unlimited) as of `now_ms`. Admits and records the
    /// request if allowed; a day boundary is the caller's concern — this
    /// tracker has no wall-clock notion of "today", so a caller that needs
    /// daily resets feeds `now_ms` as seconds-since-midnight, not an
    /// absolute timestamp.
    pub fn check_and_record(
        &mut self,
        pass_id: &str,
        now_ms: u64,
        rate_per_min: Option<u32>,
        daily_seconds: Option<u32>,
    ) -> QuotaDecision {
        let usage = self.usage.entry(pass_id.to_string()).or_default();

        if let Some(daily_seconds) = daily_seconds {
            if usage.daily_seconds_used >= f64::from(daily_seconds) {
                return QuotaDecision::Exceeded {
                    retry_after_ms: u64::MAX,
                };
            }
        }

        if let Some(rate_per_min) = rate_per_min {
            usage
                .request_times_ms
                .retain(|&t| now_ms.saturating_sub(t) < WINDOW_MS);
            if usage.request_times_ms.len() >= rate_per_min as usize {
                let oldest = usage.request_times_ms[0];
                let retry_after_ms = WINDOW_MS.saturating_sub(now_ms.saturating_sub(oldest));
                return QuotaDecision::Exceeded { retry_after_ms };
            }
        }

        usage.request_times_ms.push(now_ms);
        QuotaDecision::Allowed
    }

    /// Records `seconds` of backend time against `pass_id`'s daily usage,
    /// e.g. once a request completes.
    pub fn record_usage_seconds(&mut self, pass_id: &str, seconds: f64) {
        self.usage
            .entry(pass_id.to_string())
            .or_default()
            .daily_seconds_used += seconds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlimited_pass_is_always_allowed() {
        let mut tracker = QuotaTracker::new();
        for i in 0..1000 {
            assert_eq!(
                tracker.check_and_record("p1", i, None, None),
                QuotaDecision::Allowed
            );
        }
    }

    #[test]
    fn rate_limit_rejects_once_exceeded_within_the_window() {
        let mut tracker = QuotaTracker::new();
        assert_eq!(
            tracker.check_and_record("p1", 0, Some(2), None),
            QuotaDecision::Allowed
        );
        assert_eq!(
            tracker.check_and_record("p1", 100, Some(2), None),
            QuotaDecision::Allowed
        );
        let decision = tracker.check_and_record("p1", 200, Some(2), None);
        assert!(matches!(decision, QuotaDecision::Exceeded { .. }));
    }

    #[test]
    fn rate_limit_recovers_once_the_window_rolls_over() {
        let mut tracker = QuotaTracker::new();
        tracker.check_and_record("p1", 0, Some(1), None);
        assert!(matches!(
            tracker.check_and_record("p1", 100, Some(1), None),
            QuotaDecision::Exceeded { .. }
        ));
        assert_eq!(
            tracker.check_and_record("p1", WINDOW_MS + 1, Some(1), None),
            QuotaDecision::Allowed
        );
    }

    #[test]
    fn daily_seconds_limit_rejects_once_used_up() {
        let mut tracker = QuotaTracker::new();
        tracker.record_usage_seconds("p1", 59.0);
        assert_eq!(
            tracker.check_and_record("p1", 0, None, Some(60)),
            QuotaDecision::Allowed
        );
        tracker.record_usage_seconds("p1", 1.0);
        assert!(matches!(
            tracker.check_and_record("p1", 1, None, Some(60)),
            QuotaDecision::Exceeded { .. }
        ));
    }

    #[test]
    fn different_passes_are_tracked_independently() {
        let mut tracker = QuotaTracker::new();
        tracker.check_and_record("p1", 0, Some(1), None);
        assert_eq!(
            tracker.check_and_record("p2", 0, Some(1), None),
            QuotaDecision::Allowed
        );
    }
}

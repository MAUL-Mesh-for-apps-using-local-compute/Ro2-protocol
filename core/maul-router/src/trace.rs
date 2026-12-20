//! `PlacementTrace`: every candidate `place()` considered and why it was
//! kept or dropped, plus a plain-English `explain()`.

use crate::types::Target;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Kept,
    DroppedMissingCapability,
    DroppedContextTooSmall,
    DroppedStalePresence,
    DroppedThermal,
    DroppedQueueDepth,
    DroppedQuotaExceeded,
    DroppedPrivacy,
}

impl Outcome {
    fn reason(self) -> &'static str {
        match self {
            Outcome::Kept => "kept",
            Outcome::DroppedMissingCapability => "missing a required capability",
            Outcome::DroppedContextTooSmall => {
                "context window too small for the prompt plus max output"
            }
            Outcome::DroppedStalePresence => "presence is stale",
            Outcome::DroppedThermal => "thermal state at or above serious",
            Outcome::DroppedQueueDepth => "queue depth over 4",
            Outcome::DroppedQuotaExceeded => "over the pass's quota",
            Outcome::DroppedPrivacy => "not permitted by the step's privacy mode",
        }
    }
}

#[derive(Debug, Clone)]
pub struct TraceEntry {
    pub label: String,
    pub outcome: Outcome,
}

/// Every candidate `place()` considered, in the order it considered them,
/// plus the final ordered target list.
#[derive(Debug, Clone, Default)]
pub struct PlacementTrace {
    pub entries: Vec<TraceEntry>,
    pub ordered: Vec<Target>,
}

impl PlacementTrace {
    pub fn targets(&self) -> &[Target] {
        &self.ordered
    }

    /// A plain-English rendering of the full trace, per `GATES.md`'s
    /// "`explain()` output in plain English" requirement.
    pub fn explain(&self) -> String {
        let mut lines = Vec::new();
        for entry in &self.entries {
            lines.push(format!("{}: {}", entry.label, entry.outcome.reason()));
        }
        if self.ordered.is_empty() {
            lines.push("result: unavailable — no target survived filtering".to_string());
        } else {
            let order = self
                .ordered
                .iter()
                .map(Target::label)
                .collect::<Vec<_>>()
                .join(" -> ");
            lines.push(format!("result, in try order: {order}"));
        }
        lines.join("\n")
    }
}

//! `place()`: the v1 router rules from `ARCHITECTURE.md` §6, applied in
//! order (capability filter, health filter, privacy filter, data
//! locality, step kind, hub ordering, cloud as terminal fallback).

use std::cmp::Reverse;

use maul_proto::{DataLocality, Privacy, Step, StepKind};

use crate::trace::{Outcome, PlacementTrace, TraceEntry};
use crate::types::{Policy, Target};

/// Runs the v1 placement rules and returns the ordered target list a
/// client should try, per `ARCHITECTURE.md` §6. Pure and deterministic:
/// the same `(step, policy, mesh)` always returns the same order.
pub fn place(step: &Step, policy: &Policy, mesh: &[Target]) -> Vec<Target> {
    place_with_trace(step, policy, mesh).ordered
}

/// Like [`place`], but also returns the [`PlacementTrace`] recording why
/// each candidate was kept or dropped (`GATES.md`'s `explain()` output).
pub fn place_with_trace(step: &Step, policy: &Policy, mesh: &[Target]) -> PlacementTrace {
    let mut entries = Vec::with_capacity(mesh.len());
    let mut survivors: Vec<Target> = Vec::new();

    for target in mesh {
        let outcome = classify(step, policy, target);
        entries.push(TraceEntry {
            label: target.label(),
            outcome,
        });
        if outcome == Outcome::Kept {
            survivors.push(target.clone());
        }
    }

    let ordered = order_survivors(step, survivors);
    PlacementTrace { entries, ordered }
}

/// Applies rules 1-3 (capability, health, privacy) to decide whether one
/// target survives filtering at all.
fn classify(step: &Step, policy: &Policy, target: &Target) -> Outcome {
    let capabilities = target.capabilities();

    // Rule 1: capability filter.
    if let Some(needs) = &step.needs {
        if !needs
            .iter()
            .all(|need| capabilities.supports.contains(need))
        {
            return Outcome::DroppedMissingCapability;
        }
    }
    let required_context = step.est_prompt_tokens + step.max_output_tokens;
    if capabilities.context_window < required_context {
        return Outcome::DroppedContextTooSmall;
    }

    // Rule 2: health filter (hubs only).
    if let Target::Hub { health, .. } = target {
        if health.presence_stale {
            return Outcome::DroppedStalePresence;
        }
        if health.thermal >= maul_proto::Thermal::Serious {
            return Outcome::DroppedThermal;
        }
        if health.queue_depth > 4 {
            return Outcome::DroppedQueueDepth;
        }
        if health.quota_exceeded {
            return Outcome::DroppedQuotaExceeded;
        }
    }

    // Rule 3: privacy filter.
    if let Target::Cloud { provider, .. } = target {
        let allowed = match step.privacy {
            Privacy::DevicesOnly => false,
            Privacy::AppleCloud | Privacy::AnyCloud => {
                policy.allowed_cloud_providers.iter().any(|p| p == provider)
            }
        };
        if !allowed {
            return Outcome::DroppedPrivacy;
        }
    }

    Outcome::Kept
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lane {
    OnDevice,
    Hub,
    Cloud,
}

fn lane_of(target: &Target) -> Lane {
    match target {
        Target::OnDevice { .. } => Lane::OnDevice,
        Target::Hub { .. } => Lane::Hub,
        Target::Cloud { .. } => Lane::Cloud,
    }
}

/// Rules 4-7: data locality, step kind, hub ordering, and cloud as the
/// terminal fallback.
fn order_survivors(step: &Step, survivors: Vec<Target>) -> Vec<Target> {
    // Rule 5: step kind decides the on-device/hub family order. The
    // "plan/write/summarize/reason, or over 6,000 prompt tokens" rule is
    // an OR across step kinds, so it's checked first and can override an
    // otherwise on-device-eligible kind; everything else (including a
    // capability-matching kind at 1,000-6,000 tokens, which `ARCHITECTURE.md`
    // §6 doesn't name explicitly) defaults to the hub-first "other" rule.
    let is_escalation_kind = matches!(
        step.kind,
        StepKind::Plan | StepKind::Write | StepKind::Summarize | StepKind::Reason
    );
    let is_on_device_eligible_kind = matches!(
        step.kind,
        StepKind::Classify
            | StepKind::Extract
            | StepKind::ToolChoice
            | StepKind::Verify
            | StepKind::Rewrite
    );
    let on_device_first_by_kind =
        !is_escalation_kind && is_on_device_eligible_kind && step.est_prompt_tokens < 1000;
    // Rule 4: `data_locality = phone` puts `OnDevice` first regardless of
    // the step-kind ordering above.
    let on_device_first =
        on_device_first_by_kind || step.data_locality == Some(DataLocality::Phone);

    let mut on_device: Vec<Target> = Vec::new();
    let mut hubs: Vec<Target> = Vec::new();
    let mut clouds: Vec<Target> = Vec::new();
    for target in survivors {
        match lane_of(&target) {
            Lane::OnDevice => on_device.push(target),
            Lane::Hub => hubs.push(target),
            Lane::Cloud => clouds.push(target),
        }
    }

    // Rule 6: hub ordering — same network > direct remote > relayed; on
    // power > battery; lower queue; larger model; lower recent p50
    // latency. A stable sort keeps input order as the deterministic
    // tie-break once every key above is equal.
    hubs.sort_by_key(|target| {
        let Target::Hub {
            capabilities,
            health,
            ..
        } = target
        else {
            unreachable!("hubs vec only contains Target::Hub")
        };
        (
            health.network_path,
            !health.on_power,
            health.queue_depth,
            Reverse(capabilities.model_size_params),
            health.recent_p50_latency_ms,
        )
    });

    // Rule 7: cloud is always the terminal fallback.
    let mut ordered = Vec::with_capacity(on_device.len() + hubs.len() + clouds.len());
    if on_device_first {
        ordered.extend(on_device);
        ordered.extend(hubs);
    } else {
        ordered.extend(hubs);
        ordered.extend(on_device);
    }
    ordered.extend(clouds);
    ordered
}

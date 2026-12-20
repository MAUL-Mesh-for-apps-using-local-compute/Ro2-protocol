//! Placement inputs and outputs, per `ARCHITECTURE.md` §6.

use maul_proto::{Need, NetworkPath, Thermal};

/// A capability-bearing target `place()` can route a step to.
///
/// Each variant carries its own capabilities (and, for `Hub`, health) so
/// the `Vec<Target>` `place()` returns is self-contained: a caller doesn't
/// need to re-look-up anything to attempt the first target.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    OnDevice {
        runtime: String,
        capabilities: Capabilities,
    },
    Hub {
        device: String,
        model: String,
        capabilities: Capabilities,
        health: HubHealth,
    },
    /// "Whatever fallback the embedding application configured" — this
    /// repo supplies no cloud provider itself (`ARCHITECTURE.md` §6).
    Cloud {
        provider: String,
        capabilities: Capabilities,
    },
}

impl Target {
    pub fn capabilities(&self) -> &Capabilities {
        match self {
            Target::OnDevice { capabilities, .. } => capabilities,
            Target::Hub { capabilities, .. } => capabilities,
            Target::Cloud { capabilities, .. } => capabilities,
        }
    }

    pub fn health(&self) -> Option<&HubHealth> {
        match self {
            Target::Hub { health, .. } => Some(health),
            _ => None,
        }
    }

    /// A short, stable label for log lines and `explain()` output.
    pub fn label(&self) -> String {
        match self {
            Target::OnDevice { runtime, .. } => format!("on-device:{runtime}"),
            Target::Hub { device, model, .. } => format!("hub:{device}/{model}"),
            Target::Cloud { provider, .. } => format!("cloud:{provider}"),
        }
    }
}

/// What a target can do, independent of its current health.
#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    pub supports: Vec<Need>,
    pub context_window: u32,
    /// Used only to order `Hub` targets ("larger model first"); 0 for
    /// targets where model size isn't meaningful.
    pub model_size_params: u64,
}

/// A `Hub` target's current operating state — everything `ARCHITECTURE.md`
/// §6's health filter and hub-ordering rules read.
#[derive(Debug, Clone, PartialEq)]
pub struct HubHealth {
    pub presence_stale: bool,
    pub thermal: Thermal,
    pub queue_depth: u32,
    pub quota_exceeded: bool,
    pub network_path: NetworkPath,
    pub on_power: bool,
    pub recent_p50_latency_ms: u32,
}

/// The embedding application's policy for this placement. `devices_only`
/// drops every cloud target unconditionally; for `apple_cloud`/`any_cloud`,
/// `allowed_cloud_providers` names which cloud providers (if any) may be
/// used — an empty list behaves like `devices_only` for cloud purposes.
#[derive(Debug, Clone, Default)]
pub struct Policy {
    pub allowed_cloud_providers: Vec<String>,
}

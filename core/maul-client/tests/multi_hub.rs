//! G4.3: with three hubs, the best one is preferred, load spreads across
//! equal ones, and a hub that goes away is skipped.

use std::collections::{BTreeMap, BTreeSet};

use maul_client::{execute, AttemptOutcome, Transport};
use maul_proto::{NetworkPath, Privacy, Step, StepKind, Thermal};
use maul_router::{Capabilities, HubHealth, Policy, Target};

/// Hubs by name, with the path to each and how many requests it is running.
struct Mesh {
    hubs: BTreeMap<&'static str, (NetworkPath, u32)>,
    gone: BTreeSet<&'static str>,
}

impl Mesh {
    fn new(paths: [NetworkPath; 3]) -> Self {
        let hubs = ["a", "b", "c"].into_iter().zip(paths);
        Self {
            hubs: hubs.map(|(name, path)| (name, (path, 0))).collect(),
            gone: BTreeSet::new(),
        }
    }

    /// What the router sees: each hub as its last presence described it.
    fn targets(&self) -> Vec<Target> {
        self.hubs
            .iter()
            .map(|(name, &(network_path, queue_depth))| Target::Hub {
                device: name.to_string(),
                model: "m".to_string(),
                capabilities: Capabilities {
                    supports: Vec::new(),
                    context_window: 8_000,
                    model_size_params: 3,
                },
                health: HubHealth {
                    presence_stale: false,
                    thermal: Thermal::Nominal,
                    queue_depth,
                    quota_exceeded: false,
                    network_path,
                    on_power: true,
                    recent_p50_latency_ms: 50,
                },
            })
            .collect()
    }

    /// Sends one request that stays running, and returns who took it.
    fn send(&mut self) -> Option<String> {
        let step = Step {
            kind: StepKind::Plan,
            est_prompt_tokens: 100,
            max_output_tokens: 100,
            needs: None,
            data_locality: None,
            privacy: Privacy::DevicesOnly,
            latency_budget_ms: 500,
            trace_id: "multi".to_string(),
        };
        let targets = self.targets();
        let (_, result) = execute(&step, &Policy::default(), &targets, self);
        let Target::Hub { device, .. } = result.ok()?.target else {
            return None;
        };
        self.hubs.get_mut(device.as_str())?.1 += 1;
        Some(device)
    }
}

impl Transport for Mesh {
    fn attempt(&mut self, target: &Target, _step: &Step) -> AttemptOutcome {
        match target {
            Target::Hub { device, .. } if !self.gone.contains(device.as_str()) => {
                AttemptOutcome::FirstToken { ttft_ms: 1 }
            }
            _ => AttemptOutcome::Disconnected,
        }
    }
}

#[test]
fn the_hub_on_the_same_network_is_preferred() {
    let mut mesh = Mesh::new([NetworkPath::Relay, NetworkPath::Lan, NetworkPath::Direct]);
    assert_eq!(mesh.send().as_deref(), Some("b"));
}

#[test]
fn load_spreads_across_equal_hubs() {
    let mut mesh = Mesh::new([NetworkPath::Lan; 3]);
    for _ in 0..9 {
        mesh.send().unwrap();
    }
    assert!(
        mesh.hubs.values().all(|&(_, running)| running == 3),
        "{:?}",
        mesh.hubs
    );
}

#[test]
fn a_hub_that_left_since_its_last_presence_is_skipped() {
    let mut mesh = Mesh::new([NetworkPath::Lan, NetworkPath::Direct, NetworkPath::Relay]);
    mesh.gone.insert("a");
    assert_eq!(mesh.send().as_deref(), Some("b"));
    mesh.gone.insert("b");
    assert_eq!(mesh.send().as_deref(), Some("c"));
    mesh.gone.insert("c");
    assert_eq!(mesh.send(), None);
}

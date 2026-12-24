//! Runs the router on a scenario written as JSON, so that the shared vectors
//! in `spec/test-vectors/router` can be checked from Swift and Kotlin too.

use maul_proto::{Need, NetworkPath, Step, Thermal};
use maul_router::{place, Capabilities, HubHealth, Policy, Target};
use serde::Deserialize;

use crate::MaulError;

#[derive(Deserialize)]
struct Scenario {
    step: Step,
    allowed_cloud_providers: Vec<String>,
    mesh: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    kind: Kind,
    name: String,
    #[serde(default)]
    model: String,
    context_window: u32,
    supports: Vec<Need>,
    model_size_params: u64,
    health: Option<Health>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    OnDevice,
    Hub,
    Cloud,
}

#[derive(Deserialize)]
struct Health {
    presence_stale: bool,
    thermal: Thermal,
    queue_depth: u32,
    quota_exceeded: bool,
    network_path: NetworkPath,
    on_power: bool,
    recent_p50_latency_ms: u32,
}

fn target(node: Node) -> Option<Target> {
    let capabilities = Capabilities {
        supports: node.supports,
        context_window: node.context_window,
        model_size_params: node.model_size_params,
    };
    Some(match node.kind {
        Kind::OnDevice => Target::OnDevice {
            runtime: node.name,
            capabilities,
        },
        Kind::Cloud => Target::Cloud {
            provider: node.name,
            capabilities,
        },
        Kind::Hub => {
            let h = node.health?;
            Target::Hub {
                device: node.name,
                model: node.model,
                capabilities,
                health: HubHealth {
                    presence_stale: h.presence_stale,
                    thermal: h.thermal,
                    queue_depth: h.queue_depth,
                    quota_exceeded: h.quota_exceeded,
                    network_path: h.network_path,
                    on_power: h.on_power,
                    recent_p50_latency_ms: h.recent_p50_latency_ms,
                },
            }
        }
    })
}

/// The labels of the targets to try, in order. `None` for a scenario that
/// does not parse.
fn route(scenario_json: &str) -> Option<Vec<String>> {
    let scenario: Scenario = serde_json::from_str(scenario_json).ok()?;
    let mesh = scenario
        .mesh
        .into_iter()
        .map(target)
        .collect::<Option<Vec<_>>>()?;
    let policy = Policy {
        allowed_cloud_providers: scenario.allowed_cloud_providers,
    };
    Some(
        place(&scenario.step, &policy, &mesh)
            .iter()
            .map(Target::label)
            .collect(),
    )
}

/// For the conformance vectors: the router's order for a JSON scenario.
///
/// Fails with `MaulError::BadArgument` if the scenario does not parse.
#[uniffi::export]
pub fn route_scenario(scenario_json: String) -> Result<Vec<String>, MaulError> {
    route(&scenario_json).ok_or_else(|| MaulError::BadArgument {
        reason: "not a router scenario".to_string(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn shared_vectors() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../spec/test-vectors/router/vectors.json"
        ))
        .unwrap();
        assert!(cases.len() >= 40);
        for case in cases {
            let expect: Vec<String> = serde_json::from_value(case["expect"].clone()).unwrap();
            assert_eq!(
                super::route(&case.to_string()),
                Some(expect),
                "{}",
                case["name"]
            );
        }
    }
}

//! Table-driven acceptance test for `place()`'s v1 rules
//! (`ARCHITECTURE.md` §6), per `GATES.md`'s G1.6: at least 40 cases
//! covering every step kind, every privacy mode, capability gaps, and
//! stale/hot/busy hubs.

use maul_proto::{DataLocality, Need, Privacy, Step, StepKind};

use crate::place::place;
use crate::types::{Capabilities, HubHealth, Policy, Target};

fn step(kind: StepKind, est_prompt_tokens: u32, privacy: Privacy) -> Step {
    Step {
        kind,
        est_prompt_tokens,
        max_output_tokens: 100,
        needs: None,
        data_locality: None,
        privacy,
        latency_budget_ms: 5000,
        trace_id: "t".to_string(),
    }
}

fn caps(context_window: u32) -> Capabilities {
    Capabilities {
        supports: Vec::new(),
        context_window,
        model_size_params: 0,
    }
}

fn on_device(runtime: &str) -> Target {
    Target::OnDevice {
        runtime: runtime.to_string(),
        capabilities: caps(8_000),
    }
}

fn healthy_health() -> HubHealth {
    HubHealth {
        presence_stale: false,
        thermal: maul_proto::Thermal::Nominal,
        queue_depth: 0,
        quota_exceeded: false,
        network_path: maul_proto::NetworkPath::Lan,
        on_power: true,
        recent_p50_latency_ms: 50,
    }
}

fn hub(device: &str, model: &str, health: HubHealth) -> Target {
    Target::Hub {
        device: device.to_string(),
        model: model.to_string(),
        capabilities: Capabilities {
            supports: Vec::new(),
            context_window: 32_000,
            model_size_params: 7_000_000_000,
        },
        health,
    }
}

fn cloud(provider: &str) -> Target {
    Target::Cloud {
        provider: provider.to_string(),
        capabilities: caps(128_000),
    }
}

fn labels(targets: &[Target]) -> Vec<String> {
    targets.iter().map(Target::label).collect()
}

struct Case {
    name: &'static str,
    step: Step,
    policy: Policy,
    mesh: Vec<Target>,
    expect: Vec<&'static str>,
}

fn allow(providers: &[&str]) -> Policy {
    Policy {
        allowed_cloud_providers: providers.iter().map(|s| s.to_string()).collect(),
    }
}

fn run(case: Case) {
    let result = place(&case.step, &case.policy, &case.mesh);
    assert_eq!(
        labels(&result),
        case.expect,
        "case {:?} produced unexpected order",
        case.name
    );
}

#[test]
fn acceptance_matrix() {
    let on_dev = on_device("local");
    let hub1 = hub("d1", "m1", healthy_health());
    let cloud1 = cloud("acme");

    let cases = vec![
        // --- All step kinds, under 1,000 tokens: on-device-eligible
        // kinds go on-device-first; everything else (including kinds
        // this gate's spec doesn't name a token-based rule for) defaults
        // to hub-first, per `ARCHITECTURE.md` §6 rule 5.
        Case {
            name: "classify under 1000 tokens is on-device-first",
            step: step(StepKind::Classify, 500, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["on-device:local", "hub:d1/m1"],
        },
        Case {
            name: "extract under 1000 tokens is on-device-first",
            step: step(StepKind::Extract, 500, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["on-device:local", "hub:d1/m1"],
        },
        Case {
            name: "tool_choice under 1000 tokens is on-device-first",
            step: step(StepKind::ToolChoice, 500, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["on-device:local", "hub:d1/m1"],
        },
        Case {
            name: "verify under 1000 tokens is on-device-first",
            step: step(StepKind::Verify, 500, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["on-device:local", "hub:d1/m1"],
        },
        Case {
            name: "rewrite under 1000 tokens is on-device-first",
            step: step(StepKind::Rewrite, 500, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["on-device:local", "hub:d1/m1"],
        },
        Case {
            name: "plan is hub-first regardless of token count",
            step: step(StepKind::Plan, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "write is hub-first regardless of token count",
            step: step(StepKind::Write, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "summarize is hub-first regardless of token count",
            step: step(StepKind::Summarize, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "reason is hub-first regardless of token count",
            step: step(StepKind::Reason, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "other is hub-first",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        // --- Token-count boundaries.
        Case {
            name: "classify at exactly 1000 tokens is hub-first (not under 1000)",
            step: step(StepKind::Classify, 1000, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "classify at 999 tokens is on-device-first",
            step: step(StepKind::Classify, 999, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["on-device:local", "hub:d1/m1"],
        },
        Case {
            name: "classify at 6001 tokens is hub-first (over-6000 override)",
            step: step(StepKind::Classify, 6001, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "classify at exactly 6000 tokens is hub-first (not under 1000)",
            step: step(StepKind::Classify, 6000, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        // --- Privacy modes.
        Case {
            name: "devices_only drops cloud even when policy allows the provider",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&["acme"]),
            mesh: vec![on_dev.clone(), hub1.clone(), cloud1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "apple_cloud keeps an allowed provider",
            step: step(StepKind::Other, 200, Privacy::AppleCloud),
            policy: allow(&["acme"]),
            mesh: vec![on_dev.clone(), hub1.clone(), cloud1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local", "cloud:acme"],
        },
        Case {
            name: "apple_cloud drops a disallowed provider",
            step: step(StepKind::Other, 200, Privacy::AppleCloud),
            policy: allow(&["other-provider"]),
            mesh: vec![on_dev.clone(), hub1.clone(), cloud1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "any_cloud keeps an allowed provider",
            step: step(StepKind::Other, 200, Privacy::AnyCloud),
            policy: allow(&["acme"]),
            mesh: vec![on_dev.clone(), hub1.clone(), cloud1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local", "cloud:acme"],
        },
        Case {
            name: "any_cloud drops a disallowed provider",
            step: step(StepKind::Other, 200, Privacy::AnyCloud),
            policy: allow(&[]),
            mesh: vec![on_dev.clone(), hub1.clone(), cloud1.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        Case {
            name: "any_cloud with two providers keeps only the allowed one",
            step: step(StepKind::Other, 200, Privacy::AnyCloud),
            policy: allow(&["acme"]),
            mesh: vec![cloud1.clone(), cloud("other")],
            expect: vec!["cloud:acme"],
        },
        // --- Capability gaps.
        Case {
            name: "missing a required need drops the target",
            step: {
                let mut s = step(StepKind::Other, 200, Privacy::DevicesOnly);
                s.needs = Some(vec![Need::ToolCalling]);
                s
            },
            policy: allow(&[]),
            mesh: vec![on_dev.clone()],
            expect: vec![],
        },
        Case {
            name: "present required need keeps the target",
            step: {
                let mut s = step(StepKind::Other, 200, Privacy::DevicesOnly);
                s.needs = Some(vec![Need::ToolCalling]);
                s
            },
            policy: allow(&[]),
            mesh: vec![Target::OnDevice {
                runtime: "local".to_string(),
                capabilities: Capabilities {
                    supports: vec![Need::ToolCalling],
                    context_window: 8_000,
                    model_size_params: 0,
                },
            }],
            expect: vec!["on-device:local"],
        },
        Case {
            name: "missing one of two required needs drops the target",
            step: {
                let mut s = step(StepKind::Other, 200, Privacy::DevicesOnly);
                s.needs = Some(vec![Need::ToolCalling, Need::JsonSchema]);
                s
            },
            policy: allow(&[]),
            mesh: vec![Target::OnDevice {
                runtime: "local".to_string(),
                capabilities: Capabilities {
                    supports: vec![Need::ToolCalling],
                    context_window: 8_000,
                    model_size_params: 0,
                },
            }],
            expect: vec![],
        },
        Case {
            name: "all required needs present keeps the target",
            step: {
                let mut s = step(StepKind::Other, 200, Privacy::DevicesOnly);
                s.needs = Some(vec![Need::ToolCalling, Need::JsonSchema]);
                s
            },
            policy: allow(&[]),
            mesh: vec![Target::OnDevice {
                runtime: "local".to_string(),
                capabilities: Capabilities {
                    supports: vec![Need::ToolCalling, Need::JsonSchema, Need::Vision],
                    context_window: 8_000,
                    model_size_params: 0,
                },
            }],
            expect: vec!["on-device:local"],
        },
        Case {
            name: "context window smaller than prompt+max_output drops the target",
            step: step(StepKind::Other, 7_901, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone()],
            expect: vec![],
        },
        Case {
            name: "context window exactly equal to prompt+max_output is kept",
            step: step(StepKind::Other, 7_900, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_dev.clone()],
            expect: vec!["on-device:local"],
        },
        // --- Stale / hot / busy hubs.
        Case {
            name: "stale presence drops the hub",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![hub(
                "d1",
                "m1",
                HubHealth {
                    presence_stale: true,
                    ..healthy_health()
                },
            )],
            expect: vec![],
        },
        Case {
            name: "thermal serious drops the hub",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![hub(
                "d1",
                "m1",
                HubHealth {
                    thermal: maul_proto::Thermal::Serious,
                    ..healthy_health()
                },
            )],
            expect: vec![],
        },
        Case {
            name: "thermal critical drops the hub",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![hub(
                "d1",
                "m1",
                HubHealth {
                    thermal: maul_proto::Thermal::Critical,
                    ..healthy_health()
                },
            )],
            expect: vec![],
        },
        Case {
            name: "thermal fair keeps the hub",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![hub(
                "d1",
                "m1",
                HubHealth {
                    thermal: maul_proto::Thermal::Fair,
                    ..healthy_health()
                },
            )],
            expect: vec!["hub:d1/m1"],
        },
        Case {
            name: "queue depth over 4 drops the hub",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![hub(
                "d1",
                "m1",
                HubHealth {
                    queue_depth: 5,
                    ..healthy_health()
                },
            )],
            expect: vec![],
        },
        Case {
            name: "queue depth exactly 4 keeps the hub",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![hub(
                "d1",
                "m1",
                HubHealth {
                    queue_depth: 4,
                    ..healthy_health()
                },
            )],
            expect: vec!["hub:d1/m1"],
        },
        Case {
            name: "quota exceeded drops the hub",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![hub(
                "d1",
                "m1",
                HubHealth {
                    quota_exceeded: true,
                    ..healthy_health()
                },
            )],
            expect: vec![],
        },
        // --- Data locality override.
        Case {
            name: "phone data locality puts on-device first even for a hub-first kind",
            step: {
                let mut s = step(StepKind::Plan, 200, Privacy::DevicesOnly);
                s.data_locality = Some(DataLocality::Phone);
                s
            },
            policy: allow(&[]),
            mesh: vec![hub1.clone(), on_dev.clone()],
            expect: vec!["on-device:local", "hub:d1/m1"],
        },
        Case {
            name: "any data locality keeps the kind-based order",
            step: {
                let mut s = step(StepKind::Plan, 200, Privacy::DevicesOnly);
                s.data_locality = Some(DataLocality::Any);
                s
            },
            policy: allow(&[]),
            mesh: vec![hub1.clone(), on_dev.clone()],
            expect: vec!["hub:d1/m1", "on-device:local"],
        },
        // --- Hub ordering (rule 6), one key isolated at a time.
        Case {
            name: "hub ordering: same network beats direct remote",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                hub(
                    "remote",
                    "m",
                    HubHealth {
                        network_path: maul_proto::NetworkPath::Direct,
                        ..healthy_health()
                    },
                ),
                hub(
                    "lan",
                    "m",
                    HubHealth {
                        network_path: maul_proto::NetworkPath::Lan,
                        ..healthy_health()
                    },
                ),
            ],
            expect: vec!["hub:lan/m", "hub:remote/m"],
        },
        Case {
            name: "hub ordering: direct remote beats relayed",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                hub(
                    "relayed",
                    "m",
                    HubHealth {
                        network_path: maul_proto::NetworkPath::Relay,
                        ..healthy_health()
                    },
                ),
                hub(
                    "direct",
                    "m",
                    HubHealth {
                        network_path: maul_proto::NetworkPath::Direct,
                        ..healthy_health()
                    },
                ),
            ],
            expect: vec!["hub:direct/m", "hub:relayed/m"],
        },
        Case {
            name: "hub ordering: on power beats on battery",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                hub(
                    "battery",
                    "m",
                    HubHealth {
                        on_power: false,
                        ..healthy_health()
                    },
                ),
                hub(
                    "power",
                    "m",
                    HubHealth {
                        on_power: true,
                        ..healthy_health()
                    },
                ),
            ],
            expect: vec!["hub:power/m", "hub:battery/m"],
        },
        Case {
            name: "hub ordering: lower queue depth wins",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                hub(
                    "busy",
                    "m",
                    HubHealth {
                        queue_depth: 3,
                        ..healthy_health()
                    },
                ),
                hub(
                    "idle",
                    "m",
                    HubHealth {
                        queue_depth: 0,
                        ..healthy_health()
                    },
                ),
            ],
            expect: vec!["hub:idle/m", "hub:busy/m"],
        },
        Case {
            name: "hub ordering: larger model wins once network/power/queue tie",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                Target::Hub {
                    device: "small".to_string(),
                    model: "m".to_string(),
                    capabilities: Capabilities {
                        supports: Vec::new(),
                        context_window: 32_000,
                        model_size_params: 1_000_000_000,
                    },
                    health: healthy_health(),
                },
                Target::Hub {
                    device: "large".to_string(),
                    model: "m".to_string(),
                    capabilities: Capabilities {
                        supports: Vec::new(),
                        context_window: 32_000,
                        model_size_params: 70_000_000_000,
                    },
                    health: healthy_health(),
                },
            ],
            expect: vec!["hub:large/m", "hub:small/m"],
        },
        Case {
            name: "hub ordering: lower p50 latency wins once everything else ties",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                hub(
                    "slow",
                    "m",
                    HubHealth {
                        recent_p50_latency_ms: 400,
                        ..healthy_health()
                    },
                ),
                hub(
                    "fast",
                    "m",
                    HubHealth {
                        recent_p50_latency_ms: 50,
                        ..healthy_health()
                    },
                ),
            ],
            expect: vec!["hub:fast/m", "hub:slow/m"],
        },
        Case {
            name: "hub ordering: network path takes priority over model size",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                Target::Hub {
                    device: "lan-small".to_string(),
                    model: "m".to_string(),
                    capabilities: Capabilities {
                        supports: Vec::new(),
                        context_window: 32_000,
                        model_size_params: 1_000_000_000,
                    },
                    health: HubHealth {
                        network_path: maul_proto::NetworkPath::Lan,
                        ..healthy_health()
                    },
                },
                Target::Hub {
                    device: "relay-large".to_string(),
                    model: "m".to_string(),
                    capabilities: Capabilities {
                        supports: Vec::new(),
                        context_window: 32_000,
                        model_size_params: 70_000_000_000,
                    },
                    health: HubHealth {
                        network_path: maul_proto::NetworkPath::Relay,
                        ..healthy_health()
                    },
                },
            ],
            expect: vec!["hub:lan-small/m", "hub:relay-large/m"],
        },
        // --- Terminal/unavailable.
        Case {
            name: "empty mesh is unavailable",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![],
            expect: vec![],
        },
        Case {
            name: "every target filtered out is unavailable",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![cloud1.clone()],
            expect: vec![],
        },
        Case {
            name: "cloud is terminal even behind a healthy hub and on-device",
            step: step(StepKind::Other, 200, Privacy::AnyCloud),
            policy: allow(&["acme"]),
            mesh: vec![cloud1.clone(), hub1.clone(), on_dev.clone()],
            expect: vec!["hub:d1/m1", "on-device:local", "cloud:acme"],
        },
        Case {
            name: "two on-device runtimes keep mesh input order",
            step: step(StepKind::Classify, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![on_device("first"), on_device("second")],
            expect: vec!["on-device:first", "on-device:second"],
        },
        Case {
            name: "unhealthy hub alongside a healthy one: only the healthy one survives",
            step: step(StepKind::Other, 200, Privacy::DevicesOnly),
            policy: allow(&[]),
            mesh: vec![
                hub(
                    "sick",
                    "m",
                    HubHealth {
                        thermal: maul_proto::Thermal::Critical,
                        ..healthy_health()
                    },
                ),
                hub1.clone(),
            ],
            expect: vec!["hub:d1/m1"],
        },
    ];

    assert!(
        cases.len() >= 40,
        "GATES.md requires at least 40 cases, found {}",
        cases.len()
    );
    for case in cases {
        run(case);
    }
}

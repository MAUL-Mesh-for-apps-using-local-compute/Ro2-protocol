//! Property test for `GATES.md`'s G1.6 acceptance check: `devices_only`
//! never yields a cloud target, regardless of what else is in the mesh or
//! what the policy allows.

use maul_proto::{DataLocality, Need, Privacy, Step, StepKind};
use maul_router::{place, Capabilities, HubHealth, Policy, Target};
use proptest::prelude::*;

fn step_kind_strategy() -> impl Strategy<Value = StepKind> {
    prop_oneof![
        Just(StepKind::Classify),
        Just(StepKind::Extract),
        Just(StepKind::ToolChoice),
        Just(StepKind::Verify),
        Just(StepKind::Rewrite),
        Just(StepKind::Plan),
        Just(StepKind::Write),
        Just(StepKind::Summarize),
        Just(StepKind::Reason),
        Just(StepKind::Other),
    ]
}

fn data_locality_strategy() -> impl Strategy<Value = Option<DataLocality>> {
    prop_oneof![
        Just(None),
        Just(Some(DataLocality::Phone)),
        Just(Some(DataLocality::Any)),
    ]
}

fn step_strategy() -> impl Strategy<Value = Step> {
    (
        step_kind_strategy(),
        0u32..10_000,
        0u32..2_000,
        data_locality_strategy(),
    )
        .prop_map(
            |(kind, est_prompt_tokens, max_output_tokens, data_locality)| Step {
                kind,
                est_prompt_tokens,
                max_output_tokens,
                needs: None,
                data_locality,
                privacy: Privacy::DevicesOnly,
                latency_budget_ms: 5_000,
                trace_id: "prop".to_string(),
            },
        )
}

fn capabilities_strategy() -> impl Strategy<Value = Capabilities> {
    (0u32..200_000, 0u64..100_000_000_000).prop_map(|(context_window, model_size_params)| {
        Capabilities {
            supports: vec![
                Need::ToolCalling,
                Need::JsonSchema,
                Need::Vision,
                Need::LongContext,
                Need::Reasoning,
            ],
            context_window,
            model_size_params,
        }
    })
}

fn hub_health_strategy() -> impl Strategy<Value = HubHealth> {
    (
        any::<bool>(),
        0u32..10,
        any::<bool>(),
        any::<bool>(),
        0u32..1_000,
    )
        .prop_map(
            |(presence_stale, queue_depth, quota_exceeded, on_power, recent_p50_latency_ms)| {
                HubHealth {
                    presence_stale,
                    thermal: maul_proto::Thermal::Nominal,
                    queue_depth,
                    quota_exceeded,
                    network_path: maul_proto::NetworkPath::Lan,
                    on_power,
                    recent_p50_latency_ms,
                }
            },
        )
}

fn target_strategy() -> impl Strategy<Value = Target> {
    prop_oneof![
        capabilities_strategy().prop_map(|capabilities| Target::OnDevice {
            runtime: "local".to_string(),
            capabilities,
        }),
        (capabilities_strategy(), hub_health_strategy()).prop_map(|(capabilities, health)| {
            Target::Hub {
                device: "d".to_string(),
                model: "m".to_string(),
                capabilities,
                health,
            }
        }),
        ("acme|other|third", capabilities_strategy()).prop_map(|(provider, capabilities)| {
            Target::Cloud {
                provider,
                capabilities,
            }
        }),
    ]
}

proptest! {
    #[test]
    fn devices_only_never_yields_a_cloud_target(
        step in step_strategy(),
        mesh in prop::collection::vec(target_strategy(), 0..10),
        allowed_cloud_providers in prop::collection::vec("acme|other|third", 0..3),
    ) {
        let policy = Policy { allowed_cloud_providers };
        let result = place(&step, &policy, &mesh);
        prop_assert!(
            result.iter().all(|target| !matches!(target, Target::Cloud { .. })),
            "devices_only placement returned a cloud target: {result:?}"
        );
    }
}

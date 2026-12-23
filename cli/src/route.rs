//! `maul route --explain`: runs `maul-router`'s placement rules against a
//! small synthetic mesh and prints why each candidate was kept or
//! dropped, per `GATES.md`'s "`--explain` prints the trace in plain
//! English" acceptance text. This reference CLI has no real presence
//! feed to build a live mesh from (that's what `maul-hub`'s own
//! scheduler/presence loop is for) — a fixed, documented synthetic mesh
//! is enough to exercise and demonstrate the router itself.

use maul_proto::{Need, Privacy, Step, StepKind};
use maul_proto::{NetworkPath, Thermal};
use maul_router::{place_with_trace, Capabilities, HubHealth, Policy, Target};

fn parse_kind(kind: &str) -> StepKind {
    match kind {
        "classify" => StepKind::Classify,
        "extract" => StepKind::Extract,
        "tool_choice" => StepKind::ToolChoice,
        "verify" => StepKind::Verify,
        "rewrite" => StepKind::Rewrite,
        "plan" => StepKind::Plan,
        "write" => StepKind::Write,
        "summarize" => StepKind::Summarize,
        "reason" => StepKind::Reason,
        _ => StepKind::Other,
    }
}

fn synthetic_mesh() -> Vec<Target> {
    vec![
        Target::OnDevice {
            runtime: "core-ml".to_string(),
            capabilities: Capabilities {
                supports: vec![Need::JsonSchema],
                context_window: 4_096,
                model_size_params: 0,
            },
        },
        Target::Hub {
            device: "d_example_hub".to_string(),
            model: "reference-model".to_string(),
            capabilities: Capabilities {
                supports: vec![Need::ToolCalling, Need::JsonSchema, Need::LongContext],
                context_window: 32_768,
                model_size_params: 8_000_000_000,
            },
            health: HubHealth {
                presence_stale: false,
                thermal: Thermal::Nominal,
                queue_depth: 0,
                quota_exceeded: false,
                network_path: NetworkPath::Lan,
                on_power: true,
                recent_p50_latency_ms: 200,
            },
        },
        Target::Cloud {
            provider: "example-cloud".to_string(),
            capabilities: Capabilities {
                supports: vec![
                    Need::ToolCalling,
                    Need::JsonSchema,
                    Need::Vision,
                    Need::LongContext,
                    Need::Reasoning,
                ],
                context_window: 128_000,
                model_size_params: 0,
            },
        },
    ]
}

/// Prints `maul-router`'s placement trace for a step built from CLI flags
/// against [`synthetic_mesh`]. `--explain` is this command's only mode —
/// there's no live request to actually place.
pub fn cmd_route_explain(kind: &str, tokens: u32) -> anyhow::Result<()> {
    let step = Step {
        kind: parse_kind(kind),
        est_prompt_tokens: tokens,
        max_output_tokens: 256,
        needs: None,
        data_locality: None,
        privacy: Privacy::DevicesOnly,
        latency_budget_ms: 5_000,
        trace_id: "cli-route-explain".to_string(),
    };
    let mesh = synthetic_mesh();
    let trace = place_with_trace(&step, &Policy::default(), &mesh);
    println!("{}", trace.explain());
    if trace.targets().is_empty() {
        println!("(no target survived filtering)");
    } else {
        println!("Chosen order:");
        for target in trace.targets() {
            println!("  {}", target.label());
        }
    }
    Ok(())
}

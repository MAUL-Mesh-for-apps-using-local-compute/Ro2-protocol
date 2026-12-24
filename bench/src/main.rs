//! `bench run --all`: runs BFCL tool-calling cases against the hub's local
//! endpoint and an optional fallback, and writes a report.

mod call;
mod report;
mod score;

use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use call::{ask, Answer, Endpoint};
use maul_proto::{Need, NetworkPath, Thermal};
use maul_proto::{Privacy, Step, StepKind};
use maul_router::verify::{threshold, tool_call_score};
use maul_router::{place, Capabilities, HubHealth, Policy, Target};

const USAGE: &str = "usage: bench run (--all | --config <name>) [--limit N] [--home DIR]
                 [--data DIR] [--out DIR]

The hub is read from <home>/local-endpoint (`maul hub start --http-port 0` or
`maul serve`). A fallback is used if MAUL_BENCH_FALLBACK_URL (ending in /v1),
MAUL_BENCH_FALLBACK_KEY and MAUL_BENCH_FALLBACK_MODEL are set; its prices come
from MAUL_BENCH_PRICE_IN and MAUL_BENCH_PRICE_OUT (USD per million tokens) and
MAUL_BENCH_PRICE_DATE.";

const CONFIGS: [&str; 3] = ["cloud_fallback_only", "hub_only", "rule_of_two"];

/// `ARCHITECTURE.md` §6: move on without a first token within this.
const LATENCY_BUDGET: Duration = Duration::from_secs(30);

pub struct Outcome {
    pub category: &'static str,
    pub correct: bool,
    /// `None` if every target failed.
    pub answer: Option<Answer>,
    pub by_hub: bool,
    pub fallback_tried: bool,
}

struct Targets {
    hub: Endpoint,
    fallback: Option<Endpoint>,
}

/// The targets to try, in order, for one case.
fn order(config: &str, targets: &Targets, prompt_tokens: u32) -> Vec<bool> {
    match config {
        "hub_only" => vec![true],
        "cloud_fallback_only" => vec![false],
        _ => {
            let capabilities = Capabilities {
                supports: vec![Need::ToolCalling],
                context_window: 128_000,
                model_size_params: 0,
            };
            let mut mesh = vec![Target::Hub {
                device: "hub".into(),
                model: targets.hub.model.clone(),
                capabilities: capabilities.clone(),
                health: HubHealth {
                    presence_stale: false,
                    thermal: Thermal::Nominal,
                    queue_depth: 0,
                    quota_exceeded: false,
                    network_path: NetworkPath::Lan,
                    on_power: true,
                    recent_p50_latency_ms: 0,
                },
            }];
            let mut policy = Policy::default();
            if targets.fallback.is_some() {
                mesh.push(Target::Cloud {
                    provider: "fallback".into(),
                    capabilities,
                });
                policy.allowed_cloud_providers.push("fallback".into());
            }
            let step = Step {
                kind: StepKind::ToolChoice,
                est_prompt_tokens: prompt_tokens,
                max_output_tokens: 1024,
                needs: Some(vec![Need::ToolCalling]),
                data_locality: None,
                // The cases are a public dataset.
                privacy: Privacy::AnyCloud,
                latency_budget_ms: LATENCY_BUDGET.as_millis() as u32,
                trace_id: "bench".into(),
            };
            place(&step, &policy, &mesh)
                .iter()
                .map(|target| matches!(target, Target::Hub { .. }))
                .collect()
        }
    }
}

async fn run_case(
    http: &reqwest::Client,
    config: &str,
    targets: &Targets,
    case: &score::Case,
) -> Outcome {
    let tokens = (case.messages.to_string().len() + case.tools.to_string().len()) / 4;
    let mut outcome = Outcome {
        category: case.category,
        correct: false,
        answer: None,
        by_hub: false,
        fallback_tried: false,
    };
    let order = order(config, targets, u32::try_from(tokens).unwrap_or(u32::MAX));
    // Time lost to attempts that were given up on or rejected.
    let mut spent = Duration::ZERO;
    for (tried, &is_hub) in order.iter().enumerate() {
        let endpoint = match (is_hub, &targets.fallback) {
            (true, _) => &targets.hub,
            (false, Some(fallback)) => fallback,
            (false, None) => continue,
        };
        outcome.fallback_tried |= !is_hub;
        // Only a router may give up on a slow target.
        let first_token = if config == "rule_of_two" && is_hub && targets.fallback.is_some() {
            LATENCY_BUDGET
        } else {
            Duration::from_secs(300)
        };
        let started = std::time::Instant::now();
        match ask(http, endpoint, &case.messages, &case.tools, first_token).await {
            Ok(mut answer) => {
                // Router v2: a badly formed result is retried one tier up.
                let higher = tried + 1 < order.len();
                if config == "rule_of_two"
                    && higher
                    && threshold(StepKind::ToolChoice)
                        .is_some_and(|min| tool_call_score(&case.tools, &answer.calls) < min)
                {
                    eprintln!("{} ({config}): result rejected, escalating", case.id);
                    spent += started.elapsed();
                    continue;
                }
                answer.ttft += spent;
                answer.latency += spent;
                outcome.correct = score::correct(case, &answer.calls);
                outcome.by_hub = is_hub;
                outcome.answer = Some(answer);
                break;
            }
            Err(error) => {
                eprintln!("{} ({config}): {error:#}", case.id);
                spent += started.elapsed();
            }
        }
    }
    outcome
}

fn hub_endpoint(home: &std::path::Path) -> anyhow::Result<Endpoint> {
    let path = home.join("local-endpoint");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("no hub: {} is missing", path.display()))?;
    let mut lines = text.lines();
    Ok(Endpoint {
        url: lines.next().context("empty local-endpoint")?.into(),
        key: lines.next().context("no token in local-endpoint")?.into(),
        model: "auto".into(),
    })
}

fn fallback_endpoint() -> anyhow::Result<Option<Endpoint>> {
    let Ok(url) = std::env::var("MAUL_BENCH_FALLBACK_URL") else {
        return Ok(None);
    };
    let var = |name: &str| std::env::var(name).with_context(|| format!("{name} is not set"));
    Ok(Some(Endpoint {
        url: url.trim_end_matches('/').into(),
        key: var("MAUL_BENCH_FALLBACK_KEY")?,
        model: var("MAUL_BENCH_FALLBACK_MODEL")?,
    }))
}

struct Args {
    configs: Vec<&'static str>,
    limit: usize,
    home: PathBuf,
    data: PathBuf,
    out: Option<PathBuf>,
}

fn parse(mut args: impl Iterator<Item = String>) -> anyhow::Result<Args> {
    anyhow::ensure!(args.next().as_deref() == Some("run"), "{USAGE}");
    let user = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_default();
    let mut parsed = Args {
        configs: Vec::new(),
        limit: usize::MAX,
        home: std::env::var_os("MAUL_HOME").map_or_else(|| user.join(".maul"), PathBuf::from),
        data: user.join(".cache/ro2-bench/bfcl"),
        out: None,
    };
    while let Some(flag) = args.next() {
        if flag == "--all" {
            parsed.configs = CONFIGS.to_vec();
            continue;
        }
        let value = args.next().context(USAGE)?;
        match flag.as_str() {
            "--config" => parsed.configs.push(
                CONFIGS
                    .into_iter()
                    .find(|c| *c == value)
                    .context("unknown config")?,
            ),
            "--limit" => parsed.limit = value.parse()?,
            "--home" => parsed.home = value.into(),
            "--data" => parsed.data = value.into(),
            "--out" => parsed.out = Some(value.into()),
            _ => anyhow::bail!("{USAGE}"),
        }
    }
    anyhow::ensure!(!parsed.configs.is_empty(), "{USAGE}");
    Ok(parsed)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let args = parse(std::env::args().skip(1))?;
    let cases = score::load(&args.data, args.limit)?;
    let targets = Targets {
        hub: hub_endpoint(&args.home)?,
        fallback: fallback_endpoint()?,
    };
    let http = reqwest::Client::new();
    let date = maul_client::rfc3339::now_rfc3339()[..10].to_string();
    let out = args
        .out
        .unwrap_or_else(|| PathBuf::from("bench/results").join(&date));
    std::fs::create_dir_all(&out)?;
    let path = out.join("report.md");
    let mut runs = Vec::new();
    for config in args.configs {
        if config == "cloud_fallback_only" && targets.fallback.is_none() {
            runs.push((config, None));
        } else {
            let mut outcomes = Vec::new();
            for (done, case) in cases.iter().enumerate() {
                outcomes.push(run_case(&http, config, &targets, case).await);
                eprintln!("{config}: {}/{}", done + 1, cases.len());
            }
            runs.push((config, Some(outcomes)));
        }
        // Saved after each configuration, so a long run stopped part-way
        // still leaves its finished results.
        std::fs::write(
            &path,
            report::render(&date, &runs, targets.fallback.as_ref()),
        )?;
    }
    println!("{}", path.display());
    // A run in which nothing answered measured nothing.
    anyhow::ensure!(
        runs.iter()
            .filter_map(|(_, o)| o.as_ref())
            .flatten()
            .any(|o| o.answer.is_some()),
        "no request was answered"
    );
    Ok(())
}

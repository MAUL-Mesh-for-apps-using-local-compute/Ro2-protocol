//! The Markdown report.

use std::fmt::Write;
use std::process::Command;
use std::time::Duration;

use crate::call::Endpoint;
use crate::score::CATEGORIES;
use crate::Outcome;

fn output_of(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn hardware() -> String {
    let proc_field = |file: &str, key: &str| {
        let text = std::fs::read_to_string(file).ok()?;
        let line = text.lines().find(|l| l.starts_with(key))?;
        Some(line.split_once(':')?.1.trim().to_string())
    };
    let cpu = output_of("sysctl", &["-n", "machdep.cpu.brand_string"])
        .or_else(|| proc_field("/proc/cpuinfo", "model name"));
    let memory = output_of("sysctl", &["-n", "hw.memsize"])
        .and_then(|bytes| Some(format!("{} GB", bytes.parse::<u64>().ok()? >> 30)))
        .or_else(|| proc_field("/proc/meminfo", "MemTotal"));
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!(
        "- OS: {} {}\n- CPU: {} ({cores} threads)\n- Memory: {}\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        cpu.as_deref().unwrap_or("unknown"),
        memory.as_deref().unwrap_or("unknown"),
    )
}

fn percentile(mut values: Vec<Duration>, p: usize) -> String {
    values.sort();
    // Nearest rank.
    match (values.len() * p).div_ceil(100).checked_sub(1) {
        Some(i) => format!("{} ms", values[i].as_millis()),
        None => "–".into(),
    }
}

fn share(part: usize, whole: usize) -> String {
    format!(
        "{:.1}% ({part}/{whole})",
        100.0 * part as f64 / whole.max(1) as f64
    )
}

fn price(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.parse().ok()
}

fn cost(outcomes: &[Outcome]) -> String {
    let billed: Vec<_> = outcomes
        .iter()
        .filter(|o| !o.by_hub)
        .filter_map(|o| o.answer.as_ref())
        .collect();
    if billed.is_empty() {
        return "$0 (no fallback replies)".into();
    }
    let (Some(input), Some(output)) = (price("MAUL_BENCH_PRICE_IN"), price("MAUL_BENCH_PRICE_OUT"))
    else {
        return "prices not given".into();
    };
    let usd: f64 = billed
        .iter()
        .map(|a| (a.prompt_tokens as f64 * input + a.output_tokens as f64 * output) / 1e6)
        .sum();
    let note = if billed.iter().any(|a| a.estimated) {
        ", tokens partly estimated"
    } else {
        ""
    };
    format!("${usd:.4}{note}")
}

pub fn render(
    date: &str,
    runs: &[(&str, Option<Vec<Outcome>>)],
    fallback: Option<&Endpoint>,
) -> String {
    let mut out = format!("# Benchmark {date}\n\n## Hardware\n\n{}\n", hardware());
    out.push_str(
        "## Setup\n\n- Dataset: BFCL v3 (Apache-2.0), categories simple, multiple, irrelevance.\n\
         - Scoring is a simplified checker; do not compare with the BFCL leaderboard.\n\
         - Hub: the reference hub's local endpoint. Rate-limited requests are waited for, not counted.\n",
    );
    match fallback {
        Some(f) => {
            let date =
                std::env::var("MAUL_BENCH_PRICE_DATE").unwrap_or_else(|_| "not given".into());
            let _ = writeln!(
                out,
                "- Fallback: `{}`; prices per million tokens in {:?}, out {:?}, recorded {date}.",
                f.model,
                price("MAUL_BENCH_PRICE_IN"),
                price("MAUL_BENCH_PRICE_OUT"),
            );
        }
        None => out.push_str("- Fallback: none configured.\n"),
    }
    out.push_str(
        "\n## Results\n\n| Config | Accuracy | Local share | Latency p50 / p95 | TTFT p50 / p95 | \
         Fallback calls | Failed | Cost |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for (name, outcomes) in runs {
        let Some(outcomes) = outcomes else {
            let _ = writeln!(
                out,
                "| {name} | not run: no fallback configured | | | | | | |"
            );
            continue;
        };
        let n = outcomes.len();
        let answers = || outcomes.iter().filter_map(|o| o.answer.as_ref());
        let times = |get: fn(&crate::call::Answer) -> Duration| {
            let values: Vec<_> = answers().map(get).collect();
            format!(
                "{} / {}",
                percentile(values.clone(), 50),
                percentile(values, 95)
            )
        };
        let _ = writeln!(
            out,
            "| {name} | {} | {} | {} | {} | {} | {} | {} |",
            share(outcomes.iter().filter(|o| o.correct).count(), n),
            share(outcomes.iter().filter(|o| o.by_hub).count(), n),
            times(|a| a.latency),
            times(|a| a.ttft),
            outcomes.iter().filter(|o| o.fallback_tried).count(),
            n - answers().count(),
            cost(outcomes),
        );
    }
    out.push_str("\n## Accuracy by category\n\n| Config | simple | multiple | irrelevance |\n| --- | --- | --- | --- |\n");
    for (name, outcomes) in runs {
        let Some(outcomes) = outcomes else { continue };
        let _ = write!(out, "| {name} |");
        for category in CATEGORIES {
            let of: Vec<_> = outcomes.iter().filter(|o| o.category == category).collect();
            let _ = write!(
                out,
                " {} |",
                share(of.iter().filter(|o| o.correct).count(), of.len())
            );
        }
        out.push('\n');
    }
    out
}

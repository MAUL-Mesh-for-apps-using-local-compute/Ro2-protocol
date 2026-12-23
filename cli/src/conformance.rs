//! `maul conformance`: a handful of live checks against a real running
//! hub, per `PROTOCOL.md` §9 ("a conformance runner ships in the CLI").
//! `spec/test-vectors/validate.py` already exercises the static,
//! signature-free JSON Schema vectors; these checks instead exercise the
//! live network path (real signed certs and passes) this reference CLI's
//! own `hub`/`pairing`/`chat` modules speak, since the static vectors
//! can't carry a live connection's signed material.

use data_encoding::BASE64;
use maul_proto::{Infer, Privacy, Step, StepKind, V1};
use uuid::Uuid;

use maul_client::remote::{KnownHub, Session};

use crate::store::Store;

struct CheckResult {
    name: &'static str,
    passed: bool,
    detail: String,
}

pub async fn cmd_conformance(store: &Store) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let hub = store.load_hub()?;

    let mut results = Vec::new();

    // Check 1: hello round-trips with the real paired pass.
    let session = Session::connect(&identity, &hub).await;
    results.push(result(
        "hello round-trip succeeds",
        session
            .as_ref()
            .map(|_| ())
            .map_err(|e| anyhow::anyhow!("{e}")),
    ));

    // Check 2: an intentionally-invalid pass is rejected, not accepted.
    {
        let bogus = KnownHub {
            pass_b64: BASE64.encode(b"not a real biscuit token"),
            ..hub.clone()
        };
        results.push(result(
            "hello with an invalid pass is rejected",
            match Session::connect(&identity, &bogus).await {
                Ok(_) => Err(anyhow::anyhow!("hub accepted a bogus pass")),
                Err(_) => Ok(()),
            },
        ));
    }

    // Check 3: infer round-trips chunk(s) then done.
    {
        let outcome = async {
            let request_id = Uuid::now_v7();
            let mut reply = session?
                .infer(Infer {
                    v: V1,
                    request_id,
                    step: Step {
                        kind: StepKind::Other,
                        est_prompt_tokens: 8,
                        max_output_tokens: 32,
                        needs: None,
                        data_locality: None,
                        privacy: Privacy::DevicesOnly,
                        latency_budget_ms: 30_000,
                        trace_id: request_id.to_string(),
                    },
                    model: "auto".to_string(),
                    body: serde_json::json!({
                        "messages": [{"role": "user", "content": "conformance check"}],
                    }),
                    deadline_ms: None,
                })
                .await?;
            while reply.next().await?.is_some() {}
            anyhow::Ok(())
        }
        .await;
        results.push(result("infer round-trips chunk(s) then done", outcome));
    }

    let mut all_passed = true;
    for check in &results {
        let marker = if check.passed { "PASS" } else { "FAIL" };
        println!("[{marker}] {}{}", check.name, check.detail);
        all_passed &= check.passed;
    }

    if all_passed {
        Ok(())
    } else {
        anyhow::bail!("one or more conformance checks failed")
    }
}

fn result(name: &'static str, outcome: anyhow::Result<()>) -> CheckResult {
    match outcome {
        Ok(()) => CheckResult {
            name,
            passed: true,
            detail: String::new(),
        },
        Err(error) => CheckResult {
            name,
            passed: false,
            detail: format!(" ({error})"),
        },
    }
}

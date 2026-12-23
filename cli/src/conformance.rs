//! `maul conformance`: a handful of live checks against a real running
//! hub, per `PROTOCOL.md` §9 ("a conformance runner ships in the CLI").
//! `spec/test-vectors/validate.py` already exercises the static,
//! signature-free JSON Schema vectors; these checks instead exercise the
//! live network path (real signed certs and passes) this reference CLI's
//! own `hub`/`pairing`/`chat` modules speak, since the static vectors
//! can't carry a live connection's signed material.

use std::path::Path;

use data_encoding::BASE64;
use maul_proto::{Infer, Message, Privacy, Step, StepKind, V1};
use uuid::Uuid;

use crate::hub::Announce;
use crate::store::{KnownHub, Store};
use crate::wire::{bind_endpoint, parse_direct_addr, send_hello};

struct CheckResult {
    name: &'static str,
    passed: bool,
    detail: String,
}

/// Resolves the `(node_id, addr)` to dial: an explicit `--announce` file
/// (so conformance can be run before pairing, e.g. by the hub's own
/// operator), or else the hub this device has already paired with.
fn resolve_target(
    store: &Store,
    announce_override: Option<&Path>,
) -> anyhow::Result<(String, String)> {
    if let Some(path) = announce_override {
        let announce: Announce = serde_json::from_slice(&std::fs::read(path)?)?;
        return Ok((announce.node_id, announce.addr));
    }
    let hub: KnownHub = store.load_hub()?;
    Ok((hub.node_id, hub.addr))
}

pub async fn cmd_conformance(
    store: &Store,
    announce_override: Option<&Path>,
) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let hub = store.load_hub()?;
    let (node_id, addr) = resolve_target(store, announce_override)?;

    let mut results = Vec::new();

    let endpoint = bind_endpoint(&identity).await?;
    let addr = parse_direct_addr(&node_id, &addr)?;

    // Check 1: hello round-trips with the real paired pass.
    {
        let connection = endpoint.connect(addr.clone()).await;
        let outcome = match connection {
            Ok(connection) => match connection.open_stream().await {
                Ok(mut stream) => send_hello(&mut stream, &identity, hub.pass_b64.clone())
                    .await
                    .map(|_| ()),
                Err(error) => Err(error.into()),
            },
            Err(error) => Err(error.into()),
        };
        results.push(result("hello round-trip succeeds", outcome));
    }

    // Check 2: an intentionally-invalid pass is rejected, not accepted.
    {
        let connection = endpoint.connect(addr.clone()).await?;
        let mut stream = connection.open_stream().await?;
        let bogus_pass = BASE64.encode(b"not a real biscuit token");
        let outcome = send_hello(&mut stream, &identity, bogus_pass).await;
        results.push(result(
            "hello with an invalid pass is rejected",
            match outcome {
                Ok(_) => Err(anyhow::anyhow!("hub accepted a bogus pass")),
                Err(_) => Ok(()),
            },
        ));
    }

    // Check 3: infer round-trips chunk(s) then done.
    {
        let connection = endpoint.connect(addr.clone()).await?;
        let mut hello_stream = connection.open_stream().await?;
        let outcome = async {
            send_hello(&mut hello_stream, &identity, hub.pass_b64.clone()).await?;
            hello_stream.finish()?;
            let mut stream = connection.open_stream().await?;
            let request_id = Uuid::now_v7();
            stream
                .send(&Message::Infer(Infer {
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
                }))
                .await?;
            loop {
                match stream.recv().await? {
                    Message::Chunk(_) => continue,
                    Message::Done(_) => return Ok(()),
                    Message::Error(err) => {
                        anyhow::bail!("infer failed: {:?} ({})", err.code, err.message)
                    }
                    other => anyhow::bail!("unexpected frame: {other:?}"),
                }
            }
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

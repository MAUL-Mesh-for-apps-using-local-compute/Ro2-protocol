//! G2.4's tool-calling smoke test, run through the real backend adapter
//! against one model from `models.json`:
//!
//! ```text
//! LLAMA_ARG_CTX_SIZE=4096 RO2_TOOL_TEST=1 \
//! RO2_LLAMA_SERVER=$(which llama-server) RO2_LLAMA_MODEL=/path/model.gguf \
//! cargo test -p maul-hub --features llama-integration --test tool_calling -- --nocapture
//! ```
//!
//! `LLAMA_ARG_CTX_SIZE` keeps memory use low enough for an 8 GB machine;
//! `llama-server` otherwise sizes the context from the model.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use maul_hub::{Backend, BackendOutcome, LlamaBackend, LlamaConfig};
use maul_proto::{Infer, Privacy, Step, StepKind, V1};
use serde_json::{json, Value};

/// Fixed before any model was run. Do not lower it to make a model pass.
const REQUIRED: usize = 18;

const PROMPTS: [(&str, &str); 20] = [
    ("What is the weather in Paris right now?", "get_weather"),
    ("Do I need an umbrella in London today?", "get_weather"),
    ("How hot is it in Mumbai at the moment?", "get_weather"),
    ("Check the current conditions in Oslo.", "get_weather"),
    ("Is it snowing in Denver?", "get_weather"),
    ("Set a timer for 10 minutes.", "set_timer"),
    ("Start a 90 second countdown.", "set_timer"),
    ("Remind me in 25 minutes by setting a timer.", "set_timer"),
    ("I need a timer for 3 minutes for my tea.", "set_timer"),
    ("Time 45 seconds for me.", "set_timer"),
    (
        "Send a message to Priya saying I am running late.",
        "send_message",
    ),
    ("Text Sam: lunch at noon?", "send_message"),
    (
        "Tell Alex by message that the build passed.",
        "send_message",
    ),
    ("Message Mum that I landed safely.", "send_message"),
    (
        "Write to Chen: the meeting moved to Friday.",
        "send_message",
    ),
    ("Search my notes for the wifi password.", "search_notes"),
    ("Find the note about the tax deadline.", "search_notes"),
    (
        "Look through my notes for the pasta recipe.",
        "search_notes",
    ),
    (
        "What did I write in my notes about the car service?",
        "search_notes",
    ),
    ("Do my notes mention a passport number?", "search_notes"),
];

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({"type": "function", "function": {
        "name": name,
        "description": description,
        "parameters": {"type": "object", "properties": properties, "required": required},
    }})
}

fn tools() -> Value {
    json!([
        tool(
            "get_weather",
            "Get the current weather for a city.",
            json!({"city": {"type": "string"}}),
            &["city"]
        ),
        tool(
            "set_timer",
            "Start a countdown timer.",
            json!({"seconds": {"type": "integer"}}),
            &["seconds"]
        ),
        tool(
            "send_message",
            "Send a text message to a contact.",
            json!({"to": {"type": "string"}, "body": {"type": "string"}}),
            &["to", "body"]
        ),
        tool(
            "search_notes",
            "Search the user's saved notes.",
            json!({"query": {"type": "string"}}),
            &["query"]
        ),
    ])
}

fn required_keys(name: &str) -> &'static [&'static str] {
    match name {
        "get_weather" => &["city"],
        "set_timer" => &["seconds"],
        "send_message" => &["to", "body"],
        _ => &["query"],
    }
}

/// Runs one prompt and returns `(name, arguments)` for each tool call,
/// joining the streamed fragments.
fn call(backend: &LlamaBackend, prompt: &str) -> Vec<(String, String)> {
    let infer = Infer {
        v: V1,
        request_id: uuid::Uuid::now_v7(),
        step: Step {
            kind: StepKind::ToolChoice,
            est_prompt_tokens: 500,
            max_output_tokens: 1024,
            needs: None,
            data_locality: None,
            privacy: Privacy::DevicesOnly,
            latency_budget_ms: 60_000,
            trace_id: "g2.4".to_string(),
        },
        model: "auto".to_string(),
        body: json!({
            "messages": [{"role": "user", "content": prompt}],
            "tools": tools(),
            "temperature": 0,
            "seed": 1,
            "max_tokens": 1024,
        }),
        deadline_ms: None,
    };
    let mut calls: Vec<(String, String)> = Vec::new();
    let outcome = backend.run(
        &infer,
        &mut |delta| {
            for fragment in delta.tool_calls.unwrap_or_default() {
                let index = fragment["index"].as_u64().unwrap_or(0) as usize;
                if calls.len() <= index {
                    calls.resize(index + 1, Default::default());
                }
                let function = &fragment["function"];
                calls[index].0 += function["name"].as_str().unwrap_or_default();
                calls[index].1 += function["arguments"].as_str().unwrap_or_default();
            }
        },
        &AtomicBool::new(false),
    );
    assert!(
        matches!(outcome, BackendOutcome::Done { .. }),
        "{prompt}: {outcome:?}"
    );
    calls
}

#[test]
fn model_calls_the_right_tool() {
    let (Some(binary), Some(model)) = (
        std::env::var_os("RO2_LLAMA_SERVER"),
        std::env::var_os("RO2_LLAMA_MODEL"),
    ) else {
        eprintln!("skipping: set RO2_LLAMA_SERVER and RO2_LLAMA_MODEL");
        return;
    };
    // The tiny G2.1 fixture cannot call tools; CI sets that one.
    if std::env::var_os("RO2_TOOL_TEST").is_none() {
        eprintln!("skipping: set RO2_TOOL_TEST=1 with a model from models.json");
        return;
    }
    let backend = LlamaBackend::new(LlamaConfig {
        binary_path: binary.into(),
        model_path: model.into(),
        port: 0,
        context_tokens: 4_096,
        parallel: 1,
        startup_timeout: Duration::from_secs(120),
    });
    assert!(backend.start(), "llama-server did not become healthy");

    let mut passed = 0;
    for (prompt, expected) in PROMPTS {
        let calls = call(&backend, prompt);
        let ok = matches!(calls.as_slice(), [(name, arguments)] if name == expected
        && serde_json::from_str::<Value>(arguments).is_ok_and(|args| {
            required_keys(expected).iter().all(|key| !args[key].is_null())
        }));
        passed += usize::from(ok);
        println!("{} {prompt} -> {calls:?}", if ok { "ok  " } else { "FAIL" });
    }
    println!("{passed}/{} passed", PROMPTS.len());
    assert!(passed >= REQUIRED, "{passed} < {REQUIRED}");
}

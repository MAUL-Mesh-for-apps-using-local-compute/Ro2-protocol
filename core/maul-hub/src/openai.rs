//! Streams one chat from a server that speaks the OpenAI chat completions
//! API. Shared by [`crate::LlamaBackend`] and [`crate::EngineBackend`].

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use maul_proto::common::ErrorCode;
use maul_proto::Delta;

use crate::backend::BackendOutcome;

/// How long the model server may stay silent before a request is given up.
/// The client's default of 30 s cuts off a slow machine still reading a long
/// prompt.
const MAX_SILENCE: Duration = Duration::from_secs(600);

/// A client that talks only to the address it is given: prompts must not
/// follow a proxy setting or a redirect off this machine.
pub(crate) fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .timeout(MAX_SILENCE)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("an HTTP client with fixed settings builds")
}

/// `base_url` includes `/v1`, without a trailing slash.
pub(crate) fn chat(
    client: &reqwest::blocking::Client,
    base_url: &str,
    key: Option<&str>,
    mut body: serde_json::Value,
    emit: &mut dyn FnMut(Delta),
    cancelled: &AtomicBool,
) -> BackendOutcome {
    if let Some(object) = body.as_object_mut() {
        object.insert("stream".to_string(), serde_json::Value::Bool(true));
    }

    let mut request = client.post(format!("{base_url}/chat/completions"));
    if let Some(key) = key {
        request = request.bearer_auth(key);
    }
    let response = match request.json(&body).send() {
        Ok(response) if response.status().is_success() => response,
        Ok(response) => return refusal(response),
        Err(error) => {
            return BackendOutcome::Error(
                ErrorCode::ModelUnavailable,
                format!("the model server request failed: {error}"),
            );
        }
    };

    let mut reader = std::io::BufReader::new(response);
    let mut completion_tokens: u64 = 0;
    let mut finish_reason = None;
    let mut line = String::new();
    loop {
        if cancelled.load(Ordering::SeqCst) {
            return BackendOutcome::Cancelled;
        }
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Some(data) = line.trim().strip_prefix("data:").map(str::trim) else {
            continue;
        };
        if data == "[DONE]" {
            finish_reason.get_or_insert_with(|| "stop".to_string());
            break;
        }
        let Ok(chunk) = serde_json::from_str::<serde_json::Value>(data) else {
            continue;
        };
        let Some(choice) = chunk.get("choices").and_then(|c| c.get(0)) else {
            continue;
        };
        if let Some(delta) = choice.get("delta").and_then(map_delta) {
            // Each content or reasoning delta is one generated token.
            if delta.content.is_some() || delta.reasoning.is_some() {
                completion_tokens += 1;
            }
            emit(delta);
        }
        if let Some(reason) = choice.get("finish_reason").and_then(|r| r.as_str()) {
            finish_reason = Some(reason.to_string());
        }
    }

    // A stream that just ends was cut off, whatever arrived before.
    match finish_reason {
        Some(finish_reason) => BackendOutcome::Done {
            completion_tokens,
            finish_reason,
        },
        None => BackendOutcome::Error(
            ErrorCode::ModelUnavailable,
            "the model server stopped mid-reply".to_string(),
        ),
    }
}

/// What a request the model server would not accept means to the caller.
fn refusal(response: reqwest::blocking::Response) -> BackendOutcome {
    let status = response.status();
    let body = response.text().unwrap_or_default();
    let (code, message) = if body.contains("exceed_context_size") {
        (
            ErrorCode::ContextTooLong,
            "the prompt is longer than the model's context".to_string(),
        )
    } else if status == reqwest::StatusCode::BAD_REQUEST {
        (
            ErrorCode::BadRequest,
            "the model server rejected the request".to_string(),
        )
    } else {
        (
            ErrorCode::ModelUnavailable,
            format!("the model server returned {status}"),
        )
    };
    BackendOutcome::Error(code, message)
}

/// Maps one OpenAI streaming `delta` object, or `None` if it carries nothing.
/// Thinking models stream their thoughts as `reasoning_content` (llama.cpp) or
/// `reasoning` (Ollama).
fn map_delta(delta: &serde_json::Value) -> Option<Delta> {
    let text = |key: &str| delta.get(key).and_then(|v| v.as_str()).map(str::to_string);
    let mapped = Delta {
        content: text("content"),
        tool_calls: delta.get("tool_calls").and_then(|t| t.as_array()).cloned(),
        reasoning: text("reasoning_content").or_else(|| text("reasoning")),
    };
    (mapped.content.is_some() || mapped.tool_calls.is_some() || mapped.reasoning.is_some())
        .then_some(mapped)
}

#[cfg(test)]
mod tests {
    use super::map_delta;
    use serde_json::json;

    #[test]
    fn reasoning_content_is_forwarded_as_reasoning() {
        let delta = map_delta(&json!({"reasoning_content": "hmm"})).unwrap();
        assert_eq!(delta.reasoning.as_deref(), Some("hmm"));
        assert_eq!(delta.content, None);
        let delta = map_delta(&json!({"content": "", "reasoning": "hmm"})).unwrap();
        assert_eq!(delta.reasoning.as_deref(), Some("hmm"));
    }

    #[test]
    fn content_and_tool_calls_pass_through_and_empty_deltas_are_dropped() {
        let delta = map_delta(&json!({"content": "hi", "tool_calls": [{"index": 0}]})).unwrap();
        assert_eq!(delta.content.as_deref(), Some("hi"));
        assert_eq!(delta.tool_calls, Some(vec![json!({"index": 0})]));
        assert!(map_delta(&json!({"role": "assistant", "content": null})).is_none());
    }
}

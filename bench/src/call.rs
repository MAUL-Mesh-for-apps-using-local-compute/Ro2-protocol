//! One streamed request to an OpenAI-compatible endpoint.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use anyhow::Context;
use serde_json::{json, Value};

/// Longest a whole reply may take.
const TOTAL: Duration = Duration::from_secs(300);

pub struct Endpoint {
    /// Ends in `/v1`.
    pub url: String,
    pub key: String,
    pub model: String,
}

pub struct Answer {
    /// (name, arguments as JSON text)
    pub calls: Vec<(String, String)>,
    pub ttft: Duration,
    pub latency: Duration,
    /// As reported by the server, or else estimated as characters / 4.
    pub prompt_tokens: u64,
    pub output_tokens: u64,
    pub estimated: bool,
}

/// Fails if the first token takes longer than `first_token`.
pub async fn ask(
    http: &reqwest::Client,
    to: &Endpoint,
    messages: &Value,
    tools: &Value,
    first_token: Duration,
) -> anyhow::Result<Answer> {
    let body = json!({
        "model": to.model, "messages": messages, "tools": tools,
        "stream": true, "stream_options": {"include_usage": true},
        "max_tokens": 1024, "temperature": 0,
    });
    // A rate limit is not the model's doing: wait and ask again, timing only
    // the attempt that is accepted.
    let mut waits = 0;
    let (start, mut response) = loop {
        let start = Instant::now();
        let response = tokio::time::timeout(
            first_token,
            http.post(format!("{}/chat/completions", to.url))
                .bearer_auth(&to.key)
                .timeout(TOTAL)
                .json(&body)
                .send(),
        )
        .await
        .context("no first token in time")??;
        if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS && waits < 60 {
            waits += 1;
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        break (start, response.error_for_status()?);
    };

    let mut pending: Vec<u8> = Vec::new();
    let mut calls: BTreeMap<u64, (String, String)> = BTreeMap::new();
    let mut ttft = None;
    let mut usage = None;
    let mut output_chars = 0usize;
    'stream: loop {
        let chunk = match ttft {
            Some(_) => response.chunk().await?,
            None => tokio::time::timeout(
                first_token.saturating_sub(start.elapsed()),
                response.chunk(),
            )
            .await
            .context("no first token in time")??,
        };
        let chunk = chunk.context("the reply ended early")?;
        pending.extend_from_slice(&chunk);
        while let Some(end) = pending.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim_end().strip_prefix("data: ") else {
                continue;
            };
            if data == "[DONE]" {
                break 'stream;
            }
            let event: Value = serde_json::from_str(data)?;
            anyhow::ensure!(event["error"].is_null(), "{}", event["error"]["message"]);
            if event["usage"].is_object() {
                usage = Some(event["usage"].clone());
            }
            let delta = &event["choices"][0]["delta"];
            if delta.as_object().is_none_or(|d| d.is_empty()) {
                continue;
            }
            ttft.get_or_insert_with(|| start.elapsed());
            output_chars += delta["content"].as_str().map_or(0, str::len);
            for fragment in delta["tool_calls"].as_array().into_iter().flatten() {
                let call = calls
                    .entry(fragment["index"].as_u64().unwrap_or(0))
                    .or_default();
                let function = &fragment["function"];
                let name = function["name"].as_str().unwrap_or_default();
                let arguments = function["arguments"].as_str().unwrap_or_default();
                output_chars += name.len() + arguments.len();
                call.0.push_str(name);
                call.1.push_str(arguments);
            }
        }
    }
    let latency = start.elapsed();
    let reported = |key| usage.as_ref().and_then(|u: &Value| u[key].as_u64());
    let (prompt, output) = (reported("prompt_tokens"), reported("completion_tokens"));
    Ok(Answer {
        calls: calls.into_values().collect(),
        ttft: ttft.unwrap_or(latency),
        latency,
        estimated: prompt.is_none() || output.is_none(),
        prompt_tokens: prompt
            .unwrap_or((messages.to_string().len() + tools.to_string().len()) as u64 / 4),
        output_tokens: output.unwrap_or(output_chars as u64 / 4),
    })
}

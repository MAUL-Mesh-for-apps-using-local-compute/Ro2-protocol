//! The hub's local OpenAI-compatible endpoint (`ARCHITECTURE.md` §7): for
//! scripts, editors and MCP clients on the same machine. It listens on
//! loopback only and every request needs the local token.

use std::convert::Infallible;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use maul_hub::{Backend, BackendOutcome, Lane, QuotaLimits, Scheduler};
use maul_proto::common::ErrorCode;
use maul_proto::{Delta, Infer, Privacy, Step, StepKind, V1};
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};
use uuid::Uuid;

use maul_client::rfc3339::unix_now_secs;

use crate::store::{Store, StoreError};

/// Who local requests count as, for quotas.
const LOCAL_CALLER: &str = "local";

#[derive(Clone)]
pub struct Api {
    pub scheduler: Arc<Scheduler<Box<dyn Backend>>>,
    pub model: Arc<str>,
    pub token: Arc<str>,
    pub rate_per_min: u32,
}

/// Writes `<home>/local-endpoint` (the URL, then the token) and returns the
/// token. A token from an earlier start is kept, so tools set up with it keep
/// working; delete the file to get a new one.
pub fn publish(store: &Store, url: &str) -> Result<String, StoreError> {
    let path = store.dir().join("local-endpoint");
    let earlier = std::fs::read_to_string(&path).ok().and_then(|file| {
        let token = file.lines().nth(1)?.to_string();
        let valid = token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit());
        valid.then_some(token)
    });
    let token = earlier.unwrap_or_else(|| {
        // Random bytes, from the same generator as node keys.
        data_encoding::HEXLOWER.encode(&iroh::SecretKey::generate().to_bytes())
    });
    store.write_private(&path, format!("{url}\n{token}\n").as_bytes())?;
    println!("Local API: {url} (token in {})", path.display());
    Ok(token)
}

/// Binds the endpoint on loopback. Port 0 picks a free one.
pub async fn bind(port: u16) -> std::io::Result<tokio::net::TcpListener> {
    tokio::net::TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port))).await
}

pub async fn serve(listener: tokio::net::TcpListener, api: Api) -> std::io::Result<()> {
    let router = Router::new()
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(chat))
        .layer(middleware::from_fn_with_state(api.clone(), require_token))
        .with_state(api);
    axum::serve(listener, router).await
}

/// Compares without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

async fn require_token(State(api): State<Api>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    match given {
        Some(token) if same(token.as_bytes(), api.token.as_bytes()) => next.run(request).await,
        _ => failure(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "missing or wrong token",
        ),
    }
}

fn failure(status: StatusCode, code: &str, message: &str) -> Response {
    let body = json!({"error": {"message": message, "type": code, "code": code}});
    (status, Json(body)).into_response()
}

fn protocol_failure(code: ErrorCode, message: &str) -> Response {
    let status = match code {
        ErrorCode::QuotaExceeded => StatusCode::TOO_MANY_REQUESTS,
        ErrorCode::Overloaded | ErrorCode::ModelUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        ErrorCode::Unauthorized => StatusCode::UNAUTHORIZED,
        ErrorCode::BadRequest | ErrorCode::ContextTooLong => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let name = serde_json::to_value(code).unwrap_or_default();
    failure(status, name.as_str().unwrap_or("internal"), message)
}

async fn models(State(api): State<Api>) -> Json<Value> {
    Json(json!({"object": "list", "data": [{"id": &*api.model, "object": "model"}]}))
}

enum Piece {
    Delta(Delta),
    Finish(BackendOutcome),
}

/// The running request. Dropping it, as happens when the caller
/// disconnects, cancels the backend.
struct Running {
    api: Api,
    id: Uuid,
    pieces: UnboundedReceiver<Piece>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.api.scheduler.cancel(self.id);
    }
}

fn start(api: Api, body: Value) -> Result<Running, maul_proto::Error> {
    let request_id = Uuid::now_v7();
    let kind = if body.get("tools").is_some() {
        StepKind::ToolChoice
    } else {
        StepKind::Other
    };
    let infer = Infer {
        v: V1,
        request_id,
        step: Step {
            kind,
            est_prompt_tokens: u32::try_from(body.to_string().len() / 4).unwrap_or(u32::MAX),
            max_output_tokens: body["max_tokens"]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(1024),
            needs: None,
            data_locality: None,
            privacy: Privacy::DevicesOnly,
            latency_budget_ms: 30_000,
            trace_id: request_id.to_string(),
        },
        model: "auto".to_string(),
        body,
        deadline_ms: None,
    };
    let (tx, pieces) = unbounded_channel();
    let on_delta = {
        let tx = tx.clone();
        move |delta| {
            let _ = tx.send(Piece::Delta(delta));
        }
    };
    let limits = QuotaLimits {
        rate_per_min: Some(api.rate_per_min),
        ..Default::default()
    };
    let id = api.scheduler.submit(
        infer,
        LOCAL_CALLER,
        Lane::Owner,
        true,
        unix_now_secs() * 1000,
        limits,
        on_delta,
        move |outcome| {
            let _ = tx.send(Piece::Finish(outcome));
        },
    )?;
    Ok(Running { api, id, pieces })
}

async fn chat(State(api): State<Api>, Json(body): Json<Value>) -> Response {
    if !body["messages"].is_array() {
        return failure(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "messages must be an array",
        );
    }
    let model = body["model"].as_str().unwrap_or("auto");
    if model != "auto" && model != &*api.model {
        return failure(StatusCode::NOT_FOUND, "forbidden_model", "unknown model");
    }
    let stream = body["stream"].as_bool().unwrap_or(false);
    let model = Arc::clone(&api.model);
    let running = match start(api, body) {
        Ok(running) => running,
        Err(error) => return protocol_failure(error.code, &error.message),
    };
    if stream {
        stream_reply(running, model).into_response()
    } else {
        whole_reply(running, model).await
    }
}

fn openai_delta(delta: Delta) -> Value {
    let mut out = serde_json::Map::new();
    if let Some(content) = delta.content {
        out.insert("content".into(), content.into());
    }
    if let Some(reasoning) = delta.reasoning {
        out.insert("reasoning_content".into(), reasoning.into());
    }
    if let Some(calls) = delta.tool_calls {
        out.insert("tool_calls".into(), calls.into());
    }
    out.into()
}

fn stream_reply(
    running: Running,
    model: Arc<str>,
) -> Sse<impl futures_util::Stream<Item = Result<Event, Infallible>>> {
    let id = format!("chatcmpl-{}", running.id);
    let created = unix_now_secs();
    let events = futures_util::stream::unfold(Some(running), move |state| {
        let id = id.clone();
        let model = Arc::clone(&model);
        async move {
            let mut running = state?;
            let chunk = |delta: Value, finish: Value| {
                Event::default().data(
                    json!({
                        "id": id, "object": "chat.completion.chunk",
                        "created": created, "model": &*model,
                        "choices": [{"index": 0, "delta": delta, "finish_reason": finish}],
                    })
                    .to_string(),
                )
            };
            let (event, next) = match running.pieces.recv().await? {
                Piece::Delta(delta) => (chunk(openai_delta(delta), Value::Null), Some(running)),
                Piece::Finish(BackendOutcome::Done { finish_reason, .. }) => {
                    (chunk(json!({}), finish_reason.into()), None)
                }
                // The status line is already sent, so report it in the stream.
                Piece::Finish(outcome) => {
                    let message = match outcome {
                        BackendOutcome::Error(_, message) => message,
                        _ => "cancelled".to_string(),
                    };
                    let error = json!({"error": {"message": message}});
                    (Event::default().data(error.to_string()), None)
                }
            };
            Some((Ok(event), next))
        }
    });
    let done = futures_util::stream::iter([Ok(Event::default().data("[DONE]"))]);
    Sse::new(futures_util::StreamExt::chain(events, done))
}

async fn whole_reply(mut running: Running, model: Arc<str>) -> Response {
    let mut content = String::new();
    // Streamed tool-call fragments, joined by index.
    let mut calls: std::collections::BTreeMap<u64, (String, String, String)> = Default::default();
    while let Some(piece) = running.pieces.recv().await {
        match piece {
            Piece::Delta(delta) => {
                content.push_str(delta.content.as_deref().unwrap_or_default());
                for fragment in delta.tool_calls.unwrap_or_default() {
                    let call = calls
                        .entry(fragment["index"].as_u64().unwrap_or(0))
                        .or_default();
                    let function = &fragment["function"];
                    call.0.push_str(fragment["id"].as_str().unwrap_or_default());
                    call.1
                        .push_str(function["name"].as_str().unwrap_or_default());
                    call.2
                        .push_str(function["arguments"].as_str().unwrap_or_default());
                }
            }
            Piece::Finish(BackendOutcome::Done {
                completion_tokens,
                finish_reason,
            }) => {
                let mut message = json!({"role": "assistant", "content": content});
                if !calls.is_empty() {
                    message["tool_calls"] = calls
                        .into_values()
                        .map(|(id, name, arguments)| {
                            json!({"id": id, "type": "function",
                                   "function": {"name": name, "arguments": arguments}})
                        })
                        .collect();
                }
                return Json(json!({
                    "id": format!("chatcmpl-{}", running.id),
                    "object": "chat.completion",
                    "created": unix_now_secs(),
                    "model": &*model,
                    "choices": [{"index": 0, "message": message, "finish_reason": finish_reason}],
                    "usage": {"completion_tokens": completion_tokens},
                }))
                .into_response();
            }
            Piece::Finish(BackendOutcome::Error(code, message)) => {
                return protocol_failure(code, &message)
            }
            Piece::Finish(BackendOutcome::Cancelled) => break,
        }
    }
    protocol_failure(ErrorCode::Timeout, "cancelled")
}

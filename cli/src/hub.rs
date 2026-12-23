//! `maul hub start`: the reference hub, per `ARCHITECTURE.md` §7 and
//! `GATES.md`'s G2.2.
//!
//! Scope for this gate: one hub, one owner (itself), and one
//! concurrently-paired device — this CLI's own device-pairing flow
//! (`cmd_pair`) is for joining a hub as one of its owner's *own* devices,
//! the primary real-world use of Rule of Two (`ARCHITECTURE.md` §4).
//! Multiple simultaneously-paired devices, guest passes from a different
//! owner, and the real QR/URL + rate-limited pairing UX are not ruled
//! out by anything here — they're next steps (G2.3) this reference hub
//! doesn't need yet to pass this gate's own accept checks.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use data_encoding::{BASE32_NOPAD, BASE64};
use hmac::{Hmac, Mac};
use maul_hub::{
    Backend, BackendOutcome, Lane, LlamaBackend, LlamaConfig, QuotaLimits, Scheduler,
    SchedulerConfig,
};
use maul_identity::OwnerRoot;
use maul_net::{MessageStream, NetConnection};
use maul_pass::{AuthorizationRequest, Operation, PassFacts, PassKind, Tools};
use maul_proto::common::{ErrorCode, Platform, Sdk};
use maul_proto::{
    Capabilities as ProtoCapabilities, Chunk, Delta, Done, Error as ProtoError, Hello, HelloOk,
    HubInfo, Infer, Message, ModelInfo, PairOk, PairRequest, Presence, PresenceSub, Quota, Usage,
    V1,
};
use sha2::Sha256;
use uuid::Uuid;

use crate::identity::{decode_device_cert, encode_device_cert};
use crate::rfc3339::{format_unix_secs, now_rfc3339, unix_now_secs};
use crate::store::{Identity, Store};
use crate::wire::{bind_endpoint, direct_socket_addr};

type HmacSha256 = Hmac<Sha256>;

/// The one model this reference hub serves. Naming a catalog of real
/// models is G2.4's job; this gate only needs one to exercise the
/// backend adapter and the CLI end to end.
const MODEL_ID: &str = "reference-model";
const ONE_YEAR_SECS: u64 = 365 * 24 * 60 * 60;

/// Published to `$MAUL_HOME/hub-announce.json` at startup for a local
/// `maul pair --announce` to read — this reference CLI's stand-in for
/// scanning a QR code (the real encoding is `PROTOCOL.md` §7 / G2.3).
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Announce {
    pub hub_name: String,
    pub node_id: String,
    pub addr: String,
    pub owner_id: String,
    pub owner_root_public_key_b64: String,
    pub pairing_code: String,
}

/// A trivial backend used when `hub start` isn't given `--model`: echoes
/// the last user message back as a single chunk, so pairing and chat can
/// be smoke-tested without a real model on hand (`maul-hub::LlamaBackend`
/// is the real adapter, G2.1).
struct EchoBackend;

impl Backend for EchoBackend {
    fn run(
        &self,
        request: &Infer,
        emit: &mut dyn FnMut(Delta),
        _cancelled: &AtomicBool,
    ) -> BackendOutcome {
        let text = request
            .body
            .get("messages")
            .and_then(|messages| messages.as_array())
            .and_then(|messages| messages.last())
            .and_then(|message| message.get("content"))
            .and_then(|content| content.as_str())
            .unwrap_or("(no message)");
        emit(Delta {
            content: Some(format!("echo: {text}")),
            tool_calls: None,
            reasoning: None,
        });
        BackendOutcome::Done {
            completion_tokens: 1,
            finish_reason: "stop".to_string(),
        }
    }
}

/// What this hub remembers about the one device it has paired this
/// session — enough to re-derive effective scopes on every `hello`
/// without needing to peek inside the (opaque) Biscuit pass token.
#[derive(Clone)]
struct PairedDevice {
    device_id: String,
    pass_id: String,
    lane: Lane,
    rate_per_min: Option<u32>,
    daily_seconds: Option<u32>,
}

struct PairingState {
    code: String,
    paired: Mutex<Option<PairedDevice>>,
}

struct HubCtx {
    identity: Identity,
    owner: OwnerRoot,
    hub_name: String,
    scheduler: Scheduler<Box<dyn Backend>>,
    pairing: PairingState,
}

pub async fn cmd_hub_start(
    store: &Store,
    hub_name: String,
    model: Option<PathBuf>,
    llama_server: Option<PathBuf>,
) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let owner = OwnerRoot::from_secret_bytes(&identity.owner_secret);

    let endpoint = bind_endpoint(&identity).await?;
    let node_id = endpoint.id().to_string();
    let bound_addr = direct_socket_addr(&endpoint).to_string();

    let backend: Box<dyn Backend> = match model {
        Some(model_path) => {
            let llama = LlamaBackend::new(LlamaConfig {
                binary_path: llama_server.unwrap_or_else(|| PathBuf::from("llama-server")),
                model_path,
                port: 8732,
                startup_timeout: Duration::from_secs(60),
            });
            println!("Starting llama-server...");
            if !llama.start() {
                anyhow::bail!("llama-server did not become healthy in time");
            }
            Box::new(llama)
        }
        None => {
            println!("No --model given; using the echo backend.");
            Box::new(EchoBackend)
        }
    };

    let scheduler = Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency: 1,
        },
        Arc::new(backend),
    );

    let code_bytes: [u8; 16] = rand::random();
    let pairing_code = BASE32_NOPAD.encode(&code_bytes);

    let announce = Announce {
        hub_name: hub_name.clone(),
        node_id: node_id.clone(),
        addr: bound_addr.clone(),
        owner_id: identity.owner_id.clone(),
        owner_root_public_key_b64: BASE64.encode(&owner.public_key()),
        pairing_code: pairing_code.clone(),
    };
    std::fs::create_dir_all(store.dir())?;
    std::fs::write(store.announce_path(), serde_json::to_vec_pretty(&announce)?)?;

    println!("Hub \"{hub_name}\" listening.");
    println!("  node_id: {node_id}");
    println!("  addr:    {bound_addr}");
    println!("  pairing code: {pairing_code}");
    println!("  announce file: {}", store.announce_path().display());

    let ctx = Arc::new(HubCtx {
        identity,
        owner,
        hub_name,
        scheduler,
        pairing: PairingState {
            code: pairing_code,
            paired: Mutex::new(None),
        },
    });

    loop {
        let connection = endpoint.accept().await?;
        let ctx = Arc::clone(&ctx);
        tokio::spawn(async move {
            serve_connection(connection, ctx).await;
        });
    }
}

async fn serve_connection(connection: NetConnection, ctx: Arc<HubCtx>) {
    let connection = Arc::new(connection);
    loop {
        let stream = match connection.accept_stream().await {
            Ok(stream) => stream,
            Err(_) => return,
        };
        let ctx = Arc::clone(&ctx);
        let connection = Arc::clone(&connection);
        tokio::spawn(async move {
            if let Err(error) = handle_stream(stream, &connection, &ctx).await {
                tracing_lite_warn(&error);
            }
        });
    }
}

/// This CLI doesn't pull in `tracing` (G2.2 has no logging requirement of
/// its own); a one-line `eprintln!` is enough to surface a per-stream
/// error without crashing the hub, matching `CLAUDE.md`'s "never panic on
/// network input."
fn tracing_lite_warn(error: &anyhow::Error) {
    eprintln!("[hub] stream error: {error}");
}

async fn handle_stream(
    mut stream: MessageStream,
    connection: &NetConnection,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let remote_id = connection.remote_id().to_string();
    let first = stream.recv().await?;
    match first {
        Message::Hello(hello) => handle_hello(&mut stream, hello, &remote_id, ctx).await,
        Message::PairRequest(pair_request) => {
            handle_pair_request(&mut stream, pair_request, ctx).await
        }
        Message::Infer(infer) => handle_infer(&mut stream, infer, &remote_id, ctx).await,
        Message::PresenceSub(sub) => handle_presence(&mut stream, sub, ctx).await,
        other => {
            send_error(
                &mut stream,
                ErrorCode::BadRequest,
                None,
                &format!("unexpected first frame: {other:?}"),
            )
            .await
        }
    }
}

async fn send_error(
    stream: &mut MessageStream,
    code: ErrorCode,
    request_id: Option<Uuid>,
    message: &str,
) -> anyhow::Result<()> {
    stream
        .send(&Message::Error(ProtoError {
            v: V1,
            code,
            message: message.to_string(),
            request_id,
            retry_after_ms: None,
        }))
        .await?;
    Ok(())
}

async fn handle_hello(
    stream: &mut MessageStream,
    hello: Hello,
    remote_id: &str,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let cert = match decode_device_cert(&hello.device_cert) {
        Ok(cert) => cert,
        Err(_) => {
            return send_error(stream, ErrorCode::BadRequest, None, "malformed device_cert").await
        }
    };
    if cert.verify(&ctx.owner.public_key()).is_err() {
        return send_error(
            stream,
            ErrorCode::Unauthorized,
            None,
            "device cert does not chain to this hub's owner",
        )
        .await;
    }
    if cert.verify_node_id(remote_id).is_err() {
        return send_error(
            stream,
            ErrorCode::Unauthorized,
            None,
            "device cert node id mismatch",
        )
        .await;
    }

    let paired = ctx.pairing.paired.lock().unwrap().clone();
    let Some(paired) = paired.filter(|p| p.device_id == cert.device_id) else {
        return send_error(
            stream,
            ErrorCode::Unauthorized,
            None,
            "device has not paired with this hub",
        )
        .await;
    };

    let pass_bytes = match BASE64.decode(hello.pass.as_bytes()) {
        Ok(bytes) => bytes,
        Err(_) => return send_error(stream, ErrorCode::BadRequest, None, "malformed pass").await,
    };
    let now = now_rfc3339();
    let request = AuthorizationRequest {
        now: &now,
        resource: &ctx.identity.device_id,
        operation: Operation::Infer,
        model: MODEL_ID,
        connecting_id: &cert.device_id,
        connecting_app_id: None,
    };
    if maul_pass::authorize(
        &pass_bytes,
        &ctx.owner.public_key(),
        &request,
        Vec::<String>::new(),
    )
    .is_err()
    {
        return send_error(
            stream,
            ErrorCode::PassExpired,
            None,
            "pass failed authorization",
        )
        .await;
    }

    let hello_ok = Message::HelloOk(HelloOk {
        v: V1,
        version: 1,
        device_cert: encode_device_cert(&ctx.identity.device_cert),
        hub: HubInfo {
            name: ctx.hub_name.clone(),
            platform: ctx.identity.platform,
            hub_version: env!("CARGO_PKG_VERSION").to_string(),
        },
        capabilities: ProtoCapabilities {
            models: vec![ModelInfo {
                id: MODEL_ID.to_string(),
                context: 8_192,
                tools: false,
                json_schema: false,
                vision: false,
                reasoning: false,
            }],
            max_concurrent: 4,
            features: vec!["presence".to_string(), "cancel".to_string()],
        },
        quota: Quota {
            requests_per_min: paired.rate_per_min.unwrap_or(0),
            seconds_left_today: paired.daily_seconds.map(u64::from),
        },
    });
    stream.send(&hello_ok).await?;
    let _ = hello.client.sdk; // acknowledged, not otherwise used by this reference hub
    Ok(())
}

async fn handle_pair_request(
    stream: &mut MessageStream,
    pair_request: PairRequest,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(ctx.pairing.code.as_bytes())
        .expect("HMAC accepts a key of any length");
    mac.update(pair_request.device_cert.as_bytes());
    let expected = mac.finalize().into_bytes();
    let Ok(proof_bytes) = BASE64.decode(pair_request.proof.as_bytes()) else {
        return send_error(stream, ErrorCode::BadRequest, None, "malformed proof").await;
    };
    if proof_bytes.as_slice() != expected.as_slice() {
        return send_error(
            stream,
            ErrorCode::Unauthorized,
            None,
            "pairing proof does not match the announced code",
        )
        .await;
    }

    let Ok(device_cert) = decode_device_cert(&pair_request.device_cert) else {
        return send_error(stream, ErrorCode::BadRequest, None, "malformed device_cert").await;
    };
    if device_cert.owner_id != ctx.identity.owner_id {
        return send_error(
            stream,
            ErrorCode::BadRequest,
            None,
            "device_cert was not self-signed for this hub's owner_id",
        )
        .await;
    }

    // "On approval: ... the master's owner adopts it (owner root signs
    // its cert)" (`PROTOCOL.md` §7 step 3). This reference hub approves
    // automatically — the interactive "Allow <display_name>?" callback is
    // G2.3's job. The apprentice already baked this hub's `owner_id` into
    // the fields its hardware key signed (it read `owner_id` off the
    // pairing announce before self-signing), so adoption only needs a
    // fresh `owner_sig` — see `DeviceCert::owner_adopt`.
    let device_id = device_cert.device_id.clone();
    let display_name = device_cert.display_name.clone();
    let adopted = match device_cert.owner_adopt(&ctx.owner) {
        Ok(cert) => cert,
        Err(error) => {
            return send_error(stream, ErrorCode::BadRequest, None, &error.to_string()).await
        }
    };

    let now = unix_now_secs();
    let pass_id = format!("p_{}", Uuid::now_v7().as_simple());
    let facts = PassFacts {
        pass_id: pass_id.clone(),
        kind: PassKind::Owner,
        issuer: ctx.identity.owner_id.clone(),
        grantee: device_id.clone(),
        resource: ctx.identity.device_id.clone(),
        expires: format_unix_secs(now + ONE_YEAR_SECS),
        model_allow: None,
        rate_per_min: Some(60),
        daily_seconds: None,
        tools: Some(Tools::All),
        app_id: None,
    };
    let pass_bytes = match maul_pass::issue(&facts, &ctx.owner.secret_bytes()) {
        Ok(bytes) => bytes,
        Err(error) => {
            return send_error(stream, ErrorCode::Internal, None, &error.to_string()).await
        }
    };

    *ctx.pairing.paired.lock().unwrap() = Some(PairedDevice {
        device_id: device_id.clone(),
        pass_id,
        lane: Lane::Owner,
        rate_per_min: facts.rate_per_min,
        daily_seconds: facts.daily_seconds,
    });

    let pair_ok = Message::PairOk(PairOk {
        v: V1,
        device_cert: encode_device_cert(&adopted),
        pass: BASE64.encode(&pass_bytes),
        owner_root_public_key: BASE64.encode(&ctx.owner.public_key()),
    });
    stream.send(&pair_ok).await?;
    println!("Paired device {device_id} (\"{display_name}\")");
    Ok(())
}

enum Event {
    Delta(Delta),
    Finish(BackendOutcome),
}

async fn handle_infer(
    stream: &mut MessageStream,
    infer: Infer,
    remote_id: &str,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let request_id = infer.request_id;
    let paired = ctx.pairing.paired.lock().unwrap().clone();
    let Some(paired) = paired else {
        return send_error(
            stream,
            ErrorCode::Unauthorized,
            Some(request_id),
            "no paired device",
        )
        .await;
    };
    let _ = remote_id;

    if infer.model != "auto" && infer.model != MODEL_ID {
        return send_error(
            stream,
            ErrorCode::ForbiddenModel,
            Some(request_id),
            "unknown model",
        )
        .await;
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
    let on_delta = {
        let tx = tx.clone();
        move |delta: Delta| {
            let _ = tx.send(Event::Delta(delta));
        }
    };
    let on_finish = move |outcome: BackendOutcome| {
        let _ = tx.send(Event::Finish(outcome));
    };

    let limits = QuotaLimits {
        rate_per_min: paired.rate_per_min,
        daily_seconds: paired.daily_seconds,
    };
    let submitted = ctx.scheduler.submit(
        infer.clone(),
        &paired.pass_id,
        paired.lane,
        unix_now_secs() * 1000,
        limits,
        on_delta,
        on_finish,
    );
    let submitted = match submitted {
        Ok(id) => id,
        Err(error) => {
            stream.send(&Message::Error(error)).await?;
            return Ok(());
        }
    };

    let started = std::time::Instant::now();
    let mut index = 0u32;
    let mut completion_tokens = 0u64;
    loop {
        tokio::select! {
            event = rx.recv() => {
                match event {
                    Some(Event::Delta(delta)) => {
                        completion_tokens += 1;
                        stream.send(&Message::Chunk(Chunk { v: V1, request_id, delta, index: Some(index) })).await?;
                        index += 1;
                    }
                    Some(Event::Finish(outcome)) => {
                        match outcome {
                            BackendOutcome::Done { completion_tokens: backend_tokens, finish_reason } => {
                                stream.send(&Message::Done(Done {
                                    v: V1,
                                    request_id,
                                    model: MODEL_ID.to_string(),
                                    usage: Usage {
                                        prompt_tokens: u64::from(infer.step.est_prompt_tokens),
                                        completion_tokens: backend_tokens.max(completion_tokens),
                                    },
                                    ttft_ms: started.elapsed().as_millis() as u64,
                                    latency_ms: started.elapsed().as_millis() as u64,
                                    finish_reason,
                                    cached_tokens: None,
                                })).await?;
                            }
                            BackendOutcome::Error(code, message) => {
                                send_error(stream, code, Some(request_id), &message).await?;
                            }
                            BackendOutcome::Cancelled => {
                                send_error(stream, ErrorCode::Timeout, Some(request_id), "cancelled").await?;
                            }
                        }
                        return Ok(());
                    }
                    None => return Ok(()),
                }
            }
            frame = stream.recv() => {
                match frame {
                    Ok(Message::Cancel(cancel)) if cancel.request_id == submitted => {
                        ctx.scheduler.cancel(submitted);
                    }
                    Ok(_) | Err(_) => {}
                }
            }
        }
    }
}

async fn handle_presence(
    stream: &mut MessageStream,
    sub: PresenceSub,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let interval = Duration::from_millis(u64::from(sub.interval_ms.unwrap_or(5_000).max(1_000)));
    let _ = &ctx.hub_name;
    loop {
        let presence = Message::Presence(Presence {
            v: V1,
            models_loaded: vec![MODEL_ID.to_string()],
            free_memory_mb: 0,
            queue_depth: 0,
            on_power: true,
            thermal: maul_proto::Thermal::Nominal,
            p50_latency_ms: None,
            network: Some(maul_proto::NetworkPath::Lan),
        });
        if stream.send(&presence).await.is_err() {
            return Ok(());
        }
        tokio::time::sleep(interval).await;
    }
}

#[allow(dead_code)]
fn unused_platform_marker() -> Platform {
    Platform::Macos
}

#[allow(dead_code)]
fn unused_sdk_marker() -> Sdk {
    Sdk::Rust
}

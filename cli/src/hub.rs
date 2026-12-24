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

use data_encoding::BASE64;
use maul_hub::{
    Backend, BackendOutcome, EngineBackend, Lane, LlamaBackend, LlamaConfig, PairingAttempt,
    PairingError, PairingHost, QuotaLimits, Scheduler, SchedulerConfig,
};
use maul_identity::{DeviceCert, OwnerRoot};
use maul_net::{MessageStream, NetConnection};
use maul_pass::{AuthorizationRequest, Operation, PassFacts, PassKind, Tools};
use maul_proto::common::ErrorCode;
use maul_proto::{
    Capabilities as ProtoCapabilities, Chunk, Delta, Done, Error as ProtoError, Hello, HelloOk,
    HubInfo, Infer, Message, ModelInfo, PairOk, PairRequest, PairingLink, Presence, PresenceSub,
    Quota, Usage, V1,
};
use qrcode::{render::unicode, QrCode};
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::guests::{self, GuestTerms};
use crate::paired::{self, Paired};
use crate::store::{Identity, Store};
use crate::wire::advertised_addrs;
use maul_client::remote::{bind_endpoint, decode_device_cert, encode_device_cert};
use maul_client::rfc3339::{format_unix_secs, now_rfc3339, unix_now_secs};

/// The one model this reference hub serves. Naming a catalog of real
/// models is G2.4's job; this gate only needs one to exercise the
/// backend adapter and the CLI end to end.
const ECHO_MODEL_ID: &str = "reference-model";

/// Which model to serve, and how much of this machine it may use.
pub struct ModelOptions {
    /// A GGUF file; without one or an engine the hub echoes.
    pub path: Option<PathBuf>,
    /// An OpenAI-compatible server already running on this machine, used
    /// instead of `path`. Its key, if any, is in `MAUL_ENGINE_KEY`.
    pub engine_url: Option<String>,
    /// Which of the engine's models to serve.
    pub engine_model: Option<String>,
    pub llama_server: Option<PathBuf>,
    /// Context each request is guaranteed, in tokens. By default 8192, or
    /// 4096 with an engine: what Ollama gives on a machine with little memory.
    pub context_tokens: Option<u32>,
    /// Requests generated at once.
    pub parallel: u32,
}

/// The name apps see: the model file's name without its extension.
fn model_id(path: &std::path::Path) -> String {
    let name: String = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c))
        .take(128)
        .collect();
    if name.is_empty() {
        "local-model".to_string()
    } else {
        name
    }
}
const ONE_YEAR_SECS: u64 = 365 * 24 * 60 * 60;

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

/// Limits on every owner pass this hub issues.
const RATE_PER_MIN: u32 = 60;

/// What one connection has proved with `hello`. Requests on a connection
/// without one are refused.
#[derive(Clone)]
struct Session {
    device_id: String,
    pass: Vec<u8>,
}

type SessionSlot = Mutex<Option<Session>>;

/// Decides whether a device that proved it holds the pairing code may pair.
/// Called on a blocking thread, one request at a time. The terms are those of
/// the invite the device used, if it is a guest.
pub type Approver = Arc<dyn Fn(&DeviceCert, Option<&GuestTerms>) -> bool + Send + Sync>;

/// Asks on the terminal; `yes` approves without asking.
pub fn terminal_approver(yes: bool) -> Approver {
    Arc::new(move |cert, guest| yes || ask(cert, guest))
}

struct HubCtx {
    identity: Identity,
    /// For the record of paired devices.
    store: Store,
    owner: OwnerRoot,
    hub_name: String,
    model_id: String,
    context_tokens: u32,
    scheduler: Arc<Scheduler<Box<dyn Backend>>>,
    pairing: PairingHost,
    approve: Approver,
    /// One approval question on the terminal at a time.
    prompt: tokio::sync::Mutex<()>,
    /// Guests wait here in order. Few run at once, so the owner is never
    /// behind a queue of them.
    guest_turns: Arc<Semaphore>,
    /// One writer of the usage file at a time.
    usage_file: Mutex<()>,
}

impl HubCtx {
    fn save_usage(&self) {
        let _one_at_a_time = self.usage_file.lock();
        if let Err(error) = guests::save_usage(&self.store, &self.scheduler.usage()) {
            eprintln!("[hub] could not save usage: {error}");
        }
    }
}

/// How long a guest's request waits for its turn.
const GUEST_WAIT: Duration = Duration::from_secs(120);
/// How soon a revoked or expired device stops receiving a reply in progress.
const RECHECK: Duration = Duration::from_secs(1);

/// How devices away from this network can reach the hub.
pub struct Reach {
    pub relay: Option<String>,
    pub relay_only: bool,
    /// Announce the hub on the local network.
    pub advertise: bool,
}

pub async fn cmd_hub_start(
    store: &Store,
    hub_name: String,
    model: ModelOptions,
    approve: Approver,
    http_port: Option<u16>,
    reach: Reach,
) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let owner = OwnerRoot::from_secret_bytes(&identity.owner_secret);

    let endpoint = bind_endpoint(&identity, reach.relay.as_deref(), reach.relay_only).await?;
    if reach.relay.is_some() {
        // Wait until the relay knows us, or a link naming it is no use.
        tokio::time::timeout(Duration::from_secs(20), endpoint.online())
            .await
            .map_err(|_| anyhow::anyhow!("could not connect to the relay"))?;
    }
    let node_id = endpoint.id().to_string();
    let addrs: Vec<String> = if reach.relay_only {
        Vec::new()
    } else {
        advertised_addrs(&endpoint)
            .iter()
            .map(ToString::to_string)
            .collect()
    };

    // Held until the hub stops. Failing to announce is not fatal: pairing
    // links still work.
    let _advertisement = if reach.advertise && !reach.relay_only {
        crate::discovery::advertise(&node_id, &hub_name, &advertised_addrs(&endpoint))
            .unwrap_or_else(|error| {
                eprintln!("[hub] not announced on the local network: {error}");
                None
            })
    } else {
        None
    };

    let context_tokens = model
        .context_tokens
        .unwrap_or(if model.engine_url.is_some() {
            4096
        } else {
            8192
        });
    let mut model_id = model
        .path
        .as_deref()
        .map_or_else(|| ECHO_MODEL_ID.to_string(), model_id);
    let backend: Box<dyn Backend> = match (model.engine_url, model.path) {
        (Some(_), Some(_)) => anyhow::bail!("choose a model file or an engine, not both"),
        (Some(url), None) => {
            let key = std::env::var("MAUL_ENGINE_KEY").ok();
            let engine = tokio::task::block_in_place(|| {
                EngineBackend::connect(&url, model.engine_model.as_deref(), key)
            })?;
            model_id = engine.display_name().to_string();
            println!("Serving {model_id} from {url}.");
            Box::new(engine)
        }
        (None, Some(model_path)) => {
            // The backend uses a blocking HTTP client and waits for the
            // model to load, neither of which belongs on an async worker.
            let llama = tokio::task::block_in_place(|| {
                let llama = LlamaBackend::new(LlamaConfig {
                    binary_path: model
                        .llama_server
                        .unwrap_or_else(|| PathBuf::from("llama-server")),
                    model_path,
                    port: 0,
                    context_tokens,
                    parallel: model.parallel.max(1),
                    // Large models take minutes to load from a slow disk.
                    startup_timeout: Duration::from_secs(300),
                });
                println!("Starting llama-server...");
                if !llama.start() {
                    anyhow::bail!(
                        "llama-server did not start. Run it by hand with the same model to see why \
                         (a missing file, too little memory, or an old llama.cpp)."
                    );
                }
                Ok(llama)
            })?;
            Box::new(llama)
        }
        (None, None) => {
            println!("No --model given; using the echo backend.");
            Box::new(EchoBackend)
        }
    };

    let guest_concurrency = model.parallel.saturating_sub(1).clamp(1, 3);
    let scheduler = Arc::new(Scheduler::new(
        SchedulerConfig {
            total_concurrency: 4,
            guest_concurrency,
        },
        Arc::new(backend),
    ));
    scheduler.restore_usage(guests::load_usage(store)?);

    let pairing = PairingHost::default();
    let link = PairingLink {
        node_id: node_id.clone(),
        code: pairing.new_code(unix_now_secs() * 1000),
        hub_name: hub_name.clone(),
        owner_id: identity.owner_id.clone(),
        addrs: addrs.clone(),
        relay: reach.relay.clone(),
    }
    .to_string();
    store.write_private(&store.pairing_link_path(), link.as_bytes())?;

    println!("Hub \"{hub_name}\" listening.");
    println!("  node_id: {node_id}");
    println!("  addr:    {}", addrs.join(", "));
    if let Some(relay) = &reach.relay {
        println!("  relay:   {relay}");
    }
    let qr = QrCode::new(link.as_bytes())?;
    println!("{}", qr.render::<unicode::Dense1x2>().build());
    println!("Pair within 5 minutes (single use; restart for a new code):");
    println!("  maul pair '{link}'");

    if let Some(port) = http_port {
        let listener = crate::http::bind(port).await?;
        let url = format!("http://{}/v1", listener.local_addr()?);
        let token = crate::http::publish(store, &url)?;
        let api = crate::http::Api {
            scheduler: Arc::clone(&scheduler),
            model: model_id.as_str().into(),
            token: token.into(),
            rate_per_min: RATE_PER_MIN,
        };
        tokio::spawn(async move {
            if let Err(error) = crate::http::serve(listener, api).await {
                eprintln!("[hub] local API stopped: {error}");
            }
        });
    }

    let ctx = Arc::new(HubCtx {
        identity,
        store: Store::open(Some(store.dir().to_path_buf())),
        owner,
        hub_name,
        model_id,
        context_tokens,
        scheduler,
        pairing,
        approve,
        prompt: Default::default(),
        guest_turns: Arc::new(Semaphore::new(guest_concurrency as usize)),
        usage_file: Default::default(),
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
    let session = Arc::new(SessionSlot::default());
    loop {
        let stream = match connection.accept_stream().await {
            Ok(stream) => stream,
            Err(_) => return,
        };
        let ctx = Arc::clone(&ctx);
        let connection = Arc::clone(&connection);
        let session = Arc::clone(&session);
        tokio::spawn(async move {
            if let Err(error) = handle_stream(stream, &connection, &session, &ctx).await {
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
    session: &SessionSlot,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let remote_id = connection.remote_id().to_string();
    let first = stream.recv().await?;
    match first {
        Message::Hello(hello) => handle_hello(&mut stream, hello, &remote_id, session, ctx).await,
        Message::PairRequest(pair_request) => {
            handle_pair_request(&mut stream, pair_request, &remote_id, ctx).await
        }
        Message::Infer(infer) => handle_infer(&mut stream, infer, session, ctx).await,
        Message::PresenceSub(sub) => handle_presence(&mut stream, sub, session, ctx).await,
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

/// The record of the session's pass, if it is valid now.
fn authorize(session: &Session, ctx: &HubCtx) -> Option<Paired> {
    let now = now_rfc3339();
    let request = AuthorizationRequest {
        now: &now,
        resource: &ctx.identity.device_id,
        operation: Operation::Infer,
        model: &ctx.model_id,
        connecting_id: &session.device_id,
        connecting_app_id: None,
    };
    // If the record cannot be read, nobody gets in.
    let devices = paired::load(&ctx.store).ok()?;
    let revoked = devices.iter().filter(|d| d.revoked).map(|d| &d.pass_id);
    let pass_id =
        maul_pass::authorize(&session.pass, &ctx.owner.public_key(), &request, revoked).ok()?;
    // Nor does a pass without a record: its limits would be unknown.
    devices.into_iter().find(|d| d.pass_id == pass_id)
}

fn limits(device: &Paired) -> QuotaLimits {
    match &device.guest {
        Some(terms) => terms.limits(RATE_PER_MIN),
        None => QuotaLimits {
            rate_per_min: Some(RATE_PER_MIN),
            ..Default::default()
        },
    }
}

async fn handle_hello(
    stream: &mut MessageStream,
    hello: Hello,
    remote_id: &str,
    slot: &SessionSlot,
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

    let pass_bytes = match BASE64.decode(hello.pass.as_bytes()) {
        Ok(bytes) => bytes,
        Err(_) => return send_error(stream, ErrorCode::BadRequest, None, "malformed pass").await,
    };
    let session = Session {
        device_id: cert.device_id.clone(),
        pass: pass_bytes,
    };
    let Some(device) = authorize(&session, ctx) else {
        return send_error(
            stream,
            ErrorCode::PassExpired,
            None,
            "pass failed authorization",
        )
        .await;
    };
    let seconds_left_today = limits(&device).daily_seconds.map(|limit| {
        let used = ctx.scheduler.usage().get(&device.pass_id).copied();
        let used = used.unwrap_or_default().at(unix_now_secs() * 1000).seconds;
        u64::from(limit.saturating_sub(used as u32))
    });
    *slot.lock().unwrap() = Some(session);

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
                id: ctx.model_id.clone(),
                context: ctx.context_tokens,
                tools: false,
                json_schema: false,
                vision: false,
                reasoning: false,
            }],
            max_concurrent: 4,
            features: vec!["presence".to_string(), "cancel".to_string()],
        },
        quota: Quota {
            requests_per_min: RATE_PER_MIN,
            seconds_left_today,
        },
    });
    stream.send(&hello_ok).await?;
    Ok(())
}

/// Strips characters that could rewrite the terminal line: the name comes
/// from the network.
pub fn printable(name: &str) -> String {
    name.chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(64)
        .collect()
}

/// "Allow <display_name>?" on the terminal. Anything but yes is no,
/// including a closed stdin.
fn ask(cert: &DeviceCert, guest: Option<&GuestTerms>) -> bool {
    let access = match guest {
        Some(terms) if terms.tools => format!("as your guest {}, with tools", terms.name),
        Some(terms) => format!("as your guest {}", terms.name),
        None => "with full access".to_string(),
    };
    println!(
        "Allow \"{}\" ({}) {access}? [y/N] ",
        printable(&cert.display_name),
        printable(&cert.device_id)
    );
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).is_ok()
        && matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

async fn handle_pair_request(
    stream: &mut MessageStream,
    pair_request: PairRequest,
    remote_id: &str,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let decided = {
        let _one_at_a_time = ctx.prompt.lock().await;
        let ctx = Arc::clone(ctx);
        let remote_id = remote_id.to_string();
        tokio::task::spawn_blocking(move || {
            let attempt = PairingAttempt {
                device_cert: &pair_request.device_cert,
                proof: &pair_request.proof,
                remote_node_id: &remote_id,
                owner_id: &ctx.identity.owner_id,
            };
            let now_ms = unix_now_secs() * 1000;
            let invites = guests::invites(&ctx.store)?;
            for (_, invite) in &invites {
                ctx.pairing
                    .offer_code(&invite.code, invite.expires_at_ms, now_ms);
            }
            let mut terms = None;
            let decided = ctx.pairing.decide(&attempt, now_ms, |cert, code| {
                let used = invites.iter().find(|(_, invite)| invite.code == code);
                terms = used.and_then(|(_, invite)| invite.terms.clone());
                (ctx.approve)(cert, terms.as_ref())
            });
            for (path, invite) in &invites {
                if !ctx.pairing.is_outstanding(&invite.code, now_ms) {
                    std::fs::remove_file(path)?;
                }
            }
            anyhow::Ok(decided.map(|cert| (cert, terms)))
        })
        .await??
    };
    let (device_cert, guest) = match decided {
        Ok(decided) => decided,
        Err(error) => {
            let (code, retry_after_ms) = match error {
                PairingError::RateLimited { retry_after_ms } => {
                    (ErrorCode::QuotaExceeded, Some(retry_after_ms))
                }
                PairingError::BadCert(_) => (ErrorCode::BadRequest, None),
                _ => (ErrorCode::Unauthorized, None),
            };
            stream
                .send(&Message::Error(ProtoError {
                    v: V1,
                    code,
                    message: error.to_string(),
                    request_id: None,
                    retry_after_ms,
                }))
                .await?;
            return Ok(());
        }
    };

    let device_id = device_cert.device_id.clone();
    // For a guest, the name the owner gave them.
    let display_name = guest.as_ref().map_or_else(
        || printable(&device_cert.display_name),
        |terms| terms.name.clone(),
    );
    let adopted = match device_cert.owner_adopt(&ctx.owner) {
        Ok(cert) => cert,
        Err(error) => {
            return send_error(stream, ErrorCode::BadRequest, None, &error.to_string()).await
        }
    };

    let now = unix_now_secs();
    let pass_id = format!("p_{}", Uuid::now_v7().as_simple());
    // Recorded before the pass is sent, so every pass in use can be revoked.
    paired::update(&ctx.store, |devices| {
        devices.push(Paired {
            device_id: device_id.clone(),
            name: display_name.clone(),
            pass_id: pass_id.clone(),
            revoked: false,
            guest: guest.clone(),
        });
    })?;
    let facts = PassFacts {
        pass_id,
        kind: match guest {
            Some(_) => PassKind::Guest,
            None => PassKind::Owner,
        },
        issuer: ctx.identity.owner_id.clone(),
        grantee: device_id.clone(),
        resource: ctx.identity.device_id.clone(),
        expires: format_unix_secs(
            guest
                .as_ref()
                .map_or(now + ONE_YEAR_SECS, |terms| terms.expires_at),
        ),
        model_allow: None,
        rate_per_min: Some(RATE_PER_MIN),
        daily_requests: guest.as_ref().and_then(|terms| terms.daily_requests),
        daily_seconds: guest.as_ref().and_then(|terms| terms.daily_seconds),
        tools: Some(match guest {
            Some(terms) if !terms.tools => Tools::None,
            _ => Tools::All,
        }),
        app_id: None,
    };
    let pass_bytes = match maul_pass::issue(&facts, &ctx.owner.secret_bytes()) {
        Ok(bytes) => bytes,
        Err(error) => {
            return send_error(stream, ErrorCode::Internal, None, &error.to_string()).await
        }
    };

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
    slot: &SessionSlot,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let request_id = infer.request_id;
    let session = slot.lock().unwrap().clone();
    let authorized = session.and_then(|session| Some((authorize(&session, ctx)?, session)));
    let Some((device, session)) = authorized else {
        return send_error(
            stream,
            ErrorCode::Unauthorized,
            Some(request_id),
            "send hello with a valid pass first",
        )
        .await;
    };

    if infer.model != "auto" && infer.model != ctx.model_id {
        return send_error(
            stream,
            ErrorCode::ForbiddenModel,
            Some(request_id),
            "unknown model",
        )
        .await;
    }

    let turn = if device.guest.is_some() {
        let turns = Arc::clone(&ctx.guest_turns);
        tokio::select! {
            turn = tokio::time::timeout(GUEST_WAIT, turns.acquire_owned()) => match turn {
                Ok(turn) => Some(turn?),
                Err(_) => {
                    let busy = "the hub is busy with other guests";
                    return send_error(stream, ErrorCode::Overloaded, Some(request_id), busy).await;
                }
            },
            // A cancel, or the guest has gone.
            _ = stream.recv() => return Ok(()),
        }
    } else {
        None
    };

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
    let on_delta = {
        let tx = tx.clone();
        move |delta: Delta| {
            let _ = tx.send(Event::Delta(delta));
        }
    };
    let on_finish = {
        let ctx = Arc::clone(ctx);
        move |outcome: BackendOutcome| {
            drop(turn);
            ctx.save_usage();
            let _ = tx.send(Event::Finish(outcome));
        }
    };

    let submitted = ctx.scheduler.submit(
        infer.clone(),
        &device.pass_id,
        if device.guest.is_some() {
            Lane::Guest
        } else {
            Lane::Owner
        },
        device.guest.as_ref().is_none_or(|terms| terms.tools),
        unix_now_secs() * 1000,
        limits(&device),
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
    let mut peer_open = true;
    let mut recheck = tokio::time::interval(RECHECK);
    loop {
        tokio::select! {
            _ = recheck.tick() => {
                if authorize(&session, ctx).is_none() {
                    ctx.scheduler.cancel(submitted);
                    let ended = "access to this hub has ended";
                    return send_error(stream, ErrorCode::PassRevoked, Some(request_id), ended).await;
                }
            }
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
                                    model: ctx.model_id.clone(),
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
            frame = stream.recv(), if peer_open => {
                match frame {
                    Ok(Message::Cancel(cancel)) if cancel.request_id == submitted => {
                        ctx.scheduler.cancel(submitted);
                    }
                    Ok(_) => {}
                    Err(_) => {
                        peer_open = false;
                        ctx.scheduler.cancel(submitted);
                    }
                }
            }
        }
    }
}

async fn handle_presence(
    stream: &mut MessageStream,
    sub: PresenceSub,
    slot: &SessionSlot,
    ctx: &Arc<HubCtx>,
) -> anyhow::Result<()> {
    let session = slot.lock().unwrap().clone();
    let Some(session) = session.filter(|session| authorize(session, ctx).is_some()) else {
        return send_error(
            stream,
            ErrorCode::Unauthorized,
            None,
            "send hello with a valid pass first",
        )
        .await;
    };
    let interval = Duration::from_millis(u64::from(sub.interval_ms.unwrap_or(5_000).max(1_000)));
    loop {
        let presence = Message::Presence(Presence {
            v: V1,
            models_loaded: vec![ctx.model_id.clone()],
            free_memory_mb: 0,
            queue_depth: ctx.scheduler.running(),
            on_power: true,
            thermal: maul_proto::Thermal::Nominal,
            p50_latency_ms: None,
            network: Some(maul_proto::NetworkPath::Lan),
        });
        if authorize(&session, ctx).is_none() || stream.send(&presence).await.is_err() {
            return Ok(());
        }
        tokio::time::sleep(interval).await;
    }
}

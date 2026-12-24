//! The daemon's web page: the pairing link, a pending request to allow or
//! deny, and paired devices to revoke. Loopback only. Pages need the token in
//! the URL and actions need it in the form, so another site cannot post them.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use axum::extract::{Form, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use maul::guests;
use maul::hub::{printable, Approver};
use maul::paired;
use maul::store::Store;
use serde::Deserialize;

/// How long a request waits for an answer before it is refused.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(120);

/// The request waiting for an answer, if any.
#[derive(Default)]
struct Pending {
    request: Mutex<Option<Request>>,
    answered: Condvar,
}

struct Request {
    device_id: String,
    name: String,
    /// The owner's name for the guest, if it is one.
    guest: Option<String>,
    allow: Option<bool>,
}

#[derive(Clone)]
struct Web {
    pending: Arc<Pending>,
    store: Arc<Store>,
    token: Arc<str>,
}

/// Serves the page and returns the approver that asks through it.
pub async fn start(store: &Store, port: u16) -> anyhow::Result<Approver> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let token = data_encoding::HEXLOWER.encode(&iroh::SecretKey::generate().to_bytes());
    let url = format!("http://{}/?token={token}", listener.local_addr()?);
    let path = store.dir().join("web-url");
    store.write_private(&path, format!("{url}\n").as_bytes())?;
    println!("Web page: the address is in {}", path.display());

    let pending = Arc::new(Pending::default());
    let web = Web {
        pending: Arc::clone(&pending),
        store: Arc::new(Store::open(Some(store.dir().to_path_buf()))),
        token: token.into(),
    };
    let router = Router::new()
        .route("/", get(page))
        .route("/answer", post(answer))
        .route("/revoke", post(revoke))
        .with_state(web);
    tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, router).await {
            eprintln!("[hubd] web page stopped: {error}");
        }
    });

    Ok(Arc::new(move |cert, guest| {
        let mut request = pending.request.lock().unwrap();
        *request = Some(Request {
            device_id: cert.device_id.clone(),
            name: printable(&cert.display_name),
            guest: guest.map(|terms| terms.name.clone()),
            allow: None,
        });
        let (mut request, _) = pending
            .answered
            .wait_timeout_while(request, ANSWER_TIMEOUT, |r| {
                r.as_ref().is_some_and(|r| r.allow.is_none())
            })
            .unwrap();
        request.take().and_then(|r| r.allow).unwrap_or(false)
    }))
}

/// Names and links come from the network.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

#[derive(Deserialize)]
struct Fields {
    #[serde(default)]
    token: String,
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    allow: bool,
}

fn refused() -> Response {
    (StatusCode::UNAUTHORIZED, "missing or wrong token").into_response()
}

fn back(web: &Web) -> Response {
    Redirect::to(&format!("/?token={}", web.token)).into_response()
}

async fn page(State(web): State<Web>, Query(fields): Query<Fields>) -> Response {
    if !same(&fields.token, &web.token) {
        return refused();
    }
    let token = &web.token;
    let form = |action: &str, device_id: &str, allow: bool, label: &str| {
        format!(
            "<form method=post action=/{action}><input type=hidden name=token value={token}>\
             <input type=hidden name=device_id value=\"{}\">\
             <input type=hidden name=allow value={allow}><button>{label}</button></form>",
            escape(device_id)
        )
    };
    let mut body =
        String::from("<!doctype html><meta charset=utf-8><title>Rule of Two hub</title>");
    if let Some(request) = web.pending.request.lock().unwrap().as_ref() {
        body += &format!(
            "<h2>Allow \"{}\" ({}) {}?</h2>{}{}",
            escape(&request.name),
            escape(&request.device_id),
            match &request.guest {
                Some(name) => format!("as your guest {}", escape(name)),
                None => "with full access".to_string(),
            },
            form("answer", &request.device_id, true, "Allow"),
            form("answer", &request.device_id, false, "Deny"),
        );
    }
    let link = std::fs::read_to_string(web.store.pairing_link_path()).unwrap_or_default();
    body += &format!(
        "<h2>Pairing link</h2><p><code>{}</code></p><p>Valid for 5 minutes, once. \
         Restart the service for a new one. Reload this page to see requests.</p><h2>Devices</h2>",
        escape(&link)
    );
    let usage = guests::load_usage(&web.store).unwrap_or_default();
    for device in paired::load(&web.store).unwrap_or_default() {
        body += &format!(
            "<p>{} ({})<br>{}</p>",
            escape(&device.name),
            escape(&device.device_id),
            escape(&guests::describe(&device, usage.get(&device.pass_id)))
        );
        if !device.revoked {
            body += &form("revoke", &device.device_id, false, "Revoke");
        }
    }
    let headers = [
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
    ];
    (headers, Html(body)).into_response()
}

async fn answer(State(web): State<Web>, Form(fields): Form<Fields>) -> Response {
    if !same(&fields.token, &web.token) {
        return refused();
    }
    // The device ID ties the answer to the request that was on screen.
    if let Some(request) = web.pending.request.lock().unwrap().as_mut() {
        if request.device_id == fields.device_id {
            request.allow = Some(fields.allow);
            web.pending.answered.notify_all();
        }
    }
    back(&web)
}

async fn revoke(State(web): State<Web>, Form(fields): Form<Fields>) -> Response {
    if !same(&fields.token, &web.token) {
        return refused();
    }
    match paired::cmd_revoke(&web.store, &fields.device_id) {
        Ok(()) => back(&web),
        Err(error) => (StatusCode::NOT_FOUND, error.to_string()).into_response(),
    }
}

//! `maul-hubd`: the reference hub as a background service. It runs the same
//! hub code as `maul hub start`; approval and revocation move to a web page
//! on loopback.
//!
//! ```text
//! maul-hubd /etc/maul/hubd.json
//! maul-hubd --service C:\ProgramData\maul\hubd.json   (Windows service manager only)
//! ```

#[cfg(windows)]
mod service;
mod web;

use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;

use maul::hub::{cmd_hub_start, ModelOptions, Reach};
use maul::store::Store;
use maul_proto::Platform;
use serde::Deserialize;

/// The configuration file. Every field is optional.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    /// Where keys and state are kept (default `~/.maul`).
    home: Option<PathBuf>,
    name: Option<String>,
    /// A GGUF model; without one the hub echoes.
    model: Option<PathBuf>,
    llama_server: Option<PathBuf>,
    /// An OpenAI-compatible server on this machine, instead of `model`.
    engine_url: Option<String>,
    engine_model: Option<String>,
    /// Tokens of context per request (default 8192, or 4096 with an engine).
    context: Option<u32>,
    /// Requests generated at once (default 1).
    parallel: Option<u32>,
    relay: Option<String>,
    /// Announce the hub on the local network (default true).
    advertise: Option<bool>,
    /// The local OpenAI-compatible API, off unless set.
    http_port: Option<u16>,
    /// Stop when standard input closes, so the hub ends with the program that
    /// started it.
    exit_with_stdin: bool,
    /// The web page's port; 0 picks one.
    web_port: u16,
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--service")) {
        #[cfg(windows)]
        return service::run(args.next().map(PathBuf::from));
        #[cfg(not(windows))]
        anyhow::bail!("--service is for the Windows service manager");
    }
    serve(
        load_config(first.map(PathBuf::from))?,
        std::future::pending(),
    )
}

fn load_config(path: Option<PathBuf>) -> anyhow::Result<Config> {
    Ok(match path {
        Some(path) => serde_json::from_slice(&std::fs::read(path)?)?,
        None => Config::default(),
    })
}

/// Runs the hub until it fails or `stop` completes.
fn serve(config: Config, stop: impl Future<Output = ()>) -> anyhow::Result<()> {
    let store = Store::open(config.home);
    let name = config.name.unwrap_or_else(|| "My Hub".to_string());
    let platform = if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    };
    maul::identity::cmd_init(&store, name.clone(), platform)?;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    // A link from an earlier run would look like a hub that is ready.
    match std::fs::remove_file(store.pairing_link_path()) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    let (stdin_closed, stdin_open) = tokio::sync::oneshot::channel::<()>();
    if config.exit_with_stdin {
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            drop(stdin_closed);
        });
    } else {
        std::mem::forget(stdin_closed);
    }
    let hub = async {
        let approve = web::start(&store, config.web_port).await?;
        let reach = Reach {
            relay: config.relay,
            relay_only: false,
            advertise: config.advertise.unwrap_or(true),
        };
        cmd_hub_start(
            &store,
            name,
            ModelOptions {
                path: config.model,
                engine_url: config.engine_url,
                engine_model: config.engine_model,
                llama_server: config.llama_server,
                context_tokens: config.context,
                parallel: config.parallel.unwrap_or(1),
            },
            approve,
            config.http_port,
            reach,
        )
        .await
    };
    let result = runtime.block_on(async {
        tokio::select! {
            result = hub => result,
            () = stop => Ok(()),
            _ = stdin_open => Ok(()),
        }
    });
    // Dropping the hub's tasks also stops llama-server.
    runtime.shutdown_timeout(Duration::from_secs(10));
    result
}

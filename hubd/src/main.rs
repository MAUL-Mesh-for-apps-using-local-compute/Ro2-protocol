//! `maul-hubd`: the reference hub as a background service. It runs the same
//! hub code as `maul hub start`; approval and revocation move to a web page
//! on loopback.
//!
//! ```text
//! maul-hubd /etc/maul/hubd.json
//! ```

mod web;

use std::path::PathBuf;

use maul::hub::{cmd_hub_start, Reach};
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
    relay: Option<String>,
    /// The local OpenAI-compatible API, off unless set.
    http_port: Option<u16>,
    /// The web page's port; 0 picks one.
    web_port: u16,
}

fn main() -> anyhow::Result<()> {
    let config: Config = match std::env::args_os().nth(1) {
        Some(path) => serde_json::from_slice(&std::fs::read(&path)?)?,
        None => Config::default(),
    };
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
    runtime.block_on(async {
        let approve = web::start(&store, config.web_port).await?;
        let reach = Reach {
            relay: config.relay,
            relay_only: false,
        };
        cmd_hub_start(
            &store,
            name,
            config.model,
            config.llama_server,
            approve,
            config.http_port,
            reach,
        )
        .await
    })
}

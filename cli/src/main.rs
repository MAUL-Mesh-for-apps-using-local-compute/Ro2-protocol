//! `maul`: the Rule of Two reference CLI — pair, inspect, chat,
//! route-explain, conformance, per `GATES.md`'s G2.2.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use maul_proto::Platform;

use maul::discovery;
use maul::store::Store;
use maul::{
    chat, conformance, devices, guests, hub, identity, paired, pairing, presence, route, serve,
};

#[derive(Parser)]
#[command(name = "maul", about = "The Rule of Two reference CLI")]
struct Cli {
    /// Overrides the identity/state directory (default: `$MAUL_HOME` or
    /// `~/.maul`).
    #[arg(long, global = true)]
    home: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Creates this device's identity (owner root, device key, cert).
    Init {
        #[arg(long, default_value = "My Device")]
        name: String,
        #[arg(long, value_enum, default_value = "macos")]
        platform: PlatformArg,
    },
    /// Starts a reference hub on this device.
    Hub {
        #[command(subcommand)]
        action: HubAction,
    },
    /// Pairs this device with the hub that showed `link`.
    Pair {
        /// The `maul://pair?...` link (quote it).
        link: String,
    },
    /// Shows the hub this device has paired with.
    Devices,
    /// Serves the local OpenAI-compatible API here, answered by the paired
    /// hub.
    Serve {
        /// Loopback port; 0 picks one.
        #[arg(long, default_value_t = 0)]
        http_port: u16,
        /// Exit when stdin closes, for use as a child process.
        #[arg(long)]
        until_stdin_closes: bool,
    },
    /// Lists hubs announcing themselves on this network.
    Discover {
        #[arg(long, default_value_t = 3)]
        seconds: u64,
    },
    /// Sends one message to the paired hub and streams the reply.
    Chat {
        /// The message to send; omit to read one line from stdin.
        message: Option<String>,
    },
    /// Subscribes to the paired hub's presence for a few seconds.
    Presence {
        #[arg(long, default_value_t = 5)]
        seconds: u64,
    },
    /// Explains how a step would be routed, without sending it anywhere.
    Route {
        #[arg(long)]
        explain: bool,
        #[arg(long, default_value = "other")]
        kind: String,
        #[arg(long, default_value_t = 500)]
        tokens: u32,
    },
    /// Runs a handful of live conformance checks against the paired hub.
    Conformance,
}

#[derive(Subcommand)]
enum HubAction {
    /// Lists the devices this hub has paired with, and what they used.
    Devices,
    /// Makes a link that lets another person use this hub, within limits.
    /// Run it while the hub is running.
    Invite {
        /// Your name for the guest.
        name: String,
        #[arg(long, default_value_t = 100)]
        requests_per_day: u32,
        /// Also limit how long the model may work for them each day.
        #[arg(long)]
        minutes_per_day: Option<u32>,
        /// Days until access ends.
        #[arg(long, default_value_t = 7, value_parser = clap::value_parser!(u32).range(1..=365))]
        days: u32,
        /// Let them use tools, as coding agents need. Tools run on their
        /// machine, not on this one.
        #[arg(long)]
        tools: bool,
    },
    /// Stops a paired device's pass from working, at once.
    Revoke { device_id: String },
    /// Starts serving (foreground).
    Start {
        /// Path to a GGUF model for the `llama-server` backend. Without
        /// one, a trivial echo backend is used (for pairing/chat smoke
        /// testing without a real model).
        #[arg(long)]
        model: Option<PathBuf>,
        #[arg(long)]
        llama_server: Option<PathBuf>,
        /// Serve a model from an OpenAI-compatible server already running on
        /// this machine, e.g. http://127.0.0.1:11434/v1 for Ollama. If it
        /// needs a key, set MAUL_ENGINE_KEY.
        #[arg(long, conflicts_with = "model")]
        engine_url: Option<String>,
        /// Which of the engine's models to serve. Optional if it has one.
        #[arg(long, requires = "engine_url")]
        engine_model: Option<String>,
        /// Context each request is guaranteed, in tokens. More uses more
        /// memory. With --engine-url, state what the engine is set to.
        /// [default: 8192, or 4096 with --engine-url]
        #[arg(long)]
        context: Option<u32>,
        /// Requests the model works on at once. More uses more memory.
        #[arg(long, default_value_t = 1)]
        parallel: u32,
        #[arg(long, default_value = "My Hub")]
        name: String,
        /// Also serve an OpenAI-compatible API on this loopback port (0
        /// picks one). The URL and token are written to
        /// `<home>/local-endpoint`.
        #[arg(long)]
        http_port: Option<u16>,
        /// Also be reachable through this relay (an `iroh-relay` you or
        /// someone you trust runs). Traffic stays end-to-end encrypted.
        #[arg(long)]
        relay: Option<String>,
        /// Turn direct paths off, to test the relayed route.
        #[arg(long, requires = "relay")]
        relay_only: bool,
        /// Do not announce the hub on the local network.
        #[arg(long)]
        no_advertise: bool,
        /// Approve pairing requests without asking.
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Clone, clap::ValueEnum)]
enum PlatformArg {
    Macos,
    Linux,
    Windows,
    Ios,
    Android,
}

impl From<PlatformArg> for Platform {
    fn from(value: PlatformArg) -> Self {
        match value {
            PlatformArg::Macos => Platform::Macos,
            PlatformArg::Linux => Platform::Linux,
            PlatformArg::Windows => Platform::Windows,
            PlatformArg::Ios => Platform::Ios,
            PlatformArg::Android => Platform::Android,
        }
    }
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let store = Store::open(cli.home);

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    match cli.command {
        Command::Init { name, platform } => {
            identity::cmd_init(&store, name, platform.into())?;
            Ok(())
        }
        Command::Hub {
            action:
                HubAction::Start {
                    model,
                    llama_server,
                    engine_url,
                    engine_model,
                    context,
                    parallel,
                    name,
                    yes,
                    http_port,
                    relay,
                    relay_only,
                    no_advertise,
                },
        } => runtime.block_on(hub::cmd_hub_start(
            &store,
            name,
            hub::ModelOptions {
                path: model,
                engine_url,
                engine_model,
                llama_server,
                context_tokens: context,
                parallel,
            },
            hub::terminal_approver(yes),
            http_port,
            hub::Reach {
                relay,
                relay_only,
                advertise: !no_advertise,
            },
        )),
        Command::Hub {
            action:
                HubAction::Invite {
                    name,
                    requests_per_day,
                    minutes_per_day,
                    days,
                    tools,
                },
        } => guests::cmd_invite(
            &store,
            &name,
            requests_per_day,
            minutes_per_day,
            days,
            tools,
        ),
        Command::Hub {
            action: HubAction::Devices,
        } => paired::cmd_devices(&store),
        Command::Hub {
            action: HubAction::Revoke { device_id },
        } => paired::cmd_revoke(&store, &device_id),
        Command::Pair { link } => runtime.block_on(pairing::cmd_pair(&store, &link)),
        Command::Devices => devices::cmd_devices(&store),
        Command::Serve {
            http_port,
            until_stdin_closes,
        } => runtime.block_on(serve::cmd_serve(&store, http_port, until_stdin_closes)),
        Command::Discover { seconds } => discovery::cmd_discover(seconds),
        Command::Chat { message } => runtime.block_on(chat::cmd_chat(&store, message)),
        Command::Presence { seconds } => runtime.block_on(presence::cmd_presence(&store, seconds)),
        Command::Route {
            explain: _,
            kind,
            tokens,
        } => route::cmd_route_explain(&kind, tokens),
        Command::Conformance => runtime.block_on(conformance::cmd_conformance(&store)),
    }
}

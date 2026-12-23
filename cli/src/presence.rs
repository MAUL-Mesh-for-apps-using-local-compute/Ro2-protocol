//! `maul presence`: subscribes to the paired hub's presence frames for a
//! few seconds and prints them, per `PROTOCOL.md` §3.

use maul_proto::{Message, PresenceSub, V1};

use crate::store::Store;
use crate::wire::{bind_endpoint, parse_direct_addr, send_hello};

pub async fn cmd_presence(store: &Store, seconds: u64) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let hub = store.load_hub()?;

    let endpoint = bind_endpoint(&identity).await?;
    let addr = parse_direct_addr(&hub.node_id, &hub.addr)?;
    let connection = endpoint.connect(addr).await?;

    let mut hello_stream = connection.open_stream().await?;
    send_hello(&mut hello_stream, &identity, hub.pass_b64.clone()).await?;
    hello_stream.finish()?;

    let mut stream = connection.open_stream().await?;
    stream
        .send(&Message::PresenceSub(PresenceSub {
            v: V1,
            interval_ms: Some(1_000),
        }))
        .await?;

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(seconds);
    loop {
        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => return Ok(()),
            frame = stream.recv() => match frame? {
                Message::Presence(presence) => println!("{presence:?}"),
                other => anyhow::bail!("unexpected frame during presence: {other:?}"),
            },
        }
    }
}

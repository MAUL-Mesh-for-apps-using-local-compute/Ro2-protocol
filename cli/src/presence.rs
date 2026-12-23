//! `maul presence`: subscribes to the paired hub's presence frames for a
//! few seconds and prints them, per `PROTOCOL.md` §3.

use maul_proto::{Message, PresenceSub, V1};

use maul_client::remote::Session;

use crate::store::Store;

pub async fn cmd_presence(store: &Store, seconds: u64) -> anyhow::Result<()> {
    let identity = store.load_identity()?;
    let hub = store.load_hub()?;

    let session = Session::connect(&identity, &hub).await?;
    let mut stream = session.open_stream().await?;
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

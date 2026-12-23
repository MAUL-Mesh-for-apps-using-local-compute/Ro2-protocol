//! `maul pair <link>`: the apprentice side of `PROTOCOL.md` §7.

use crate::store::Store;

pub async fn cmd_pair(store: &Store, link: &str) -> anyhow::Result<()> {
    let mut identity = store.load_identity()?;
    println!("Waiting for approval on the hub...");
    let hub = maul_client::remote::pair(&mut identity, link).await?;
    store.save_identity(&identity)?;
    store.save_hub(&hub)?;
    println!("Paired with hub \"{}\".", hub.name);
    Ok(())
}

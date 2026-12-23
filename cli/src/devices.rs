//! `maul devices`: shows the one hub this device has paired with (this
//! reference CLI's single-paired-hub scope, per `store::KnownHub`'s doc
//! comment).

use crate::store::Store;

pub fn cmd_devices(store: &Store) -> anyhow::Result<()> {
    match store.load_hub() {
        Ok(hub) => {
            println!("Paired hub: {}", hub.name);
            println!("  node_id: {}", hub.node_id);
            println!("  addr:    {}", hub.addr);
        }
        Err(_) => println!("Not paired with any hub yet. Run `maul pair --announce <file>`."),
    }
    Ok(())
}

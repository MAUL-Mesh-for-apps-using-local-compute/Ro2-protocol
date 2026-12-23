//! `maul init`: creates this device's identity.

use maul_proto::Platform;

use crate::store::{Identity, Store, StoreError};

/// Creates a new identity for this device. A no-op (prints and returns) if
/// one already exists, so `maul init` is safe to run more than once.
pub fn cmd_init(store: &Store, display_name: String, platform: Platform) -> Result<(), StoreError> {
    if store.has_identity() {
        println!("Identity already exists at {}", store.dir().display());
        return Ok(());
    }

    let identity = Identity::generate(&display_name, platform);
    store.save_identity(&identity)?;

    println!("Created identity at {}", store.dir().display());
    println!("  device_id: {}", identity.device_id);
    println!("  owner_id:  {}", identity.owner_id);
    println!("  node_id:   {}", identity.device_cert.iroh_node_id);
    Ok(())
}

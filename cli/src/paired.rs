//! The hub's record of the passes it has issued, so one can be revoked
//! (`ARCHITECTURE.md` §11, "stolen device"). `maul hub revoke` edits the file
//! while the hub runs; the hub reads it before every request.

use serde::{Deserialize, Serialize};

use crate::store::{Store, StoreError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Paired {
    pub device_id: String,
    pub name: String,
    pub pass_id: String,
    pub revoked: bool,
}

pub fn load(store: &Store) -> Result<Vec<Paired>, StoreError> {
    match std::fs::read(path(store)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

/// Replaces the file in one step, so a reader never sees half of it.
pub fn save(store: &Store, devices: &[Paired]) -> Result<(), StoreError> {
    let temporary = path(store).with_extension("tmp");
    store.write_private(&temporary, &serde_json::to_vec_pretty(devices)?)?;
    std::fs::rename(temporary, path(store))?;
    Ok(())
}

fn path(store: &Store) -> std::path::PathBuf {
    store.dir().join("paired.json")
}

pub fn cmd_devices(store: &Store) -> anyhow::Result<()> {
    for device in load(store)? {
        let state = if device.revoked { " (revoked)" } else { "" };
        println!("{}  {}{state}", device.device_id, device.name);
    }
    Ok(())
}

pub fn cmd_revoke(store: &Store, device_id: &str) -> anyhow::Result<()> {
    let mut devices = load(store)?;
    let mut found = false;
    for device in devices.iter_mut().filter(|d| d.device_id == device_id) {
        device.revoked = true;
        found = true;
    }
    anyhow::ensure!(found, "no paired device {device_id}");
    save(store, &devices)?;
    println!("Revoked {device_id}.");
    Ok(())
}

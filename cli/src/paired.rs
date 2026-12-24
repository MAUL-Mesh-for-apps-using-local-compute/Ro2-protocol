//! The hub's record of the passes it has issued, so one can be revoked
//! (`ARCHITECTURE.md` §11, "stolen device"). `maul hub revoke` edits the file
//! while the hub runs; the hub reads it before every request.

use serde::{Deserialize, Serialize};

use crate::guests::{self, GuestTerms};
use crate::store::{Store, StoreError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Paired {
    pub device_id: String,
    pub name: String,
    pub pass_id: String,
    pub revoked: bool,
    /// Set for a guest; `None` is one of the owner's own devices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guest: Option<GuestTerms>,
}

pub fn load(store: &Store) -> Result<Vec<Paired>, StoreError> {
    match std::fs::read(path(store)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

/// Changes the record. The hub and `maul hub revoke` are separate processes,
/// so a lock keeps one from undoing the other's change; the file is replaced
/// in one step, so a reader never sees half of it.
pub fn update<T>(
    store: &Store,
    change: impl FnOnce(&mut Vec<Paired>) -> T,
) -> Result<T, StoreError> {
    let lock_path = path(store).with_extension("lock");
    store.write_private(&lock_path, b"")?;
    let lock = std::fs::File::open(lock_path)?;
    lock.lock()?;
    let mut devices = load(store)?;
    let result = change(&mut devices);
    let temporary = path(store).with_extension("tmp");
    store.write_private(&temporary, &serde_json::to_vec_pretty(&devices)?)?;
    std::fs::rename(temporary, path(store))?;
    Ok(result)
}

fn path(store: &Store) -> std::path::PathBuf {
    store.dir().join("paired.json")
}

pub fn cmd_devices(store: &Store) -> anyhow::Result<()> {
    let usage = guests::load_usage(store)?;
    for device in load(store)? {
        println!("{}  {}", device.device_id, device.name);
        let used = usage.get(&device.pass_id);
        println!("    {}", guests::describe(&device, used));
    }
    Ok(())
}

pub fn cmd_revoke(store: &Store, device_id: &str) -> anyhow::Result<()> {
    let found = update(store, |devices| {
        let mut found = false;
        for device in devices.iter_mut().filter(|d| d.device_id == device_id) {
            device.revoked = true;
            found = true;
        }
        found
    })?;
    anyhow::ensure!(found, "no paired device {device_id}");
    println!("Revoked {device_id}.");
    Ok(())
}

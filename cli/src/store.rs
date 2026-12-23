//! Local on-disk identity and pairing state for the `maul` CLI, kept
//! under `$MAUL_HOME` (default `~/.maul`) — this reference CLI's stand-in
//! for Keychain/Keystore (`ARCHITECTURE.md` §4: "wherever the host
//! platform keeps keys ... or a software key for CLI/tests").

use std::path::PathBuf;

use maul_identity::DeviceCert;
use maul_proto::Platform;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("no identity found at {0}; run `maul init` first")]
    NotInitialized(PathBuf),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("malformed state file: {0}")]
    Malformed(#[from] serde_json::Error),
}

fn default_home() -> PathBuf {
    if let Some(dir) = std::env::var_os("MAUL_HOME") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .unwrap_or_else(|| ".".into());
    PathBuf::from(home).join(".maul")
}

/// This device's identity: its owner root, hardware key, iroh node key,
/// and device certificate. `maul init` creates one; every other command
/// loads it.
#[derive(Debug, Serialize, Deserialize)]
pub struct Identity {
    pub owner_id: String,
    pub owner_secret: [u8; 32],
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    /// This device's iroh node secret key — kept stable across restarts
    /// so its node ID (and anyone who has paired with it) doesn't change.
    pub node_secret: [u8; 32],
    pub hw_secret: [u8; 32],
    pub device_cert: DeviceCert,
}

/// A hub this device has successfully paired with, per `PROTOCOL.md` §7
/// step 3's `pair_ok`. One per `Store` for this reference CLI — pairing
/// with multiple hubs is a real use case this plain reference
/// implementation doesn't need to cover (`docs/decisions/0005...`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnownHub {
    pub name: String,
    pub node_id: String,
    /// `ip:port`, for direct (non-relay) dialing — this CLI's pairing and
    /// chat flows are for one machine or one LAN, matching G2.2's own
    /// "on one machine" acceptance text; `maul-net`'s relay support
    /// (G1.4) is for the transport layer generally, not wired into this
    /// CLI's own dialing convenience yet.
    pub addr: String,
    pub owner_root_public_key_b64: String,
    pub device_cert_b64: String,
    pub pass_b64: String,
}

pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn open(home: Option<PathBuf>) -> Self {
        Self {
            dir: home.unwrap_or_else(default_home),
        }
    }

    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    fn identity_path(&self) -> PathBuf {
        self.dir.join("identity.json")
    }

    fn hub_path(&self) -> PathBuf {
        self.dir.join("hub.json")
    }

    /// Where `hub start` also writes its pairing link, for scripts.
    pub fn pairing_link_path(&self) -> PathBuf {
        self.dir.join("pairing-link")
    }

    fn read<T: for<'de> Deserialize<'de>>(&self, path: PathBuf) -> Result<T, StoreError> {
        let bytes = std::fs::read(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                StoreError::NotInitialized(path.clone())
            } else {
                StoreError::Io(error)
            }
        })?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn write<T: Serialize>(&self, path: PathBuf, value: &T) -> Result<(), StoreError> {
        self.write_private(&path, &serde_json::to_vec_pretty(value)?)
    }

    /// Writes a file only this user can read: these files hold keys,
    /// passes and pairing codes.
    pub fn write_private(&self, path: &std::path::Path, bytes: &[u8]) -> Result<(), StoreError> {
        use std::io::Write;
        std::fs::create_dir_all(&self.dir)?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(path)?;
        #[cfg(unix)]
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
        file.write_all(bytes)?;
        Ok(())
    }

    pub fn has_identity(&self) -> bool {
        self.identity_path().exists()
    }

    pub fn load_identity(&self) -> Result<Identity, StoreError> {
        self.read(self.identity_path())
    }

    pub fn save_identity(&self, identity: &Identity) -> Result<(), StoreError> {
        self.write(self.identity_path(), identity)
    }

    pub fn load_hub(&self) -> Result<KnownHub, StoreError> {
        self.read(self.hub_path())
    }

    pub fn save_hub(&self, hub: &KnownHub) -> Result<(), StoreError> {
        self.write(self.hub_path(), hub)
    }
}

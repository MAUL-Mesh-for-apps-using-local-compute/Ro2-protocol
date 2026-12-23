//! Local on-disk identity and pairing state for the `maul` CLI, kept
//! under `$MAUL_HOME` (default `~/.maul`) — this reference CLI's stand-in
//! for Keychain/Keystore (`ARCHITECTURE.md` §4: "wherever the host
//! platform keeps keys ... or a software key for CLI/tests").

use std::path::PathBuf;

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

pub use maul_client::remote::{Identity, KnownHub};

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

//! Shared identity helpers: creating this device's own identity
//! (`maul init`) and the base64 cert/pass encoding `PROTOCOL.md` §2/§6
//! uses on the wire.

use data_encoding::BASE64;
use maul_identity::{DeviceCert, IdentityError, OwnerRoot, SoftwareSigner};
use maul_proto::Platform;
use uuid::Uuid;

use crate::rfc3339::now_rfc3339;
use crate::store::{Identity, Store, StoreError};

#[derive(Debug, thiserror::Error)]
pub enum CliIdentityError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Identity(#[from] IdentityError),
}

/// Creates a brand-new identity for this device: a fresh owner root (this
/// device adopts itself, per `ARCHITECTURE.md` §4's "first device creates
/// an owner root locally"), a software hardware-key signer, and a stable
/// iroh node key. A no-op (prints and returns) if one already exists —
/// `maul init` is safe to run more than once.
pub fn cmd_init(
    store: &Store,
    display_name: String,
    platform: Platform,
) -> Result<(), CliIdentityError> {
    if store.has_identity() {
        println!("Identity already exists at {}", store.dir().display());
        return Ok(());
    }

    let owner = OwnerRoot::generate();
    let hw_signer = SoftwareSigner::generate();
    let node_secret = iroh::SecretKey::generate();
    let node_id = node_secret.public().to_string();

    let owner_id = format!("o_{}", Uuid::now_v7().as_simple());
    let device_id = format!("d_{}", Uuid::now_v7().as_simple());
    let created_at = now_rfc3339();

    let device_cert = DeviceCert::create(
        &device_id,
        &display_name,
        platform,
        &node_id,
        &owner_id,
        &created_at,
        &hw_signer,
        &owner,
    );

    let identity = Identity {
        owner_id,
        owner_secret: owner.secret_bytes(),
        device_id,
        display_name,
        platform,
        node_secret: node_secret.to_bytes(),
        hw_secret: hw_signer.to_bytes(),
        device_cert,
    };
    store.save_identity(&identity)?;

    println!("Created identity at {}", store.dir().display());
    println!("  device_id: {}", identity.device_id);
    println!("  owner_id:  {}", identity.owner_id);
    println!("  node_id:   {node_id}");
    Ok(())
}

/// Base64-encodes a [`DeviceCert`] for the wire, per `PROTOCOL.md` §2/§6
/// (`device_cert` fields are base64 of this crate's own JSON rendering —
/// opaque to the protocol layer, which only ever treats it as bytes).
pub fn encode_device_cert(cert: &DeviceCert) -> String {
    BASE64.encode(&serde_json::to_vec(cert).expect("DeviceCert serialization cannot fail"))
}

pub fn decode_device_cert(encoded: &str) -> Result<DeviceCert, CliIdentityError> {
    let bytes = BASE64
        .decode(encoded.as_bytes())
        .map_err(|_| IdentityError::MalformedField("device_cert"))?;
    serde_json::from_slice(&bytes).map_err(|_| IdentityError::MalformedField("device_cert").into())
}

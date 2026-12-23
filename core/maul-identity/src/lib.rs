//! Device identity, certificates and the owner root, per `PROTOCOL.md` §6
//! and `ARCHITECTURE.md` §4.

pub mod cert;
pub mod error;
pub mod owner;
pub mod proof;
pub mod signer;

pub use cert::DeviceCert;
pub use error::IdentityError;
pub use owner::{verify_owner_signature, OwnerRoot};
pub use proof::{pairing_proof, verify_pairing_proof};
pub use signer::{verify_device_signature, DeviceSigner, SoftwareSigner};

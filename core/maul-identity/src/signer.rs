//! The `DeviceSigner` trait and its software-backed implementation.
//!
//! `PROTOCOL.md` §6 and `ARCHITECTURE.md` §4 put the device's hardware key on
//! P-256 (Secure Enclave on Apple platforms, Android Keystore/StrongBox
//! elsewhere), with software keys as the fallback for the CLI and tests.
//! `DeviceSigner` abstracts over where that key actually lives so a future
//! Secure-Enclave- or Keystore-backed signer is a drop-in replacement for
//! [`SoftwareSigner`] without changing anything in `cert.rs`.

use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::elliptic_curve::Generate;

use crate::error::IdentityError;

/// A P-256 keypair capable of signing a device certificate's hardware-key
/// fields, wherever that key is actually held.
pub trait DeviceSigner {
    /// The SEC1-compressed P-256 public key (33 bytes).
    fn public_key(&self) -> [u8; 33];

    /// Signs `message`, returning a fixed-size (r || s) ECDSA signature.
    fn sign(&self, message: &[u8]) -> [u8; 64];
}

/// A software-only [`DeviceSigner`], for the CLI, tests, and any platform
/// without a hardware-backed keystore.
pub struct SoftwareSigner {
    signing_key: SigningKey,
}

impl SoftwareSigner {
    /// Generates a new software P-256 keypair.
    pub fn generate() -> Self {
        Self {
            signing_key: SigningKey::generate_from_rng(&mut rand::rng()),
        }
    }

    /// The raw 32-byte P-256 secret scalar. Key material — handle it the
    /// same way `OwnerRoot::secret_bytes` is handled (`CLAUDE.md`:
    /// "secrets only via environment or keychain"). Exposed so a caller
    /// (the CLI's local identity store) can persist this key across
    /// restarts without this crate knowing anything about storage.
    pub fn to_bytes(&self) -> [u8; 32] {
        self.signing_key.to_bytes().into()
    }

    /// Restores a [`SoftwareSigner`] from bytes exported by
    /// [`to_bytes`](Self::to_bytes).
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, IdentityError> {
        let signing_key = SigningKey::from_bytes(bytes.into())
            .map_err(|_| IdentityError::MalformedField("hw_secret_key"))?;
        Ok(Self { signing_key })
    }
}

impl DeviceSigner for SoftwareSigner {
    fn public_key(&self) -> [u8; 33] {
        let point = self.signing_key.verifying_key().to_sec1_point(true);
        point
            .as_bytes()
            .try_into()
            .expect("P-256 compressed point is 33 bytes")
    }

    fn sign(&self, message: &[u8]) -> [u8; 64] {
        let signature: Signature = self.signing_key.sign(message);
        signature.to_bytes().into()
    }
}

/// Verifies a P-256 signature from any [`DeviceSigner`] implementation,
/// given its raw compressed public key.
pub fn verify_device_signature(
    public_key: &[u8; 33],
    message: &[u8],
    signature: &[u8; 64],
) -> Result<(), IdentityError> {
    let verifying_key = VerifyingKey::from_sec1_bytes(public_key)
        .map_err(|_| IdentityError::MalformedField("hw_public_key"))?;
    let signature =
        Signature::from_slice(signature).map_err(|_| IdentityError::MalformedField("hw_sig"))?;
    verifying_key
        .verify(message, &signature)
        .map_err(|_| IdentityError::InvalidHwSignature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn software_signer_round_trips() {
        let signer = SoftwareSigner::generate();
        let message = b"device certificate fields";
        let signature = signer.sign(message);
        verify_device_signature(&signer.public_key(), message, &signature).unwrap();
    }

    #[test]
    fn tampered_message_fails_verification() {
        let signer = SoftwareSigner::generate();
        let signature = signer.sign(b"original");
        let err =
            verify_device_signature(&signer.public_key(), b"tampered", &signature).unwrap_err();
        assert_eq!(err, IdentityError::InvalidHwSignature);
    }

    #[test]
    fn to_bytes_and_from_bytes_restore_the_same_key() {
        let signer = SoftwareSigner::generate();
        let restored = SoftwareSigner::from_bytes(&signer.to_bytes()).unwrap();
        assert_eq!(signer.public_key(), restored.public_key());
    }

    #[test]
    fn wrong_public_key_fails_verification() {
        let signer = SoftwareSigner::generate();
        let other = SoftwareSigner::generate();
        let message = b"device certificate fields";
        let signature = signer.sign(message);
        let err = verify_device_signature(&other.public_key(), message, &signature).unwrap_err();
        assert_eq!(err, IdentityError::InvalidHwSignature);
    }
}

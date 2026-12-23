//! The owner root key: an Ed25519 key that signs device certificates and
//! passes, per `ARCHITECTURE.md` §4. Recoverable via a human-typable code.

use data_encoding::BASE32_NOPAD;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

use crate::error::IdentityError;

const RECOVERY_CODE_GROUP_LEN: usize = 5;

/// CRC-8 (polynomial 0x07), used only to catch typos in a recovery code —
/// not a cryptographic check.
fn crc8(bytes: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn group_with_dashes(s: &str, group_len: usize) -> String {
    s.as_bytes()
        .chunks(group_len)
        .map(|chunk| std::str::from_utf8(chunk).unwrap())
        .collect::<Vec<_>>()
        .join("-")
}

/// The owner root keypair.
pub struct OwnerRoot {
    signing_key: SigningKey,
}

impl OwnerRoot {
    /// Generates a new owner root keypair.
    pub fn generate() -> Self {
        Self {
            signing_key: SigningKey::generate(&mut rand::rng()),
        }
    }

    /// The raw Ed25519 public key (32 bytes).
    pub fn public_key(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    /// Restores an [`OwnerRoot`] directly from a raw 32-byte seed (as
    /// returned by [`secret_bytes`](Self::secret_bytes)) — for a caller
    /// (the CLI's local identity store) that already keeps the seed in
    /// its own storage format, rather than the human-typable recovery
    /// code [`import_recovery_code`](Self::import_recovery_code) parses.
    pub fn from_secret_bytes(seed: &[u8; 32]) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(seed),
        }
    }

    /// The raw Ed25519 seed (32 bytes) backing this keypair. This is key
    /// material — treat it the same way a private key is treated elsewhere
    /// (`CLAUDE.md`: "secrets only via environment or keychain"). Exposed so
    /// other crates whose own Ed25519 implementation differs from this
    /// crate's (e.g. `maul-pass`'s use of `biscuit-auth`'s key type) can
    /// still sign as the same owner root, since an Ed25519 seed is portable
    /// across implementations.
    pub fn secret_bytes(&self) -> [u8; 32] {
        self.signing_key.to_bytes()
    }

    /// Signs `message` (a device certificate's or pass's canonical bytes).
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.signing_key.sign(message).to_bytes()
    }

    /// Exports a human-typable recovery code: the 32-byte seed plus a 1-byte
    /// CRC-8 checksum, Base32-encoded and grouped for readability (e.g.
    /// `ABCDE-FGHIJ-...`). Restoring from this code recreates the identical
    /// keypair, including its public key.
    pub fn export_recovery_code(&self) -> String {
        let seed = self.signing_key.to_bytes();
        let mut payload = Vec::with_capacity(33);
        payload.extend_from_slice(&seed);
        payload.push(crc8(&seed));
        group_with_dashes(&BASE32_NOPAD.encode(&payload), RECOVERY_CODE_GROUP_LEN)
    }

    /// Restores an [`OwnerRoot`] from a code exported by
    /// [`export_recovery_code`](Self::export_recovery_code). Dashes and
    /// whitespace are ignored; the checksum is verified before the keypair
    /// is reconstructed.
    pub fn import_recovery_code(code: &str) -> Result<Self, IdentityError> {
        let cleaned: String = code
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect::<String>()
            .to_uppercase();
        let decoded = BASE32_NOPAD
            .decode(cleaned.as_bytes())
            .map_err(|_| IdentityError::InvalidRecoveryCode)?;
        if decoded.len() != 33 {
            return Err(IdentityError::InvalidRecoveryCode);
        }
        let (checksum, seed) = decoded.split_last().expect("checked length above");
        if crc8(seed) != *checksum {
            return Err(IdentityError::InvalidRecoveryCode);
        }
        let seed: [u8; 32] = seed
            .try_into()
            .map_err(|_| IdentityError::InvalidRecoveryCode)?;
        Ok(Self {
            signing_key: SigningKey::from_bytes(&seed),
        })
    }
}

/// Verifies an Ed25519 signature made by an owner root, given its raw
/// public key.
pub fn verify_owner_signature(
    public_key: &[u8; 32],
    message: &[u8],
    signature: &[u8; 64],
) -> Result<(), IdentityError> {
    let verifying_key = VerifyingKey::from_bytes(public_key)
        .map_err(|_| IdentityError::MalformedField("owner_public_key"))?;
    let signature = Signature::from_bytes(signature);
    verifying_key
        .verify(message, &signature)
        .map_err(|_| IdentityError::InvalidOwnerSignature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify_round_trips() {
        let owner = OwnerRoot::generate();
        let message = b"a device certificate";
        let signature = owner.sign(message);
        verify_owner_signature(&owner.public_key(), message, &signature).unwrap();
    }

    #[test]
    fn tampered_message_fails_verification() {
        let owner = OwnerRoot::generate();
        let signature = owner.sign(b"original");
        let err = verify_owner_signature(&owner.public_key(), b"tampered", &signature).unwrap_err();
        assert_eq!(err, IdentityError::InvalidOwnerSignature);
    }

    #[test]
    fn recovery_code_restores_the_same_public_key() {
        let owner = OwnerRoot::generate();
        let code = owner.export_recovery_code();
        let restored = OwnerRoot::import_recovery_code(&code).unwrap();
        assert_eq!(owner.public_key(), restored.public_key());
    }

    #[test]
    fn recovery_code_tolerates_whitespace_and_case() {
        let owner = OwnerRoot::generate();
        let code = owner.export_recovery_code().to_lowercase();
        let code = format!("  {code}  ");
        let restored = OwnerRoot::import_recovery_code(&code).unwrap();
        assert_eq!(owner.public_key(), restored.public_key());
    }

    #[test]
    fn corrupted_recovery_code_is_rejected() {
        let owner = OwnerRoot::generate();
        let code = owner.export_recovery_code();
        // Flip a character that isn't a dash, to trip the checksum.
        let flip_index = code.find(|c: char| c != '-').unwrap();
        let mut chars: Vec<char> = code.chars().collect();
        chars[flip_index] = if chars[flip_index] == 'A' { 'B' } else { 'A' };
        let tampered: String = chars.into_iter().collect();
        let Err(err) = OwnerRoot::import_recovery_code(&tampered) else {
            panic!("expected a corrupted recovery code to be rejected");
        };
        assert_eq!(err, IdentityError::InvalidRecoveryCode);
    }
}

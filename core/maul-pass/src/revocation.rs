//! Revocation, per `PROTOCOL.md` §5's revocation object and §3's `revoke`
//! message.

use std::collections::HashSet;

use data_encoding::BASE64;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use maul_proto::Revocation;
use serde::Serialize;

use crate::error::PassError;

/// The fields a revocation's `sig` is computed over — everything except the
/// signature itself. `PROTOCOL.md` §5 doesn't spell out the exact
/// canonicalization, so this crate picks one (canonical-order JSON of the
/// other three fields) and applies it consistently to both signing and
/// verification.
#[derive(Serialize)]
struct SignedFields<'a> {
    pass_id: &'a str,
    revoked_at: &'a str,
    issuer: &'a str,
}

fn signing_bytes(revocation: &Revocation) -> Vec<u8> {
    serde_json::to_vec(&SignedFields {
        pass_id: &revocation.pass_id,
        revoked_at: &revocation.revoked_at,
        issuer: &revocation.issuer,
    })
    .expect("SignedFields serialization cannot fail")
}

/// Verifies a revocation's signature against the owner root that must have
/// issued it.
pub fn verify_revocation(
    revocation: &Revocation,
    owner_public_key: &[u8; 32],
) -> Result<(), PassError> {
    let verifying_key = VerifyingKey::from_bytes(owner_public_key)
        .map_err(|_| PassError::InvalidFacts("malformed owner public key"))?;
    let sig_bytes: [u8; 64] = BASE64
        .decode(revocation.sig.as_bytes())
        .map_err(|_| PassError::InvalidFacts("malformed revocation signature"))?
        .try_into()
        .map_err(|_| PassError::InvalidFacts("malformed revocation signature"))?;
    let signature = Signature::from_bytes(&sig_bytes);
    verifying_key
        .verify(&signing_bytes(revocation), &signature)
        .map_err(|_| PassError::NotAuthorized("revocation signature is invalid".to_string()))
}

/// Signs a revocation for `pass_id`, given the owner root's raw Ed25519
/// seed (see `maul_identity::OwnerRoot::secret_bytes`).
pub fn sign_revocation(
    pass_id: impl Into<String>,
    revoked_at: impl Into<String>,
    issuer: impl Into<String>,
    owner_secret_bytes: &[u8; 32],
) -> Revocation {
    let signing_key = ed25519_dalek::SigningKey::from_bytes(owner_secret_bytes);
    let pass_id = pass_id.into();
    let revoked_at = revoked_at.into();
    let issuer = issuer.into();
    let bytes = serde_json::to_vec(&SignedFields {
        pass_id: &pass_id,
        revoked_at: &revoked_at,
        issuer: &issuer,
    })
    .expect("SignedFields serialization cannot fail");
    let sig = ed25519_dalek::Signer::sign(&signing_key, &bytes);
    Revocation {
        pass_id,
        revoked_at,
        issuer,
        sig: BASE64.encode(&sig.to_bytes()),
    }
}

/// A hub's set of revoked pass IDs. `PROTOCOL.md` §5: "Masters persist
/// revocations until the pass would have expired" — this reference
/// implementation keeps that policy as the caller's responsibility (drop
/// entries once the corresponding pass's `expires` has passed) rather than
/// tracking expiry itself, since this store doesn't see pass facts.
#[derive(Debug, Default)]
pub struct RevocationStore {
    revoked: HashSet<String>,
}

impl RevocationStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a revocation whose signature has already been checked with
    /// [`verify_revocation`].
    pub fn insert(&mut self, pass_id: impl Into<String>) {
        self.revoked.insert(pass_id.into());
    }

    pub fn is_revoked(&self, pass_id: &str) -> bool {
        self.revoked.contains(pass_id)
    }

    pub fn revoked_ids(&self) -> impl Iterator<Item = &str> {
        self.revoked.iter().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_revocation_verifies() {
        let owner = maul_identity::OwnerRoot::generate();
        let revocation = sign_revocation(
            "p_123",
            "2026-12-20T07:00:00Z",
            "o_abc",
            &owner.secret_bytes(),
        );
        verify_revocation(&revocation, &owner.public_key()).unwrap();
    }

    #[test]
    fn tampered_revocation_fails() {
        let owner = maul_identity::OwnerRoot::generate();
        let mut revocation = sign_revocation(
            "p_123",
            "2026-12-20T07:00:00Z",
            "o_abc",
            &owner.secret_bytes(),
        );
        revocation.pass_id = "p_456".to_string();
        assert!(verify_revocation(&revocation, &owner.public_key()).is_err());
    }

    #[test]
    fn store_tracks_revoked_ids() {
        let mut store = RevocationStore::new();
        assert!(!store.is_revoked("p_1"));
        store.insert("p_1");
        assert!(store.is_revoked("p_1"));
        assert_eq!(store.revoked_ids().collect::<Vec<_>>(), vec!["p_1"]);
    }
}

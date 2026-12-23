//! Device certificates, per `PROTOCOL.md` §6.

use data_encoding::BASE64;
use maul_proto::{Platform, V1};
use serde::{Deserialize, Serialize};

use crate::error::IdentityError;
use crate::owner::{verify_owner_signature, OwnerRoot};
use crate::signer::{verify_device_signature, DeviceSigner};

/// A device certificate binding a device's hardware key and iroh node ID to
/// an owner, per `PROTOCOL.md` §6.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceCert {
    pub v: V1,
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    pub iroh_node_id: String,
    /// Base64 SEC1-compressed P-256 public key.
    pub hw_public_key: String,
    pub owner_id: String,
    /// ISO 8601 timestamp, kept opaque per `maul-proto`'s convention.
    pub created_at: String,
    /// Base64 ECDSA signature by the hardware key over this cert's other
    /// fields.
    pub hw_sig: String,
    /// Base64 Ed25519 signature by the owner root over this cert's other
    /// fields plus `hw_sig`.
    pub owner_sig: String,
}

/// The fields a device certificate's `hw_sig` is computed over — everything
/// except the two signatures themselves.
#[derive(Serialize)]
struct SignedFields<'a> {
    v: V1,
    device_id: &'a str,
    display_name: &'a str,
    platform: Platform,
    iroh_node_id: &'a str,
    hw_public_key: &'a str,
    owner_id: &'a str,
    created_at: &'a str,
}

impl DeviceCert {
    /// Builds and signs a new device certificate: `hw_signer` signs the
    /// cert's fields, then `owner` signs those fields plus the resulting
    /// `hw_sig` — matching `PROTOCOL.md` §6's `owner_sig` description
    /// ("sig by owner root over the fields above plus hw_sig").
    #[allow(clippy::too_many_arguments)]
    pub fn create(
        device_id: impl Into<String>,
        display_name: impl Into<String>,
        platform: Platform,
        iroh_node_id: impl Into<String>,
        owner_id: impl Into<String>,
        created_at: impl Into<String>,
        hw_signer: &dyn DeviceSigner,
        owner: &OwnerRoot,
    ) -> Self {
        let device_id = device_id.into();
        let display_name = display_name.into();
        let iroh_node_id = iroh_node_id.into();
        let owner_id = owner_id.into();
        let created_at = created_at.into();
        let hw_public_key = BASE64.encode(&hw_signer.public_key());

        let signed_fields = SignedFields {
            v: V1,
            device_id: &device_id,
            display_name: &display_name,
            platform,
            iroh_node_id: &iroh_node_id,
            hw_public_key: &hw_public_key,
            owner_id: &owner_id,
            created_at: &created_at,
        };
        let hw_signing_bytes =
            serde_json::to_vec(&signed_fields).expect("SignedFields serialization cannot fail");
        let hw_sig_bytes = hw_signer.sign(&hw_signing_bytes);

        let mut owner_signing_bytes = hw_signing_bytes;
        owner_signing_bytes.extend_from_slice(&hw_sig_bytes);
        let owner_sig_bytes = owner.sign(&owner_signing_bytes);

        Self {
            v: V1,
            device_id,
            display_name,
            platform,
            iroh_node_id,
            hw_public_key,
            owner_id,
            created_at,
            hw_sig: BASE64.encode(&hw_sig_bytes),
            owner_sig: BASE64.encode(&owner_sig_bytes),
        }
    }

    fn hw_signing_bytes(&self) -> Vec<u8> {
        let signed_fields = SignedFields {
            v: self.v,
            device_id: &self.device_id,
            display_name: &self.display_name,
            platform: self.platform,
            iroh_node_id: &self.iroh_node_id,
            hw_public_key: &self.hw_public_key,
            owner_id: &self.owner_id,
            created_at: &self.created_at,
        };
        serde_json::to_vec(&signed_fields).expect("SignedFields serialization cannot fail")
    }

    /// Verifies this certificate's hardware signature and that its owner
    /// signature chains to `owner_public_key`. Does not check
    /// `iroh_node_id` against a live connection — use
    /// [`verify_node_id`](Self::verify_node_id) for that.
    pub fn verify(&self, owner_public_key: &[u8; 32]) -> Result<(), IdentityError> {
        let hw_sig = self.verify_hw_sig()?;
        let owner_sig: [u8; 64] = BASE64
            .decode(self.owner_sig.as_bytes())
            .map_err(|_| IdentityError::MalformedField("owner_sig"))?
            .try_into()
            .map_err(|_| IdentityError::MalformedField("owner_sig"))?;

        let mut owner_signing_bytes = self.hw_signing_bytes();
        owner_signing_bytes.extend_from_slice(&hw_sig);
        verify_owner_signature(owner_public_key, &owner_signing_bytes, &owner_sig)
    }

    /// Verifies only the hardware signature — all a hub can check on a cert
    /// its owner has not signed yet — and returns the signature bytes.
    ///
    /// ```
    /// # use maul_identity::{DeviceCert, OwnerRoot, SoftwareSigner};
    /// # let cert = DeviceCert::create("d_1", "Phone", maul_proto::Platform::Ios, "n",
    /// #     "o_1", "2026-01-01T00:00:00Z", &SoftwareSigner::generate(), &OwnerRoot::generate());
    /// cert.verify_hw_sig().unwrap();
    /// ```
    pub fn verify_hw_sig(&self) -> Result<[u8; 64], IdentityError> {
        let hw_public_key: [u8; 33] = BASE64
            .decode(self.hw_public_key.as_bytes())
            .map_err(|_| IdentityError::MalformedField("hw_public_key"))?
            .try_into()
            .map_err(|_| IdentityError::MalformedField("hw_public_key"))?;
        let hw_sig: [u8; 64] = BASE64
            .decode(self.hw_sig.as_bytes())
            .map_err(|_| IdentityError::MalformedField("hw_sig"))?
            .try_into()
            .map_err(|_| IdentityError::MalformedField("hw_sig"))?;
        verify_device_signature(&hw_public_key, &self.hw_signing_bytes(), &hw_sig)?;
        Ok(hw_sig)
    }

    /// Replaces `owner_sig` with a fresh signature by `owner`, leaving
    /// every hardware-signed field (including `hw_sig`) untouched — for
    /// pairing (`PROTOCOL.md` §7 step 3: "the master's owner adopts it
    /// (owner root signs its cert)"). The apprentice is expected to have
    /// already baked the adopting owner's `owner_id` into the fields
    /// `hw_sig` covers (it learns that `owner_id` from the pairing
    /// QR/announce before self-signing), so this never changes
    /// `owner_id` itself — only whose key backs `owner_sig`.
    pub fn owner_adopt(mut self, owner: &OwnerRoot) -> Result<Self, IdentityError> {
        let hw_sig: [u8; 64] = BASE64
            .decode(self.hw_sig.as_bytes())
            .map_err(|_| IdentityError::MalformedField("hw_sig"))?
            .try_into()
            .map_err(|_| IdentityError::MalformedField("hw_sig"))?;
        let mut owner_signing_bytes = self.hw_signing_bytes();
        owner_signing_bytes.extend_from_slice(&hw_sig);
        self.owner_sig = BASE64.encode(&owner.sign(&owner_signing_bytes));
        Ok(self)
    }

    /// Checks this certificate's `iroh_node_id` against the node ID a live
    /// connection actually presented, per `PROTOCOL.md` §2's hello
    /// verification rules.
    pub fn verify_node_id(&self, remote_node_id: &str) -> Result<(), IdentityError> {
        if self.iroh_node_id == remote_node_id {
            Ok(())
        } else {
            Err(IdentityError::NodeIdMismatch)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer::SoftwareSigner;

    fn make_cert() -> (DeviceCert, OwnerRoot, SoftwareSigner) {
        let owner = OwnerRoot::generate();
        let hw_signer = SoftwareSigner::generate();
        let cert = DeviceCert::create(
            "d_test0000000000000000000A",
            "Test Device",
            Platform::Ios,
            "ab3k7xyz2mnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz234567",
            "o_test0000000000000000000B",
            "2026-12-20T06:00:00Z",
            &hw_signer,
            &owner,
        );
        (cert, owner, hw_signer)
    }

    #[test]
    fn valid_cert_verifies() {
        let (cert, owner, _hw_signer) = make_cert();
        cert.verify(&owner.public_key()).unwrap();
        cert.verify_node_id(&cert.iroh_node_id).unwrap();
    }

    #[test]
    fn tampered_cert_fails_verification() {
        let (mut cert, owner, _hw_signer) = make_cert();
        cert.display_name = "Someone Else's Device".to_string();
        let err = cert.verify(&owner.public_key()).unwrap_err();
        assert_eq!(err, IdentityError::InvalidHwSignature);
    }

    #[test]
    fn tampered_hw_sig_fails_verification() {
        let (mut cert, owner, _hw_signer) = make_cert();
        let mut sig_bytes = BASE64.decode(cert.hw_sig.as_bytes()).unwrap();
        sig_bytes[0] ^= 0xFF;
        cert.hw_sig = BASE64.encode(&sig_bytes);
        let err = cert.verify(&owner.public_key()).unwrap_err();
        assert_eq!(err, IdentityError::InvalidHwSignature);
    }

    #[test]
    fn owner_adopt_lets_a_different_owner_chain_the_cert() {
        let (cert, _original_owner, _hw_signer) = make_cert();
        let adopting_owner = OwnerRoot::generate();
        let adopted = cert.clone().owner_adopt(&adopting_owner).unwrap();
        adopted.verify(&adopting_owner.public_key()).unwrap();
        // hw_sig (and every hw-signed field) is untouched by adoption.
        assert_eq!(adopted.hw_sig, cert.hw_sig);
        assert_eq!(adopted.owner_id, cert.owner_id);
    }

    #[test]
    fn owner_adopt_rejects_a_malformed_hw_sig() {
        let (mut cert, _owner, _hw_signer) = make_cert();
        cert.hw_sig = "not base64!!".to_string();
        let adopting_owner = OwnerRoot::generate();
        let err = cert.owner_adopt(&adopting_owner).unwrap_err();
        assert_eq!(err, IdentityError::MalformedField("hw_sig"));
    }

    #[test]
    fn node_id_mismatch_fails() {
        let (cert, _owner, _hw_signer) = make_cert();
        let err = cert.verify_node_id("a-different-node-id").unwrap_err();
        assert_eq!(err, IdentityError::NodeIdMismatch);
    }

    #[test]
    fn chain_to_wrong_owner_fails() {
        let (cert, _owner, _hw_signer) = make_cert();
        let wrong_owner = OwnerRoot::generate();
        let err = cert.verify(&wrong_owner.public_key()).unwrap_err();
        assert_eq!(err, IdentityError::InvalidOwnerSignature);
    }

    #[test]
    fn device_cert_shape_round_trips_from_fixture() {
        let json = include_str!("../../../spec/examples/valid/device_cert.json");
        let cert: DeviceCert = serde_json::from_str(json).unwrap();
        assert_eq!(cert.platform, Platform::Ios);
        let reserialized = serde_json::to_value(&cert).unwrap();
        let original: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(reserialized, original);
    }

    #[test]
    fn device_cert_rejects_missing_owner_sig() {
        let json =
            include_str!("../../../spec/examples/invalid/device_cert_missing_owner_sig.json");
        assert!(serde_json::from_str::<DeviceCert>(json).is_err());
    }

    #[test]
    fn device_cert_rejects_unknown_platform() {
        let json = include_str!("../../../spec/examples/invalid/device_cert_unknown_platform.json");
        assert!(serde_json::from_str::<DeviceCert>(json).is_err());
    }
}

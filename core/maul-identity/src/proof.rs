//! The pairing proof, per `PROTOCOL.md` §7:
//! `HMAC-SHA256(code, device_cert)`, where `device_cert` is the exact
//! UTF-8 bytes of the field sent in `pair_request`.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

fn mac(code: &str, device_cert: &str) -> Hmac<Sha256> {
    let mut mac =
        Hmac::<Sha256>::new_from_slice(code.as_bytes()).expect("HMAC accepts a key of any length");
    mac.update(device_cert.as_bytes());
    mac
}

/// Computes the proof an apprentice sends.
///
/// ```
/// let proof = maul_identity::pairing_proof("CODE", "cert");
/// assert!(maul_identity::verify_pairing_proof("CODE", "cert", &proof));
/// ```
pub fn pairing_proof(code: &str, device_cert: &str) -> [u8; 32] {
    mac(code, device_cert).finalize().into_bytes().into()
}

/// Checks a received proof in constant time.
///
/// ```
/// assert!(!maul_identity::verify_pairing_proof("CODE", "cert", b"wrong"));
/// ```
pub fn verify_pairing_proof(code: &str, device_cert: &str, proof: &[u8]) -> bool {
    mac(code, device_cert).verify_slice(proof).is_ok()
}

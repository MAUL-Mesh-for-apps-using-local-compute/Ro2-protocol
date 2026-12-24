//! Deciding `pair_request`s, per `PROTOCOL.md` §7: a single-use code that
//! lives for five minutes, at most five failed proofs per minute, and an
//! approval callback. Time is passed in as `now_ms`.

use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;

use data_encoding::{BASE32_NOPAD, BASE64};
use maul_identity::{verify_pairing_proof, DeviceCert};
use thiserror::Error;

/// How long a pairing code stays valid.
pub const CODE_TTL_MS: u64 = 5 * 60 * 1000;
const MAX_FAILURES: usize = 5;
const FAILURE_WINDOW_MS: u64 = 60 * 1000;

/// Why a `pair_request` was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PairingError {
    /// Too many failed proofs in the last minute.
    #[error("too many failed pairing attempts")]
    RateLimited {
        /// When to try again.
        retry_after_ms: u64,
    },
    /// No code is outstanding: none was made, it expired, or it was used.
    #[error("no pairing code is active; ask the hub for a new one")]
    NoActiveCode,
    /// The proof does not match the code.
    #[error("pairing proof does not match the code")]
    BadProof,
    /// The device certificate is unusable.
    #[error("invalid device certificate: {0}")]
    BadCert(&'static str),
    /// The person at the hub said no.
    #[error("pairing was not approved")]
    Denied,
}

/// What the hub knows about the request it is deciding.
#[derive(Debug, Clone, Copy)]
pub struct PairingAttempt<'a> {
    /// The base64 `device_cert` field, exactly as received.
    pub device_cert: &'a str,
    /// The base64 `proof` field.
    pub proof: &'a str,
    /// The node ID of the connection the request arrived on.
    pub remote_node_id: &'a str,
    /// The hub's owner, which the certificate must already name.
    pub owner_id: &'a str,
}

struct Code {
    value: String,
    expires_at_ms: u64,
}

#[derive(Default)]
struct State {
    /// The hub's own code, from [`PairingHost::new_code`].
    code: Option<Code>,
    /// Codes made elsewhere, from [`PairingHost::offer_code`].
    offered: Vec<Code>,
    /// Offered codes that were used, so offering one again does nothing.
    spent: HashSet<String>,
    failures: VecDeque<u64>,
}

/// A random 128-bit pairing code in base32.
///
/// ```
/// assert_eq!(maul_hub::random_code().len(), 26);
/// ```
pub fn random_code() -> String {
    let bytes: [u8; 16] = rand::random();
    BASE32_NOPAD.encode(&bytes)
}

/// The hub's pairing state.
///
/// ```
/// let host = maul_hub::PairingHost::default();
/// let code = host.new_code(0);
/// assert_eq!(code.len(), 26); // 128 bits, base32
/// ```
#[derive(Default)]
pub struct PairingHost(Mutex<State>);

impl PairingHost {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // A panic while holding this lock leaves nothing half-written.
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Makes a fresh code, replacing any outstanding one.
    ///
    /// ```
    /// let host = maul_hub::PairingHost::default();
    /// assert_ne!(host.new_code(0), host.new_code(0));
    /// ```
    pub fn new_code(&self, now_ms: u64) -> String {
        let value = random_code();
        self.state().code = Some(Code {
            value: value.clone(),
            expires_at_ms: now_ms + CODE_TTL_MS,
        });
        value
    }

    /// Accepts a code made with [`random_code`] until `expires_at_ms`, and
    /// for at most [`CODE_TTL_MS`]. A code that was already used stays used.
    ///
    /// ```
    /// let host = maul_hub::PairingHost::default();
    /// let code = maul_hub::random_code();
    /// host.offer_code(&code, 1_000, 0);
    /// assert!(host.is_outstanding(&code, 999));
    /// assert!(!host.is_outstanding(&code, 1_000));
    /// ```
    pub fn offer_code(&self, code: &str, expires_at_ms: u64, now_ms: u64) {
        let mut state = self.state();
        if state.spent.contains(code) || state.offered.iter().any(|c| c.value == code) {
            return;
        }
        state.offered.push(Code {
            value: code.to_string(),
            expires_at_ms: expires_at_ms.min(now_ms + CODE_TTL_MS),
        });
    }

    /// Whether `code` can still be used to pair.
    pub fn is_outstanding(&self, code: &str, now_ms: u64) -> bool {
        let state = self.state();
        let found = state.code.iter().chain(&state.offered);
        found
            .filter(|c| c.value == code)
            .any(|c| now_ms < c.expires_at_ms)
    }

    /// Checks the rate limit and proof, and destroys the code on success,
    /// so no second request can use it even while the first one waits for
    /// approval. Returns the code that was used.
    fn consume(&self, attempt: &PairingAttempt<'_>, now_ms: u64) -> Result<String, PairingError> {
        let mut state = self.state();
        while state
            .failures
            .front()
            .is_some_and(|&at| now_ms >= at + FAILURE_WINDOW_MS)
        {
            state.failures.pop_front();
        }
        if state.failures.len() >= MAX_FAILURES {
            let oldest = state.failures.front().copied().unwrap_or(now_ms);
            return Err(PairingError::RateLimited {
                retry_after_ms: (oldest + FAILURE_WINDOW_MS).saturating_sub(now_ms),
            });
        }
        state.code = state.code.take().filter(|c| now_ms < c.expires_at_ms);
        state.offered.retain(|c| now_ms < c.expires_at_ms);
        let outcome = if state.code.is_none() && state.offered.is_empty() {
            Err(PairingError::NoActiveCode)
        } else {
            BASE64
                .decode(attempt.proof.as_bytes())
                .ok()
                .and_then(|proof| {
                    let codes = state.code.iter().chain(&state.offered);
                    codes
                        .map(|code| &code.value)
                        .find(|code| verify_pairing_proof(code, attempt.device_cert, &proof))
                        .cloned()
                })
                .ok_or(PairingError::BadProof)
        };
        match &outcome {
            Ok(used) => {
                state.code = state.code.take().filter(|c| c.value != *used);
                state.offered.retain(|c| c.value != *used);
                state.spent.insert(used.clone());
            }
            Err(_) => state.failures.push_back(now_ms),
        }
        outcome
    }

    /// Decides one request. `approve` is asked only after the proof and
    /// certificate check out, and may block on a person; it is told which
    /// code was used. On success the returned certificate still needs the
    /// owner's signature.
    ///
    /// ```
    /// # use maul_hub::{PairingAttempt, PairingError, PairingHost};
    /// let host = PairingHost::default();
    /// let attempt = PairingAttempt {
    ///     device_cert: "", proof: "", remote_node_id: "n", owner_id: "o_1",
    /// };
    /// assert_eq!(host.decide(&attempt, 0, |_, _| true), Err(PairingError::NoActiveCode));
    /// ```
    pub fn decide(
        &self,
        attempt: &PairingAttempt<'_>,
        now_ms: u64,
        approve: impl FnOnce(&DeviceCert, &str) -> bool,
    ) -> Result<DeviceCert, PairingError> {
        let code = self.consume(attempt, now_ms)?;
        let cert: DeviceCert = BASE64
            .decode(attempt.device_cert.as_bytes())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .ok_or(PairingError::BadCert("not a device certificate"))?;
        cert.verify_hw_sig()
            .map_err(|_| PairingError::BadCert("bad hardware signature"))?;
        cert.verify_node_id(attempt.remote_node_id)
            .map_err(|_| PairingError::BadCert("node id does not match this connection"))?;
        if cert.owner_id != attempt.owner_id {
            return Err(PairingError::BadCert("not made for this hub's owner"));
        }
        if !approve(&cert, &code) {
            return Err(PairingError::Denied);
        }
        Ok(cert)
    }
}

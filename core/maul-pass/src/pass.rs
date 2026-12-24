//! Issuing, attenuating and authorizing Biscuit-backed passes, per
//! `PROTOCOL.md` §5.

use std::time::Duration;

use biscuit_auth::builder::{AuthorizerBuilder, BiscuitBuilder, BlockBuilder};
use biscuit_auth::datalog::RunLimits;
use biscuit_auth::{Biscuit, PrivateKey, PublicKey};

/// `biscuit-auth`'s own `RunLimits::default()` budgets only 1ms of
/// Datalog execution time — tuned for a quiet machine, not a busy one.
/// Under real load (or a loaded CI runner — `biscuit-auth`'s own test
/// suite bumps this to 10s for exactly that reason), that default makes
/// `authorize()` spuriously reject a valid pass with a
/// "Reached Datalog execution limits" error. Our authority blocks are
/// small and fixed-shape, so a much larger budget costs nothing in the
/// normal case while removing this flakiness.
fn generous_limits() -> RunLimits {
    RunLimits {
        max_time: Duration::from_millis(100),
        ..RunLimits::default()
    }
}

use crate::error::PassError;
use crate::facts::PassFacts;

/// The operation an `infer`/`embed` request is making, per `PROTOCOL.md`
/// §5's `operation("infer"|"embed")` ambient fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    Infer,
    Embed,
}

impl Operation {
    fn as_datalog_str(self) -> &'static str {
        match self {
            Operation::Infer => "infer",
            Operation::Embed => "embed",
        }
    }
}

/// What the master actually observes about the current request and
/// connection, fed to the Biscuit authorizer as ambient facts.
pub struct AuthorizationRequest<'a> {
    /// RFC 3339 "now", per the caller's clock. Taken explicitly (not read
    /// from the system clock in this crate) so callers — and tests — fully
    /// control it.
    pub now: &'a str,
    /// This hub's own device ID.
    pub resource: &'a str,
    pub operation: Operation,
    /// The already-resolved model ID. Callers must resolve `"auto"` to a
    /// concrete model before calling this — routing is `maul-router`'s job
    /// (G1.6), not this crate's.
    pub model: &'a str,
    /// The connecting device's `device_id`, or an app pass's app-key ID.
    pub connecting_id: &'a str,
    /// The connecting app's `app_id`, if this is an app-pass connection.
    pub connecting_app_id: Option<&'a str>,
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn owner_key_provider(owner_public_key: &[u8; 32]) -> Result<PublicKey, PassError> {
    PublicKey::from_bytes(owner_public_key, biscuit_auth::builder::Algorithm::Ed25519)
        .map_err(|e| PassError::InvalidToken(e.to_string()))
}

/// Issues a new pass: builds and signs a Biscuit token whose authority
/// block is `facts`' Datalog rendering.
pub fn issue(facts: &PassFacts, owner_secret_bytes: &[u8; 32]) -> Result<Vec<u8>, PassError> {
    facts.validate()?;
    let root_key = PrivateKey::from_bytes(
        owner_secret_bytes,
        biscuit_auth::builder::Algorithm::Ed25519,
    )
    .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    let biscuit = BiscuitBuilder::new()
        .code(facts.authority_block_source())
        .map_err(|e| PassError::InvalidToken(e.to_string()))?
        .build(&root_key)
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    biscuit
        .to_vec()
        .map_err(|e| PassError::InvalidToken(e.to_string()))
}

/// Attenuates (narrows) an existing pass by appending a new block of
/// Datalog `checks` — never facts that could widen access, since this
/// crate's authorizer only ever trusts the authority block and its own
/// ambient facts (see `facts.rs`'s doc comment). The caller's private key
/// is never needed for this.
pub fn attenuate(
    pass_bytes: &[u8],
    owner_public_key: &[u8; 32],
    checks: &str,
) -> Result<Vec<u8>, PassError> {
    let key = owner_key_provider(owner_public_key)?;
    let biscuit =
        Biscuit::from(pass_bytes, key).map_err(|e| PassError::InvalidToken(e.to_string()))?;
    let block = BlockBuilder::new()
        .code(checks)
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    let attenuated = biscuit
        .append(block)
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    attenuated
        .to_vec()
        .map_err(|e| PassError::InvalidToken(e.to_string()))
}

/// Verifies `pass_bytes` chains to `owner_public_key` and authorizes
/// `request`, enforcing every check the pass's authority block carries
/// (expiry, grantee, resource, model allow-list, app ID) plus revocation.
/// Returns the pass ID the owner signed, for looking up its limits.
pub fn authorize(
    pass_bytes: &[u8],
    owner_public_key: &[u8; 32],
    request: &AuthorizationRequest,
    revoked_pass_ids: impl IntoIterator<Item = impl AsRef<str>>,
) -> Result<String, PassError> {
    let key = owner_key_provider(owner_public_key)?;
    let biscuit =
        Biscuit::from(pass_bytes, key).map_err(|e| PassError::InvalidToken(e.to_string()))?;

    let mut authorizer = AuthorizerBuilder::new();
    authorizer = authorizer
        .code(format!("time({});", request.now))
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    authorizer = authorizer
        .code(format!("resource({});", quote(request.resource)))
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    authorizer = authorizer
        .code(format!(
            "operation({});",
            quote(request.operation.as_datalog_str())
        ))
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    authorizer = authorizer
        .code(format!("model({});", quote(request.model)))
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    authorizer = authorizer
        .code(format!("connecting_id({});", quote(request.connecting_id)))
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    if let Some(app_id) = request.connecting_app_id {
        authorizer = authorizer
            .code(format!("connecting_app_id({});", quote(app_id)))
            .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    }
    for pass_id in revoked_pass_ids {
        authorizer = authorizer
            .code(format!("revoked({});", quote(pass_id.as_ref())))
            .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    }
    authorizer = authorizer
        .code("deny if pass_id($p), revoked($p);\nallow if true;")
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    authorizer = authorizer.set_limits(generous_limits());

    let mut authorizer = authorizer
        .build(&biscuit)
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    authorizer
        .authorize()
        .map_err(|e| PassError::NotAuthorized(e.to_string()))?;
    // Only the owner-signed block is asked, not blocks a holder appended.
    let ids: Vec<(String,)> = authorizer
        .query("id($p) <- pass_id($p)")
        .map_err(|e| PassError::InvalidToken(e.to_string()))?;
    match ids.as_slice() {
        [(id,)] => Ok(id.clone()),
        _ => Err(PassError::InvalidFacts("expected exactly one pass_id")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::{PassKind, Tools};

    fn owner_keys() -> ([u8; 32], [u8; 32]) {
        let owner = maul_identity::OwnerRoot::generate();
        (owner.secret_bytes(), owner.public_key())
    }

    fn owner_pass(resource: &str) -> PassFacts {
        PassFacts {
            pass_id: "p_owner_1".into(),
            kind: PassKind::Owner,
            issuer: "o_1".into(),
            grantee: "d_1".into(),
            resource: resource.into(),
            expires: "2027-01-01T00:00:00Z".into(),
            model_allow: None,
            rate_per_min: None,
            daily_requests: None,
            daily_seconds: None,
            tools: None,
            app_id: None,
        }
    }

    fn base_request<'a>(now: &'a str, resource: &'a str) -> AuthorizationRequest<'a> {
        AuthorizationRequest {
            now,
            resource,
            operation: Operation::Infer,
            model: "balanced-8b-q4",
            connecting_id: "d_1",
            connecting_app_id: None,
        }
    }

    #[test]
    fn a_holder_cannot_claim_another_pass_id() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        let request = base_request("2026-12-20T00:00:00Z", "d_hub");
        let forged = attenuate(&pass, &public, "pass_id(\"p_other\");").unwrap();
        for pass in [pass, forged] {
            let id = authorize(&pass, &public, &request, Vec::<String>::new()).unwrap();
            assert_eq!(id, "p_owner_1");
        }
    }

    #[test]
    fn valid_pass_authorizes() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        let request = base_request("2026-12-20T00:00:00Z", "d_hub");
        authorize(&pass, &public, &request, Vec::<String>::new()).unwrap();
    }

    #[test]
    fn expired_pass_is_rejected() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        let request = base_request("2027-06-01T00:00:00Z", "d_hub");
        assert!(authorize(&pass, &public, &request, Vec::<String>::new()).is_err());
    }

    #[test]
    fn wrong_hub_is_rejected() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        let request = base_request("2026-12-20T00:00:00Z", "d_other_hub");
        assert!(authorize(&pass, &public, &request, Vec::<String>::new()).is_err());
    }

    #[test]
    fn owner_wildcard_resource_allows_any_hub() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("*"), &secret).unwrap();
        for hub in ["d_hub_a", "d_hub_b"] {
            let request = base_request("2026-12-20T00:00:00Z", hub);
            authorize(&pass, &public, &request, Vec::<String>::new()).unwrap();
        }
    }

    #[test]
    fn wrong_grantee_is_rejected() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        let mut request = base_request("2026-12-20T00:00:00Z", "d_hub");
        request.connecting_id = "d_someone_else";
        assert!(authorize(&pass, &public, &request, Vec::<String>::new()).is_err());
    }

    #[test]
    fn wrong_app_is_rejected() {
        let (secret, public) = owner_keys();
        let facts = PassFacts {
            pass_id: "p_app_1".into(),
            kind: PassKind::App,
            issuer: "o_1".into(),
            grantee: "ak_1".into(),
            resource: "d_hub".into(),
            expires: "2027-01-01T00:00:00Z".into(),
            model_allow: None,
            rate_per_min: None,
            daily_requests: None,
            daily_seconds: None,
            tools: Some(Tools::None),
            app_id: Some("com.example.journal".into()),
        };
        let pass = issue(&facts, &secret).unwrap();
        let mut request = base_request("2026-12-20T00:00:00Z", "d_hub");
        request.connecting_id = "ak_1";
        request.connecting_app_id = Some("com.example.other");
        assert!(authorize(&pass, &public, &request, Vec::<String>::new()).is_err());

        let mut ok_request = base_request("2026-12-20T00:00:00Z", "d_hub");
        ok_request.connecting_id = "ak_1";
        ok_request.connecting_app_id = Some("com.example.journal");
        authorize(&pass, &public, &ok_request, Vec::<String>::new()).unwrap();
    }

    #[test]
    fn model_not_allowed_is_rejected() {
        let (secret, public) = owner_keys();
        let mut facts = owner_pass("d_hub");
        facts.model_allow = Some(vec!["balanced-8b-q4".into()]);
        let pass = issue(&facts, &secret).unwrap();

        let mut request = base_request("2026-12-20T00:00:00Z", "d_hub");
        request.model = "other-model";
        assert!(authorize(&pass, &public, &request, Vec::<String>::new()).is_err());

        let mut ok_request = base_request("2026-12-20T00:00:00Z", "d_hub");
        ok_request.model = "balanced-8b-q4";
        authorize(&pass, &public, &ok_request, Vec::<String>::new()).unwrap();
    }

    #[test]
    fn revoked_pass_is_rejected() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        let request = base_request("2026-12-20T00:00:00Z", "d_hub");
        assert!(authorize(&pass, &public, &request, ["p_owner_1"]).is_err());
        authorize(&pass, &public, &request, Vec::<String>::new()).unwrap();
    }

    #[test]
    fn attenuated_widening_attempt_is_rejected() {
        let (secret, public) = owner_keys();
        let mut facts = owner_pass("d_hub");
        facts.model_allow = Some(vec!["balanced-8b-q4".into()]);
        let pass = issue(&facts, &secret).unwrap();

        // A holder appends a block claiming a wider model allow-list. Since
        // the authorizer only trusts the authority block by default, this
        // must not actually widen access.
        let widened = attenuate(&pass, &public, "model_allow(\"other-model\");").unwrap();

        let mut request = base_request("2026-12-20T00:00:00Z", "d_hub");
        request.model = "other-model";
        assert!(authorize(&widened, &public, &request, Vec::<String>::new()).is_err());

        let mut ok_request = base_request("2026-12-20T00:00:00Z", "d_hub");
        ok_request.model = "balanced-8b-q4";
        authorize(&widened, &public, &ok_request, Vec::<String>::new()).unwrap();
    }

    #[test]
    fn attenuation_can_narrow_resource() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("*"), &secret).unwrap();
        let narrowed = attenuate(&pass, &public, "check if resource(\"d_hub_a\");").unwrap();

        let allowed = base_request("2026-12-20T00:00:00Z", "d_hub_a");
        authorize(&narrowed, &public, &allowed, Vec::<String>::new()).unwrap();

        let blocked = base_request("2026-12-20T00:00:00Z", "d_hub_b");
        assert!(authorize(&narrowed, &public, &blocked, Vec::<String>::new()).is_err());
    }

    #[test]
    fn wrong_root_key_is_rejected() {
        let (secret, _public) = owner_keys();
        let (_other_secret, other_public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        let request = base_request("2026-12-20T00:00:00Z", "d_hub");
        assert!(authorize(&pass, &other_public, &request, Vec::<String>::new()).is_err());
    }

    #[test]
    fn clock_skew_around_expiry_boundary() {
        let (secret, public) = owner_keys();
        let pass = issue(&owner_pass("d_hub"), &secret).unwrap();
        // 5 minutes before expiry: still valid.
        let before = base_request("2026-12-31T23:55:00Z", "d_hub");
        // 5 minutes after expiry: rejected.
        let after = base_request("2027-01-01T00:05:00Z", "d_hub");
        authorize(&pass, &public, &before, Vec::<String>::new()).unwrap();
        assert!(authorize(&pass, &public, &after, Vec::<String>::new()).is_err());
    }
}

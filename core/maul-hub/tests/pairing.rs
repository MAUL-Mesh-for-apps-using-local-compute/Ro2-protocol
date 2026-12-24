//! G2.3 acceptance checks for the pairing rules.

use data_encoding::BASE64;
use maul_hub::{PairingAttempt, PairingError, PairingHost, CODE_TTL_MS};
use maul_identity::{pairing_proof, DeviceCert, OwnerRoot, SoftwareSigner};
use maul_proto::Platform;

fn cert(node_id: &str, owner_id: &str) -> String {
    let cert = DeviceCert::create(
        "d_1",
        "Phone",
        Platform::Ios,
        node_id,
        owner_id,
        "2026-01-01T00:00:00Z",
        &SoftwareSigner::generate(),
        &OwnerRoot::generate(),
    );
    BASE64.encode(&serde_json::to_vec(&cert).unwrap())
}

fn decide(
    host: &PairingHost,
    code: &str,
    cert: &str,
    now_ms: u64,
    approve: bool,
) -> Result<(), PairingError> {
    let proof = BASE64.encode(&pairing_proof(code, cert));
    let attempt = PairingAttempt {
        device_cert: cert,
        proof: &proof,
        remote_node_id: "node",
        owner_id: "o_hub",
    };
    host.decide(&attempt, now_ms, |_, _| approve).map(|_| ())
}

#[test]
fn valid_pairing_succeeds_once() {
    let host = PairingHost::default();
    let code = host.new_code(0);
    let cert = cert("node", "o_hub");
    assert_eq!(decide(&host, &code, &cert, 1, true), Ok(()));
    assert_eq!(
        decide(&host, &code, &cert, 2, true),
        Err(PairingError::NoActiveCode),
        "a reused code must fail"
    );
}

#[test]
fn wrong_hmac_fails_and_leaves_the_code_usable() {
    let host = PairingHost::default();
    let code = host.new_code(0);
    let cert = cert("node", "o_hub");
    assert_eq!(
        decide(&host, "WRONG", &cert, 1, true),
        Err(PairingError::BadProof)
    );
    assert_eq!(decide(&host, &code, &cert, 2, true), Ok(()));
}

#[test]
fn sixth_attempt_in_a_minute_is_rejected() {
    let host = PairingHost::default();
    let code = host.new_code(0);
    let cert = cert("node", "o_hub");
    for at in 0..5 {
        assert_eq!(
            decide(&host, "WRONG", &cert, at, true),
            Err(PairingError::BadProof)
        );
    }
    // Even with the right code.
    assert_eq!(
        decide(&host, &code, &cert, 10, true),
        Err(PairingError::RateLimited {
            retry_after_ms: 59_990
        })
    );
    assert_eq!(decide(&host, &code, &cert, 60_000, true), Ok(()));
}

#[test]
fn code_expires_after_five_minutes() {
    let host = PairingHost::default();
    let cert = cert("node", "o_hub");
    let code = host.new_code(0);
    assert_eq!(
        decide(&host, &code, &cert, CODE_TTL_MS, true),
        Err(PairingError::NoActiveCode)
    );
    let code = host.new_code(0);
    assert_eq!(decide(&host, &code, &cert, CODE_TTL_MS - 1, true), Ok(()));
}

#[test]
fn denial_uses_up_the_code() {
    let host = PairingHost::default();
    let code = host.new_code(0);
    let cert = cert("node", "o_hub");
    assert_eq!(
        decide(&host, &code, &cert, 1, false),
        Err(PairingError::Denied)
    );
    assert_eq!(
        decide(&host, &code, &cert, 2, true),
        Err(PairingError::NoActiveCode)
    );
}

#[test]
fn certs_for_another_connection_or_owner_are_refused_without_asking() {
    for cert in [cert("other-node", "o_hub"), cert("node", "o_other")] {
        let host = PairingHost::default();
        let code = host.new_code(0);
        assert!(matches!(
            decide(&host, &code, &cert, 1, true),
            Err(PairingError::BadCert(_))
        ));
    }
}

#[test]
fn an_offered_code_works_once_beside_the_hubs_own_and_names_itself() {
    let host = PairingHost::default();
    let cert = cert("node", "o_hub");
    let own = host.new_code(0);
    let guest = maul_hub::random_code();
    host.offer_code(&guest, u64::MAX, 0);
    assert!(!host.is_outstanding(&guest, CODE_TTL_MS), "capped");

    assert_eq!(
        decide(&host, &guest, &cert, 1, false),
        Err(PairingError::Denied)
    );
    assert!(!host.is_outstanding(&guest, 1));
    host.offer_code(&guest, u64::MAX, 1);
    assert_eq!(
        decide(&host, &guest, &cert, 2, true),
        Err(PairingError::BadProof)
    );
    assert_eq!(decide(&host, &own, &cert, 3, true), Ok(()));
}

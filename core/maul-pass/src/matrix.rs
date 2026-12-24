//! The `GATES.md` G1.3 table-driven acceptance test: at least 25 cases
//! across expired, wrong hub, wrong grantee, wrong app, model not allowed,
//! attenuated widening attempts, revoked, and clock skew ±5 min — each
//! case asserting whether authorization should succeed or fail.

#[cfg(test)]
mod tests {
    use crate::facts::{PassFacts, PassKind, Tools};
    use crate::pass::{attenuate, authorize, issue, AuthorizationRequest, Operation};

    fn owner() -> ([u8; 32], [u8; 32]) {
        let owner = maul_identity::OwnerRoot::generate();
        (owner.secret_bytes(), owner.public_key())
    }

    fn base_facts(kind: PassKind, resource: &str, expires: &str) -> PassFacts {
        PassFacts {
            pass_id: "p_matrix".into(),
            kind,
            issuer: "o_matrix".into(),
            grantee: "d_matrix".into(),
            resource: resource.into(),
            expires: expires.into(),
            model_allow: None,
            rate_per_min: None,
            daily_requests: None,
            daily_seconds: None,
            tools: None,
            app_id: None,
        }
    }

    fn req<'a>(
        now: &'a str,
        resource: &'a str,
        connecting_id: &'a str,
    ) -> AuthorizationRequest<'a> {
        AuthorizationRequest {
            now,
            resource,
            operation: Operation::Infer,
            model: "balanced-8b-q4",
            connecting_id,
            connecting_app_id: None,
        }
    }

    type Case = (&'static str, bool, fn() -> bool);

    fn run(name: &str, expected_ok: bool, actual_ok: bool, failures: &mut Vec<String>) {
        if actual_ok != expected_ok {
            failures.push(format!(
                "{name}: expected authorization to {}, but it did not",
                if expected_ok { "succeed" } else { "fail" }
            ));
        }
    }

    #[test]
    fn acceptance_matrix() {
        let cases: Vec<Case> = vec![
            ("owner pass, valid", true, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_hub", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            ("owner pass, expired", false, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2027-06-01T00:00:00Z", "d_hub", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            (
                "owner pass, exactly at expiry boundary (inclusive)",
                true,
                || {
                    let (secret, public) = owner();
                    let pass = issue(
                        &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                        &secret,
                    )
                    .unwrap();
                    authorize(
                        &pass,
                        &public,
                        &req("2027-01-01T00:00:00Z", "d_hub", "d_matrix"),
                        Vec::<String>::new(),
                    )
                    .is_ok()
                },
            ),
            ("owner pass, 1s after expiry boundary", false, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2027-01-01T00:00:01Z", "d_hub", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            (
                "owner pass, clock skew -5min before expiry still valid",
                true,
                || {
                    let (secret, public) = owner();
                    let pass = issue(
                        &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                        &secret,
                    )
                    .unwrap();
                    authorize(
                        &pass,
                        &public,
                        &req("2026-12-31T23:55:00Z", "d_hub", "d_matrix"),
                        Vec::<String>::new(),
                    )
                    .is_ok()
                },
            ),
            (
                "owner pass, clock skew +5min after expiry rejected",
                false,
                || {
                    let (secret, public) = owner();
                    let pass = issue(
                        &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                        &secret,
                    )
                    .unwrap();
                    authorize(
                        &pass,
                        &public,
                        &req("2027-01-01T00:05:00Z", "d_hub", "d_matrix"),
                        Vec::<String>::new(),
                    )
                    .is_ok()
                },
            ),
            ("owner pass, wrong hub", false, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_other_hub", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            ("owner pass, wildcard resource allows hub A", true, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "*", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_hub_a", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            ("owner pass, wildcard resource allows hub B", true, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "*", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_hub_b", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            ("owner pass, wrong grantee", false, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_hub", "d_impostor"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            ("owner pass, wrong root key", false, || {
                let (secret, _public) = owner();
                let (_other_secret, other_public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &other_public,
                    &req("2026-12-20T00:00:00Z", "d_hub", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            ("owner pass, tampered token bytes", false, || {
                let (secret, public) = owner();
                let mut pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                let last = pass.len() - 1;
                pass[last] ^= 0xFF;
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_hub", "d_matrix"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            ("owner pass, revoked", false, || {
                let (secret, public) = owner();
                let pass = issue(
                    &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                    &secret,
                )
                .unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_hub", "d_matrix"),
                    ["p_matrix"],
                )
                .is_ok()
            }),
            (
                "owner pass, not revoked (control for the above)",
                true,
                || {
                    let (secret, public) = owner();
                    let pass = issue(
                        &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                        &secret,
                    )
                    .unwrap();
                    authorize(
                        &pass,
                        &public,
                        &req("2026-12-20T00:00:00Z", "d_hub", "d_matrix"),
                        ["p_some_other_pass"],
                    )
                    .is_ok()
                },
            ),
            ("app pass, valid", true, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::App, "d_hub", "2027-01-01T00:00:00Z");
                facts.grantee = "ak_1".into();
                facts.app_id = Some("com.example.journal".into());
                let pass = issue(&facts, &secret).unwrap();
                let mut r = req("2026-12-20T00:00:00Z", "d_hub", "ak_1");
                r.connecting_app_id = Some("com.example.journal");
                authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
            }),
            ("app pass, wrong app", false, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::App, "d_hub", "2027-01-01T00:00:00Z");
                facts.grantee = "ak_1".into();
                facts.app_id = Some("com.example.journal".into());
                let pass = issue(&facts, &secret).unwrap();
                let mut r = req("2026-12-20T00:00:00Z", "d_hub", "ak_1");
                r.connecting_app_id = Some("com.example.other");
                authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
            }),
            ("app pass, missing app id on the connection", false, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::App, "d_hub", "2027-01-01T00:00:00Z");
                facts.grantee = "ak_1".into();
                facts.app_id = Some("com.example.journal".into());
                let pass = issue(&facts, &secret).unwrap();
                let r = req("2026-12-20T00:00:00Z", "d_hub", "ak_1");
                authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
            }),
            ("app pass, wrong grantee (app key)", false, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::App, "d_hub", "2027-01-01T00:00:00Z");
                facts.grantee = "ak_1".into();
                facts.app_id = Some("com.example.journal".into());
                let pass = issue(&facts, &secret).unwrap();
                let mut r = req("2026-12-20T00:00:00Z", "d_hub", "ak_2");
                r.connecting_app_id = Some("com.example.journal");
                authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
            }),
            ("guest pass, valid with allowed model", true, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::Guest, "d_hub", "2027-01-01T00:00:00Z");
                facts.grantee = "o_guest".into();
                facts.model_allow = Some(vec!["fast-3b-q4".into()]);
                let pass = issue(&facts, &secret).unwrap();
                let mut r = req("2026-12-20T00:00:00Z", "d_hub", "o_guest");
                r.model = "fast-3b-q4";
                authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
            }),
            ("guest pass, model not allowed", false, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::Guest, "d_hub", "2027-01-01T00:00:00Z");
                facts.grantee = "o_guest".into();
                facts.model_allow = Some(vec!["fast-3b-q4".into()]);
                let pass = issue(&facts, &secret).unwrap();
                let mut r = req("2026-12-20T00:00:00Z", "d_hub", "o_guest");
                r.model = "balanced-8b-q4";
                authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
            }),
            (
                "guest pass without model_allow permits any model",
                true,
                || {
                    let (secret, public) = owner();
                    let mut facts = base_facts(PassKind::Guest, "d_hub", "2027-01-01T00:00:00Z");
                    facts.grantee = "o_guest".into();
                    let pass = issue(&facts, &secret).unwrap();
                    let mut r = req("2026-12-20T00:00:00Z", "d_hub", "o_guest");
                    r.model = "literally-anything";
                    authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
                },
            ),
            ("guest pass, expired", false, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::Guest, "d_hub", "2026-12-21T00:00:00Z");
                facts.grantee = "o_guest".into();
                let pass = issue(&facts, &secret).unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-22T00:00:00Z", "d_hub", "o_guest"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            (
                "attenuation attempt to widen model_allow is still rejected",
                false,
                || {
                    let (secret, public) = owner();
                    let mut facts = base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z");
                    facts.model_allow = Some(vec!["balanced-8b-q4".into()]);
                    let pass = issue(&facts, &secret).unwrap();
                    let widened =
                        attenuate(&pass, &public, "model_allow(\"forbidden-model\");").unwrap();
                    let mut r = req("2026-12-20T00:00:00Z", "d_hub", "d_matrix");
                    r.model = "forbidden-model";
                    authorize(&widened, &public, &r, Vec::<String>::new()).is_ok()
                },
            ),
            (
                "same widening attempt still honors the originally allowed model",
                true,
                || {
                    let (secret, public) = owner();
                    let mut facts = base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z");
                    facts.model_allow = Some(vec!["balanced-8b-q4".into()]);
                    let pass = issue(&facts, &secret).unwrap();
                    let widened =
                        attenuate(&pass, &public, "model_allow(\"forbidden-model\");").unwrap();
                    let mut r = req("2026-12-20T00:00:00Z", "d_hub", "d_matrix");
                    r.model = "balanced-8b-q4";
                    authorize(&widened, &public, &r, Vec::<String>::new()).is_ok()
                },
            ),
            (
                "attenuation attempt to widen a wildcard-like resource claim is rejected",
                false,
                || {
                    let (secret, public) = owner();
                    let pass = issue(
                        &base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z"),
                        &secret,
                    )
                    .unwrap();
                    // Holder appends a block asserting the check passes for any
                    // resource by adding a permissive-looking rule; it must not
                    // override the authority block's own check.
                    let widened = attenuate(&pass, &public, "resource(\"d_other_hub\");").unwrap();
                    authorize(
                        &widened,
                        &public,
                        &req("2026-12-20T00:00:00Z", "d_other_hub", "d_matrix"),
                        Vec::<String>::new(),
                    )
                    .is_ok()
                },
            ),
            (
                "attenuation can narrow a wildcard resource to one hub (allowed hub)",
                true,
                || {
                    let (secret, public) = owner();
                    let pass = issue(
                        &base_facts(PassKind::Owner, "*", "2027-01-01T00:00:00Z"),
                        &secret,
                    )
                    .unwrap();
                    let narrowed =
                        attenuate(&pass, &public, "check if resource(\"d_hub_a\");").unwrap();
                    authorize(
                        &narrowed,
                        &public,
                        &req("2026-12-20T00:00:00Z", "d_hub_a", "d_matrix"),
                        Vec::<String>::new(),
                    )
                    .is_ok()
                },
            ),
            (
                "attenuation can narrow a wildcard resource to one hub (other hub rejected)",
                false,
                || {
                    let (secret, public) = owner();
                    let pass = issue(
                        &base_facts(PassKind::Owner, "*", "2027-01-01T00:00:00Z"),
                        &secret,
                    )
                    .unwrap();
                    let narrowed =
                        attenuate(&pass, &public, "check if resource(\"d_hub_a\");").unwrap();
                    authorize(
                        &narrowed,
                        &public,
                        &req("2026-12-20T00:00:00Z", "d_hub_b", "d_matrix"),
                        Vec::<String>::new(),
                    )
                    .is_ok()
                },
            ),
            ("service pass, valid", true, || {
                let (secret, public) = owner();
                let mut facts = base_facts(PassKind::Service, "d_hub", "2027-01-01T00:00:00Z");
                facts.grantee = "svc_sync".into();
                let pass = issue(&facts, &secret).unwrap();
                authorize(
                    &pass,
                    &public,
                    &req("2026-12-20T00:00:00Z", "d_hub", "svc_sync"),
                    Vec::<String>::new(),
                )
                .is_ok()
            }),
            (
                "embed operation is authorized the same as infer for an allowed model",
                true,
                || {
                    let (secret, public) = owner();
                    let mut facts = base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z");
                    facts.model_allow = Some(vec!["embed-model".into()]);
                    let pass = issue(&facts, &secret).unwrap();
                    let mut r = req("2026-12-20T00:00:00Z", "d_hub", "d_matrix");
                    r.operation = Operation::Embed;
                    r.model = "embed-model";
                    authorize(&pass, &public, &r, Vec::<String>::new()).is_ok()
                },
            ),
            (
                "structural rate/daily/tools fields don't block an otherwise-valid request",
                true,
                || {
                    let (secret, public) = owner();
                    let mut facts = base_facts(PassKind::Owner, "d_hub", "2027-01-01T00:00:00Z");
                    facts.rate_per_min = Some(20);
                    facts.daily_seconds = Some(7200);
                    facts.tools = Some(Tools::All);
                    let pass = issue(&facts, &secret).unwrap();
                    authorize(
                        &pass,
                        &public,
                        &req("2026-12-20T00:00:00Z", "d_hub", "d_matrix"),
                        Vec::<String>::new(),
                    )
                    .is_ok()
                },
            ),
        ];

        assert!(
            cases.len() >= 25,
            "GATES.md requires at least 25 cases; this matrix has {}",
            cases.len()
        );

        let mut failures = Vec::new();
        for (name, expected_ok, case_fn) in &cases {
            run(name, *expected_ok, case_fn(), &mut failures);
        }
        assert!(
            failures.is_empty(),
            "failing cases:\n{}",
            failures.join("\n")
        );
    }
}

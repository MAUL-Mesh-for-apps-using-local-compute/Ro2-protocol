//! A pass's authority-block facts, per `PROTOCOL.md` §5. Mirrors
//! `spec/schemas/pass_facts.schema.json`.

use serde::{Deserialize, Serialize};

use crate::error::PassError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassKind {
    Owner,
    App,
    Guest,
    Service,
}

impl PassKind {
    fn as_datalog_str(self) -> &'static str {
        match self {
            PassKind::Owner => "owner",
            PassKind::App => "app",
            PassKind::Guest => "guest",
            PassKind::Service => "service",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tools {
    None,
    All,
}

impl Tools {
    fn as_datalog_str(self) -> &'static str {
        match self {
            Tools::None => "none",
            Tools::All => "all",
        }
    }
}

/// A pass's authority-block facts: what a Biscuit token signed from these
/// facts grants, before any attenuation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassFacts {
    pub pass_id: String,
    pub kind: PassKind,
    pub issuer: String,
    pub grantee: String,
    /// A hub's device ID, or `"*"` — valid only for `kind: Owner`, per
    /// `PROTOCOL.md` §5 ("`\"*\"` only for owner passes across own hubs").
    pub resource: String,
    /// RFC 3339 timestamp, kept as an opaque string; the Biscuit Datalog
    /// parser understands date literals directly, so no date library is
    /// needed in this crate.
    pub expires: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_allow: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_per_min: Option<u32>,
    /// Requests per UTC day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_requests: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daily_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Tools>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
}

impl PassFacts {
    /// Checks the structural rules `PROTOCOL.md` §5 states in prose: an
    /// `app_id` is required for (and only meaningful for) `kind: App`; the
    /// wildcard resource `"*"` is only valid for `kind: Owner`.
    pub fn validate(&self) -> Result<(), PassError> {
        if self.kind == PassKind::App && self.app_id.is_none() {
            return Err(PassError::InvalidFacts("app passes require app_id"));
        }
        if self.kind != PassKind::App && self.app_id.is_some() {
            return Err(PassError::InvalidFacts("only app passes may set app_id"));
        }
        if self.resource == "*" && self.kind != PassKind::Owner {
            return Err(PassError::InvalidFacts(
                "resource \"*\" is only valid for owner passes",
            ));
        }
        Ok(())
    }

    /// Renders this pass's authority-block Datalog source: its facts, plus
    /// the checks that make the grant self-enforcing (expiry; resource,
    /// grantee and app-id matching; model allow-listing). Embedding these
    /// checks in the authority block — rather than relying on application
    /// code alone — means they hold even against a token a holder has
    /// attenuated, since Biscuit's authorizer only trusts facts from the
    /// authority block and the authorizer itself by default (never from
    /// appended blocks), so an attenuated block can narrow this grant but
    /// never widen it.
    pub(crate) fn authority_block_source(&self) -> String {
        let mut src = String::new();
        push_fact(&mut src, "pass_id", &quote(&self.pass_id));
        push_fact(&mut src, "kind", &quote(self.kind.as_datalog_str()));
        push_fact(&mut src, "issuer", &quote(&self.issuer));
        push_fact(&mut src, "grantee", &quote(&self.grantee));
        push_fact(&mut src, "expires", &self.expires);
        src.push_str(&format!("check if time($t), $t <= {};\n", self.expires));
        src.push_str("check if grantee($g), connecting_id($g);\n");
        if self.resource != "*" {
            // Note: this check must NOT be paired with a same-named
            // `resource(...)` fact of our own in this block — that would
            // let the check trivially match against the grant's own fact
            // instead of the authorizer's ambient `resource(this hub)`
            // fact, defeating the check entirely. The hub ID is a ground
            // literal here deliberately, matched only against the ambient
            // fact.
            src.push_str(&format!("check if resource({});\n", quote(&self.resource)));
        }
        if let Some(model_allow) = &self.model_allow {
            for model in model_allow {
                push_fact(&mut src, "model_allow", &quote(model));
            }
            src.push_str("check if model($m), model_allow($m);\n");
        }
        if let Some(rate_per_min) = self.rate_per_min {
            push_fact(&mut src, "rate_per_min", &rate_per_min.to_string());
        }
        if let Some(daily_requests) = self.daily_requests {
            push_fact(&mut src, "daily_requests", &daily_requests.to_string());
        }
        if let Some(daily_seconds) = self.daily_seconds {
            push_fact(&mut src, "daily_seconds", &daily_seconds.to_string());
        }
        if let Some(tools) = self.tools {
            push_fact(&mut src, "tools", &quote(tools.as_datalog_str()));
        }
        if let Some(app_id) = &self.app_id {
            push_fact(&mut src, "app_id", &quote(app_id));
            src.push_str("check if app_id($a), connecting_app_id($a);\n");
        }
        src
    }
}

fn push_fact(src: &mut String, predicate: &str, value: &str) {
    src.push_str(predicate);
    src.push('(');
    src.push_str(value);
    src.push_str(");\n");
}

/// Quotes a string as a Biscuit Datalog string literal, escaping backslashes
/// and double quotes. Pass facts in this protocol are system-generated
/// opaque IDs, not arbitrary user text, so this minimal escaping is
/// sufficient; it exists so a stray `"` can't break out of the literal.
fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_pass_without_app_id_is_rejected() {
        let facts = PassFacts {
            pass_id: "p_1".into(),
            kind: PassKind::App,
            issuer: "o_1".into(),
            grantee: "ak_1".into(),
            resource: "d_1".into(),
            expires: "2027-01-01T00:00:00Z".into(),
            model_allow: None,
            rate_per_min: None,
            daily_requests: None,
            daily_seconds: None,
            tools: None,
            app_id: None,
        };
        assert!(facts.validate().is_err());
    }

    #[test]
    fn wildcard_resource_requires_owner_kind() {
        let facts = PassFacts {
            pass_id: "p_1".into(),
            kind: PassKind::Guest,
            issuer: "o_1".into(),
            grantee: "o_2".into(),
            resource: "*".into(),
            expires: "2027-01-01T00:00:00Z".into(),
            model_allow: None,
            rate_per_min: None,
            daily_requests: None,
            daily_seconds: None,
            tools: None,
            app_id: None,
        };
        assert!(facts.validate().is_err());
    }

    fn check_fixture_round_trips(json: &str) {
        let facts: PassFacts = serde_json::from_str(json).unwrap();
        facts.validate().unwrap();
        let reserialized = serde_json::to_value(&facts).unwrap();
        let original: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(reserialized, original);
    }

    #[test]
    fn pass_owner_fixture_round_trips() {
        check_fixture_round_trips(include_str!("../../../spec/examples/valid/pass_owner.json"));
    }

    #[test]
    fn pass_app_fixture_round_trips() {
        check_fixture_round_trips(include_str!("../../../spec/examples/valid/pass_app.json"));
    }

    #[test]
    fn pass_guest_fixture_round_trips() {
        check_fixture_round_trips(include_str!("../../../spec/examples/valid/pass_guest.json"));
    }
}

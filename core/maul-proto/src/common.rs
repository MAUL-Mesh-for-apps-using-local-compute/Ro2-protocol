//! Shared enums and the `v` envelope field, per `PROTOCOL.md` §1-§4.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The `"v": 1` field every Rule of Two v1 frame carries.
///
/// Serializes as the integer `1` and refuses to deserialize anything else
/// (including the string `"1"`), matching `common.schema.json`'s `const: 1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct V1;

impl Serialize for V1 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(1)
    }
}

impl<'de> Deserialize<'de> for V1 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let n = u8::deserialize(deserializer)?;
        if n == 1 {
            Ok(V1)
        } else {
            Err(serde::de::Error::custom(format!("expected v = 1, got {n}")))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sdk {
    Swift,
    Kotlin,
    Rust,
    Js,
    Python,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Macos,
    Ios,
    Android,
    Linux,
    Windows,
}

/// Ordered from least to most severe, matching `ARCHITECTURE.md` §6's
/// `thermal >= serious` health-filter check (`maul-router`, G1.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Thermal {
    Nominal,
    Fair,
    Serious,
    Critical,
}

/// Ordered best-first (`Lan < Direct < Relay`), matching `ARCHITECTURE.md`
/// §6's hub-ordering rule "same network > direct remote > relayed"
/// (`maul-router`, G1.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NetworkPath {
    Lan,
    Direct,
    Relay,
}

/// The Rule of Two error codes from `PROTOCOL.md` §3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    BadRequest,
    Unauthorized,
    PassExpired,
    PassRevoked,
    ForbiddenModel,
    QuotaExceeded,
    ModelUnavailable,
    Overloaded,
    ContextTooLong,
    UnsupportedCapability,
    VersionUnsupported,
    Timeout,
    Internal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_round_trips() {
        let json = serde_json::to_string(&V1).unwrap();
        assert_eq!(json, "1");
        let v: V1 = serde_json::from_str("1").unwrap();
        assert_eq!(v, V1);
    }

    #[test]
    fn v1_rejects_string() {
        assert!(serde_json::from_str::<V1>("\"1\"").is_err());
    }

    #[test]
    fn v1_rejects_other_integers() {
        assert!(serde_json::from_str::<V1>("2").is_err());
    }
}

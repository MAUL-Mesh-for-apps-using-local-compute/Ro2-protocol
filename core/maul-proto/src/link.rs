//! The pairing link a hub shows as a QR code, per `PROTOCOL.md` §7.

use std::fmt;
use std::str::FromStr;

use thiserror::Error;

const PREFIX: &str = "maul://pair?";

/// A parsed `maul://pair` link.
///
/// ```
/// use maul_proto::PairingLink;
///
/// let link: PairingLink = "maul://pair?n=abc&c=MFRGG&h=My%20Hub&o=o_1&a=127.0.0.1:4000"
///     .parse()
///     .unwrap();
/// assert_eq!(link.hub_name, "My Hub");
/// assert_eq!(link.to_string().parse::<PairingLink>().unwrap(), link);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingLink {
    /// `n`: the hub's node ID.
    pub node_id: String,
    /// `c`: the one-time code, base32.
    pub code: String,
    /// `h`: the hub's display name.
    pub hub_name: String,
    /// `o`: the hub's owner ID.
    pub owner_id: String,
    /// `a` (optional, repeatable): direct `ip:port` hints.
    pub addrs: Vec<String>,
    /// `r` (optional): the URL of a relay the hub can be reached through.
    pub relay: Option<String>,
}

/// Why a string is not a usable pairing link.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LinkError {
    /// The string does not start with `maul://pair?`.
    #[error("not a maul://pair link")]
    NotPairingLink,
    /// A required parameter is absent or empty.
    #[error("pairing link is missing `{0}`")]
    Missing(&'static str),
    /// A parameter is not valid percent-encoded UTF-8.
    #[error("pairing link has a badly encoded value")]
    Encoding,
}

fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b':' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(value: &str) -> Result<String, LinkError> {
    let mut out = Vec::with_capacity(value.len());
    let mut bytes = value.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let mut hex = || {
            bytes
                .next()
                .and_then(|d| char::from(d).to_digit(16))
                .ok_or(LinkError::Encoding)
        };
        let (high, low) = (hex()?, hex()?);
        out.push((high * 16 + low) as u8);
    }
    String::from_utf8(out).map_err(|_| LinkError::Encoding)
}

impl fmt::Display for PairingLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{PREFIX}n={}&c={}&h={}&o={}",
            encode(&self.node_id),
            encode(&self.code),
            encode(&self.hub_name),
            encode(&self.owner_id)
        )?;
        for addr in &self.addrs {
            write!(f, "&a={}", encode(addr))?;
        }
        if let Some(relay) = &self.relay {
            write!(f, "&r={}", encode(relay))?;
        }
        Ok(())
    }
}

impl FromStr for PairingLink {
    type Err = LinkError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let query = s
            .trim()
            .strip_prefix(PREFIX)
            .ok_or(LinkError::NotPairingLink)?;
        let (mut node_id, mut code, mut hub_name, mut owner_id) = Default::default();
        let mut addrs = Vec::new();
        let mut relay = None;
        for pair in query.split('&') {
            let Some((key, value)) = pair.split_once('=') else {
                continue;
            };
            let value = decode(value)?;
            match key {
                "n" => node_id = value,
                "c" => code = value,
                "h" => hub_name = value,
                "o" => owner_id = value,
                "a" => addrs.push(value),
                "r" => relay = Some(value),
                // Unknown parameters are ignored so the link can grow.
                _ => {}
            }
        }
        let required = |value: String, name| {
            if value.is_empty() {
                Err(LinkError::Missing(name))
            } else {
                Ok(value)
            }
        };
        Ok(Self {
            node_id: required(node_id, "n")?,
            code: required(code, "c")?,
            hub_name: required(hub_name, "h")?,
            owner_id: required(owner_id, "o")?,
            addrs,
            relay,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awkward_hub_names_round_trip() {
        let link = PairingLink {
            node_id: "abc".into(),
            code: "MFRGG".into(),
            hub_name: "Ayush's & Co = 100% café".into(),
            owner_id: "o_1".into(),
            addrs: vec!["127.0.0.1:1".into(), "[::1]:2".into()],
            relay: Some("http://relay.example:3340/".into()),
        };
        assert_eq!(link.to_string().parse::<PairingLink>(), Ok(link));
    }

    #[test]
    fn bad_links_are_typed_errors() {
        let parse = |s: &str| s.parse::<PairingLink>().unwrap_err();
        assert_eq!(parse("https://example.com"), LinkError::NotPairingLink);
        assert_eq!(parse("maul://pair?n=a&c=b&h=c"), LinkError::Missing("o"));
        assert_eq!(parse("maul://pair?n=%"), LinkError::Encoding);
        assert_eq!(parse("maul://pair?n=%é"), LinkError::Encoding);
    }
}

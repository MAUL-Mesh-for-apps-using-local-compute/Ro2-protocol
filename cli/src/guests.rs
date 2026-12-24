//! Letting another person use the hub, within limits. `maul hub invite`
//! leaves an invite for the running hub, which turns it into a guest pass
//! when the guest pairs (`docs/decisions/0023-guest-invites.md`).

use std::collections::HashMap;
use std::path::PathBuf;

use maul_client::rfc3339::{format_unix_secs, unix_now_secs};
use maul_hub::{QuotaLimits, Usage, CODE_TTL_MS};
use maul_proto::PairingLink;
use serde::{Deserialize, Serialize};

use crate::hub::printable;
use crate::paired::Paired;
use crate::store::{Store, StoreError};

/// What a guest may do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuestTerms {
    /// The owner's name for the guest, not one the guest chose.
    pub name: String,
    pub daily_requests: Option<u32>,
    pub daily_seconds: Option<u32>,
    /// Let the model ask the guest's own programs to act, as coding agents
    /// need. They run on the guest's machine, never on the hub.
    #[serde(default)]
    pub tools: bool,
    /// When access ends, in seconds since 1970.
    pub expires_at: u64,
}

impl GuestTerms {
    pub fn limits(&self, rate_per_min: u32) -> QuotaLimits {
        QuotaLimits {
            rate_per_min: Some(rate_per_min),
            daily_requests: self.daily_requests,
            daily_seconds: self.daily_seconds,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Invite {
    pub code: String,
    pub expires_at_ms: u64,
    /// `None` invites one of the owner's own devices, with full access.
    pub terms: Option<GuestTerms>,
}

fn invites_dir(store: &Store) -> PathBuf {
    store.dir().join("invites")
}

/// Unused invites and the files they are in. One file each, so the command
/// and the hub never write the same one.
pub fn invites(store: &Store) -> Result<Vec<(PathBuf, Invite)>, StoreError> {
    let entries = match std::fs::read_dir(invites_dir(store)) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == "json") {
            found.push((
                path.clone(),
                serde_json::from_slice(&std::fs::read(&path)?)?,
            ));
        }
    }
    Ok(found)
}

/// Writes an invite for the running hub and returns the link to send.
pub fn invite(store: &Store, terms: Option<GuestTerms>) -> anyhow::Result<PairingLink> {
    // The hub's own link has its address; only the code differs.
    let mut link: PairingLink = std::fs::read_to_string(store.pairing_link_path())
        .map_err(|_| anyhow::anyhow!("start the hub first: maul hub start"))?
        .parse()?;
    link.code = maul_hub::random_code();
    let invite = Invite {
        code: link.code.clone(),
        expires_at_ms: unix_now_secs() * 1000 + CODE_TTL_MS,
        terms,
    };
    let path = invites_dir(store).join(format!("{}.json", uuid::Uuid::now_v7().as_simple()));
    std::fs::create_dir_all(invites_dir(store))?;
    let temporary = path.with_extension("tmp");
    store.write_private(&temporary, &serde_json::to_vec(&invite)?)?;
    std::fs::rename(temporary, path)?;
    Ok(link)
}

impl GuestTerms {
    /// Terms that start now and last `days` (1 to 365).
    pub fn new(
        name: &str,
        requests_per_day: u32,
        minutes_per_day: Option<u32>,
        days: u32,
        tools: bool,
    ) -> anyhow::Result<Self> {
        let name = printable(name);
        anyhow::ensure!(!name.trim().is_empty(), "the guest needs a name");
        anyhow::ensure!((1..=365).contains(&days), "days must be 1 to 365");
        Ok(Self {
            name,
            daily_requests: Some(requests_per_day),
            daily_seconds: minutes_per_day.map(|minutes| minutes.saturating_mul(60)),
            tools,
            expires_at: unix_now_secs() + u64::from(days) * 24 * 60 * 60,
        })
    }
}

pub fn cmd_invite(
    store: &Store,
    name: &str,
    requests_per_day: u32,
    minutes_per_day: Option<u32>,
    days: u32,
    tools: bool,
) -> anyhow::Result<()> {
    let terms = GuestTerms::new(name, requests_per_day, minutes_per_day, days, tools)?;
    println!(
        "Send this to {}. It works once, within 5 minutes, while the hub runs:",
        terms.name
    );
    println!("  maul pair '{}'", invite(store, Some(terms))?);
    println!("Then allow the request on the hub.");
    Ok(())
}

fn usage_path(store: &Store) -> PathBuf {
    store.dir().join("usage.json")
}

/// What each pass has used, by pass ID.
pub fn load_usage(store: &Store) -> Result<HashMap<String, Usage>, StoreError> {
    match std::fs::read(usage_path(store)) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(HashMap::new()),
        Err(error) => Err(error.into()),
    }
}

/// Only the hub writes this file, one call at a time.
pub fn save_usage(store: &Store, usage: &HashMap<String, Usage>) -> Result<(), StoreError> {
    let temporary = usage_path(store).with_extension("tmp");
    store.write_private(&temporary, &serde_json::to_vec(usage)?)?;
    std::fs::rename(temporary, usage_path(store))?;
    Ok(())
}

/// One line on a device's access and what it has used. Days are UTC.
pub fn describe(device: &Paired, usage: Option<&Usage>) -> String {
    let now = unix_now_secs();
    let used = usage.copied().unwrap_or_default().at(now * 1000);
    let of = |limit: Option<u32>| limit.map_or(String::new(), |limit| format!(" of {limit}"));
    let guest = device.guest.as_ref();
    let access = match guest {
        _ if device.revoked => "revoked".to_string(),
        Some(terms) if terms.expires_at <= now => "guest, ended".to_string(),
        Some(terms) => format!(
            "guest{} until {}",
            if terms.tools { " with tools" } else { "" },
            format_unix_secs(terms.expires_at)
        ),
        None => "full access".to_string(),
    };
    format!(
        "{access}; today {}{} requests, {:.0}{} s, {} tokens; {} requests in all",
        used.requests,
        of(guest.and_then(|g| g.daily_requests)),
        used.seconds,
        of(guest.and_then(|g| g.daily_seconds)),
        used.tokens,
        used.total_requests,
    )
}

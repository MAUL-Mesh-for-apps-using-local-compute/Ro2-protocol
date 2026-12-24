//! Finding hubs on the local network, per `ARCHITECTURE.md` §5: hubs
//! advertise `_maul._udp.local` with TXT `node`, `name` and `v`.
//!
//! A name heard here is only a claim. Nothing is trusted until the hub
//! proves its node key and a pass is checked.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};

const SERVICE: &str = "_maul._udp.local.";

/// A hub heard on the local network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nearby {
    pub node_id: String,
    pub name: String,
}

/// Advertises until dropped.
pub struct Advertisement(ServiceDaemon);

impl Drop for Advertisement {
    fn drop(&mut self) {
        // Says goodbye, so browsers drop the hub at once.
        if let Ok(done) = self.0.shutdown() {
            let _ = done.recv_timeout(Duration::from_secs(1));
        }
    }
}

/// The first `max` bytes of `text`, cut between characters.
fn clip(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Advertises this hub at its private addresses. `None` if it has none.
pub fn advertise(
    node_id: &str,
    name: &str,
    addrs: &[SocketAddr],
) -> anyhow::Result<Option<Advertisement>> {
    let lan: Vec<&SocketAddr> = addrs.iter().filter(|a| !a.ip().is_loopback()).collect();
    let Some(port) = lan.first().map(|a| a.port()) else {
        return Ok(None);
    };
    let ips: Vec<IpAddr> = lan.iter().map(|a| a.ip()).collect();
    let short = clip(node_id, 16);
    // A DNS label holds 63 bytes.
    let instance = format!("{} {short}", clip(&name.replace('.', " "), 40));
    let properties = [("node", node_id), ("name", clip(name, 200)), ("v", "1")];
    let info = ServiceInfo::new(
        SERVICE,
        &instance,
        &format!("maul-{short}.local."),
        &ips[..],
        port,
        &properties[..],
    )?;
    let daemon = ServiceDaemon::new()?;
    daemon.register(info)?;
    Ok(Some(Advertisement(daemon)))
}

/// Listens for `timeout` and returns the hubs heard, ordered by node ID.
pub fn browse(timeout: Duration) -> anyhow::Result<Vec<Nearby>> {
    let daemon = Advertisement(ServiceDaemon::new()?);
    let events = daemon.0.browse(SERVICE)?;
    let deadline = Instant::now() + timeout;
    let mut found = BTreeMap::new();
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        let Ok(event) = events.recv_timeout(left) else {
            break;
        };
        if let ServiceEvent::ServiceResolved(service) = event {
            if let Some(node_id) = service.get_property_val_str("node") {
                let name = service.get_property_val_str("name").unwrap_or_default();
                found.insert(node_id.to_string(), name.to_string());
            }
        }
    }
    Ok(found
        .into_iter()
        .map(|(node_id, name)| Nearby { node_id, name })
        .collect())
}

/// `maul discover`.
pub fn cmd_discover(seconds: u64) -> anyhow::Result<()> {
    let hubs = browse(Duration::from_secs(seconds))?;
    if hubs.is_empty() {
        println!("No hubs heard on this network.");
    }
    for hub in hubs {
        // The name is whatever a stranger chose to send.
        println!(
            "{}  {}",
            hub.node_id.escape_default(),
            crate::hub::printable(&hub.name)
        );
    }
    Ok(())
}

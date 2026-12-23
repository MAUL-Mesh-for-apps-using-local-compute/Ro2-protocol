//! Shared wire helpers: endpoint/address construction and the `hello`
//! handshake, per `PROTOCOL.md` §1-§2. This CLI dials hubs directly by
//! IP (no relay yet) — see `store::KnownHub`'s doc comment for why that's a
//! reasonable scope for this gate.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use iroh::{EndpointAddr, EndpointId};
use maul_net::{MessageStream, NetConfig, NetEndpoint};
use maul_proto::{ClientInfo, Hello, Message, Sdk, V1};

use crate::identity::encode_device_cert;
use crate::store::Identity;

/// Binds a loopback-capable, non-relayed endpoint for `identity`.
pub async fn bind_endpoint(identity: &Identity) -> anyhow::Result<NetEndpoint> {
    let endpoint = NetEndpoint::bind(NetConfig {
        secret_key: iroh::SecretKey::from_bytes(&identity.node_secret),
        relay_mode: iroh::RelayMode::Disabled,
        max_idle_timeout: None,
    })
    .await?;
    Ok(endpoint)
}

/// This endpoint's loopback-substituted direct socket address (iroh
/// reports the wildcard bind address otherwise — see G1.4's
/// `docs/progress/G1.4.md`), as `"127.0.0.1:<port>"`.
pub fn direct_socket_addr(endpoint: &NetEndpoint) -> SocketAddr {
    let port = endpoint
        .bound_sockets()
        .first()
        .map(|socket| socket.port())
        .unwrap_or(0);
    SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port)
}

/// The addresses a hub puts in its pairing link: its private (home or
/// office network) IPv4 addresses, then loopback for same-machine use.
pub fn advertised_addrs(endpoint: &NetEndpoint) -> Vec<SocketAddr> {
    lan_then_loopback(
        endpoint.addr().ip_addrs().copied(),
        direct_socket_addr(endpoint),
    )
}

fn lan_then_loopback(
    found: impl Iterator<Item = SocketAddr>,
    loopback: SocketAddr,
) -> Vec<SocketAddr> {
    found
        .filter(|addr| matches!(addr.ip(), IpAddr::V4(ip) if ip.is_private()))
        .take(3)
        .chain([loopback])
        .collect()
}

/// Parses a `node_id`/`"ip:port"` pair (as carried in a pairing link
/// or a `KnownHub`) into a dialable address.
pub fn parse_direct_addr(node_id: &str, addr: &str) -> anyhow::Result<EndpointAddr> {
    let id: EndpointId = node_id
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid node id: {node_id}"))?;
    let socket: SocketAddr = addr
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid address: {addr}"))?;
    Ok(EndpointAddr::new(id).with_ip_addr(socket))
}

/// Sends `hello` on `stream` and returns the master's `hello_ok`, or an
/// error describing why it was rejected.
pub async fn send_hello(
    stream: &mut MessageStream,
    identity: &Identity,
    pass_b64: String,
) -> anyhow::Result<maul_proto::HelloOk> {
    let hello = Message::Hello(Hello {
        v: V1,
        versions: vec![1],
        device_cert: encode_device_cert(&identity.device_cert),
        pass: pass_b64,
        client: ClientInfo {
            sdk: Sdk::Rust,
            sdk_version: env!("CARGO_PKG_VERSION").to_string(),
            app_id: None,
            os: std::env::consts::OS.to_string(),
        },
    });
    stream.send(&hello).await?;
    match stream.recv().await? {
        Message::HelloOk(ok) => Ok(ok),
        Message::Error(err) => {
            anyhow::bail!("hello rejected: {:?} ({})", err.code, err.message)
        }
        other => anyhow::bail!("unexpected reply to hello: {other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::lan_then_loopback;

    #[test]
    fn only_private_addresses_are_advertised_and_loopback_comes_last() {
        let parse = |s: &str| s.parse().unwrap();
        let found = ["8.8.8.8:1", "192.168.1.5:1", "169.254.0.2:1", "10.0.0.7:1"];
        assert_eq!(
            lan_then_loopback(found.iter().map(|s| parse(s)), parse("127.0.0.1:1")),
            ["192.168.1.5:1", "10.0.0.7:1", "127.0.0.1:1"].map(parse)
        );
    }
}

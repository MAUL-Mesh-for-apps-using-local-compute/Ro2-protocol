//! The hub's side of address handling: what to put in a pairing link.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use maul_net::NetEndpoint;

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

/// This machine's address on a private network, if it has one. Sends nothing.
pub fn local_private_addr() -> Option<IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("10.255.255.255:9").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    matches!(ip, IpAddr::V4(v4) if v4.is_private()).then_some(ip)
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

use std::time::Duration;

use maul::discovery::{advertise, browse};

#[test]
fn an_advertised_hub_is_heard() {
    // GitHub's macOS runners do not deliver multicast. Linux and Windows CI
    // and local macOS runs still exercise this.
    if cfg!(target_os = "macos") && std::env::var_os("GITHUB_ACTIONS").is_some() {
        eprintln!("skipped: no multicast on GitHub's macOS runners");
        return;
    }
    let addrs = maul::wire::local_private_addr().map(|ip| [(ip, 40_123).into()]);
    let Some(addrs) = addrs else {
        eprintln!("no private address here; nothing to advertise on");
        return;
    };
    let node = "f".repeat(64);
    let _ad = advertise(&node, "Test hub. é", &addrs)
        .unwrap()
        .expect("has a LAN address");
    let hubs = browse(Duration::from_secs(5)).unwrap();
    let ours = hubs.iter().find(|h| h.node_id == node).expect("not heard");
    assert_eq!(ours.name, "Test hub. é");
}

#[test]
fn loopback_alone_is_not_advertised() {
    let addrs = ["127.0.0.1:1".parse().unwrap()];
    assert!(advertise("x", "y", &addrs).unwrap().is_none());
}

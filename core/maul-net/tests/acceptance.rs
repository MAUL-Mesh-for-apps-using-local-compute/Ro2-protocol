//! G1.4 acceptance checks (`GATES.md`): 1,000 ordered frames, disconnect
//! detection within 2 s, and operation with relays forced.

use std::time::Duration;

use iroh::endpoint::presets;
use iroh::{Endpoint, EndpointAddr, RelayMode, SecretKey};
use iroh_relay::tls::CaTlsConfig;
use maul_net::{NetConfig, NetEndpoint};
use maul_proto::{Message, Ping, V1};

fn direct_addr(endpoint: &NetEndpoint) -> EndpointAddr {
    let socket = endpoint
        .bound_sockets()
        .into_iter()
        .find(|addr| addr.is_ipv4())
        .expect("bound ipv4 socket");
    // `bound_sockets` reports the wildcard bind address; dial loopback directly.
    let socket = std::net::SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), socket.port());
    EndpointAddr::new(endpoint.id()).with_ip_addr(socket)
}

fn ping(nonce: &str) -> Message {
    Message::Ping(Ping {
        v: V1,
        nonce: nonce.to_string(),
    })
}

#[tokio::test]
async fn exchanges_1000_frames_in_order() {
    let server = NetEndpoint::bind(NetConfig {
        secret_key: SecretKey::generate(),
        relay_mode: RelayMode::Disabled,
        max_idle_timeout: None,
        relay_only: false,
    })
    .await
    .expect("bind server");
    let client = NetEndpoint::bind(NetConfig {
        secret_key: SecretKey::generate(),
        relay_mode: RelayMode::Disabled,
        max_idle_timeout: None,
        relay_only: false,
    })
    .await
    .expect("bind client");

    let server_addr = direct_addr(&server);

    let server_task = tokio::spawn(async move {
        let conn = server.accept().await.expect("accept connection");
        let mut stream = conn.accept_stream().await.expect("accept stream");
        for i in 0..1000u32 {
            let msg = stream.recv().await.expect("recv frame");
            match msg {
                Message::Ping(ping) => assert_eq!(ping.nonce, i.to_string()),
                other => panic!("unexpected message: {other:?}"),
            }
        }
        server.close().await;
    });

    let conn = client.connect(server_addr).await.expect("connect");
    let mut stream = conn.open_stream().await.expect("open stream");
    for i in 0..1000u32 {
        stream
            .send(&ping(&i.to_string()))
            .await
            .expect("send frame");
    }
    stream.finish().expect("finish stream");

    server_task.await.expect("server task");
    client.close().await;
}

#[tokio::test]
async fn detects_disconnect_within_2s() {
    let idle_timeout = Some(Duration::from_millis(500));

    let server = NetEndpoint::bind(NetConfig {
        secret_key: SecretKey::generate(),
        relay_mode: RelayMode::Disabled,
        max_idle_timeout: idle_timeout,
        relay_only: false,
    })
    .await
    .expect("bind server");
    let client = NetEndpoint::bind(NetConfig {
        secret_key: SecretKey::generate(),
        relay_mode: RelayMode::Disabled,
        max_idle_timeout: idle_timeout,
        relay_only: false,
    })
    .await
    .expect("bind client");

    let server_addr = direct_addr(&server);

    let server_task = tokio::spawn(async move {
        let conn = server.accept().await.expect("accept connection");
        let reason = conn.closed().await;
        server.close().await;
        reason
    });

    let conn = client.connect(server_addr).await.expect("connect");
    // Simulate a vanished peer: drop the connection without closing cleanly.
    drop(conn);

    let result = tokio::time::timeout(Duration::from_secs(2), server_task).await;
    result
        .expect("disconnect detected within 2s")
        .expect("server task");
    client.close().await;
}

/// Binds a raw iroh endpoint with all local IP transports removed, so the
/// only way to reach it is through the given relay — used to exercise the
/// "direct paths disabled" half of G1.4's forced-relay acceptance check.
/// (`NetEndpoint::bind` intentionally has no such knob: skipping TLS
/// verification, which this also needs for the test relay's self-signed
/// cert, must never be reachable from production configuration.)
async fn bind_relay_only(relay_map: iroh::RelayMap) -> Endpoint {
    Endpoint::builder(presets::Minimal)
        .secret_key(SecretKey::generate())
        .alpns(vec![maul_net::ALPN.to_vec()])
        .ca_tls_config(CaTlsConfig::insecure_skip_verify())
        .relay_mode(RelayMode::Custom(relay_map))
        .bind()
        .await
        .expect("bind relay-only endpoint")
}

#[tokio::test]
async fn works_with_relay_forced() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();
    let (relay_map, relay_url, _relay_server) = iroh::test_utils::run_relay_server()
        .await
        .expect("run local relay");
    let (addr_tx, addr_rx) = tokio::sync::oneshot::channel();

    let server_relay_map = relay_map.clone();
    let server_task = tokio::spawn(async move {
        let server = bind_relay_only(server_relay_map).await;
        server.online().await;
        // Hand the peer only a relay URL, never a direct address: neither
        // side ever learns the other's socket address, so no direct path is
        // attempted, exercising G1.4's "direct paths disabled" case.
        addr_tx.send(server.id()).expect("send server id");

        let incoming = server.accept().await.expect("incoming connection");
        let connection = incoming.await.expect("accepted connection");
        let (mut send, mut recv) = connection.accept_bi().await.expect("accept stream");
        let mut buf = [0u8; 5];
        recv.read_exact(&mut buf).await.expect("read via relay");
        assert_eq!(&buf, b"ping!");
        send.write_all(b"pong!").await.expect("write via relay");
        send.finish().expect("finish send");
        let _ = recv.read_to_end(0).await;
        server.close().await;
    });

    let client_task = tokio::spawn(async move {
        let client = bind_relay_only(relay_map).await;
        let server_id = addr_rx.await.expect("receive server id");
        let server_addr = EndpointAddr::new(server_id).with_relay_url(relay_url);
        let connection = client
            .connect(server_addr, maul_net::ALPN)
            .await
            .expect("connect via relay");
        let (mut send, mut recv) = connection.open_bi().await.expect("open stream");
        send.write_all(b"ping!").await.expect("write via relay");
        let mut buf = [0u8; 5];
        recv.read_exact(&mut buf).await.expect("read via relay");
        assert_eq!(&buf, b"pong!");
        send.finish().expect("finish send");
        client.close().await;
    });

    server_task.await.expect("server task");
    client_task.await.expect("client task");
}

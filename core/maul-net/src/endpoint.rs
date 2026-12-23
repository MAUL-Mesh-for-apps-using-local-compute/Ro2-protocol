//! The Rule of Two iroh endpoint wrapper, per `PROTOCOL.md` §1 and
//! `ARCHITECTURE.md` §5.

use std::io::Cursor;
use std::time::Duration;

use iroh::endpoint::{Connection, QuicTransportConfig, RecvStream, SendStream};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, SecretKey};
use maul_proto::Message;

use crate::error::NetError;

/// The ALPN Rule of Two v1 negotiates, per `PROTOCOL.md` §1.
pub const ALPN: &[u8] = b"rule-of-two/1";

/// Configuration for a [`NetEndpoint`]. There is no default relay mode: a
/// caller must choose one explicitly (`RelayMode::Disabled`, `Default`, or
/// `Custom`), since this repo never operates a relay itself and shouldn't
/// silently default to contacting one (`ARCHITECTURE.md` §5).
pub struct NetConfig {
    pub secret_key: SecretKey,
    pub relay_mode: RelayMode,
    /// How long a connection may go without a response before QUIC considers
    /// it dead. `None` uses iroh's own default.
    pub max_idle_timeout: Option<Duration>,
    /// Use only the relay: no direct IP paths. For testing the relayed
    /// route; needs a `relay_mode` other than `Disabled`.
    pub relay_only: bool,
}

/// One device's iroh endpoint: accepts and dials Rule of Two connections.
pub struct NetEndpoint {
    endpoint: Endpoint,
}

impl NetEndpoint {
    /// Binds a new endpoint, accepting the Rule of Two ALPN.
    pub async fn bind(config: NetConfig) -> Result<Self, NetError> {
        let mut builder = Endpoint::builder(iroh::endpoint::presets::Minimal)
            .secret_key(config.secret_key)
            .alpns(vec![ALPN.to_vec()])
            .relay_mode(config.relay_mode);
        if config.relay_only {
            builder = builder.clear_ip_transports();
        }
        if let Some(timeout) = config.max_idle_timeout {
            let idle_timeout = timeout
                .try_into()
                .map_err(|_| NetError::Bind("max_idle_timeout out of range".to_string()))?;
            let transport_config = QuicTransportConfig::builder()
                .max_idle_timeout(Some(idle_timeout))
                .build();
            builder = builder.transport_config(transport_config);
        }
        let endpoint = builder
            .bind()
            .await
            .map_err(|e| NetError::Bind(e.to_string()))?;
        Ok(Self { endpoint })
    }

    /// This endpoint's node ID, which peers dial.
    pub fn id(&self) -> EndpointId {
        self.endpoint.id()
    }

    /// The local socket addresses this endpoint is bound to, for building a
    /// direct [`EndpointAddr`] in tests that force relay-free connections.
    pub fn bound_sockets(&self) -> Vec<std::net::SocketAddr> {
        self.endpoint.bound_sockets()
    }

    /// This endpoint's current dialable address (relay URL and/or direct
    /// addresses), for handing to a peer out-of-band.
    pub fn addr(&self) -> EndpointAddr {
        self.endpoint.addr()
    }

    /// Resolves once this endpoint has an active home relay connection.
    pub async fn online(&self) {
        self.endpoint.online().await;
    }

    /// Accepts the next incoming connection.
    pub async fn accept(&self) -> Result<NetConnection, NetError> {
        let incoming = self
            .endpoint
            .accept()
            .await
            .ok_or(NetError::EndpointClosed)?;
        let connection = incoming
            .await
            .map_err(|e| NetError::Connection(e.to_string()))?;
        Ok(NetConnection { connection })
    }

    /// Dials `addr` over the Rule of Two ALPN.
    pub async fn connect(&self, addr: impl Into<EndpointAddr>) -> Result<NetConnection, NetError> {
        let connection = self
            .endpoint
            .connect(addr, ALPN)
            .await
            .map_err(|e| NetError::Connect(e.to_string()))?;
        Ok(NetConnection { connection })
    }

    /// Closes the endpoint; `accept` calls in flight return
    /// [`NetError::EndpointClosed`].
    pub async fn close(&self) {
        self.endpoint.close().await;
    }
}

/// One connection to a peer, identified by its node ID.
pub struct NetConnection {
    connection: Connection,
}

impl NetConnection {
    pub fn remote_id(&self) -> EndpointId {
        self.connection.remote_id()
    }

    /// Opens a new bidirectional stream (the dialing side of a request).
    pub async fn open_stream(&self) -> Result<MessageStream, NetError> {
        let (send, recv) = self
            .connection
            .open_bi()
            .await
            .map_err(|e| NetError::Stream(e.to_string()))?;
        Ok(MessageStream { send, recv })
    }

    /// Accepts the next bidirectional stream the peer opens (one stream per
    /// request, per `PROTOCOL.md` §1).
    pub async fn accept_stream(&self) -> Result<MessageStream, NetError> {
        let (send, recv) = self
            .connection
            .accept_bi()
            .await
            .map_err(|e| NetError::Stream(e.to_string()))?;
        Ok(MessageStream { send, recv })
    }

    /// Resolves once the connection is closed (by either side) or errors —
    /// used to detect a disconnect, per G1.4's acceptance check.
    pub async fn closed(&self) -> String {
        self.connection.closed().await.to_string()
    }
}

/// One bidirectional QUIC stream, framed per `PROTOCOL.md` §1. Used both
/// for a single request/response exchange and for a longer-lived exchange
/// like a presence subscription (`presence_sub`/`presence` frames).
pub struct MessageStream {
    send: SendStream,
    recv: RecvStream,
}

impl MessageStream {
    /// Sends one length-prefixed frame carrying `message`.
    pub async fn send(&mut self, message: &Message) -> Result<(), NetError> {
        let framed = maul_proto::encode_message(message)?;
        self.send
            .write_all(&framed)
            .await
            .map_err(|e| NetError::Stream(e.to_string()))?;
        Ok(())
    }

    /// Reads one length-prefixed frame and decodes it as a [`Message`].
    /// Rejects an oversize declared length before reading the body, same
    /// as `maul_proto::decode_frame`.
    pub async fn recv(&mut self) -> Result<Message, NetError> {
        let mut len_buf = [0u8; 4];
        self.recv
            .read_exact(&mut len_buf)
            .await
            .map_err(|e| NetError::Stream(e.to_string()))?;
        let len = u32::from_be_bytes(len_buf);
        if len > maul_proto::MAX_FRAME_LEN {
            return Err(NetError::Frame(maul_proto::FrameError::Oversize(
                len as usize,
            )));
        }
        let mut body = vec![0u8; len as usize];
        self.recv
            .read_exact(&mut body)
            .await
            .map_err(|e| NetError::Stream(e.to_string()))?;
        // Re-parse through maul_proto::decode_message so both the sync and
        // async paths share one JSON-decoding implementation.
        let mut framed = Vec::with_capacity(4 + body.len());
        framed.extend_from_slice(&len_buf);
        framed.extend_from_slice(&body);
        let message = maul_proto::decode_message(&mut Cursor::new(framed))?;
        Ok(message)
    }

    /// Finishes the send side: no more frames will be sent on this stream.
    pub fn finish(&mut self) -> Result<(), NetError> {
        self.send
            .finish()
            .map_err(|e| NetError::Stream(e.to_string()))
    }
}

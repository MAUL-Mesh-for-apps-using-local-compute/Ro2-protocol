//! The apprentice side of the wire protocol: create a device identity, pair
//! with a hub (`PROTOCOL.md` §7), and stream inference from it (§2-§4).
//! The CLI and the SDKs share this code.
//!
//! Connections are direct by IP, or through a relay named in the pairing
//! link. This project runs no relay: the hub's owner chooses one.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use data_encoding::BASE64;
use iroh::{EndpointAddr, EndpointId, RelayMode, RelayUrl};
use maul_identity::{pairing_proof, DeviceCert, IdentityError, OwnerRoot, SoftwareSigner};
use maul_net::{MessageStream, NetConfig, NetConnection, NetEndpoint, NetError};
use maul_proto::{
    ClientInfo, Delta, Done, Hello, HelloOk, Infer, Message, PairRequest, PairingLink, Platform,
    Sdk, V1,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::rfc3339::now_rfc3339;

/// Longer than a pairing code lives, so a slow approval is the hub's call.
const PAIR_REPLY_TIMEOUT: Duration = Duration::from_secs(330);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Why talking to a hub failed.
#[derive(Debug, Error)]
pub enum RemoteError {
    /// The transport failed.
    #[error(transparent)]
    Net(#[from] NetError),
    /// A key, certificate or signature was unusable.
    #[error(transparent)]
    Identity(#[from] IdentityError),
    /// The pairing link did not parse.
    #[error(transparent)]
    Link(#[from] maul_proto::LinkError),
    /// A node ID or address did not parse.
    #[error("invalid hub address: {0}")]
    Address(String),
    /// No address in the link answered.
    #[error("could not reach the hub at any address")]
    Unreachable,
    /// The hub answered with an error frame.
    #[error("hub refused: {:?} ({})", .0.code, .0.message)]
    Refused(maul_proto::Error),
    /// The hub sent something the protocol doesn't allow here.
    #[error("unexpected reply from hub: {0}")]
    Protocol(String),
}

/// This device's keys and certificate. Holds secrets: store it privately.
#[derive(Debug, Serialize, Deserialize)]
pub struct Identity {
    pub owner_id: String,
    pub owner_secret: [u8; 32],
    pub device_id: String,
    pub display_name: String,
    pub platform: Platform,
    /// The iroh node secret key, kept stable so the node ID doesn't change.
    pub node_secret: [u8; 32],
    pub hw_secret: [u8; 32],
    pub device_cert: DeviceCert,
}

impl Identity {
    /// A new identity that owns itself until it pairs with a hub, with
    /// software keys.
    ///
    /// ```
    /// use maul_client::remote::Identity;
    /// let identity = Identity::generate("Phone", maul_proto::Platform::Ios);
    /// assert_eq!(identity.display_name, "Phone");
    /// ```
    pub fn generate(display_name: &str, platform: Platform) -> Self {
        let owner = OwnerRoot::generate();
        let hw_signer = SoftwareSigner::generate();
        let node_secret = iroh::SecretKey::generate();
        let owner_id = format!("o_{}", Uuid::now_v7().as_simple());
        let device_id = format!("d_{}", Uuid::now_v7().as_simple());
        let device_cert = DeviceCert::create(
            &device_id,
            display_name,
            platform,
            node_secret.public().to_string(),
            &owner_id,
            now_rfc3339(),
            &hw_signer,
            &owner,
        );
        Self {
            owner_id,
            owner_secret: owner.secret_bytes(),
            device_id,
            display_name: display_name.to_string(),
            platform,
            node_secret: node_secret.to_bytes(),
            hw_secret: hw_signer.to_bytes(),
            device_cert,
        }
    }
}

/// A hub this device has paired with, per `PROTOCOL.md` §7 step 3.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnownHub {
    pub name: String,
    pub node_id: String,
    /// The hub's direct `ip:port` hints.
    pub addrs: Vec<String>,
    /// The relay the hub can be reached through, if it uses one.
    #[serde(default)]
    pub relay: Option<String>,
    pub owner_root_public_key_b64: String,
    pub device_cert_b64: String,
    pub pass_b64: String,
}

/// Base64 of the certificate's JSON, as `device_cert` fields carry it.
pub fn encode_device_cert(cert: &DeviceCert) -> String {
    BASE64.encode(&serde_json::to_vec(cert).expect("DeviceCert serialization cannot fail"))
}

/// The inverse of [`encode_device_cert`].
pub fn decode_device_cert(encoded: &str) -> Result<DeviceCert, IdentityError> {
    let malformed = || IdentityError::MalformedField("device_cert");
    let bytes = BASE64.decode(encoded.as_bytes()).map_err(|_| malformed())?;
    serde_json::from_slice(&bytes).map_err(|_| malformed())
}

/// Binds this identity's endpoint. With no `relay`, only direct connections
/// are possible. `relay_only` turns direct paths off.
pub async fn bind_endpoint(
    identity: &Identity,
    relay: Option<&str>,
    relay_only: bool,
) -> Result<NetEndpoint, RemoteError> {
    let relay_mode = match relay {
        Some(url) => RelayMode::custom([relay_url(url)?]),
        None => RelayMode::Disabled,
    };
    Ok(NetEndpoint::bind(NetConfig {
        secret_key: iroh::SecretKey::from_bytes(&identity.node_secret),
        relay_mode,
        max_idle_timeout: None,
        relay_only,
    })
    .await?)
}

fn relay_url(url: &str) -> Result<RelayUrl, RemoteError> {
    url.parse()
        .map_err(|_| RemoteError::Address(url.to_string()))
}

/// Dials every known path to the hub at once; iroh uses the best that works.
async fn dial(
    endpoint: &NetEndpoint,
    node_id: &str,
    addrs: &[String],
    relay: Option<&str>,
) -> Result<NetConnection, RemoteError> {
    let id: EndpointId = node_id
        .parse()
        .map_err(|_| RemoteError::Address(node_id.to_string()))?;
    let mut target = EndpointAddr::new(id);
    for addr in addrs {
        let socket: SocketAddr = addr
            .parse()
            .map_err(|_| RemoteError::Address(addr.clone()))?;
        target = target.with_ip_addr(socket);
    }
    if let Some(url) = relay {
        target = target.with_relay_url(relay_url(url)?);
    }
    let connection = tokio::time::timeout(CONNECT_TIMEOUT, endpoint.connect(target))
        .await
        .map_err(|_| RemoteError::Unreachable)?
        .map_err(|_| RemoteError::Unreachable)?;
    Ok(connection)
}

fn unexpected(message: Message) -> RemoteError {
    match message {
        Message::Error(error) => RemoteError::Refused(error),
        other => RemoteError::Protocol(format!("{other:?}")),
    }
}

/// Pairs with the hub that showed `link`, waiting for its approval. On
/// success `identity` is adopted by the hub's owner; save both.
pub async fn pair(identity: &mut Identity, link: &str) -> Result<KnownHub, RemoteError> {
    let link: PairingLink = link.parse()?;
    let self_signed = DeviceCert::create(
        &identity.device_id,
        &identity.display_name,
        identity.platform,
        &identity.device_cert.iroh_node_id,
        &link.owner_id,
        now_rfc3339(),
        &SoftwareSigner::from_bytes(&identity.hw_secret)?,
        &OwnerRoot::from_secret_bytes(&identity.owner_secret),
    );
    let device_cert = encode_device_cert(&self_signed);
    let proof = BASE64.encode(&pairing_proof(&link.code, &device_cert));

    let endpoint = bind_endpoint(identity, link.relay.as_deref(), false).await?;
    let connection = dial(&endpoint, &link.node_id, &link.addrs, link.relay.as_deref()).await?;

    let mut stream = connection.open_stream().await?;
    stream
        .send(&Message::PairRequest(PairRequest {
            v: V1,
            device_cert,
            proof,
        }))
        .await?;
    let reply = tokio::time::timeout(PAIR_REPLY_TIMEOUT, stream.recv())
        .await
        .map_err(|_| RemoteError::Protocol("no answer to pair_request".to_string()))??;
    let pair_ok = match reply {
        Message::PairOk(pair_ok) => pair_ok,
        other => return Err(unexpected(other)),
    };

    let adopted = decode_device_cert(&pair_ok.device_cert)?;
    let owner_key: [u8; 32] = BASE64
        .decode(pair_ok.owner_root_public_key.as_bytes())
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| RemoteError::Protocol("malformed owner key".to_string()))?;
    adopted.verify(&owner_key)?;
    if adopted.device_id != identity.device_id || adopted.owner_id != link.owner_id {
        return Err(RemoteError::Protocol(
            "certificate for another device or owner".to_string(),
        ));
    }
    identity.owner_id = link.owner_id;
    identity.device_cert = adopted;
    Ok(KnownHub {
        name: link.hub_name,
        node_id: link.node_id,
        addrs: link.addrs,
        relay: link.relay,
        owner_root_public_key_b64: pair_ok.owner_root_public_key,
        device_cert_b64: pair_ok.device_cert,
        pass_b64: pair_ok.pass,
    })
}

/// Dropping the last of these closes the connection.
struct Link {
    // Held so the connection stays up.
    _endpoint: Arc<NetEndpoint>,
    connection: NetConnection,
}

/// The endpoint a [`Dialer`] holds, and what it was bound with.
type Bound = ([u8; 32], Option<String>, Arc<NetEndpoint>);

/// Connects again and again from one local port. A hub remembers each port a
/// device has used until that device goes quiet, so a long-running app should
/// keep one of these.
///
/// ```no_run
/// # async fn f(identity: maul_client::remote::Identity, hub: maul_client::remote::KnownHub)
/// # -> Result<(), maul_client::remote::RemoteError> {
/// let dialer = maul_client::remote::Dialer::default();
/// let first = dialer.connect(&identity, &hub).await?;
/// let second = dialer.connect(&identity, &hub).await?;
/// # Ok(()) }
/// ```
#[derive(Default)]
pub struct Dialer {
    bound: tokio::sync::Mutex<Option<Bound>>,
}

impl Dialer {
    /// As [`Session::connect`].
    pub async fn connect(
        &self,
        identity: &Identity,
        hub: &KnownHub,
    ) -> Result<Session, RemoteError> {
        let endpoint = {
            let mut bound = self.bound.lock().await;
            match bound.as_ref() {
                Some((secret, relay, endpoint))
                    if *secret == identity.node_secret && *relay == hub.relay =>
                {
                    Arc::clone(endpoint)
                }
                _ => {
                    let endpoint =
                        Arc::new(bind_endpoint(identity, hub.relay.as_deref(), false).await?);
                    *bound = Some((
                        identity.node_secret,
                        hub.relay.clone(),
                        Arc::clone(&endpoint),
                    ));
                    endpoint
                }
            }
        };
        let session = Session::open(endpoint, identity, hub).await;
        if matches!(session, Err(RemoteError::Unreachable | RemoteError::Net(_))) {
            // The network may have changed under the port; start over next time.
            *self.bound.lock().await = None;
        }
        session
    }
}

/// A connection to a paired hub, after a successful `hello`.
pub struct Session {
    link: Arc<Link>,
    /// What the hub said about itself.
    pub hello: HelloOk,
}

impl Session {
    /// Connects and says `hello` with the pass from pairing.
    ///
    /// Opens a new port each time; keep a [`Dialer`] to connect repeatedly.
    pub async fn connect(identity: &Identity, hub: &KnownHub) -> Result<Self, RemoteError> {
        Dialer::default().connect(identity, hub).await
    }

    async fn open(
        endpoint: Arc<NetEndpoint>,
        identity: &Identity,
        hub: &KnownHub,
    ) -> Result<Self, RemoteError> {
        let connection = dial(&endpoint, &hub.node_id, &hub.addrs, hub.relay.as_deref()).await?;
        let mut stream = connection.open_stream().await?;
        stream
            .send(&Message::Hello(Hello {
                v: V1,
                versions: vec![1],
                device_cert: encode_device_cert(&identity.device_cert),
                pass: hub.pass_b64.clone(),
                client: ClientInfo {
                    sdk: Sdk::Rust,
                    sdk_version: env!("CARGO_PKG_VERSION").to_string(),
                    app_id: None,
                    os: std::env::consts::OS.to_string(),
                },
            }))
            .await?;
        let hello = match stream.recv().await? {
            Message::HelloOk(hello) => hello,
            other => return Err(unexpected(other)),
        };
        stream.finish()?;
        Ok(Self {
            link: Arc::new(Link {
                _endpoint: endpoint,
                connection,
            }),
            hello,
        })
    }

    /// Opens a new stream, for requests this type has no method for.
    pub async fn open_stream(&self) -> Result<MessageStream, RemoteError> {
        Ok(self.link.connection.open_stream().await?)
    }

    /// Sends one request; read the reply from the returned stream.
    pub async fn infer(&self, request: Infer) -> Result<Reply, RemoteError> {
        let mut stream = self.open_stream().await?;
        stream.send(&Message::Infer(request)).await?;
        Ok(Reply {
            stream,
            done: None,
            _link: Arc::clone(&self.link),
        })
    }
}

/// The streamed answer to one [`Session::infer`].
pub struct Reply {
    stream: MessageStream,
    done: Option<Done>,
    // A reply outlives its `Session` if the caller drops that first.
    _link: Arc<Link>,
}

impl Reply {
    /// The hub's closing summary, once [`Reply::next`] has returned `None`.
    pub fn done(&self) -> Option<&Done> {
        self.done.as_ref()
    }

    /// The next piece of the answer, or `None` once the hub says it's done.
    pub async fn next(&mut self) -> Result<Option<Delta>, RemoteError> {
        if self.done.is_some() {
            return Ok(None);
        }
        match self.stream.recv().await? {
            Message::Chunk(chunk) => Ok(Some(chunk.delta)),
            Message::Done(done) => {
                self.done = Some(done);
                Ok(None)
            }
            other => Err(unexpected(other)),
        }
    }
}

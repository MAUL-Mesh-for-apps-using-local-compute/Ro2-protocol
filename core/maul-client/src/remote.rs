//! The apprentice side of the wire protocol: create a device identity, pair
//! with a hub (`PROTOCOL.md` §7), and stream inference from it (§2-§4).
//! The CLI and the SDKs share this code.
//!
//! Connections are direct by IP; relays are not supported yet.

use std::net::SocketAddr;
use std::time::Duration;

use data_encoding::BASE64;
use iroh::{EndpointAddr, EndpointId};
use maul_identity::{pairing_proof, DeviceCert, IdentityError, OwnerRoot, SoftwareSigner};
use maul_net::{MessageStream, NetConfig, NetConnection, NetEndpoint, NetError};
use maul_proto::{
    ClientInfo, Delta, Hello, HelloOk, Infer, Message, PairRequest, PairingLink, Platform, Sdk, V1,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::rfc3339::now_rfc3339;

/// Longer than a pairing code lives, so a slow approval is the hub's call.
const PAIR_REPLY_TIMEOUT: Duration = Duration::from_secs(330);
/// Per address, so an unreachable one doesn't hold up the next.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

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
    /// The `ip:port` that answered at pairing time.
    pub addr: String,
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

/// Binds this identity's endpoint, without a relay.
pub async fn bind_endpoint(identity: &Identity) -> Result<NetEndpoint, NetError> {
    NetEndpoint::bind(NetConfig {
        secret_key: iroh::SecretKey::from_bytes(&identity.node_secret),
        relay_mode: iroh::RelayMode::Disabled,
        max_idle_timeout: None,
    })
    .await
}

fn direct_addr(node_id: &str, addr: &str) -> Result<EndpointAddr, RemoteError> {
    let id: EndpointId = node_id
        .parse()
        .map_err(|_| RemoteError::Address(node_id.to_string()))?;
    let socket: SocketAddr = addr
        .parse()
        .map_err(|_| RemoteError::Address(addr.to_string()))?;
    Ok(EndpointAddr::new(id).with_ip_addr(socket))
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

    let endpoint = bind_endpoint(identity).await?;
    let mut reached = None;
    for addr in &link.addrs {
        let target = direct_addr(&link.node_id, addr)?;
        if let Ok(Ok(connection)) =
            tokio::time::timeout(CONNECT_TIMEOUT, endpoint.connect(target)).await
        {
            reached = Some((connection, addr.clone()));
            break;
        }
    }
    let (connection, addr) = reached.ok_or(RemoteError::Unreachable)?;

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
        addr,
        owner_root_public_key_b64: pair_ok.owner_root_public_key,
        device_cert_b64: pair_ok.device_cert,
        pass_b64: pair_ok.pass,
    })
}

/// A connection to a paired hub, after a successful `hello`.
pub struct Session {
    // Held so the connection stays up.
    _endpoint: NetEndpoint,
    connection: NetConnection,
    /// What the hub said about itself.
    pub hello: HelloOk,
}

impl Session {
    /// Connects and says `hello` with the pass from pairing.
    pub async fn connect(identity: &Identity, hub: &KnownHub) -> Result<Self, RemoteError> {
        let endpoint = bind_endpoint(identity).await?;
        let connection = endpoint
            .connect(direct_addr(&hub.node_id, &hub.addr)?)
            .await?;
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
            _endpoint: endpoint,
            connection,
            hello,
        })
    }

    /// Opens a new stream, for requests this type has no method for.
    pub async fn open_stream(&self) -> Result<MessageStream, RemoteError> {
        Ok(self.connection.open_stream().await?)
    }

    /// Sends one request; read the reply from the returned stream.
    pub async fn infer(&self, request: Infer) -> Result<Reply, RemoteError> {
        let mut stream = self.open_stream().await?;
        stream.send(&Message::Infer(request)).await?;
        Ok(Reply {
            stream,
            done: false,
        })
    }
}

/// The streamed answer to one [`Session::infer`].
pub struct Reply {
    stream: MessageStream,
    done: bool,
}

impl Reply {
    /// The next piece of the answer, or `None` once the hub says it's done.
    pub async fn next(&mut self) -> Result<Option<Delta>, RemoteError> {
        if self.done {
            return Ok(None);
        }
        match self.stream.recv().await? {
            Message::Chunk(chunk) => Ok(Some(chunk.delta)),
            Message::Done(_) => {
                self.done = true;
                Ok(None)
            }
            other => Err(unexpected(other)),
        }
    }
}

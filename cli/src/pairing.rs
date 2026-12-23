//! `maul pair <link>`: the apprentice side of `PROTOCOL.md` §7.

use std::time::Duration;

use data_encoding::BASE64;
use maul_identity::{pairing_proof, DeviceCert, OwnerRoot, SoftwareSigner};
use maul_proto::{Message, PairRequest, PairingLink, V1};

use crate::identity::{decode_device_cert, encode_device_cert};
use crate::rfc3339::now_rfc3339;
use crate::store::{KnownHub, Store};
use crate::wire::{bind_endpoint, parse_direct_addr};

/// Longer than the code lives, so a slow approval is the hub's call.
const REPLY_TIMEOUT: Duration = Duration::from_secs(330);

/// Per address, so an unreachable one doesn't hold up the next.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

pub async fn cmd_pair(store: &Store, link: &str) -> anyhow::Result<()> {
    let mut identity = store.load_identity()?;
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

    let endpoint = bind_endpoint(&identity).await?;
    let mut reached = None;
    for addr in &link.addrs {
        let target = parse_direct_addr(&link.node_id, addr)?;
        if let Ok(Ok(connection)) =
            tokio::time::timeout(CONNECT_TIMEOUT, endpoint.connect(target)).await
        {
            reached = Some((connection, addr.clone()));
            break;
        }
    }
    let Some((connection, addr)) = reached else {
        anyhow::bail!("could not reach the hub at any address in the link");
    };

    let mut stream = connection.open_stream().await?;
    stream
        .send(&Message::PairRequest(PairRequest {
            v: V1,
            device_cert,
            proof,
        }))
        .await?;
    println!("Waiting for approval on the hub...");

    match tokio::time::timeout(REPLY_TIMEOUT, stream.recv()).await?? {
        Message::PairOk(pair_ok) => {
            let adopted = decode_device_cert(&pair_ok.device_cert)?;
            let owner_key: [u8; 32] = BASE64
                .decode(pair_ok.owner_root_public_key.as_bytes())?
                .try_into()
                .map_err(|_| anyhow::anyhow!("hub sent a malformed owner key"))?;
            adopted.verify(&owner_key)?;
            anyhow::ensure!(
                adopted.device_id == identity.device_id && adopted.owner_id == link.owner_id,
                "hub returned a certificate for something else"
            );
            identity.owner_id = link.owner_id.clone();
            identity.device_cert = adopted;
            store.save_identity(&identity)?;
            store.save_hub(&KnownHub {
                name: link.hub_name.clone(),
                node_id: link.node_id.clone(),
                addr,
                owner_root_public_key_b64: pair_ok.owner_root_public_key,
                device_cert_b64: pair_ok.device_cert,
                pass_b64: pair_ok.pass,
            })?;
            println!("Paired with hub \"{}\".", link.hub_name);
            Ok(())
        }
        Message::Error(err) => anyhow::bail!("pairing rejected: {:?} ({})", err.code, err.message),
        other => anyhow::bail!("unexpected reply to pair_request: {other:?}"),
    }
}

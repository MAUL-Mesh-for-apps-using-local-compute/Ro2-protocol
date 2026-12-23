//! `maul pair --announce <file>`: the apprentice side of `PROTOCOL.md`
//! §7's pairing flow. Reads a hub's announce file (this reference CLI's
//! stand-in for scanning its QR code — see `hub::Announce`'s doc
//! comment), self-signs a device cert for that hub's `owner_id`, and
//! sends `pair_request`.

use std::path::Path;

use data_encoding::BASE64;
use hmac::{Hmac, Mac};
use maul_identity::{DeviceCert, OwnerRoot, SoftwareSigner};
use maul_proto::{Message, PairRequest, V1};
use sha2::Sha256;

use crate::hub::Announce;
use crate::identity::{decode_device_cert, encode_device_cert};
use crate::rfc3339::now_rfc3339;
use crate::store::{KnownHub, Store};
use crate::wire::{bind_endpoint, parse_direct_addr};

type HmacSha256 = Hmac<Sha256>;

pub async fn cmd_pair(store: &Store, announce_path: &Path) -> anyhow::Result<()> {
    let mut identity = store.load_identity()?;
    let announce: Announce = serde_json::from_slice(&std::fs::read(announce_path)?)?;

    let owner = OwnerRoot::from_secret_bytes(&identity.owner_secret);
    let hw_signer = SoftwareSigner::from_bytes(&identity.hw_secret)?;
    let self_signed = DeviceCert::create(
        &identity.device_id,
        &identity.display_name,
        identity.platform,
        &identity.device_cert.iroh_node_id,
        &announce.owner_id,
        now_rfc3339(),
        &hw_signer,
        &owner,
    );
    let encoded_cert = encode_device_cert(&self_signed);

    let mut mac = <HmacSha256 as Mac>::new_from_slice(announce.pairing_code.as_bytes())
        .expect("HMAC accepts a key of any length");
    mac.update(encoded_cert.as_bytes());
    let proof = BASE64.encode(&mac.finalize().into_bytes());

    let endpoint = bind_endpoint(&identity).await?;
    let addr = parse_direct_addr(&announce.node_id, &announce.addr)?;
    let connection = endpoint.connect(addr).await?;
    let mut stream = connection.open_stream().await?;
    stream
        .send(&Message::PairRequest(PairRequest {
            v: V1,
            device_cert: encoded_cert,
            proof,
        }))
        .await?;

    match stream.recv().await? {
        Message::PairOk(pair_ok) => {
            let adopted = decode_device_cert(&pair_ok.device_cert)?;
            identity.owner_id = announce.owner_id.clone();
            identity.device_cert = adopted;
            store.save_identity(&identity)?;

            store.save_hub(&KnownHub {
                name: announce.hub_name.clone(),
                node_id: announce.node_id.clone(),
                addr: announce.addr.clone(),
                owner_root_public_key_b64: pair_ok.owner_root_public_key,
                device_cert_b64: encode_device_cert(&identity.device_cert),
                pass_b64: pair_ok.pass,
            })?;
            println!("Paired with hub \"{}\".", announce.hub_name);
            Ok(())
        }
        Message::Error(err) => anyhow::bail!("pairing rejected: {:?} ({})", err.code, err.message),
        other => anyhow::bail!("unexpected reply to pair_request: {other:?}"),
    }
}

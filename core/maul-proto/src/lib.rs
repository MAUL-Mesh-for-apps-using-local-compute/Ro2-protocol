//! Rule of Two v1 framing and message types, per `PROTOCOL.md`.
//!
//! This crate is transport-agnostic: it defines the wire frame codec and the
//! JSON message shapes, but doesn't open connections. `maul-net` (G1.4) wraps
//! [`frame::encode_message`]/[`frame::decode_message`] around iroh's async
//! QUIC streams.

pub mod common;
pub mod frame;
pub mod link;
pub mod message;
pub mod step;

pub use common::{ErrorCode, NetworkPath, Platform, Sdk, Thermal, V1};
pub use frame::{
    decode_frame, decode_message, encode_frame, encode_message, FrameError, MAX_FRAME_LEN,
};
pub use link::{LinkError, PairingLink};
pub use message::{
    Cancel, Capabilities, Chunk, ClientInfo, Delta, Done, Embed, EmbedResult, Error, Hello,
    HelloOk, HubInfo, Infer, Message, ModelInfo, PairOk, PairRequest, Ping, Pong, Presence,
    PresenceSub, Quota, Revocation, Revoke, Usage,
};
pub use step::{DataLocality, Need, Privacy, Step, StepKind};

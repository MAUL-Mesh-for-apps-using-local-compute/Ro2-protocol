//! Length-prefixed JSON framing, per `PROTOCOL.md` §1.
//!
//! Each frame is a `u32` big-endian length followed by that many bytes of
//! UTF-8 JSON, capped at [`MAX_FRAME_LEN`]. This module is transport-agnostic
//! (plain `std::io`); `maul-net` (G1.4) adapts it to iroh's async QUIC
//! streams.

use std::io::{self, Read};

use crate::message::Message;

/// Maximum frame size: 4 MiB, per `PROTOCOL.md` §1.
pub const MAX_FRAME_LEN: u32 = 4 * 1024 * 1024;

/// Every error here corresponds to the single wire-level error code
/// `PROTOCOL.md` §1 specifies for framing problems: `bad_request`.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    #[error("frame payload of {0} bytes exceeds the {MAX_FRAME_LEN}-byte maximum")]
    Oversize(usize),
    #[error("i/o error reading or writing a frame: {0}")]
    Io(#[from] io::Error),
    #[error("frame payload is not valid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
}

impl FrameError {
    /// The Rule of Two error code a peer MUST reply with for this failure.
    pub fn error_code(&self) -> &'static str {
        "bad_request"
    }
}

/// Encodes `payload` (already-serialized JSON bytes) as one length-prefixed
/// frame.
pub fn encode_frame(payload: &[u8]) -> Result<Vec<u8>, FrameError> {
    if payload.len() > MAX_FRAME_LEN as usize {
        return Err(FrameError::Oversize(payload.len()));
    }
    let len = payload.len() as u32;
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Reads exactly one length-prefixed frame's payload bytes from `reader`.
///
/// Returns [`FrameError::Oversize`] without reading the claimed payload if
/// the declared length exceeds [`MAX_FRAME_LEN`], so an adversarial peer
/// can't force an unbounded read.
pub fn decode_frame<R: Read>(reader: &mut R) -> Result<Vec<u8>, FrameError> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)?;
    let len = u32::from_be_bytes(len_buf);
    if len > MAX_FRAME_LEN {
        return Err(FrameError::Oversize(len as usize));
    }
    let mut buf = vec![0u8; len as usize];
    reader.read_exact(&mut buf)?;
    Ok(buf)
}

/// Serializes `message` and encodes it as one frame.
pub fn encode_message(message: &Message) -> Result<Vec<u8>, FrameError> {
    let json = serde_json::to_vec(message)?;
    encode_frame(&json)
}

/// Reads one frame from `reader` and deserializes it as a [`Message`].
pub fn decode_message<R: Read>(reader: &mut R) -> Result<Message, FrameError> {
    let payload = decode_frame(reader)?;
    let message = serde_json::from_slice(&payload)?;
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn encode_decode_round_trips() {
        let payload = b"{\"type\":\"ping\",\"v\":1,\"nonce\":\"abc\"}".to_vec();
        let framed = encode_frame(&payload).unwrap();
        let mut cursor = Cursor::new(framed);
        let decoded = decode_frame(&mut cursor).unwrap();
        assert_eq!(decoded, payload);
    }

    #[test]
    fn encode_rejects_oversize_payload() {
        let payload = vec![0u8; MAX_FRAME_LEN as usize + 1];
        let err = encode_frame(&payload).unwrap_err();
        assert_eq!(err.error_code(), "bad_request");
        assert!(matches!(err, FrameError::Oversize(_)));
    }

    #[test]
    fn decode_rejects_oversize_header_without_reading_body() {
        let mut header = (MAX_FRAME_LEN + 1).to_be_bytes().to_vec();
        // No body bytes follow; a reader that tried to read the declared
        // length would hit EOF. The oversize check must fire first.
        let mut cursor = Cursor::new(&mut header);
        let err = decode_frame(&mut cursor).unwrap_err();
        assert_eq!(err.error_code(), "bad_request");
        assert!(matches!(err, FrameError::Oversize(_)));
    }

    #[test]
    fn decode_rejects_truncated_frame() {
        let mut framed = encode_frame(b"{}").unwrap();
        framed.truncate(framed.len() - 1);
        let mut cursor = Cursor::new(framed);
        let err = decode_frame(&mut cursor).unwrap_err();
        assert_eq!(err.error_code(), "bad_request");
        assert!(matches!(err, FrameError::Io(_)));
    }

    #[test]
    fn decode_rejects_malformed_json() {
        let framed = encode_frame(b"not json").unwrap();
        let mut cursor = Cursor::new(framed);
        let err = decode_message(&mut cursor).unwrap_err();
        assert_eq!(err.error_code(), "bad_request");
        assert!(matches!(err, FrameError::InvalidJson(_)));
    }

    #[test]
    fn message_round_trips_through_a_frame() {
        let json = include_str!("../../../spec/examples/valid/ping.json");
        let message: Message = serde_json::from_str(json).unwrap();
        let framed = encode_message(&message).unwrap();
        let mut cursor = Cursor::new(framed);
        let decoded = decode_message(&mut cursor).unwrap();
        assert_eq!(decoded, message);
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(10_000))]

        #[test]
        fn frame_round_trip_preserves_arbitrary_payloads(
            payload in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..4096)
        ) {
            let framed = encode_frame(&payload).unwrap();
            let mut cursor = Cursor::new(framed);
            let decoded = decode_frame(&mut cursor).unwrap();
            proptest::prop_assert_eq!(decoded, payload);
        }

        #[test]
        fn any_oversize_payload_is_rejected_at_encode(
            extra in 1usize..4096
        ) {
            let payload = vec![0u8; MAX_FRAME_LEN as usize + extra];
            let err = encode_frame(&payload);
            proptest::prop_assert!(matches!(err, Err(FrameError::Oversize(_))));
        }

        #[test]
        fn any_oversize_declared_length_is_rejected_at_decode(
            len in (MAX_FRAME_LEN + 1)..=u32::MAX
        ) {
            let mut header = len.to_be_bytes().to_vec();
            let mut cursor = Cursor::new(&mut header);
            let err = decode_frame(&mut cursor);
            proptest::prop_assert!(matches!(err, Err(FrameError::Oversize(_))));
        }
    }
}

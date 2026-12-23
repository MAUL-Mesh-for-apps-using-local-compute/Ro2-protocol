#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;

// Feeds arbitrary bytes straight into the frame + message decoder. Per
// PROTOCOL.md §1, a malformed or oversize frame must produce a
// bad_request-mappable error, never a panic.
fuzz_target!(|data: &[u8]| {
    let mut cursor = Cursor::new(data);
    let _ = maul_proto::decode_message(&mut cursor);
});

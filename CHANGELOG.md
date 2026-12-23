# Changelog

Nothing has been released.

## Unreleased

- Rule of Two v1 draft: framing, identity, passes, pairing, inference, presence.
- Reference hub and `maul` CLI, with a `llama-server` backend.
- Pairing links with a QR code; home-network addresses in the link.
- Local OpenAI-compatible endpoint (loopback, token).
- First Swift and Python client libraries.

### Security

- The hub served `infer` and `presence_sub` to connections that had never
  sent `hello`, once any device had paired. Fixed before any release.

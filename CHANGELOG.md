# Changelog

Nothing has been released.

## Unreleased

- Rule of Two v1 draft: framing, identity, passes, pairing, inference, presence.
- Reference hub and `maul` CLI, with a `llama-server` backend.
- Pairing links with a QR code; home-network addresses in the link.
- Local OpenAI-compatible endpoint (loopback, token).
- First Swift, Kotlin, Python and JavaScript client libraries.
- `maul serve`: the local endpoint on a paired device, used by Node to reach
  a hub over the mesh.
- Hubs announce themselves on the local network; `maul discover`, and
  nearby-hub lists in the Swift and Kotlin libraries.
- Client libraries and `maul serve` connect from one port, so a busy app no
  longer grows the hub's memory with each request.
- `maul-hubd`, a background hub with a loopback web page; systemd unit and
  Windows service installer.

### Security

- The hub served `infer` and `presence_sub` to connections that had never
  sent `hello`, once any device had paired. Fixed before any release.

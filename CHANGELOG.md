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
- `maul hub invite --tools` lets a chosen guest use tools. Off by default.
- `maul-hubd` has a loopback JSON API for programs that run the hub, and can
  stop with the program that started it (`exit_with_stdin`).
- `maul hub invite <name>` lets another person use the hub, with a daily limit
  and an end date (100 requests and 7 days unless changed). Guests wait in
  line, cannot use tools, and `maul hub revoke` cuts them off mid-reply.
- `maul hub devices` and the `maul-hubd` page show what each device used.
- The local API's token stays the same across restarts.
- Fixed: daily time limits were never counted.
- `maul hub start --engine-url` serves a model from Ollama or another
  OpenAI-compatible server already running on the machine.
- The hub reports the loaded model's name, limits it to 8,192 tokens of
  context and one request at a time by default (`--context`, `--parallel`),
  uses a free port for `llama-server`, and fails fast if it cannot start.
- Fixed: a reply silent for 30 s (a long prompt on a small machine) was cut off
  and reported as a success; a broken stream is now an error; too long a prompt
  returns `context_too_long`; debug builds no longer panic on `--model`.
- A workflow that builds hub archives for macOS, Linux and Windows, and CI
  keeps the Android sample APK. Nothing is published.
- `maul-hubd`, a background hub with a loopback web page; systemd unit and
  Windows service installer.

### Security

- The hub served `infer` and `presence_sub` to connections that had never
  sent `hello`, once any device had paired. Fixed before any release.

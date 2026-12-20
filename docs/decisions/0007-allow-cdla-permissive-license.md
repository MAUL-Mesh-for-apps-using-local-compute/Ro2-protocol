# 0007: Allow the CDLA-Permissive-2.0 licence for `webpki-roots`

## Context
G1.4 (`maul-net`) adds `iroh` as a dependency for the Rule of Two transport. `iroh`'s relay/DNS-discovery support (`iroh-relay`, `iroh-dns`) unconditionally depends on `webpki-roots` (bundled Mozilla root CA certificates, used to verify TLS when dialing a relay or DNS-over-HTTPS server). `webpki-roots` 1.0.12's licence is `CDLA-Permissive-2.0` — the Linux Foundation's "Community Data License Agreement – Permissive – Version 2.0" — which isn't on `CLAUDE.md`'s allow-list (MIT, Apache-2.0, BSD, MPL-2.0, ISC, Zlib, Unicode).

Unlike G1.1's NCSA exception (`docs/decisions/0006-ncsa-license-for-fuzz-tooling.md`), this one ships in every build that uses `maul-net`'s relay support — it isn't dev-only tooling, so that ADR's narrow scoping doesn't cover it.

Checked the licence text directly (`cdla.dev/permissive-2-0`, cross-referenced against `spdx.org/licenses/CDLA-Permissive-2.0.html`): it's a data licence (root CA bundles are data, not code) with no copyleft or share-alike term, no attribution/copyright-notice requirement, and no restriction on commercial use or combining with other licences. Its only condition is that a recipient who *shares* the data (modified or not) makes the licence text available alongside it — which `webpki-roots` already does by shipping its own `LICENSE` file in the crate. In substance it's at least as permissive as the already-allowed BSD-3-Clause/MIT, just a distinct SPDX identifier written for data bundles rather than source code.

Also fixed a related false-positive while investigating: `cargo deny check licenses` was additionally flagging `Unlicense` (from `async_io_stream`, `pharos`, `ws_stream_wasm`) pulled in via `iroh-relay`'s `wasm32`-only websocket fallback (`target.'cfg(all(target_family = "wasm", target_os = "unknown"))'`). This repo never builds for `wasm32` (`ARCHITECTURE.md` §2/§12: macOS/Linux/Windows for the hub/CLI, iOS/Android for the client SDKs via UniFFI) — `deny.toml` had no `[graph].targets` restriction, so `cargo-deny` was evaluating licence requirements for a target this repo will never compile for. Fixed by adding an explicit `targets` list to `[graph]` covering this repo's actual platforms, which removes those wasm-only crates from the evaluated graph entirely — not a licence-allow-list change, just a scope correction.

## Decision
Add `CDLA-Permissive-2.0` to `deny.toml`'s license allow-list, unscoped (unlike the fuzz-only NCSA exception, this one needs to cover a normal, shipped dependency). Record `webpki-roots` in `docs/dependencies.md` with this ADR as the "why".

## Alternatives considered
- **Disable iroh's relay/DNS features to avoid the dependency entirely.** Rejected: relay fallback is core to `ARCHITECTURE.md` §5 ("iroh handles hole punching and falls back to whatever relay map the client is configured with") and this gate's own acceptance check ("works with relays forced... using a local relay in tests"). Dropping it would mean failing G1.4's acceptance check to avoid a dependency that, on inspection, poses no real licensing problem.
- **Vendor a different root-certificate source.** Rejected: `iroh-relay`/`iroh-dns` depend on `webpki-roots` directly, not through a swappable abstraction this repo controls; forking or patching n0's crates over a licence that turns out to be compatible anyway would be pure overhead.
- **Stop and ask the maintainer every time, as a blanket rule.** The maintainer's standing guidance from this same session (when the NCSA question came up at G1.1) was: verify whether the licence is safe for this open-source repo to use, and proceed if so, rather than defaulting to asking each time a permissive-but-unlisted licence shows up. This ADR documents that verification so it doesn't need re-deriving.

## Consequences
- `deny.toml`'s allow-list now includes `CDLA-Permissive-2.0` for the whole workspace (not scoped to a sub-crate the way the NCSA exception was), since `webpki-roots` is a normal, shipped dependency of `maul-net`.
- Future dependencies under `CDLA-Permissive-2.0` elsewhere in this repo don't need a fresh maintainer check — this ADR already establishes it's compatible with the project's MIT licensing and allow-list goals.
- `deny.toml`'s `[graph].targets` list should be kept in sync with `ARCHITECTURE.md` §2/§12 if this repo's supported platforms change.

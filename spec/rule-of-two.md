# Rule of Two protocol, version 1 (draft)

Rule of Two is how MAUL devices talk. A **master** (hub) serves models. An **apprentice** (client) sends steps of an agent's work. This document is normative for v1; the agent copies it to `spec/rule-of-two.md` at gate L0 and keeps both in sync. Key words MUST, SHOULD and MAY are used as in RFC 2119.

## 1. Transport
- Connections run over iroh (QUIC) with ALPN `rule-of-two/1`. Both peers are identified by their iroh node IDs (Ed25519 public keys).
- Each request uses its own bidirectional QUIC stream. The first stream of a connection carries the handshake.
- Framing: `u32` big-endian length, then that many bytes of UTF-8 JSON. Maximum frame size 4 MiB. A peer receiving a larger or malformed frame MUST reply `error{code:"bad_request"}` and close the stream.
- Every frame has `"type"` and `"v": 1`.

## 2. Handshake

Apprentice → master:
```json
{ "type": "hello", "v": 1,
  "versions": [1],
  "device_cert": "<base64 cert>",
  "pass": "<base64 biscuit>",
  "client": { "sdk": "swift|kotlin|rust|js|python", "sdk_version": "1.2.0", "app_id": "com.example.journal", "os": "ios 27.1" } }
```

Master → apprentice:
```json
{ "type": "hello_ok", "v": 1, "version": 1,
  "device_cert": "<base64 cert>",
  "hub": { "name": "Priya's MacBook Pro", "platform": "macos", "hub_version": "1.0.0" },
  "capabilities": { "models": [ { "id": "balanced-8b-q4", "context": 32768, "tools": true, "json_schema": true, "vision": false, "reasoning": false } ],
                    "max_concurrent": 2, "features": ["presence", "cancel", "embeddings"] },
  "quota": { "requests_per_min": 60, "seconds_left_today": null } }
```
or `error` with `unauthorized`, `pass_expired`, `pass_revoked`, `version_unsupported`, then close.

**Verification on `hello` (master MUST do all):**
1. Device cert signature chains to an owner root the master trusts (its own owner, or the issuer of a valid guest pass).
2. Cert's `iroh_node_id` equals the connection's remote node ID.
3. Pass signature valid; pass grantee equals the cert's device ID (or app key for app passes); resource equals this hub; not expired; not in the revocation list.
4. Record the effective scopes (models, rates, tools) for the connection.

The apprentice MUST verify the master's cert chains to the expected owner root (its own, or the one named in its guest pass).

## 3. Messages

| Type | Dir | Required fields | Optional |
| --- | --- | --- | --- |
| `presence_sub` | A→M | — | `interval_ms` (≥ 1000) |
| `presence` | M→A | `models_loaded[]`, `free_memory_mb`, `queue_depth`, `on_power`, `thermal` | `p50_latency_ms`, `network: "lan"|"direct"|"relay"` (as seen by master) |
| `infer` | A→M | `request_id` (UUIDv7), `step`, `model` (`id` or `"auto"`), `body` (OpenAI chat completions request, `stream: true`) | `deadline_ms` |
| `chunk` | M→A | `request_id`, `delta` (OpenAI streaming choice delta: `content`, `tool_calls`, `reasoning`) | `index` |
| `done` | M→A | `request_id`, `model`, `usage{prompt_tokens, completion_tokens}`, `ttft_ms`, `latency_ms`, `finish_reason` | `cached_tokens` |
| `embed` | A→M | `request_id`, `model`, `input[]` | — |
| `embed_result` | M→A | `request_id`, `vectors[][]`, `model` | — |
| `cancel` | A→M | `request_id` | — |
| `revoke` | either | `revocation` (signed by owner root) | — |
| `ping` / `pong` | either | `nonce` | — |
| `error` | either | `code`, `message` | `request_id`, `retry_after_ms` |

**Error codes:** `bad_request`, `unauthorized`, `pass_expired`, `pass_revoked`, `forbidden_model`, `quota_exceeded`, `model_unavailable`, `overloaded`, `context_too_long`, `unsupported_capability`, `version_unsupported`, `timeout`, `internal`.

## 4. Step metadata (in every `infer`)
```json
{ "kind": "classify|extract|tool_choice|verify|rewrite|plan|write|summarize|reason|other",
  "est_prompt_tokens": 850, "max_output_tokens": 256,
  "needs": ["tool_calling", "json_schema", "vision", "long_context", "reasoning"],
  "data_locality": "phone|any",
  "privacy": "devices_only|apple_cloud|any_cloud",
  "latency_budget_ms": 1500,
  "trace_id": "<uuid shared by steps of one agent run>" }
```
Masters MUST NOT log `body` contents. Masters MAY log step metadata counters.

## 5. Passes (Biscuit)

Authority block, signed by the issuing owner root:
```
pass_id("p_01J...");
kind("owner"|"app"|"guest");
issuer("<owner id>");
grantee("<device id or app key id>");
resource("<hub device id>" | "*");      // "*" only for owner passes across own hubs
expires(2027-01-16T00:00:00Z);
check if time($t), $t <= 2027-01-16T00:00:00Z;
```
Optional facts and checks (attenuation blocks MAY only narrow):
```
model_allow("balanced-8b-q4");          // repeated; absent = all
rate_per_min(20);
daily_requests(100);                     // per UTC day, as is daily_seconds
daily_seconds(7200);
tools("none"|"all");
app_id("com.example.journal");          // required for kind("app")
```
Verification uses the Rust `biscuit-auth` authorizer with facts `time(now)`, `resource(this hub)`, `operation("infer"|"embed")`, `model(requested)`. Masters cache verification per connection and recheck expiry at least every minute.

**Revocation object:** `{ "pass_id": "...", "revoked_at": "...", "issuer": "<owner id>", "sig": "<owner root signature>" }`. Masters persist revocations until the pass would have expired.

## 6. Device certificate
```json
{ "v": 1, "device_id": "d_01J...", "display_name": "Priya's iPhone", "platform": "ios",
  "iroh_node_id": "<base32>", "hw_public_key": "<base64 P-256>", "owner_id": "o_01J...",
  "created_at": "2026-12-20T06:00:00Z",
  "hw_sig": "<sig by hw key over the fields above>",
  "owner_sig": "<sig by owner root over the fields above plus hw_sig>" }
```

## 7. Pairing (QR, same network or remote)
1. Master shows `maul://pair?n=<node id>&c=<128-bit one-time code, base32>&h=<hub name>&o=<owner id>[&a=<ip:port>]*[&r=<relay URL>]`, valid 5 minutes, single use. Values are percent-encoded; `a` is an optional, repeatable direct-address hint; `r` is an optional relay the hub is reachable through; unknown parameters are ignored.
2. Apprentice dials `n`, sends `pair_request{ device_cert (self-signed for a new device, or owner-signed), proof: HMAC-SHA256(code, device_cert) }`, where the HMAC key is the code's text and the message is the exact UTF-8 bytes of the `device_cert` field as sent.
3. Master shows "Allow <display_name>?" to the user. On approval: if the apprentice has no owner, the master's owner adopts it (owner root signs its cert); master issues an `owner` pass (or `app` pass for an app instance, or a `guest` pass if the code came from an invite for another person) and returns `pair_ok{ device_cert (owner-signed), pass, owner_root_public_key }`.
4. The one-time code is destroyed after use or expiry. Failed proofs are rate limited (5 per minute).

## 8. Versioning
- Minor additions (new optional fields, new message types guarded by `features`) do not change `v`.
- Breaking changes bump the ALPN (`rule-of-two/2`). Masters SHOULD support the previous version for 12 months.

## 9. Conformance
`spec/test-vectors/` holds canonical frames, certs and passes with expected verification results. Every implementation (Rust core, and any independent implementation) MUST pass them. A conformance runner ships in the CLI: `maul conformance --target <node id>`.

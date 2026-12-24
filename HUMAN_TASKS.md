# Tasks only the maintainer can do

The agent adds detailed, numbered steps here whenever a gate is `WAITING_HUMAN`. This list is what is known in advance, so you can start early. Costs are approximate; check current prices.

This repo is scoped to the Rule of Two protocol, its reference implementation, and thin client SDKs (see `docs/decisions/0004-scope-repo-to-protocol-and-reference-implementation.md`). Tasks that only made sense for the separate, for-profit MAUL product (Apple Developer Program/notarization for a Mac app, Stripe, Play Console, APNs/Firebase, cloud hosting for services) have been removed from this list — they belong to that product's own `HUMAN_TASKS.md` if and when that repo exists.

## Before you start (recommended now)
- [ ] **A second machine (Mac, Linux box, or both) for the two-machine conformance test (G2.5)** and multi-hardware benchmark runs (G6.2). Development works on a single machine; these specific gates need two.
- [ ] **A real iPhone and a real Android phone** for the discovery-parity device checks (G3.3).
- [ ] **GitHub organization/repo name** check — confirm `Ro2-protocol` (or whatever name you settle on) is the name you want public before G5.3.
- [ ] **Trademark search** for "Rule of Two" if you plan to use it as a project/brand name beyond this repo. Consult a lawyer before relying on it commercially.
- [ ] **Package registry accounts** for the 1.0 release gate (G7.4): crates.io, an Apple Developer account for SwiftPM/XCFramework signing (if required by then), a Maven Central / Sonatype account, an npm account, a PyPI account.

## Needed by level
| Gate | What you need to do | Why |
| --- | --- | --- |
| G2.5 | Run the two-machine test script on two computers | Real network behaviour |
| G3.3 | Run the discovery checklist on a real iPhone and a real Android phone | Real local-network permission behaviour |
| G4.2 | Provide (or point at a cloud) NVIDIA GPU machine for the CUDA/Vulkan backend smoke test | GPU backend verification |
| G5.3 | Make the repository public, tag the first release | Agent never publishes or posts for you |
| G6.2 | Run the benchmark on real hardware | Honest, reproducible numbers |
| G7.1 | Optionally engage an external security auditor before 1.0 | Independent verification |
| G7.4 | Create/confirm accounts on crates.io, Maven Central, npm, PyPI (and Apple's tooling if SwiftPM signing needs it) | Publish the 1.0 packages |

## Waiting now
<!-- The agent writes current asks here with exact steps -->

- **G7.2 (not ready for you yet):** the 72-hour `scripts/soak.sh 72` run would
  fail today on memory growth (`docs/progress/G7.2.md`). That gets fixed
  first.

- **G3.6 (try one editor, 10 minutes):** run
  `cargo run -p maul -- init` once, then
  `cargo run -p maul -- hub start --http-port 8765`, and point an editor or
  chat app that supports "OpenAI-compatible" at the values in
  `docs/recipes/README.md`. It should answer `echo: <your message>`. Tell the
  agent which app, and whether it worked.

- **G2.5 (two-machine test, about 20 minutes):** shows it works between two
  real computers. You need a second Mac or Linux machine with Rust and this
  repository, on the same Wi-Fi.
  1. **Direct.** On machine A run `scripts/two-machine-test.sh hub`. Copy the
     `maul pair '...'` link it prints.
  2. On machine B run `scripts/two-machine-test.sh client '<link>'`.
  3. On A, answer `y` to "Allow ...?". B should end with `RESULT: PASS (direct)`.
  4. **Relay.** Stop the hub (Ctrl-C). On machine A, in another terminal, run
     `cargo install iroh-relay --features server` once, then `iroh-relay --dev`
     (listens on port 3340, unencrypted HTTP, for testing only).
  5. On A run `scripts/two-machine-test.sh hub http://<A's IP address>:3340`,
     then repeat steps 2 and 3 with the new link. B should end with
     `RESULT: PASS (relay)`.
  6. Paste both `RESULT` lines, or any error, back to the agent.

- **G5.2 (before launch, 2 minutes):** `SECURITY.md` tells people to report
  privately, but that is switched off.
  1. On GitHub open the repository → **Settings** → **Advanced Security**.
  2. Next to **Private vulnerability reporting**, click **Enable**.
  3. Optional: **Issues** → **Labels** → **New label** → `good first issue`,
     if it is not already there.

- **G1.1 (passed, non-blocking):** a new nightly GitHub Actions workflow, `.github/workflows/fuzz-nightly.yml`, fuzzes `maul-proto`'s frame decoder for 10 minutes every night at 07:00 UTC. This sandbox has no way to see this repo's Actions runs, so once it's merged:
  1. Go to the repo's **Actions** tab → **Fuzz (nightly)** workflow.
  2. Either wait for the first scheduled run, or click **Run workflow** to trigger it immediately (it's also listed under `workflow_dispatch`).
  3. Confirm it goes green (no crash found in `cargo fuzz run frame_decode -- -max_total_time=600`). If it fails, the job uploads `fuzz/artifacts/` as a build artifact — download and paste the crashing input into a new issue or straight into the next session.

## G6.1 benchmark: a fallback endpoint (costs money)

Why: two of the three benchmark configurations compare against a cloud model.
This repo supplies none, and running one spends money.

1. Choose any OpenAI-compatible provider and model, and create an API key.
2. In your own terminal (never paste the key into a chat or a file in the
   repo), set `MAUL_BENCH_FALLBACK_URL` (ending in `/v1`),
   `MAUL_BENCH_FALLBACK_KEY`, `MAUL_BENCH_FALLBACK_MODEL`,
   `MAUL_BENCH_PRICE_IN`, `MAUL_BENCH_PRICE_OUT` (USD per million tokens) and
   `MAUL_BENCH_PRICE_DATE`.
3. Run `scripts/bench-hub.sh <model.gguf> 100`. That is at most 300 cases per
   configuration sent to the provider.
4. Tell me the path of the report it prints.

Or tell me to skip it, and the report will keep saying "not run".


## G4.2: one smoke test on an NVIDIA GPU

Why: the gate needs it and there is no NVIDIA hardware here. A rented cloud
GPU also works, but costs money.

1. On Linux with an NVIDIA GPU, build `llama.cpp` with CUDA
   (`docs/guide/gpu.md`).
2. In this repo: `scripts/fetch-models.sh ~/.cache/ro2-models`
3. Run:
   ```sh
   LLAMA_ARG_CTX_SIZE=4096 RO2_TOOL_TEST=1 \
   RO2_LLAMA_SERVER=/path/to/llama.cpp/build/bin/llama-server \
   RO2_LLAMA_MODEL=~/.cache/ro2-models/granite-4.1-3b-Q4_K_M.gguf \
   cargo test -p maul-hub --features llama-integration --test tool_calling -- --nocapture
   ```
4. Paste back the output and `nvidia-smi --query-gpu=name,driver_version --format=csv`.

## G3.3: see a hub appear on an Android phone

Why: discovery has to be seen on a real device. Needs an Android phone on the
same Wi-Fi as your laptop.

1. Build and install the sample app (`android/README.md`, then
   `gradle -p android/sdk :sample:installDebug` with the phone plugged in).
2. On the laptop: `cargo run -p maul -- init`, then
   `cargo run -p maul -- hub start`.
3. Open the app. Tell me how many seconds until "Nearby hubs" shows the hub
   (the target is under 3), and any error.

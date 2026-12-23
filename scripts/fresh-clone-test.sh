#!/usr/bin/env bash
# Clones the current commit into an empty directory, builds and tests it,
# then follows the README quick start with the echo backend.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
work=$(mktemp -d)
hub=""
trap '[ -z "$hub" ] || kill $hub 2>/dev/null || true; rm -rf "$work"' EXIT
git clone -q "$root" "$work/repo"
cd "$work/repo"

cargo build --workspace
cargo test --workspace

maul=target/debug/maul
$maul --home "$work/hub" init >/dev/null
$maul --home "$work/hub" hub start --yes >"$work/hub.log" 2>&1 &
hub=$!
for _ in $(seq 100); do
  [ -s "$work/hub/pairing-link" ] && break
  sleep 0.1
done
$maul --home "$work/client" init >/dev/null
$maul --home "$work/client" pair "$(cat "$work/hub/pairing-link")"
[ "$($maul --home "$work/client" chat hello)" = "echo: hello" ]
echo "fresh clone: OK"

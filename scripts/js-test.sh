#!/usr/bin/env bash
# Runs the JavaScript tests and example against a real hub in echo mode.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build -q -p maul
MAUL_HOME=$(mktemp -d)
export MAUL_HOME
target/debug/maul init >/dev/null
target/debug/maul hub start --http-port 0 >"$MAUL_HOME/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$MAUL_HOME"' EXIT
for _ in $(seq 100); do
  [ -s "$MAUL_HOME/local-endpoint" ] && break
  sleep 0.1
done
node --test js/test/*.test.mjs
node js/examples/chat.mjs

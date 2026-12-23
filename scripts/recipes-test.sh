#!/usr/bin/env bash
# Runs the tested recipes in docs/recipes against a real hub in echo mode.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build -q -p maul
MAUL_HOME=$(mktemp -d)
export MAUL_HOME
python3 -m venv "$MAUL_HOME/venv"
"$MAUL_HOME/venv/bin/pip" install -q "openai>=1,<3"
target/debug/maul init >/dev/null
target/debug/maul hub start --http-port 0 >"$MAUL_HOME/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$MAUL_HOME"' EXIT
for _ in $(seq 100); do
  [ -s "$MAUL_HOME/local-endpoint" ] && break
  sleep 0.1
done
out=$("$MAUL_HOME/venv/bin/python" -I docs/recipes/openai-sdk.py)
echo "$out"
[ "$(grep -c '^echo: ping$' <<<"$out")" = 2 ]

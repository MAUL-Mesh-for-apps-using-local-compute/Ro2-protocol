#!/usr/bin/env bash
# Installs the package in a fresh virtual environment and runs the example
# against a real hub in echo mode.
set -euo pipefail

cd "$(dirname "$0")/.."
scripts/build-python.sh
cargo build -q -p maul
home=$(mktemp -d)
python3 -m venv "$home/venv"
"$home/venv/bin/pip" install -q ./python
target/debug/maul --home "$home" init >/dev/null
target/debug/maul --home "$home" hub start --yes --name "Python test hub" >"$home/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$home"' EXIT
for _ in $(seq 100); do
  [ -s "$home/pairing-link" ] && break
  sleep 0.1
done
# Run from the temporary directory so the installed package is the one used.
example="$PWD/python/examples/chat.py"
link="$(cat "$home/pairing-link")"
out=$(cd "$home" && "$home/venv/bin/python" "$example" "$link")
echo "$out"
grep -q "Paired with Python test hub" <<<"$out"
grep -q "ping" <<<"$out"

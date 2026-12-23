#!/usr/bin/env bash
# Runs the JavaScript tests and example against a real hub in echo mode, with
# a second device paired to it, then type-checks the declarations.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build -q -p maul
MAUL_BIN=$PWD/target/debug/maul
MAUL_HOME=$(mktemp -d)
MAUL_APPRENTICE_HOME=$(mktemp -d)
export MAUL_BIN MAUL_HOME MAUL_APPRENTICE_HOME
"$MAUL_BIN" init >/dev/null
"$MAUL_BIN" hub start --yes --http-port 0 >"$MAUL_HOME/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$MAUL_HOME" "$MAUL_APPRENTICE_HOME"' EXIT
for _ in $(seq 100); do
  [ -s "$MAUL_HOME/local-endpoint" ] && break
  sleep 0.1
done
link=$(sed -n "s/.*maul pair '\(.*\)'.*/\1/p" "$MAUL_HOME/hub.log")
"$MAUL_BIN" --home "$MAUL_APPRENTICE_HOME" init >/dev/null
"$MAUL_BIN" --home "$MAUL_APPRENTICE_HOME" pair "$link" >/dev/null
node --test js/test/*.test.mjs
node js/examples/chat.mjs
# A private cache, so a broken ~/.npm does not matter.
npx --cache "$MAUL_HOME/npm" --yes -p typescript@5.9.3 tsc --noEmit --strict --target es2022 --module nodenext \
  --lib es2022,dom js/test/types.ts

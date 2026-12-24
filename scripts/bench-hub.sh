#!/usr/bin/env bash
# Starts a hub with a real model and runs the benchmark against it.
#   scripts/bench-hub.sh <model.gguf> [cases per category] [config]
# RO2_LLAMA_SERVER names llama-server if it is not on PATH.
set -euo pipefail

cd "$(dirname "$0")/.."
model=$1
limit=${2:-1000}
cargo build --release -q -p maul -p maul-bench
scripts/fetch-bfcl.sh >/dev/null
home=$(mktemp -d)
target/release/maul --home "$home" init >/dev/null
# Room for the largest tool lists.
LLAMA_ARG_CTX_SIZE=${LLAMA_ARG_CTX_SIZE:-8192} target/release/maul --home "$home" hub start \
  --model "$model" --llama-server "${RO2_LLAMA_SERVER:-llama-server}" --http-port 0 >"$home/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$home"' EXIT
for _ in $(seq 600); do
  [ -s "$home/local-endpoint" ] && break
  kill -0 $hub || { cat "$home/hub.log"; exit 1; }
  sleep 0.2
done
if [ -n "${3:-}" ]; then which=(--config "$3"); else which=(--all); fi
target/release/bench run "${which[@]}" --limit "$limit" --home "$home"

#!/usr/bin/env bash
# Pairs a second device with a hub that serves a model from an engine already
# running on this machine, and chats with it.
#
#   scripts/engine-test.sh <engine-url> <model>
#
# With RO2_TOOL_CALL=1 it also needs the model to answer with a tool call
# through the hub's local API. Build first: cargo build -p maul
set -euo pipefail

url=${1:?usage: engine-test.sh <engine-url> <model>}
model=${2:?usage: engine-test.sh <engine-url> <model>}
cd "$(dirname "$0")/.."
maul=$PWD/target/debug/maul
home=$(mktemp -d)
guest=$(mktemp -d)
"$maul" --home "$home" init >/dev/null
"$maul" --home "$guest" init >/dev/null
"$maul" --home "$home" hub start --yes --no-advertise --http-port 0 \
  --engine-url "$url" --engine-model "$model" >"$home/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$home" "$guest"' EXIT
for _ in $(seq 100); do
  [ -s "$home/local-endpoint" ] && break
  kill -0 $hub 2>/dev/null || { cat "$home/hub.log"; exit 1; }
  sleep 0.1
done
"$maul" --home "$guest" pair "$(cat "$home/pairing-link")" >/dev/null
reply=$("$maul" --home "$guest" chat "Reply with one short sentence about the sea.")
[ -n "$reply" ]
echo "PASS paired device: $reply"

if [ -n "${RO2_TOOL_CALL:-}" ]; then
  { read -r base; read -r token; } <"$home/local-endpoint"
  curl -sS --fail -m 60 -H "Authorization: Bearer $token" \
    -H 'Content-Type: application/json' "$base/chat/completions" -d '{
      "model": "auto", "stream": true, "max_tokens": 100,
      "messages": [{"role": "user", "content": "What is the weather in Pune?"}],
      "tools": [{"type": "function", "function": {"name": "get_weather",
        "description": "Current weather for a city",
        "parameters": {"type": "object", "required": ["city"],
          "properties": {"city": {"type": "string"}}}}}]}' >"$home/tools.txt"
  # The arguments arrive in pieces.
  python3 -I - "$home/tools.txt" <<'PY'
import json, sys
name = arguments = ""
for line in open(sys.argv[1]):
    if line.startswith("data: {"):
        delta = json.loads(line[6:])["choices"][0]["delta"]
        for call in delta.get("tool_calls", []):
            name += call["function"].get("name", "")
            arguments += call["function"].get("arguments", "")
assert name == "get_weather" and json.loads(arguments) == {"city": "Pune"}, (name, arguments)
PY
  echo "PASS tool call through the local API"
fi

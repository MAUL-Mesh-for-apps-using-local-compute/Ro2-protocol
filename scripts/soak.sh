#!/usr/bin/env bash
# G7.2 soak: a paired device keeps using a real hub (echo backend) for the
# given number of hours. Fails on any failed request, a dead hub, or hub
# memory more than 10% above where it was after warm-up.
#   scripts/soak.sh <hours> [seconds of warm-up]
set -euo pipefail

cd "$(dirname "$0")/.."
hours=${1:?usage: soak.sh <hours> [warm-up seconds]}
warmup=${2:-600}
cargo build --release -q -p maul
maul=$PWD/target/release/maul
hubhome=$(mktemp -d)
device=$(mktemp -d)
"$maul" --home "$hubhome" init >/dev/null
"$maul" --home "$hubhome" hub start --yes --no-advertise >"$hubhome/hub.log" 2>&1 &
hub=$!
trap 'kill $hub 2>/dev/null || true; rm -rf "$hubhome" "$device"' EXIT
link=
for _ in $(seq 100); do
  link=$(sed -n "s/.*maul pair '\(.*\)'.*/\1/p" "$hubhome/hub.log")
  [ -n "$link" ] && break
  sleep 0.1
done
"$maul" --home "$device" init >/dev/null
"$maul" --home "$device" pair "$link" >/dev/null

# The hub allows 60 requests a minute; stay under it.
start=$(date +%s)
end=$((start + $(awk -v h="$hours" 'BEGIN { printf "%d", h * 3600 }')))
requests=0
base=0
peak=0
while [ "$(date +%s)" -lt $end ]; do
  "$maul" --home "$device" chat "soak $requests" >/dev/null
  requests=$((requests + 1))
  if [ $((requests % 100)) -eq 0 ]; then
    "$maul" --home "$device" presence --seconds 2 >/dev/null
  fi
  rss=$(ps -o rss= -p $hub | tr -d ' ')
  if [ $(($(date +%s) - start)) -ge "$warmup" ]; then
    [ $base -eq 0 ] && base=$rss
    [ "$rss" -gt $peak ] && peak=$rss
    if [ $((rss * 10)) -gt $((base * 11)) ]; then
      echo "memory grew from $base KB to $rss KB after $requests requests"
      exit 1
    fi
    [ $((requests % 500)) -eq 0 ] && echo "$requests requests, $rss KB (baseline $base KB)"
  fi
  sleep 1.2
done
echo "passed: $requests requests in $hours h, hub memory baseline $base KB, peak $peak KB"

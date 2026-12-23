#!/usr/bin/env bash
# G2.5: hub on one machine, client on another.
#
#   scripts/two-machine-test.sh hub [relay-url]     on machine A
#   scripts/two-machine-test.sh client '<link>'     on machine B
#
# With a relay URL the hub turns direct paths off, so everything is relayed.
# Both use a fresh temporary identity and the echo backend.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build -q -p maul
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
maul=(target/debug/maul --home "$home")
"${maul[@]}" init --name "two-machine $1" >/dev/null

case "${1:-}" in
  hub)
    if [ -n "${2:-}" ]; then
      "${maul[@]}" hub start --relay "$2" --relay-only
    else
      "${maul[@]}" hub start
    fi
    ;;
  client)
    link=${2:?usage: two-machine-test.sh client '<link>'}
    "${maul[@]}" pair "$link"
    "${maul[@]}" devices
    reply=$("${maul[@]}" chat "two machines")
    echo "$reply"
    "${maul[@]}" conformance
    [ "$reply" = "echo: two machines" ]
    case "$link" in *"&r="*) route=relay ;; *) route=direct ;; esac
    echo "RESULT: PASS ($route) $(uname -sm), commit $(git rev-parse --short HEAD), $(date -u +%F)"
    ;;
  *)
    echo "usage: two-machine-test.sh hub [relay-url] | client '<link>'" >&2
    exit 2
    ;;
esac

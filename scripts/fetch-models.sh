#!/usr/bin/env bash
# Downloads every entry of models.json into a directory and verifies its
# checksum. Usage: scripts/fetch-models.sh <directory>
set -euo pipefail

dest=${1:?usage: fetch-models.sh <directory>}
manifest="$(cd "$(dirname "$0")/.." && pwd)/models.json"
mkdir -p "$dest"

python3 -I -c 'import json, sys
for m in json.load(open(sys.argv[1]))["models"]:
    url = "https://huggingface.co/%s/resolve/%s/%s" % (m["repo"], m["revision"], m["file"])
    print(m["file"], m["sha256"], url)' "$manifest" |
while read -r file sha256 url; do
  if [ ! -f "$dest/$file" ]; then
    curl --fail --location --retry 3 -o "$dest/$file.part" "$url"
    mv "$dest/$file.part" "$dest/$file"
  fi
  echo "$sha256  $dest/$file" | shasum -a 256 -c -
done

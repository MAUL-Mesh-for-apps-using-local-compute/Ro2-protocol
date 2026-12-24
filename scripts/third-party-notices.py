#!/usr/bin/env python3
"""Prints the licence notices of every crate built into the binaries.

Usage: third-party-notices.py <target-triple>...
"""
import json
import pathlib
import subprocess
import sys

packages = {}
for target in sys.argv[1:] or sys.exit(__doc__):
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", target]))
    built = {node["id"] for node in metadata["resolve"]["nodes"]}
    packages.update(
        (p["id"], p) for p in metadata["packages"] if p["id"] in built and p["source"])

for package in sorted(packages.values(), key=lambda p: (p["name"], p["version"])):
    print("=" * 72)
    print(f"{package['name']} {package['version']} ({package['license']})")
    print(package["repository"] or "")
    folder = pathlib.Path(package["manifest_path"]).parent
    for path in sorted(folder.iterdir()):
        if path.is_file() and path.name.upper().startswith(("LICENSE", "COPYING", "NOTICE")):
            print(f"\n--- {path.name} ---\n")
            print(path.read_text(encoding="utf-8", errors="replace"))

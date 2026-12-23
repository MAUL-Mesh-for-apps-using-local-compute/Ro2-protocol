#!/usr/bin/env python3
"""Checks that every relative link in the Markdown files leads somewhere.
External links are not fetched."""

import pathlib
import re
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
files = subprocess.run(
    ["git", "ls-files", "*.md"], cwd=root, capture_output=True, text=True, check=True
).stdout.split()


def anchor(heading):
    return re.sub(r"[^\w\- ]", "", heading.strip().lower()).replace(" ", "-")


broken = []
for name in files:
    text = re.sub(r"```.*?```", "", (root / name).read_text(), flags=re.S)
    text = re.sub(r"`[^`\n]*`", "", text)
    for link in re.findall(r"\]\(([^)\s]+)\)", text):
        if "://" in link or link.startswith("mailto:"):
            continue
        path, _, fragment = link.partition("#")
        target = (root / name).parent / path if path else root / name
        if not target.exists():
            broken.append(f"{name}: {link}")
        elif fragment and target.suffix == ".md":
            headings = re.findall(r"^#+ (.+)$", target.read_text(), flags=re.M)
            if fragment not in map(anchor, headings):
                broken.append(f"{name}: {link} (no such heading)")

print("\n".join(broken) or f"{len(files)} files: all relative links resolve")
sys.exit(1 if broken else 0)

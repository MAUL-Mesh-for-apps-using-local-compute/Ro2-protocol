#!/usr/bin/env python3
"""Validate spec/examples against spec/schemas per spec/test-vectors/manifest.json.

Run from anywhere:
    python3 spec/test-vectors/validate.py

Every "valid" vector must pass schema validation; every "invalid" vector
must fail. This is gate G0.4's conformance check (PROTOCOL.md §9). It has
no third-party dependency other than the `jsonschema` package (MIT
licence, see docs/dependencies.md).
"""

import json
import sys
from pathlib import Path

from jsonschema import Draft202012Validator
from referencing import Registry, Resource

SPEC_DIR = Path(__file__).resolve().parent.parent
SCHEMAS_DIR = SPEC_DIR / "schemas"
EXAMPLES_DIR = SPEC_DIR / "examples"
MANIFEST = SPEC_DIR / "test-vectors" / "manifest.json"


def load_registry() -> Registry:
    resources = []
    for schema_path in SCHEMAS_DIR.glob("*.schema.json"):
        schema = json.loads(schema_path.read_text())
        resources.append((schema_path.name, Resource.from_contents(schema)))
    return Registry().with_resources(resources)


def main() -> int:
    registry = load_registry()
    manifest = json.loads(MANIFEST.read_text())

    failures = []
    checked = 0

    for vector in manifest["vectors"]:
        checked += 1
        schema_name = vector["schema"]
        example_path = EXAMPLES_DIR / vector["example"]
        expect = vector["expect"]

        schema = json.loads((SCHEMAS_DIR / schema_name).read_text())
        instance = json.loads(example_path.read_text())

        validator = Draft202012Validator(schema, registry=registry)
        errors = list(validator.iter_errors(instance))
        is_valid = not errors

        if expect == "valid" and not is_valid:
            failures.append(
                f"FAIL {vector['example']} against {schema_name}: expected valid, "
                f"got errors: {[e.message for e in errors]}"
            )
        elif expect == "invalid" and is_valid:
            failures.append(
                f"FAIL {vector['example']} against {schema_name}: expected invalid "
                f"({vector.get('reason', '?')}), but it validated"
            )
        else:
            status = "ok (valid)" if expect == "valid" else f"ok (invalid: {errors[0].message})"
            print(f"PASS {vector['example']} — {status}")

    print(f"\n{checked} vectors checked, {len(failures)} failed.")
    for failure in failures:
        print(failure)

    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())

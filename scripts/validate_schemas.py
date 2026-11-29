#!/usr/bin/env python3
import argparse
import json
import os
import pathlib
import sys

try:
    import jsonschema  # type: ignore
except Exception:
    jsonschema = None

parser = argparse.ArgumentParser()
parser.add_argument("--strict", action="store_true", help="Fail if jsonschema is unavailable")
args = parser.parse_args()

ci_truthy = os.environ.get("CI", "").strip().lower() in {"1", "true", "yes"}
if jsonschema is None:
    if args.strict or ci_truthy:
        print("schema failure: python package 'jsonschema' is required in strict/CI mode", file=sys.stderr)
        raise SystemExit(1)
    print("warning: python package 'jsonschema' not installed; performing JSON syntax check only", file=sys.stderr)

root = pathlib.Path(__file__).resolve().parents[1]
failures = []
for path in sorted((root / "schemas").glob("*.schema.json")):
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        if jsonschema is not None:
            jsonschema.validators.validator_for(data).check_schema(data)
    except Exception as exc:
        failures.append((path, exc))

if failures:
    for path, exc in failures:
        print(f"schema failure: {path}: {exc}", file=sys.stderr)
    raise SystemExit(1)
print("schema validation: ok")

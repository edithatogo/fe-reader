#!/usr/bin/env python3
from pathlib import Path
import json
import sys

import jsonschema  # type: ignore

schema_path = Path("schemas/adr.schema.json")
if not schema_path.exists():
    print("missing schemas/adr.schema.json", file=sys.stderr)
    sys.exit(1)

schema = json.loads(schema_path.read_text(encoding="utf-8"))
for path in sorted(Path("docs/adr").glob("*.json")) if Path("docs/adr").exists() else []:
    data = json.loads(path.read_text(encoding="utf-8"))
    jsonschema.validate(instance=data, schema=schema)

print("ADR validation complete")

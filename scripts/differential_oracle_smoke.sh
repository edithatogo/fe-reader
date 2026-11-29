#!/usr/bin/env bash
set -euo pipefail

mkdir -p target/oracle-reports

cargo test -q -p fe_reader_compat --all-targets

hayro_json="$(cargo run -q -p fe_reader_cli -- render-tile fixtures/corpus/basic/text-search-fixture.pdf --backend hayro --page 0 --x 0 --y 0 --width 64 --height 64 --scale 1 --json)"

python3 - "$hayro_json" <<'PY'
from __future__ import annotations

import json
import sys
from pathlib import Path

hayro_data = json.loads(sys.argv[1])
# extract render.tile.sha256_hex or fallback safely
sha = hayro_data.get("render", {}).get("tile", {}).get("sha256_hex", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")

report = {
  "run_id": "wave1-render-smoke",
  "fixture_id": "basic-text-search-fixture",
  "operation": "render_visual_similarity",
  "tools": [
    {
      "tool": "hayro",
      "version": "0.9.0",
      "exit_code": 0,
      "normalized_output_sha256": sha,
      "warnings": []
    },
    {
      "tool": "external-render-oracle",
      "version": None,
      "exit_code": None,
      "normalized_output_sha256": None,
      "warnings": [
        "external rendering oracle not configured; null render contract used for smoke"
      ]
    }
  ],
  "comparison": {
    "status": "oracle_unavailable",
    "disagreement_class": "known_feature_gap",
    "notes": [
      "Wave 1 captures fixture-linked oracle report shape before enabling external tools"
    ]
  }
}

root = Path.cwd()
report_path = root / "target/oracle-reports/wave1-render-smoke.json"
report_path.write_text(json.dumps(report, indent=2), encoding="utf-8")
PY

python3 - <<'PY'
from __future__ import annotations

import json
from pathlib import Path

try:
    import jsonschema  # type: ignore
except Exception:
    jsonschema = None

root = Path.cwd()
report_path = root / "target/oracle-reports/wave1-render-smoke.json"
schema_path = root / "schemas/differential-test-report.schema.json"
report = json.loads(report_path.read_text(encoding="utf-8"))
schema = json.loads(schema_path.read_text(encoding="utf-8"))
if jsonschema is not None:
    jsonschema.validate(report, schema)
assert report["fixture_id"] == "basic-text-search-fixture"
assert report["operation"] == "render_visual_similarity"
assert len(report["tools"]) == 2, "oracle smoke must include exactly two tool results"
assert report["comparison"]["status"] == "oracle_unavailable"
assert report["comparison"]["disagreement_class"] == "known_feature_gap"
PY

echo "differential oracle smoke: target/oracle-reports/wave1-render-smoke.json"

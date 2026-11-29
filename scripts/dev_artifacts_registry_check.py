#!/usr/bin/env python3
"""Verify dev release artifacts, SHA-256 checksums, and fail-closed registry honesty."""
from __future__ import annotations

import hashlib
import json
import pathlib
import subprocess
import sys

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[1]


def main() -> int:
    build_res = subprocess.run(
        [sys.executable, str(ROOT / "scripts/build_dev_release_artifacts.py")], cwd=ROOT
    )
    if build_res.returncode != 0:
        raise SystemExit(build_res.returncode)

    out_dir = ROOT / "target/release-artifacts"
    manifest = json.loads((out_dir / "dev-artifact-manifest.json").read_text(encoding="utf-8"))
    if manifest.get("artifact_class") != "development_unsigned":
        raise SystemExit("dev artifact manifest must declare development_unsigned")

    for art in manifest.get("artifacts", []):
        if art.get("signed") or art.get("notarized") or art.get("public_release"):
            raise SystemExit(f"dev artifact {art.get('filename')} must not claim signed/public status")
        bundle = out_dir / art["filename"]
        if not bundle.exists():
            raise SystemExit(f"missing artifact bundle: {bundle}")
        actual = hashlib.sha256(bundle.read_bytes()).hexdigest()
        if actual != art["sha256_hex"]:
            raise SystemExit(f"checksum mismatch for {art['filename']}")

    reg = yaml.safe_load((ROOT / "packaging/registry-status.yaml").read_text(encoding="utf-8"))
    for name, entry in (reg.get("registries") or {}).items():
        status = str(entry.get("status", ""))
        if not (status.startswith("blocked_") or status.endswith("_deferred")):
            raise SystemExit(f"registry {name} must stay blocked/deferred until external gates pass (got {status})")

    print("dev artifacts registry check: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

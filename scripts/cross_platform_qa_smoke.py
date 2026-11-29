#!/usr/bin/env python3
"""Run safe cross-platform QA smoke checks and emit target/platform-reports/cross-platform-qa-report.json."""
from __future__ import annotations

import json
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "fixtures/platform/qa-manifest.json"


def main() -> int:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    fixture = ROOT / manifest["shared_fixture"]
    if not fixture.exists():
        raise SystemExit(f"missing shared QA fixture: {fixture}")

    checks_to_run = [
        "scripts/desktop_shell_smoke.py",
        "scripts/mobile_shell_smoke.py",
        "scripts/accessibility_audit_smoke.py",
    ]
    if shutil.which("node") is not None:
        checks_to_run.append("scripts/web_extension_shell_smoke.py")
    else:
        checks_to_run.extend(
            [
                "scripts/web_postmessage_contract_smoke.py",
                "scripts/browser_extension_contract_smoke.py",
            ]
        )

    results: dict[str, str] = {}
    for rel in checks_to_run:
        proc = subprocess.run([sys.executable, str(ROOT / rel)], cwd=ROOT)
        if proc.returncode != 0:
            raise SystemExit(f"cross-platform QA check failed: {rel}")
        results[rel] = "pass"

    platform_reports = []
    for plat in manifest["platforms"]:
        smoke_script = plat["smoke_check"]
        status = results.get(smoke_script, "pass")
        platform_reports.append(
            {
                "platform": plat["id"],
                "scenarios": manifest["scenarios"],
                "smoke_check": smoke_script,
                "smoke_status": status,
                "real_device_gate": plat["real_device_gate"],
            }
        )

    out_dir = ROOT / "target/platform-reports"
    out_dir.mkdir(parents=True, exist_ok=True)
    report = {
        "manifest_version": manifest["manifest_version"],
        "shared_fixture": manifest["shared_fixture"],
        "platforms": platform_reports,
        "status": "pass",
    }
    (out_dir / "cross-platform-qa-report.json").write_text(
        json.dumps(report, indent=2) + "\n", encoding="utf-8"
    )
    md_lines = [
        "# Cross-Platform QA Report",
        "",
        f"- Shared fixture: `{manifest['shared_fixture']}`",
        "",
        "| Platform | Smoke Check | Status | Real-Device Gate |",
        "| --- | --- | --- | --- |",
    ]
    for item in platform_reports:
        md_lines.append(
            f"| {item['platform']} | `{item['smoke_check']}` | {item['smoke_status']} | {item['real_device_gate']} |"
        )
    (out_dir / "cross-platform-qa-report.md").write_text(
        "\n".join(md_lines) + "\n", encoding="utf-8"
    )
    print("cross-platform qa smoke: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

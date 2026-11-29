#!/usr/bin/env python3
"""Validate Android & iOS mobile shell scaffolds and UniFFI plan-only bindings."""
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
ANDROID = ROOT / "native/android/FeReaderMobileShell.kt"
IOS = ROOT / "native/ios/FeReaderMobileShell.swift"
UNIFFI = ROOT / "crates/fe_reader_uniffi/src/lib.rs"

failures = []
for p in (ANDROID, IOS, UNIFFI):
    if not p.exists():
        failures.append(f"missing mobile artifact: {p.relative_to(ROOT)}")

if not failures:
    kt = ANDROID.read_text(encoding="utf-8")
    sw = IOS.read_text(encoding="utf-8")
    rs = UNIFFI.read_text(encoding="utf-8")
    for token in ("planMobileWorkflowAction", "approvedForApply", "ANNOTATE", "REDACT", "CONVERT"):
        if token not in kt:
            failures.append(f"Android scaffold missing {token}")
    for token in ("planMobileWorkflowAction", "approvedForApply", "annotate", "redact", "convert"):
        if token not in sw:
            failures.append(f"iOS scaffold missing {token}")
    if "plan_mobile_workflow_action" not in rs:
        failures.append("fe_reader_uniffi missing plan_mobile_workflow_action export")

if failures:
    print("\n".join(failures), file=sys.stderr)
    raise SystemExit(1)

res = subprocess.run([sys.executable, str(ROOT / "scripts/mobile_smoke_bindings_check.py")], cwd=ROOT)
if res.returncode != 0:
    raise SystemExit(res.returncode)

print("mobile shell smoke: ok")

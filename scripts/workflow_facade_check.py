#!/usr/bin/env python3
"""Check the shared workflow facade keeps stable operation IDs and mutation guards."""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
IDS = [
    "fe.reader.open", "fe.reader.render_tile", "fe.reader.search",
    "fe.diagnostics.inspect", "fe.diagnostics.metadata", "fe.diagnostics.accessibility",
    "fe.diagnostics.prepress", "fe.diagnostics.lab_inspect",
    "fe.workflow.metadata_plan", "fe.workflow.metadata_apply", "fe.workflow.receipt_verify",
]
facade = (ROOT / "crates/fe_reader_facade/src/lib.rs").read_text(encoding="utf-8")
core = (ROOT / "crates/fe_reader_core/Cargo.toml").read_text(encoding="utf-8")
failures = [f"missing operation id {i}" for i in IDS if f'"{i}"' not in facade]
failures += [f"facade missing guard {g}" for g in ("evaluate_policy", "expected_sha256_hex", "approval_token", "plan_id") if g not in facade]
if "fe_reader_facade" in core or "fe_reader_storage" in core:
    failures.append("fe_reader_core must not depend on facade/storage")
if failures:
    print("\n".join(failures), file=sys.stderr)
    raise SystemExit(1)
print("workflow facade check: ok")

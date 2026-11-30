#!/usr/bin/env python3
"""Validate the Wave 0 supply-chain tooling contract."""

from __future__ import annotations

import json
import sys
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
DENY = ROOT / "deny.toml"
VET = ROOT / "supply-chain/config.toml"
GATE = ROOT / "scripts/supply_chain_gate.sh"
SBOM = ROOT / "scripts/sbom_audit.sh"
WORKFLOW = ROOT / ".github/workflows/02-security-supply-chain.yml"
MATRIX = ROOT / "contracts/ci/contract-test-matrix.yaml"
SNAPSHOT = ROOT / "contracts/snapshots/security/supply-chain.preview.json"


def fail(message: str) -> None:
    raise SystemExit(f"supply-chain contract check failed: {message}")


def read_toml(path: Path) -> dict:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except tomllib.TOMLDecodeError as exc:
        fail(f"{path.relative_to(ROOT)} is not valid TOML: {exc}")


def require_deny_config() -> None:
    data = read_toml(DENY)
    advisories = data.get("advisories", {})
    licenses = data.get("licenses", {})
    bans = data.get("bans", {})
    sources = data.get("sources", {})

    if advisories.get("yanked") != "deny":
        fail("deny.toml must deny yanked crates")
    if "https://github.com/RustSec/advisory-db" not in advisories.get("db-urls", []):
        fail("deny.toml must use the RustSec advisory database")
    for license_id in ("Apache-2.0", "MIT", "BSD-3-Clause", "MPL-2.0"):
        if license_id not in licenses.get("allow", []):
            fail(f"deny.toml licenses.allow missing {license_id}")
    if bans.get("multiple-versions") != "warn":
        fail("deny.toml must keep duplicate crates advisory during bootstrap")
    if bans.get("wildcards") != "warn":
        fail("deny.toml must keep wildcard deps advisory during bootstrap")
    if sources.get("unknown-registry") != "deny" or sources.get("unknown-git") != "deny":
        fail("deny.toml must deny unknown registries and git sources")
    if sources.get("allow-git") != []:
        fail("deny.toml must not allow git dependencies in the baseline lane")


def require_vet_config() -> None:
    data = read_toml(VET)
    if data.get("cargo-vet", {}).get("version") != "0.10":
        fail("cargo-vet config must declare version 0.10")
    imports = data.get("imports", {})
    google = imports.get("google", {})
    if "rust-crate-audits" not in google.get("url", ""):
        fail("cargo-vet config must import external audit evidence")
    policy = data.get("policy", {})
    for crate in ("fe_reader_core", "fe_reader_pdf_model"):
        criteria = policy.get(crate, {}).get("criteria", [])
        for criterion in ("safe-to-run", "safe-to-deploy"):
            if criterion not in criteria:
                fail(f"cargo-vet policy for {crate} missing {criterion}")


def require_script_tokens() -> None:
    gate_text = GATE.read_text(encoding="utf-8")
    for token in ("cargo deny check", "cargo audit", "cargo vet", "exit $status"):
        if token not in gate_text:
            fail(f"supply_chain_gate.sh missing token {token!r}")

    sbom_text = SBOM.read_text(encoding="utf-8")
    for token in (
        "cargo cyclonedx",
        "FE_RELEASE_CHANNEL",
        "stable",
        "preview",
        "beta",
        "target/release-evidence/sbom-status.json",
    ):
        if token not in sbom_text:
            fail(f"sbom_audit.sh missing token {token!r}")


def require_workflow_and_matrix() -> None:
    workflow_text = WORKFLOW.read_text(encoding="utf-8")
    for token in (
        "permissions:\n  contents: read",
        "concurrency:",
        "timeout-minutes:",
        "bash scripts/security_policy_check.sh",
        "bash scripts/actions_security_gate.sh",
        "bash scripts/supply_chain_gate.sh",
    ):
        if token not in workflow_text:
            fail(f"security supply-chain workflow missing token {token!r}")

    matrix_text = MATRIX.read_text(encoding="utf-8")
    for token in (
        "supply_chain:",
        "command: scripts/supply_chain_gate.sh",
        "supply_chain_contract:",
        "command: python3 scripts/supply_chain_contract_check.py",
    ):
        if token not in matrix_text:
            fail(f"contract test matrix missing token {token!r}")


def require_snapshot() -> None:
    try:
        snapshot = json.loads(SNAPSHOT.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        fail(f"supply-chain snapshot is not valid JSON: {exc}")

    expected = {
        "surface": "security_supply_chain",
        "stability": "preview",
        "phase": "K1",
        "contract": "cargo_deny_audit_vet",
        "policy": "advisory_during_bootstrap_release_blocking_for_public_channels",
    }
    for key, value in expected.items():
        if snapshot.get(key) != value:
            fail(f"supply-chain snapshot {key} expected {value!r}, got {snapshot.get(key)!r}")
    for tool in ("cargo-deny", "cargo-audit", "cargo-vet"):
        if tool not in snapshot.get("required_tools", []):
            fail(f"supply-chain snapshot missing required tool {tool}")


def main() -> int:
    require_deny_config()
    require_vet_config()
    require_script_tokens()
    require_workflow_and_matrix()
    require_snapshot()
    print("supply-chain contract check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())

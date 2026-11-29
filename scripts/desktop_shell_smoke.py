#!/usr/bin/env python3
"""Validate the Tauri v2 + Svelte 5 desktop shell scaffold and bridge contracts."""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
REQUIRED_FILES = [
    "docs/desktop-shell-parity.md",
    "crates/fe_reader_desktop_bridge/Cargo.toml",
    "crates/fe_reader_desktop_bridge/src/lib.rs",
    "apps/desktop-tauri/package.json",
    "apps/desktop-tauri/vite.config.ts",
    "apps/desktop-tauri/index.html",
    "apps/desktop-tauri/src/main.ts",
    "apps/desktop-tauri/src/App.svelte",
    "apps/desktop-tauri/src/lib/bindings.ts",
    "apps/desktop-tauri/src-tauri/Cargo.toml",
    "apps/desktop-tauri/src-tauri/build.rs",
    "apps/desktop-tauri/src-tauri/tauri.conf.json",
    "apps/desktop-tauri/src-tauri/capabilities/default.json",
    "apps/desktop-tauri/src-tauri/src/main.rs",
    "apps/desktop-tauri/src-tauri/src/lib.rs",
]

failures = [f"missing file: {rel}" for rel in REQUIRED_FILES if not (ROOT / rel).exists()]

tauri_conf = ROOT / "apps/desktop-tauri/src-tauri/tauri.conf.json"
if tauri_conf.exists():
    conf = json.loads(tauri_conf.read_text(encoding="utf-8"))
    if conf.get("identifier") != "io.fereader.desktop":
        failures.append("tauri.conf.json unexpected identifier")

cap_file = ROOT / "apps/desktop-tauri/src-tauri/capabilities/default.json"
if cap_file.exists():
    cap = json.loads(cap_file.read_text(encoding="utf-8"))
    if cap.get("permissions") != ["core:default"]:
        failures.append("capabilities/default.json must stay minimal (core:default)")

tauri_lib = ROOT / "apps/desktop-tauri/src-tauri/src/lib.rs"
if tauri_lib.exists():
    text = tauri_lib.read_text(encoding="utf-8")
    for cmd in [
        "desktop_facade_catalog",
        "desktop_open_document",
        "desktop_cancel_render",
        "desktop_render_tile_binary",
        "desktop_search_document",
        "desktop_semantic_overlay",
        "desktop_plan_metadata_update",
        "desktop_plan_workflow_action",
    ]:
        if cmd not in text:
            failures.append(f"src-tauri/src/lib.rs missing command: {cmd}")
    if "tauri::ipc::Response" not in text:
        failures.append("src-tauri/src/lib.rs must use binary tauri::ipc::Response")

core_toml = (ROOT / "crates/fe_reader_core/Cargo.toml").read_text(encoding="utf-8")
if "fe_reader_desktop_bridge" in core_toml or "tauri" in core_toml:
    failures.append("fe_reader_core must not depend on desktop bridge or tauri")

for os_surface in [
    "native/macos/FeReaderNativeApp.swift",
    "script/build_and_run.sh",
    "scripts/install_windows.ps1",
    "scripts/linux_container_smoke.sh",
]:
    if not (ROOT / os_surface).exists():
        failures.append(f"missing desktop surface check file: {os_surface}")

if failures:
    print("\n".join(failures), file=sys.stderr)
    raise SystemExit(1)

print("desktop shell smoke: ok")

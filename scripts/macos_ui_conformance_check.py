#!/usr/bin/env python3
"""Enforce standard UI framework primitives across macOS SwiftUI and Tauri/Svelte shells."""
from __future__ import annotations

import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]


def main() -> int:
    failures: list[str] = []

    swift_path = ROOT / "native/macos/FeReaderNativeApp.swift"
    swift = swift_path.read_text(encoding="utf-8")
    required_swiftui = [
        "NavigationSplitView",
        ".listStyle(.sidebar)",
        ".inspector(isPresented:",
        "ContentUnavailableView",
        ".searchable(",
        "PDFView",
        "PDFThumbnailView",
        ".toolbar",
        ".formStyle(.grouped)",
    ]
    for token in required_swiftui:
        if token not in swift:
            failures.append(f"FeReaderNativeApp.swift missing standard SwiftUI primitive: {token}")

    forbidden_swiftui = [
        "AppColors.sidebar",
        "NSColor.controlBackgroundColor",
    ]
    for token in forbidden_swiftui:
        if token in swift:
            failures.append(f"FeReaderNativeApp.swift contains legacy custom wireframe token: {token}")

    svelte_path = ROOT / "apps/desktop-tauri/src/App.svelte"
    svelte = svelte_path.read_text(encoding="utf-8")
    for token in ['role="document"', 'role="status"', "aria-label=", "./lib/bindings"]:
        if token not in svelte:
            failures.append(f"App.svelte missing semantic/typed UI token: {token}")

    if failures:
        print("UI CONFORMANCE CHECK FAILED", file=sys.stderr)
        for f in failures:
            print(f" - {f}", file=sys.stderr)
        return 1

    print("ui conformance check: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

# Track BS: Desktop Shell Parity

## Overview

Bring Windows and Linux desktop shell behavior toward the macOS SwiftUI/PDFKit reference while preserving adapter boundaries and mutation safety.

## Functional Requirements

- Keep the macOS SwiftUI/PDFKit shell as the reference reader surface (ADR-0011).
- Add or harden Windows and Linux Tauri v2 (`tauri-runtime-wry`) + Svelte 5 desktop shell parity for open, recents, navigation, zoom, search, inspect, validate and workflow planning, per `docs/adr/0012-ui-render-storage-stack.json`.
- Stream rendered tiles over binary IPC (`tauri::ipc::Response` / custom protocol) with cancellation tokens; derive TypeScript IPC bindings from `schemars` JSON Schemas until `tauri-specta` 2.0 GA is released.
- Provide desktop smoke tests for macOS, Windows and Linux.
- Keep direct mutations disabled unless they use the approved mutation pipeline.

## Non-Functional Requirements

- Desktop shells must call adapter surfaces or CLI/core contracts rather than embedding document logic in UI code.
- Windows and Linux packaging status must remain honest about signing and registry blockers.

## Acceptance Criteria

- macOS, Windows and Linux can launch the desktop shell and open the baseline fixture in smoke tests.
- Search, inspect and validate have equivalent user-visible paths on all desktop platforms.
- Workflow actions expose plan/review gates and do not bypass policy.

## Out of Scope

- Store publication.
- Direct redaction apply.

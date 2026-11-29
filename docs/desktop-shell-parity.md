# Desktop Shell Parity Notes (Track BS)

## macOS Reference Behavior (`native/macos/FeReaderNativeApp.swift`, ADR-0011)

- **Shell:** SwiftUI + narrow AppKit interop + `PDFKit` (`PDFView`).
- **Capabilities:** Open local PDF, recents list, page navigation/zoom/fit, in-document search, metadata/inspect/validate/accessibility diagnostics via bundled `fe-reader` CLI, keyboard shortcuts, and VoiceOver labels.

## Windows & Linux Tauri v2 Parity Shell (`apps/desktop-tauri` + `fe_reader_desktop_bridge`, ADR-0012)

- **Rust Bridge (`crates/fe_reader_desktop_bridge`):** Pure-Rust adapter exposing `DesktopShellState` (open, recents, `hayro` LRU tile cache + `RenderCancelToken`, deterministic search, `/StructTreeRoot`/reading-order `SemanticOverlayNode`s, and plan-only workflow calls through `fe_reader_facade`).
- **Tauri v2 Shell (`apps/desktop-tauri`):** `tauri 2.13` (`tauri-runtime-wry`) + Svelte 5 frontend streaming RGBA tiles via `tauri::ipc::Response` (`desktop_render_tile_binary`) with ARIA `role="document"` overlay and read-only/plan-only default capabilities (`capabilities/default.json`).
- **Typed Bindings:** Derived via `export_ts_bindings()` into `apps/desktop-tauri/src/lib/bindings.ts` until `tauri-specta` 2.0 GA ships.
- **Claim Boundary:** Windows/Linux remain `plan-only` in `docs/platform-parity-matrix.json` until packaged installers and live GUI E2E smoke runs are verified on Windows and Linux hosts.

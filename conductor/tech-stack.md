# Tech Stack

## Core

- Rust 2024 by default with the latest verified stable toolchain; experimental/nightly work stays out of core.
- One shared deterministic Rust PDF engine across all five OSes (macOS, Windows, Linux, Android, iOS); never split core parsing, redaction, or verification across per-OS native engines (`PDFKit`, `PdfRenderer`, `Windows.Data.Pdf`).
- `lopdf = "0.40.0"`
- `hayro = "0.9.0"` (`Apache-2.0 OR MIT`, `#![forbid(unsafe_code)]`) — active pure-Rust PDF parser/interpreter/rasterizer in `fe_reader_render` across all 5 OSes and WASM.
- `krilla` (built on `pdf-writer`) for high-level PDF generation and sanitizing rewrites.
- `pdf_oxide = "0.3.47"` target/evaluate
- `serde`, `serde_json`, `schemars`, `thiserror`, `anyhow`, `sha2`, `uuid`, `time` (dependencies are added to `Cargo.toml` only when implemented; no speculative unused dependencies).

## Deterministic Search, Text & Jobs

- `tantivy` for full-text search indexing (added when replacing Wave 0 in-memory span search).
- `cosmic-text` + `unicode-bidi` for text shaping, BiDi, and font fallback.
- `tokio_util::sync::CancellationToken` for async job cancellation when the job scheduler is wired up.

## Rendering

<<<<<<< HEAD
- `hayro = "0.9.0"` (`#![forbid(unsafe_code)]`, `Apache-2.0 OR MIT`) in `fe_reader_render_hayro` as the pure-Rust CPU baseline and CI differential oracle.
- `pdfium-render = "0.9.1"` in `fe_reader_render_pdfium` (isolated in an unprivileged worker subprocess behind `rendering_performance_promotion` for full-spec compatibility).
- Optional later: `wgpu`, `vello`, `skia-safe` (disabled by default behind `rendering_performance_promotion`).
||||||| c255439
- `pdfium-render = "0.9.1"` in `fe_reader_render_pdfium`
- Optional later: `wgpu = "29.0.3"`, `vello = "0.8.0"`, `skia-safe = "0.93.1"`
=======
- `hayro = "0.9.0"` — active pure-Rust CPU rasterizer in `fe_reader_render` across all 5 OSes + WASM.
- `pdfium-render = "0.9.1"` in `fe_reader_render_pdfium` (paired with `bblanchon/pdfium-binaries` across all 5 OSes when needed for encrypted/complex PDFs).
- Optional later: `wgpu = "29.0.3"`, `vello = "0.8.0"`, `skia-safe = "0.93.1"` strictly behind frontier feature flags only when implemented.
>>>>>>> backup/local-pre-sync-20261129

## UI

- **Model A (one shared UI + thin native OS hooks)** across macOS, Windows, Linux, Android, iOS, and Web/PWA:
  - Primary: **Tauri v2 + Svelte/TypeScript + EmbedPDF** (`@embedpdf/pdfium` + `@embedpdf/viewer-svelte`, Apache-2.0) for WCAG 2.2 DOM accessibility and Web/PWA parity; heavy parsing, search, and verified mutations stay in Rust to stay within mobile WebView memory budgets.
  - Thin native OS wrappers only (QuickLook, Explorer preview, D-Bus, Android Intents, iOS App Intents/Files) via `fe_reader_uniffi` and `fe_reader_c_abi`.
  - Documented alternatives: **Flutter + `pdfrx` (MIT) + `flutter_rust_bridge`** if mobile native touch feel and large-PDF memory headroom later outweigh Web/PWA parity; **`gpui` + `gpui-pdf`** only as a desktop-only pure-Rust option (not 5-OS).

## Bindings

- `uniffi = "0.31.1"`
- C# via third-party bindgen evaluation and/or `extern "C"` ABI fallback with NuGet wrapper.

## Automation

- `rmcp = "1.6.0"` target for MCP server.
- COM, AppleScript/App Intents, D-Bus, Android intents, iOS App Intents.

## Plugins

- Extism runtime dependency deferred during Wave 0 because `extism = "1.21.0"` pins a vulnerable `wasmtime = "41"` line; keep the plugin host as a scaffold until a non-vulnerable release is available.
- Direct Wasmtime integration deferred unless Component Model requirements justify it.

## Conversion

- Pandoc provider.
- LibreOffice provider.
- Typst/Quarto/LaTeX source-linked project providers.

## Validation/security

- `cargo deny`, `cargo audit`, `cargo vet`, `cargo fuzz`, `proptest`.
- `serde-saphyr` in `xtask` for YAML performance budget parsing (replaces deprecated `serde_yaml`).
- `rusqlite` (WAL mode) in `fe_reader_storage` adapter for ACID journal/receipt storage; `sqlite-vec` strictly deferred to `frontier_intelligence_preview` (Wave 6+).
- veraPDF external adapter for PDF/A/PDF/UA validation.


## v5 note

This v5 package adds PDF Engineering Lab, repair/recovery, differential oracles, API compatibility governance, release evidence, prepress/font fidelity, feature flags and ADR/RFC governance.

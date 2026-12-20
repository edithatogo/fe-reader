# Tech Stack

## Core

- Rust 2024 by default with the latest verified stable toolchain; experimental/nightly work stays out of core.
- `lopdf = "0.47.0"`
- `pdf_oxide = "0.3.47"` target/evaluate
- `serde`, `serde_json`, `schemars`, `thiserror`, `anyhow`, `sha2`, `uuid`, `time`

## Rendering

- `hayro = "0.9.0"` (`#![forbid(unsafe_code)]`, `Apache-2.0 OR MIT`) in `fe_reader_render_hayro` as the pure-Rust CPU baseline and CI differential oracle.
- `pdfium-render = "0.9.1"` in `fe_reader_render_pdfium` (isolated in an unprivileged worker subprocess behind `rendering_performance_promotion` for full-spec compatibility).
- Optional later: `wgpu`, `vello`, `skia-safe` (disabled by default behind `rendering_performance_promotion`).

## UI

- Tauri v2 primary shell.
- Svelte/TypeScript initial frontend.
- Swift/Kotlin native wrappers where platform affordances require them.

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

Dependencies are added only for implemented consumers. The shared deterministic PDF parser, redaction and verification paths stay in Rust across platforms; native adapters preserve the shared mutation and audit contracts.

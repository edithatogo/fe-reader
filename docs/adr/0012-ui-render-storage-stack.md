# ADR-0012: Cross-Platform UI Shell, Dual-Engine Rendering, Storage, and Provenance Stack

- **ID:** `0012-ui-render-storage-stack`
- **Status:** Accepted
- **Machine Record:** [`0012-ui-render-storage-stack.json`](./0012-ui-render-storage-stack.json)
- **Related ADRs:** `0001-headless-rust-core`, `0002-operation-intent-patch-plan-receipt`, `0003-rendering-adapter-boundary`, `0004-secure-redaction-full-rewrite`, `0010-feature-flags-frontier`, `0011-native-macos-shell-framework`

## Context

Fe Reader requires a concrete, license-compliant, cross-platform stack for desktop (`macOS`, `Windows`, `Linux`), mobile (`Android`, `iOS`), local persistence/provenance, and deterministic PDF rendering without violating `fe_reader_core` purity or the `OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt` pipeline.

## Decision

### 1. Cross-Platform UI Shell & IPC

- **macOS:** Retain the SwiftUI + narrow AppKit + `PDFKit` reference shell (`native/macos/FeReaderNativeApp.swift`, ADR-0011), evolving CLI subprocess calls toward a shared Rust facade (`fe_reader_uniffi` / binary IPC).
- **Windows & Linux (`Track BS`):** Use **Tauri v2 (`tauri 2.13+`, `tauri-runtime-wry`) + Svelte 5** in a dedicated adapter shell. Keep Tauri v3 (`tauri-runtime-cef`) only as a documented contingency if OS webview quirks block acceptance tests.
- **Typed IPC:** Defer `tauri-specta` (`2.0.0-rc.29`) until `2.0.0` GA; derive TypeScript bindings from `schemars` JSON Schemas (`schemas/*.schema.json`) in the interim.
- **Android & iOS (`Track BT`, behind `mobile_public_launch`):** Native Kotlin/Compose and SwiftUI shells over `fe_reader_uniffi`, rather than mobile WebView wrappers, to satisfy TalkBack/VoiceOver, PencilKit, SAF, and battery/power gates.
- **Rejected:** `GPUI` (`0.2.2`) and `iced` (`0.14.0`) due to lack of mobile support, immature accessibility/IME/text-selection parity, and upstream churn.

### 2. Dual-Engine Rendering & PDF Object Pipeline

- **Pure-Rust CPU Baseline & CI Oracle:** `hayro` (`0.9.0`, `#![forbid(unsafe_code)]`, `Apache-2.0 OR MIT`) in `crates/fe_reader_render_hayro` implementing `RenderBackend` with `RenderCancelToken` support. Provides zero-FFI rendering and CI differential oracle comparison without bundling native binaries.
- **Production Compatibility Rasterizer:** `pdfium-render` (`Apache-2.0 OR MIT`) in `crates/fe_reader_render_pdfium`, gated behind `rendering_performance_promotion` for full-spec fallback (CJK, AcroForms, complex shading/ICC). Must execute inside an **unprivileged worker subprocess** (`fe-reader-render-worker`) with per-OS dynamic-library signing/provenance checks and binary RGBA/WebP tile IPC (`tauri::ipc::Response` / custom protocol) rather than base64 JSON.
- **PDF AST & Mode-Strict Writes:** `lopdf` for AST inspection + `pdf-writer` for deterministic serialization in `fe_reader_pdf_model`, enforcing `WriteMode::IncrementalAppend` for signature-preserving edits and `WriteMode::SanitizingRewrite` for ADR-0004 secure redaction.

### 3. Local Persistence, Provenance & Frontier Intelligence

- **Transaction Journal & Receipt Archive:** `rusqlite` (`MIT`, WAL mode, `synchronous=FULL`, `foreign_keys=ON`) in a dedicated `fe_reader_storage` adapter crate, retaining JSON sidecar export/import for human auditability and crash recovery.
- **Cryptographic Provenance:** `sha2` (SHA-256) remains canonical for `DocumentFingerprint` and receipts. `blake3` (`CC0-1.0 OR Apache-2.0`) may be used optionally for internal tile/chunk cache keys. `ed25519-dalek` (`BSD-3-Clause`, permitted by `deny.toml`) is approved for adapter-layer local receipt signing once key lifecycle docs are finalized.
- **Local Vector Index:** `sqlite-vec` (`0.1.10-alpha.4`) remains excluded from default builds and is permitted only behind `frontier_intelligence_preview` (Wave 6+).

## Trade-Off Summary

| Concern | Chosen Approach | Alternative Rejected | Rationale |
| --- | --- | --- | --- |
| Desktop/Mobile UI | macOS SwiftUI + Win/Linux Tauri v2/Svelte 5 + Native Mobile (`UniFFI`) | `GPUI` / `iced` everywhere | Preserves macOS investment, delivers native mobile a11y/OS integration, avoids custom IME/screen-reader reimplementation |
| Rendering Safety | Pure-Rust `hayro` baseline + subprocess-isolated `pdfium-render` | In-process C++ PDFium or browser PDF.js | Prevents C++ `SIGSEGV` from crashing UI/corrupting journals and avoids JS-thread memory bottlenecks |
| Typed IPC | `schemars` JSON Schema -> TS until `tauri-specta` 2.0 GA | Pre-release `tauri-specta 2.0.0-rc.29` | Avoids unstable RC dependency in stable baseline |
| Persistence | `rusqlite` WAL adapter + JSON sidecars | SQLite inside `fe_reader_core` | Preserves zero-C / zero-IO purity of `fe_reader_core` |

## Wave & Feature-Gate Placement

| Component | Lane / Feature Gate | Blocks Desktop Stable? |
| --- | --- | --- |
| Supply-chain remediation (`rand`/`chacha20`, `xtask` `serde-saphyr`), `ADR-0012`, `hayro` CPU adapter + CLI `render-tile`, `proptest` core invariants | **Wave 0 / Stable Desktop Baseline** | Yes |
| `fe_reader_storage` (`rusqlite` WAL), signed `AuditReceipt` chain, `pdf-writer` write modes, Tauri v2 + Svelte 5 Win/Linux shell | **Desktop Parity (`Track BR`/`BS`/`BV`)** | No |
| Subprocess-isolated `pdfium-render` worker + GPU compositing (`wgpu`/`vello`) + thermal/power budgets | `rendering_performance_promotion` (off by default) | No |
| Android & iOS native shells via `fe_reader_uniffi` | `mobile_public_launch` (off by default) | No |
| `sqlite-vec` local embeddings & RAG indexing | `frontier_intelligence_preview` (off by default) | No |

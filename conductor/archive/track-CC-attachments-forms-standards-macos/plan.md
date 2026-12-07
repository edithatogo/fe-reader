# Plan: Track CC — Attachments Extraction, AcroForm UI & Standards Preflight

## Phase CC1: Rust Diagnostics & Safe Extraction
- [x] Add `extract_embedded_file_bytes` / `extract_embedded_file_path` (with path-traversal sanitization) and `inspect_acroform_fields_bytes` / `inspect_acroform_fields_path` in `crates/fe_reader_pdf_model/src/diagnostics.rs`.
- [x] Extend `PdfPrepressRawFacts` and `PrepressReport` with deterministic `StandardsPreflightSummary` (PDF/A, PDF/UA, PDF/X, PDF 2.0 checks).

## Phase CC2: CLI & macOS Native UI Integration
- [x] Add `fe-reader extract-attachment` and `fe-reader form-fields` CLI subcommands.
- [x] Wire **Extract…** attachment action, interactive **AcroForm** field editor + **Save Filled Form…**, and structured **Standards Preflight** badges into `native/macos/FeReaderNativeApp.swift`.
- [x] Run `cargo clippy -- -D warnings`, `cargo test`, and `swiftc -parse-as-library`.

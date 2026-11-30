# Plan: Track CB — Signed Documents Inspection & macOS Verification

## Phase CB1: Pure-Rust Signature & ByteRange Inspection
- [x] Add `crates/fe_reader_pdf_model/src/signatures.rs` (`PdfSignatureField`, `PdfSignaturesReport`, `inspect_signatures_bytes`, `inspect_signatures_path`) with unit tests.
- [x] Add `fe-reader signatures <path> [--json]` CLI subcommand.

## Phase CB2: macOS Security.framework CMS Verification & UI
- [x] Decode `fe-reader signatures --json` in `FeReaderNativeApp.swift` and verify `/Contents` PKCS#7 payloads via macOS `Security.framework` (`CMSDecoder`).
- [x] Render a structured **Signatures** section in the macOS Inspector showing signer, reason, `/ByteRange` EOF coverage, and CMS verification status.
- [x] Run `cargo clippy -- -D warnings`, `cargo test`, and `swiftc -parse-as-library`.

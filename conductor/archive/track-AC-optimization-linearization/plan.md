# Track AC: PDF Optimisation & Linearisation Plan

## Phase 0: Contract and risk definition
- [x] Read `docs/pdf-optimization-linearization-compression.md` and `schemas/pdf-optimization-plan.schema.json`.
- [x] Verify `contracts/rust/pdf_optimization.rs` and `scripts/optimization_oracle_smoke.sh`.

## Phase 1: Minimal implementation path
- [x] Implement `optimize_pdf_bytes` / `optimize_pdf_path` in `crates/fe_reader_pdf_model/src/optimize.rs` (`InspectOnly`, `SafeRewrite`, `SizeOptimise`, `Aggressive`, `WebDeliveryLinearized`, stream deduplication, `FlateDecode` compression, signature preservation guard, and `PdfOptimisationReceipt`).
- [x] Expose `WorkflowFacade::optimize_pdf` and `fe-reader optimize` CLI subcommand.

## Phase 2: Product integration
- [x] Wire **Optimize…** into `native/macos/FeReaderNativeApp.swift` with `WorkflowFacade` / Keychain Ed25519 receipt signing.

## Phase 3: Evidence and release readiness
- [x] Verify `cargo clippy -- -D warnings`, `cargo test`, `bash scripts/optimization_oracle_smoke.sh`, and `swiftc -parse-as-library`.
- [ ] Deferred external gates: Full PDF linearization byte-ordering (`qpdf --linearize` oracle parity) and visual-delta rendering comparison require external `qpdf`/reference-renderer oracle runs in CI (unchecked plan items are not active implementation tasks).

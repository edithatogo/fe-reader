# Completion Evidence: Track CE — Frontier Apple Kits & Markdown Source Preview

## CE1 — In-process read-only ABI migration

- `fe_reader_c_abi` ABI is now `0.2.0` (additive preview change) and exports
  `fe_reader_c_abi_inspect_json`, `fe_reader_c_abi_metadata_json`,
  `fe_reader_c_abi_lab_inspect_json`, `fe_reader_c_abi_accessibility_json`,
  `fe_reader_c_abi_metadata_scrub_plan_json` and `fe_reader_c_abi_string_free`.
- The new exports are read-only or plan-only, return local JSON, never write document bytes and do
  not expose apply.
- macOS now calls these exports in-process through `InProcessAbiBridge.runReadOnly` for Inspect,
  Metadata, Lab Validate, Accessibility and Metadata Scrub. The bundled CLI is used only when the
  dylib is absent.
- Contract evidence: `contracts/snapshots/c-abi/fe_reader_c_abi.facade.json`,
  `crates/fe_reader_c_abi/include/fe_reader_c_abi.h`, `scripts/c_abi_snapshot_check.sh`.
- API compatibility note: `docs/api-compatibility-governance.md` records the additive preview
  ABI decision.

## CE2 — PaperKit markup overlay

- `native/macos/Sources/FeReaderShared/PaperMarkupPlan.swift` adds `MarkupPatchPlan`,
  `MarkupCommitCoordinator` and receipt verification. Plans are always
  `requiresReview = true` and `approvedForApply = false`.
- Commit verifies the approval token, the pre-apply document SHA-256, the receipt plan id, the
  `verification_status == passed` value and the receipt fingerprint before opening the output.
- `PaperMarkupEditorSheet` hosts `PaperMarkupViewController` behind `#if canImport(PaperKit)` and a
  macOS 26 availability guard, with the current PDF page as the backdrop.
- `fe-reader annotate` now accepts `--plan-id` and `--markup-file`. The PaperKit payload is stored on
  the PDF annotation as `/FePaperMarkup` plus `/FePaperMarkupSHA256` and is verified after save, so
  the vector source survives the mutation rather than being reduced to the callout text.
- Tests: `FeReaderSharedTests` covers plan review invariants, hash checks, stale-document rejection,
  receipt verification and missing-approval rejection; `fe_reader_pdf_model` covers payload
  preservation and digest verification.

## CE3/CE4 prior implementation

The opt-in Speech/MetalFX/SpatialPreview/Network work, BackgroundTasks scheduling, CryptoTokenKit
identity lookup, link-confirmation hardening, scanner capture, review-packet receiver, Markdown
preview and Apple-kit test expansion remain in place from earlier phases.

## CE4 — External release gate (deferred)

`scripts/package_macos_app.sh` now assembles a hardened-runtime app shell with the CLI,
`libfe_reader_c_abi.dylib` and the XPC worker, signs all nested code, notarizes and staples the app
and DMG when credentials exist, and writes
`target/release-evidence/macos-packaging-ce4.json`.

On this host the gate is **blocked**, not completed:

- `security find-identity -v -p codesigning` reports `0 valid identities found`.
- No Developer ID Application certificate or `notarytool` keychain profile is available.
- Thumbnail and Widget `.appex` bundles require Xcode target generation; the current SwiftPM
  targets are libraries and cannot be packaged as app extensions without that step.

These remain external gates and are recorded in the evidence JSON rather than claimed as passed.

## Validation run

- `cargo test -p fe_reader_pdf_model -p fe_reader_facade -p fe_reader_cli -p fe_reader_c_abi`
- `bash scripts/c_abi_snapshot_check.sh`
- `swift test --package-path native/macos` (10/10 passing)
- `swiftc -warnings-as-errors -parse-as-library ... native/macos/Sources/FeReaderShared/*.swift native/macos/FeReaderNativeApp.swift`
- `python3 scripts/macos_ui_conformance_check.py`
- `bash scripts/package_macos_app.sh` (bundle assembled; signing/notarization deferred)

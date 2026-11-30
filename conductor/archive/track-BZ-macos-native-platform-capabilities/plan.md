# Plan: Track BZ — macOS Native Platform Capabilities

## Phase BZ1: Reader UX, Thumbnails, Printing & Windowing
- [x] Evaluate macOS frameworks (core vs. frontier vs. excluded) in `spec.md`.
- [x] Add `PDFThumbnailView` sidebar toggle, `NSPrintOperation` print support, `NSDocumentController` recents, and `NSWindow` automatic tabbing.

## Phase BZ2: Security & Biometric Gates
- [x] Add `LocalAuthentication` (`LAContext`) Touch ID / system-password gate before high-risk mutations (`Redact`, `Delete Page`).
- [x] Add `Security` Keychain helper for storing/loading the local Ed25519 receipt-signing key.

## Phase BZ3: On-Device Intelligence & System Integration
- [x] Add `NaturalLanguage` (`NLTagger`) on-device entity scanner for redaction candidates.
- [x] Add `CoreSpotlight` local indexing for opened PDFs.
- [x] Add `QuickLookUI` (`QLPreviewPanel`) preview trigger and `AppIntents` read-only `InspectPdfIntent`.
- [x] Add opt-in `FoundationModels` on-device summary action (availability-checked, read-only).

## Phase BZ4: In-Process FFI & Offline Translation
- [x] Probe `fe_reader_c_abi` (`libfe_reader_c_abi.dylib`) in-process via `dlopen` and pass Keychain Ed25519 signing keys (`--sign-key-hex`) to `fe-reader` mutations (`page-ops`, `form-fill`, `annotate`, `redact`).
- [x] Add opt-in on-device `Translation` (`.translationPresentation`) for extracted/OCR text.

## Phase BZ5: Interactive Markup & Hardware Capability Check
- [x] Add native `AppKit` / `Core Graphics` freehand ink markup sheet committed through `PatchPlan -> Apply -> Verify -> AuditReceipt`.
- [x] Surface `Metal` device availability (`MTLCreateSystemDefaultDevice()`) in Contracts & Safety without enabling unverified custom GPU compositing.

## Phase BZ6: Multi-Target Bundle, Extensions & Isolation (Deferred — Requires `.xcodeproj` / `.appex` & Evaluation Baselines)
- [ ] Deferred external/bundle gate: Migrate `script/build_and_run.sh` single-file `swiftc` build to a multi-target Xcode/SwiftPM bundle for `SwiftDataMacros` and `.appex` extension entitlements (`XPC` sandboxed parser worker, `QuickLookThumbnailing` `QLThumbnailProvider`, `WidgetKit` widget).
- [ ] Deferred frontier gate: Keep `Core AI`, `MLX`, `Evaluations`, and `Spatial Preview` disabled until `Track AH` evaluation baselines and `AGENTS.md` governance gates are met.

# Spec: Track CG — Apple Platform Framework, API & ABI Parity Remediation

## Goal

Turn the documented macOS ↔ iOS/iPadOS mapping from Track CF into an implemented, buildable and CI-enforced Apple platform boundary. Close the framework, kit, API and ABI gaps recorded in [gap-analysis.md](./gap-analysis.md) without weakening Fe Reader's local-first, plan-first and mutation-safety rules.

## Current baseline

- `native/macos/FeReaderNativeApp.swift` is the reference shell: roughly 3,200 lines, broad Apple framework use, real PDFKit rendering, Vision/OCR, scanning, signatures, forms, standards, Markdown preview, QuickLook, Spotlight, Translation, TipKit and local Foundation Models flows.
- `native/ios/FeReaderMobileShell.swift` is a roughly 470-line plan-only scaffold. It can open a PDF with PDFKit, run page-level Vision OCR/barcodes, use the document camera, show QuickLook, draw on an isolated PencilKit canvas and advertise a Bonjour service. It is not an app target and does not link `fe_reader_uniffi`.
- `native/macos/Sources/FeReaderShared/` contains useful shared utilities, but neither the macOS app nor the iOS shell imports `FeReaderShared`. Only the XPC worker and widget extension import it.
- `contracts/apple-platform-parity.json` describes target parity. It currently reads as if wide 1:1 framework parity and in-process UniFFI parity already exist; the audit shows they do not.
- `docs/platform-parity-matrix.json` correctly records iOS as `plan-only`.
- `crates/fe_reader_uniffi` exports a small read-only/plan-only facade, but no generated Swift bindings or XCFramework are in the tree and the iOS bridge fabricates plan identifiers locally.
- The macOS C ABI is probed only by version symbols; operations still run through the bundled `fe-reader` CLI via `Process`. The XPC worker exists but the app never connects to it.

The full framework, API and ABI inventory is in [gap-analysis.md](./gap-analysis.md).

## Problem statement

Track CF is currently a specification and a typechecked scaffold, not verified parity. The most serious gaps are:

1. **No shared Swift runtime.** `FeReaderShared` is not consumed by either host, and the macOS Markdown renderer is duplicated in `FeReaderNativeApp.swift`.
2. **No real mobile Rust ABI.** `PlanOnlyUniFfiMobileBridge` returns local `"uniffi-plan-..."` identifiers and never calls generated UniFFI bindings.
3. **No enforced contract.** No schema or CI check validates `contracts/apple-platform-parity.json` against imports, symbols or ABI linkage.
4. **No iOS app target.** CI typechecks one Swift file; there is no Xcode project or app target, no Info.plist, no document types, no extension packaging and no simulator UI test.
5. **Framework inventory is overstated.** The contract lists 21 direct 1:1 frameworks; the iOS shell imports 7, and WebKit is preview-only. Several macOS frameworks are only imported or capability-probed rather than used.
6. **Host adapters are partial.** iOS has no document browser/open-in-place flow, no `PKToolPicker`, no Live Text `ImageAnalysisInteraction`, no `BGProcessingTask` handler, no ShareLink/Transferable flow and no independent multi-window state.
7. **Automation ABIs are contract-only.** The iOS App Intents file is a sketch; the macOS AppleScript dictionary has no `NSAppleEventManager` implementation; URL/document types and app extensions are not packaged.
8. **Verification does not prove parity.** `swift test` passes 6 shared utility tests and iOS typechecks pass, but none of that exercises host integration, ABI calls, extension packaging or framework availability.

## Functional requirements

### R1 — Make the contract truthful and enforceable

- Add a schema for `contracts/apple-platform-parity.json` and a checker that validates every claimed framework, capability, shared target and ABI against real import/usage evidence.
- Reference the [cross-platform gap alternatives](contracts/cross_platform/gap_alternatives.json) covering every Apple parity framework across Android, Linux, and Windows with native-first policies and shared-Rust-engine mappings.
- Record per-platform implementation states (`implemented`, `partial`, `probe-only`, `contract-only`, `absent`, `external-gate`).
- Keep `docs/platform-parity-matrix.json` aligned with the contract and keep iOS `plan-only` until the relevant acceptance criteria pass.
- Update Track CF so its mapping table is explicitly a target architecture, not a current parity claim.

### R2 — Make `FeReaderShared` the real shared runtime

- Import `FeReaderShared` from both host implementations.
- Remove the duplicated macOS Markdown renderer and use `MarkdownHtmlRenderer`.
- Use `DocumentConversionKind`, `LinkSafetyInspector` and `LocalReviewPacket` in both hosts where applicable.
- Move `KeychainSigningKeyStore` into the shared target with platform guards, or explicitly document why it remains macOS-only.
- Wire `SwiftDataRecentsStore` into production recents or remove it from the contract; tests-only usage does not count as implementation.
- Add shared tests that run on macOS and iOS simulator destinations.

### R3 — Make the UniFFI and C ABI boundaries real

- Generate Swift bindings from `fe_reader_uniffi` and package a device/simulator XCFramework.
- Replace `PlanOnlyUniFfiMobileBridge` with an adapter that calls generated functions such as `plan_mobile_workflow_action`, `binding_info`, `create_read_only_intent` and `draft_noop_plan`.
- Prohibit fabricated plan IDs and any mobile apply path until the canonical approval, journal, verify and receipt contracts exist.
- Wire macOS C ABI operations (not just version probing) or define a dated migration gate with a fallback.
- Wire the XPC client, ship a valid XPC service bundle and keep the worker read-only/plan-only.
- Implement the iOS App Intents contract or mark it contract-only in the parity contract.
- Implement AppleScript handlers for the published `.sdef`, or downgrade the AppleScript surface to contract-only and update entitlements/documentation.

### R4 — Complete the macOS side and remove probe-only claims

- Add structured diagnostics (`OSLog`/`Logger`) with privacy-safe fields and no document text by default.
- Add `MetricKit` performance, hang, energy and thermal reporting where available.
- Add opt-in `UserNotifications` completion/attention notifications for long-running jobs.
- Add `SMAppService` login-item/background-maintenance registration where appropriate.
- Add `ShareLink`/`CoreTransferable` and/or `NSSharingServicePicker` export paths.
- Add `NSFileCoordinator` and security-scoped access hardening.
- Integrate `QuickLookThumbnailing` in the app, not only in the thumbnail extension.
- Decide explicitly for every probe-only framework (`Metal`, `MetalFX`, `PaperKit`, `LinkSecurity`, `SpatialPreview`, `Speech`, `BackgroundTasks`) whether to implement, feature-gate or remove the probe claim.
- Package Widget, Thumbnail and XPC extensions with the correct `NSExtension` plists, entitlements, signing and app-group configuration.

### R5 — Complete the iOS/iPadOS side

- Create a real iOS app target (Xcode project or equivalent) with Info.plist, document types, open-in-place support and simulator/device build checks.
- Implement `UIDocumentBrowserViewController`/`UIDocumentPickerViewController` with security-scoped URL handling.
- Bring PDFKit feature parity for search, outline, annotations, forms, page operations and thumbnails, subject to plan-only mutation rules.
- Integrate PencilKit through `PDFPageOverlayViewProvider` with `PKToolPicker` and persist markup only through the mutation pipeline.
- Add VisionKit `DataScannerViewController` and `ImageAnalysisInteraction` for camera/Live Text workflows.
- Add CoreImage document enhancement/deskew and availability-gated Vision document recognition.
- Add `BGProcessingTaskRequest` and a registered `BGTaskScheduler` handler for long scans/OCR, with power and thermal checks.
- Implement iOS App Intents and App Shortcuts.
- Add SwiftData recents, CoreSpotlight indexing, NaturalLanguage extraction and Translation on iOS where the user opts in.
- Add CryptoKit/Security-backed signing or receipt verification with Keychain storage.
- Add `ShareLink`/`CoreTransferable`, a share extension and Quick Look/thumbnail extensions.
- Add `SFSafariViewController` for checked external links.
- Add explicit `UIAccessibility` labels, traits, custom actions and VoiceOver test coverage.
- Use independent scene state for multi-window; support Stage Manager, keyboard shortcuts and drag-and-drop with `Transferable`/`UTType` conversion.
- Implement real local peer discovery and data exchange (`NWBrowser` + `NWConnection`, or `MultipeerConnectivity`) or mark local review as unavailable on iOS.

### R6 — Verification, packaging and claim governance

- Add CI checks for the parity contract, shared imports, absence of duplicate renderers, absence of fabricated UniFFI plan IDs and real ABI linkage.
- Build and test the iOS app target in the simulator; add at least one UI smoke test for open, OCR, scan, ink and share.
- Build the macOS app with shared/extension targets and verify extension packaging.
- Add golden/fixture coverage for shared Markdown rendering, classification, link safety, recents and review packets on both platforms.
- Add performance/thermal budget coverage for scan, OCR, searchable-PDF and thumbnail workflows.
- Record API compatibility notes and versioning decisions for any new UniFFI/C ABI surface.
- Run phase gates, `conductor-review`, lifecycle checks, push commits and notes, and wait for green CI before closing the track.

### R7 — Cross-platform (Android/Linux/Windows) alternatives and native-first selection

- Maintain the versioned cross-platform mapping at [contracts/cross_platform/gap_alternatives.json](contracts/cross_platform/gap_alternatives.json) covering all 21 Apple parity frameworks on Android, Linux and Windows.
- Every entry records: `alternative_sdk`, pinned `version`, `approach` (`native_api`/`platform_sdk`/`third_party`), `native_option`, `shared_engine`, `selection_rationale`, `status`, `evaluation_criteria` and a documentation URL.
- Selection policy: prefer native/first-party OS APIs where OS integration matters (biometrics, signing keys, file types, hardware acceleration); use the shared Rust engine (`pdfium-render`, `hayro`, `rusqlite`, `wgpu`, `fe_reader_security`) where cross-platform consistency matters; record why when neither exists.
- Keep `fe_reader_core` pure; platform alternatives live in adapters or the shell, never in core.
- Reject any alternative that defaults on cloud/ML/network without an explicit opt-in gate.

## Non-functional requirements

- Local-first: no cloud sync, telemetry, analytics or document uploads by default.
- Privacy: no document text in logs, notifications, Spotlight metadata or diagnostics without explicit opt-in.
- Security: all writes remain `OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt`; mobile applies stay disabled until the full boundary exists.
- Architecture: `fe_reader_core` stays pure Rust; Apple frameworks stay in adapters/hosts; no UI/platform dependencies leak into core.
- Availability: every new Apple API is guarded by deployment-target and `#available`/`canImport` checks.
- Accessibility: keyboard, VoiceOver, Dynamic Type, contrast and reduced-motion paths are part of acceptance, not follow-up.
- Performance: scanning, OCR, indexing and thumbnailing must respect power/thermal budgets and cancellation.
- Packaging: extensions require explicit entitlements, sandbox review and signing/notarization evidence; external gates are recorded, not faked.
- Dependency policy: latest verified stable dependencies only; no git, nightly, GPU or ML defaults without governance metadata.

## Acceptance criteria

- `contracts/apple-platform-parity.json` validates against a schema and every evidence path exists.
- A CI script fails if either host stops importing `FeReaderShared`, if the macOS duplicate Markdown renderer returns, if the iOS shell fabricates a UniFFI plan ID, or if the contract claims a capability without evidence.
- Both hosts use shared document classification, Markdown rendering, link safety and recents behavior.
- `fe_reader_uniffi` Swift bindings are generated and linked; the iOS bridge calls real exported functions and has no local plan-ID fallback.
- The macOS C ABI and/or UniFFI operation path is exercised by a contract test; XPC is either wired and packaged or explicitly retired.
- The iOS app target builds for simulator and device and launches with a document picker.
- iOS framework statuses in the contract match actual imports/use; no `direct_1_to_1` claim remains for an absent or probe-only framework.
- App Intents, AppleScript, URL/document types, widget/thumbnail/XPC/share extensions and background tasks have an explicit implemented or deferred-external-gate status.
- Cross-platform gap alternatives at `contracts/cross_platform/gap_alternatives.json` are valid and cover all 21 Apple parity frameworks on Android, Linux, and Windows with native-first policies and shared-Rust-engine mappings.
- macOS and iOS shared tests pass; an iOS UI smoke test covers open, OCR, scan, ink and share flows.
- `docs/platform-parity-matrix.json`, Track CF, the contract and the gap analysis agree.
- `python3 scripts/conductor_lifecycle_check.py` passes and CI is green for the final SHA.

## Out of scope

- Cloud sync, CloudKit, analytics, telemetry or remote collaboration.
- Enabling local ML/RAG/LLM by default; Foundation Models and Speech remain opt-in and availability-gated.
- App Store submission, notarization and signing as implementation tasks; these remain external gates with evidence.
- Full macOS feature parity in a single change; R4/R5 are prioritized and may ship in slices.
- Replacing PDFKit with a custom renderer, or moving PDF/UI logic into `fe_reader_core`.

## Sequencing

1. CG1 contract truth and checker.
2. CG2 shared Swift runtime.
3. CG3 UniFFI/C ABI/XPC and automation boundaries.
4. CG4 macOS completion and packaging.
5. CG5 iOS/iPadOS completion and app target.
6. CG6 verification, performance/accessibility and claim governance.
7. CG7 optional frontier APIs, gated and non-blocking.

CG1 and CG2 are prerequisites for trustworthy parity claims. CG3 is a prerequisite for any iOS mutation beyond plan-only. CG4 and CG5 may run in parallel after CG2. CG7 must not block launch or enable defaults.

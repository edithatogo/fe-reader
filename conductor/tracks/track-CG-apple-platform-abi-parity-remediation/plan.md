# Plan: Track CG — Apple Platform Framework, API & ABI Parity Remediation

## Phase CG1: Contract Truth, Schema and CI Enforcement

- [ ] Task: Add `schemas/apple-platform-parity.schema.json` covering platforms, shared targets, framework states, host adapters, iPadOS enhancements, implementation status and evidence.
- [ ] Task: Add `scripts/apple_platform_parity_check.py` that validates the contract, evidence paths, shared-target imports, duplicate-renderer removal, absence of fabricated UniFFI plan IDs and real ABI linkage.
- [ ] Task: Wire the checker into `.github/workflows/09-platform-tests.yml` and the PR contract lane with `timeout-minutes`, `concurrency` and minimal `permissions`.
- [ ] Task: Correct `contracts/apple-platform-parity.json` to record per-platform implementation states and remove or downgrade unsupported `direct_1_to_1` claims.
- [ ] Task: Fix the `KeychainSigningKeyStore` location claim and every other shared-module claim that is not in `FeReaderShared`.
- [ ] Task: Align `docs/platform-parity-matrix.json`, Track CF and the contract with the gap analysis.
- [ ] Task: Update Track CF so its app-to-app table is marked as target architecture and links to this track's gap analysis.
- [ ] Task: Run `python3 scripts/apple_platform_parity_check.py`, `python3 scripts/platform_parity_matrix_check.py` and `python3 scripts/validate_schemas.py`.

## Phase CG2: Shared Swift Runtime

- [ ] Task: Add `import FeReaderShared` to `native/macos/FeReaderNativeApp.swift` and `native/ios/FeReaderMobileShell.swift`.
- [ ] Task: Replace the duplicated macOS `renderMarkdownHTML` path with `MarkdownHtmlRenderer`.
- [ ] Task: Use `DocumentConversionKind`, `LinkSafetyInspector` and `LocalReviewPacket` in both hosts where their workflows apply.
- [ ] Task: Move `KeychainSigningKeyStore` into `FeReaderShared` with macOS-only Security guards, or document and enforce macOS-only status in the contract.
- [ ] Task: Wire `SwiftDataRecentsStore` into production recents on both hosts or remove it from the shared/parity claims.
- [ ] Task: Add golden tests for shared Markdown rendering, classification, link safety, recents and review packets.
- [ ] Task: Run `swift test` in `native/macos` and iOS simulator shared-target typechecks/tests.

## Phase CG3: UniFFI, C ABI, XPC and Automation Boundaries

- [ ] Task: Generate Swift bindings from `fe_reader_uniffi` and add a reproducible binding-generation script.
- [ ] Task: Build `FeReaderUniFFI.xcframework` for `aarch64-apple-ios` and `aarch64-apple-ios-sim` and link it to the iOS target.
- [ ] Task: Replace `PlanOnlyUniFfiMobileBridge` with a real adapter over `plan_mobile_workflow_action`, `binding_info`, `create_read_only_intent` and `draft_noop_plan`.
- [ ] Task: Add a test that fails if the mobile bridge fabricates a plan ID or sets `approvedForApply` to true.
- [ ] Task: Wire the macOS C ABI beyond version probing, or add a dated migration gate and contract status for the remaining `Process` path.
- [ ] Task: Wire an `NSXPCConnection` client and package a valid XPC service bundle, or retire the worker and remove the claim.
- [ ] Task: Implement the iOS App Intents contract (`FeOpenDocumentIntent`, `FeExtractPageTextIntent`, `FePlanWorkflowIntent`) and an `AppShortcutsProvider`.
- [ ] Task: Implement macOS AppleScript handlers for the published `.sdef`, or downgrade the surface to contract-only and align entitlements/docs.
- [ ] Task: Add API compatibility notes, versioning decisions and snapshot checks for any new UniFFI/C ABI surface.
- [ ] Task: Run `bash scripts/uniffi_smoke_check.sh`, `cargo check -p fe_reader_uniffi --target aarch64-apple-ios-sim` and focused ABI tests.

## Phase CG4: macOS Completion and Packaging

- [ ] Task: Add `OSLog`/`Logger` structured diagnostics with privacy-sensitive fields redacted by default.
- [ ] Task: Add `MetricKit` performance, hang, energy and thermal diagnostics where available.
- [ ] Task: Add opt-in `UserNotifications` completion/failure notifications for long-running jobs.
- [ ] Task: Add `SMAppService` login-item/background-maintenance registration where appropriate.
- [ ] Task: Add `ShareLink`/`CoreTransferable` and/or `NSSharingServicePicker` export paths.
- [ ] Task: Add `NSFileCoordinator` and security-scoped bookmark hardening.
- [ ] Task: Integrate `QuickLookThumbnailing` in the app for recents and attachments.
- [ ] Task: Decide and implement or remove each probe-only claim: `Metal`, `MetalFX`, `PaperKit`, `LinkSecurity`, `SpatialPreview`, `Speech`, `BackgroundTasks`.
- [ ] Task: Package Widget, Thumbnail and XPC extensions with `NSExtension` plists, entitlements, app groups and signing configuration.
- [ ] Task: Add accessibility labels, traits, identifiers and a VoiceOver/XCUITest smoke path.
- [ ] Task: Run the macOS build and `python3 scripts/macos_ui_conformance_check.py`.

## Phase CG5: iOS/iPadOS Completion and App Target

- [ ] Task: Create a real iOS app target with Info.plist, `CFBundleDocumentTypes`, URL/document handling and simulator/device build settings.
- [ ] Task: Add `UIDocumentBrowserViewController`/open-in-place and security-scoped URL access.
- [ ] Task: Add PDFKit search, outline, annotation, form, page-operation and thumbnail parity with plan-only mutation rules.
- [ ] Task: Integrate `PDFPageOverlayViewProvider`, `PKCanvasView` and `PKToolPicker` for page-level ink with a plan-only save path.
- [ ] Task: Add `DataScannerViewController` and `ImageAnalysisInteraction` for camera Live Text and data detectors.
- [ ] Task: Add CoreImage document enhancement/deskew and availability-gated Vision document recognition.
- [ ] Task: Add `BGProcessingTaskRequest`, registered `BGTaskScheduler` handlers and power/thermal gating.
- [ ] Task: Add SwiftData recents, `CoreSpotlight`, `NaturalLanguage` and `Translation` parity where opted in.
- [ ] Task: Add `CryptoKit`/`Security` hashing, receipt verification and Keychain-backed signing keys.
- [ ] Task: Add `ShareLink`/`CoreTransferable`, share extension and Quick Look/thumbnail extensions.
- [ ] Task: Add `SFSafariViewController` for checked external links.
- [ ] Task: Add explicit `UIAccessibility` labels, traits, custom actions and VoiceOver test coverage.
- [ ] Task: Give each `WindowGroup` independent scene state; add Stage Manager, keyboard shortcuts and `Transferable`/`UTType` drag-and-drop conversion.
- [ ] Task: Implement real local review discovery/exchange with `NWBrowser` + `NWConnection` or `MultipeerConnectivity`, or mark iOS local review unavailable.
- [ ] Task: Run iOS simulator/device builds, typechecks and a launch smoke test.

## Phase CG6: Verification, Performance and Claim Governance

- [ ] Task: Add an iOS UI smoke test covering open, OCR, scan, ink and share flows.
- [ ] Task: Add macOS/iOS golden fixtures for Markdown preview, conversion classification, link safety, recents and review packets.
- [ ] Task: Add performance/thermal budget coverage for scan, OCR, searchable-PDF and thumbnail workflows.
- [ ] Task: Add CI evidence for simulator build, device build, extension packaging and shared/framework import checks.
- [ ] Task: Update `docs/platform-parity-matrix.json`, `contracts/apple-platform-parity.json`, Track CF and Track CG with final evidence.
- [ ] Task: Run `conductor-review`, apply high-confidence fixes, rerun focused validation and record review evidence.
- [ ] Task: Run `bash scripts/conductor_phase_gate.sh --phase CG6 --auto-fix` and `python3 scripts/conductor_lifecycle_check.py`.
- [ ] Task: Commit with Conductor trailers, add a `refs/notes/conductor` note, push commits/notes and wait for green GitHub Actions.
- [ ] Task: Archive the track after review, validation, notes, pushes and final-SHA CI pass.

## Phase CG7: Optional Frontier APIs (Non-Blocking, Feature-Gated)

> Cross-platform frontier context is surveyed in [frontier-feature-survey.md](./frontier-feature-survey.md): bleeding-edge GPU/AI/plugin lanes, SOTA shipping APIs per OS, `frontier_intelligence_preview` / `rendering_performance_promotion` gates, beyond-frontier speculation, and `preview`-stability contracts. Every item below stays disabled by default and non-blocking.

- [ ] Task: Evaluate Foundation Models on supported iOS versions behind an explicit opt-in and availability gate.
- [ ] Task: Evaluate `AVSpeechSynthesizer`/`Speech` read-aloud and dictation for accessibility.
- [ ] Task: Evaluate `TranslationSession` programmatic translation.
- [ ] Task: Evaluate `PaperKit`, `SpatialPreview`/`RealityKit` and `MetalFX` for macOS frontier workflows with an owner, feature gate, rollback plan and exit criteria.
- [ ] Task: Evaluate `GroupActivities`/`MultipeerConnectivity` for local collaboration without cloud services.
- [ ] Task: Evaluate bleeding-edge GPU frontier (`wgpu`, `vello`, `skia-safe`) across macOS/iOS/Android/Linux/Windows behind `rendering_performance_promotion`; keep CPU/PDFium fallback mandatory and no GPU default.
- [ ] Task: Evaluate `frontier_intelligence_preview` (local ML/RAG) parity across Android (ML Kit GenAI), Windows (ONNX/DirectML) and Linux (Candle/Burn) without enabling defaults or network access.
- [ ] Task: Evaluate PaperKit alternatives (tldraw SDK, Excalidraw, Windows Ink) and cross-platform ink/markup SDKs across Android/Linux/Windows; record per-alternative version in `contracts/cross_platform/gap_alternatives.json`.
- [ ] Task: Keep every CG7 item disabled by default and non-blocking for launch; record owner, rollback plan and exit criteria per `docs/bleeding-edge-policy.md`.

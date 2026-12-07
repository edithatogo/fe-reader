# Track CG Gap Analysis — Apple Platform Frameworks, Kits, APIs and ABIs

Status: read-only audit baseline recorded 2026-11-30. This document records the gaps that Track CG exists to close. It does not claim that the recommended APIs are implemented.

## 1. Scope and method

Compared surfaces:

- macOS reference shell: `native/macos/FeReaderNativeApp.swift`
- macOS shared library: `native/macos/Sources/FeReaderShared/`
- macOS extension targets: `FeReaderXPCWorker`, `FeReaderThumbnailExtension`, `FeReaderWidgetExtension`
- iOS/iPadOS shell: `native/ios/FeReaderMobileShell.swift`
- Apple contracts: `contracts/apple-platform-parity.json`, `contracts/platform/macos-applescript/`, `contracts/platform/ios-appintents/`
- ABI crate: `crates/fe_reader_uniffi/`, `crates/fe_reader_c_abi/`, `crates/fe_reader_cli/`
- CI and packaging: `.github/workflows/09-platform-tests.yml`, `script/build_and_run.sh`, `packaging/macos/`, `scripts/build_ios_xcframework.sh`

Classification used below:

- **Implemented**: imported and used by a production path.
- **Partial**: used, but only a subset of the claimed workflow or with important missing host behavior.
- **Probe-only**: imported or `canImport`-checked, but only reported as a capability.
- **Contract-only**: present in a contract/schema/plan, not in executable host code.
- **Source target only**: source exists, but the artifact is not packaged or linked.
- **Absent**: not present.

The working tree contained uncommitted C-ABI, Cargo lock and macOS-app changes during this audit. The audit records the code as read; it does not evaluate or modify those uncommitted changes.

## 2. Executive findings

1. macOS is the real reference implementation. It uses PDFKit, Vision, VisionKit, CoreImage, WebKit, NaturalLanguage, Translation, CoreSpotlight, CryptoKit, Security, CryptoTokenKit, LocalAuthentication, Network, AppIntents, TipKit, Foundation Models, QuickLook and ImageCaptureCore in production paths.
2. iOS/iPadOS is a plan-only scaffold, not a shipped app. It has basic PDFKit, Vision page OCR/barcodes, document camera, QuickLook, PencilKit canvas and token/biometric probes, but no app target and no real Rust ABI.
3. `FeReaderShared` is not shared with either host. Only the XPC worker and widget import it. The macOS app duplicates the Markdown renderer; the iOS shell does not use the shared utilities.
4. The iOS `UniFfiMobileBridge` is a local stub. It generates `"uniffi-plan-..."` identifiers and never calls generated UniFFI bindings. No Swift binding or XCFramework is present.
5. The macOS C ABI is probed only for version symbols. Operations still go through `Process`/`fe-reader`. The XPC worker exists but the app never connects to it, and no XPC service bundle/plist is packaged.
6. The contract overstates parity. It lists 21 direct 1:1 frameworks, but the iOS shell imports only 7; WebKit is preview-only; 14 listed frameworks are absent. Several macOS frameworks are only probe-only.
7. Automation contracts are not implemented. The iOS App Intents file is a sketch; the macOS AppleScript dictionary has no event handlers; URL/document types and app extensions are not packaged.
8. CI does not test the parity claim. It runs 6 shared utility tests and typechecks two Swift files. It does not build an iOS app, link UniFFI, exercise XPC, or validate the Apple contract.
9. `docs/platform-parity-matrix.json` is more accurate than the Apple contract: iOS is recorded as `plan-only`.
10. Track CF's plan is fully checked, but the implementation is scaffold-level. That is a completion-language problem, not a code problem; Track CG owns remediation and Track CF must stop presenting the mapping as achieved parity.

## 3. macOS framework and API inventory

| Framework / kit / API | Production use in macOS shell | Status |
|---|---|---|
| AppKit | `NSOpenPanel`, `NSSavePanel`, `NSAlert`, `NSImage`, `NSWorkspace`, pasteboard, printing, `NSView` ink, scanner UI | Implemented |
| SwiftUI | App shell, commands, inspector, sheets, settings | Implemented |
| PDFKit | `PDFDocument`, `PDFView`, annotations, forms, page operations, thumbnails, image-to-PDF | Implemented |
| QuickLookUI | `QLPreviewPanel` coordinator | Implemented |
| QuickLookThumbnailing | `QLThumbnailProvider` source in `FeReaderThumbnailExtension` | Source target only; not bundled in the preview app |
| UniformTypeIdentifiers | File pickers, drop targets, type classification | Implemented |
| Vision | `VNRecognizeTextRequest`, `VNDetectBarcodesRequest`, `VNDetectDocumentSegmentationRequest` | Implemented |
| VisionKit | `ImageAnalysisOverlayView` Live Text overlay | Implemented |
| ImageCaptureCore | `ICDeviceBrowser` / `ICScannerDevice` scanner discovery and capture | Implemented |
| CoreImage | `CIPerspectiveCorrection` deskew pipeline | Implemented |
| WebKit | Markdown/HTML preview and `WKWebView.createPDF` export | Implemented |
| NaturalLanguage | `NLTagger` named-entity extraction | Implemented |
| Translation | SwiftUI `translationPresentation` for selected page/OCR text | Implemented, system presentation only |
| CoreSpotlight | Opt-in `CSSearchableIndex` document indexing | Implemented |
| CryptoKit | SHA-256 document hashing | Implemented, limited use |
| Security | Keychain signing keys, CMS verification, token identity query | Implemented |
| CryptoTokenKit | `TKTokenWatcher` and `SecItemCopyMatching` token identities | Implemented |
| LocalAuthentication | Biometric/passcode gate before high-risk actions | Implemented |
| Network | `NWListener` Bonjour advertisement, `NWConnection` review-packet receive | Partial: no `NWBrowser`, no durable protocol |
| AppIntents | `InspectPdfIntent` plus one shortcut phrase | Implemented, narrow |
| TipKit | One contextual Markdown/deskew tip | Implemented, narrow |
| Foundation Models | Availability-gated local page summary and document Q&A | Implemented on supported macOS |
| Speech | `SFSpeechRecognizer` availability probe only | Probe-only |
| Metal | `MTLCreateSystemDefaultDevice()` name in diagnostics | Probe-only |
| MetalFX | `canImport` capability probe only | Probe-only |
| PaperKit | `canImport` capability probe only | Probe-only |
| LinkSecurity | `canImport` probe; actual link checks use local rules | Probe-only / fallback |
| SpatialPreview | `canImport` capability probe only | Probe-only |
| BackgroundTasks | Imported, no `BGTaskScheduler` usage; uses `NSBackgroundActivityScheduler` instead | Import only |
| SwiftData | `SwiftDataRecentsStore` in `FeReaderShared`; used only by tests | Unwired |
| WidgetKit | Widget source target exists | Source target only; not bundled |
| NSXPCConnection / XPC | Worker server implements inspect/security-scan over XPC | Partial: no client connection, no packaged service |
| NSDocumentController | Recent-document registration only | Implemented, narrow |
| AppKit print / `NSPrintOperation` | Print command | Implemented |
| Accessibility | UI has some accessibility identifiers; no dedicated `NSAccessibility` audit or VoiceOver test | Partial |

## 4. iOS/iPadOS framework and API inventory

| Framework / kit / API | Production use in iOS shell | Status |
|---|---|---|
| SwiftUI | Shell, sidebar, sheets, `NavigationSplitView`, `WindowGroup` | Implemented scaffold |
| UIKit | `UIViewRepresentable`, `UIDocumentPickerViewController`, `UIViewControllerRepresentable` | Implemented |
| PDFKit | `PDFDocument`, `PDFView`, page thumbnails, `PDFPage(image:)` scan save | Implemented, partial |
| Vision | Current-page `VNRecognizeTextRequest` and `VNDetectBarcodesRequest` | Partial: current page only, no deskew/segmentation |
| VisionKit | `VNDocumentCameraViewController` scan flow | Implemented |
| PencilKit | `PKCanvasView` in a separate sheet | Partial: no `PKToolPicker`, no page overlay, no persistence |
| QuickLook | `QLPreviewController` | Implemented |
| WebKit | `WKWebView` HTML preview | Partial: no `createPDF`, no source editor |
| UniformTypeIdentifiers | Picker/drop types | Partial: accepts `.md`/`.docx`/images, but only PDFs open |
| CryptoTokenKit | `TKTokenWatcher` token probe | Implemented |
| LocalAuthentication | `LAContext` device-owner authentication | Implemented |
| Network | `NWListener` Bonjour advertisement only; incoming connections are cancelled | Partial |
| BackgroundTasks | `BGAppRefreshTaskRequest` submission only | Partial: no handler registration, no processing task |
| Foundation | URLs, files, JSON, dates | Implemented |
| UIDocumentBrowserViewController | Not used; only `UIDocumentPickerViewController` | Absent |
| PDFKit search/outline/annotations/forms | Not exposed in the shell | Absent |
| AppIntents / AppShortcuts | Contract sketch only in `contracts/platform/ios-appintents/` | Contract-only |
| CoreImage | No deskew/document enhancement | Absent |
| NaturalLanguage | No entity extraction | Absent |
| Translation | No translation flow | Absent |
| CoreSpotlight | No indexing | Absent |
| CryptoKit | No hashing/signature use | Absent |
| Security | No Keychain/signing/CMS use | Absent |
| SwiftData | Shared store not imported | Absent |
| WidgetKit | No widget extension | Absent |
| Speech | No speech/read-aloud | Absent |
| Metal / MetalFX | No renderer use | Absent |
| Foundation Models | No local model use | Absent |
| ImageAnalysisInteraction / DataScannerViewController | No Live Text or data scanner | Absent |
| QuickLookThumbnailing | No thumbnail generator | Absent |
| ShareLink / CoreTransferable / UIActivityViewController | No share/export path | Absent |
| SFSafariViewController | No isolated external-link browser | Absent |
| UIAccessibility | No explicit labels/traits/custom actions or VoiceOver tests | Absent/partial |
| BGProcessingTaskRequest | No long-task processing request | Absent |
| PDFPageOverlayViewProvider | No PencilKit page overlay | Absent |
| MultipeerConnectivity | Not used; raw `NWListener` only | Absent |
| UserNotifications | No completion/attention notifications | Absent |
| OSLog / MetricKit | No structured logs or metric reports | Absent |

## 5. ABI and integration inventory

| ABI / integration | macOS | iOS/iPadOS | Gap |
|---|---|---|---|
| Rust CLI (`fe-reader`) | Bundled and invoked through `Process` by `NativeCliAdapter` | Forbidden; cannot spawn processes | Mobile still has no equivalent operation path |
| C ABI (`fe_reader_c_abi`) | `InProcessAbiBridge` probes major/minor version symbols; no operation calls | Not linked | Version probe is not an implementation of the operation ABI |
| UniFFI (`fe_reader_uniffi`) | Not linked | Local `PlanOnlyUniFfiMobileBridge` stub; no generated Swift binding | Both hosts lack the exported facade; mobile fabricates plan IDs |
| XCFramework | N/A | `scripts/build_ios_xcframework.sh` exists; no artifact in tree | No build step, link step or CI artifact |
| XPC | Worker server + protocol exist; app never opens a connection | N/A | No client, no service plist, no packaged service |
| App Intents | One implemented intent | Contract sketch only | iOS automation and Shortcuts do not exist |
| AppleScript | `.sdef` contract only; no `NSAppleEventManager` handlers | N/A | Contract is not executable; entitlement file is not applied by the preview build |
| URL schemes / document types | Info.plist has no `CFBundleURLTypes` or `CFBundleDocumentTypes` | No Info.plist/app target | No open-with, drag-to-app or document-handler registration |
| App extensions | Widget and thumbnail source targets; XPC worker binary copied | None | Widget/thumbnail not bundled; no share/Quick Look/thumbnail extension on iOS |
| Background scheduling | `NSBackgroundActivityScheduler` implemented | `BGAppRefreshTaskRequest` submit only | No iOS handler; no processing task; no power/thermal gating |
| Local network collaboration | Listener plus `NWConnection` receive | Listener advertises, cancels connections | iOS cannot receive review packets |
| Share/export | Save panels, print, WebKit PDF export | None | No mobile share/export flow |
| File access | Sandbox entitlement file exists; preview build has no signing/entitlements | Picker uses `asCopy: true`; no security-scoped open-in-place | File grant lifecycle is not implemented consistently |
| Diagnostics | No `OSLog`, no MetricKit | No `OSLog`, no MetricKit | No privacy-safe structured diagnostics or field performance signals |

## 6. Contract and claim drift

`contracts/apple-platform-parity.json` currently claims:

- 21 direct 1:1 frameworks: PDFKit, Vision, CoreImage, WebKit, UniformTypeIdentifiers, NaturalLanguage, Translation, CoreSpotlight, CryptoKit, Security, CryptoTokenKit, LocalAuthentication, Network, AppIntents, TipKit, SwiftData, WidgetKit, Speech, Metal, MetalFX, Foundation Models.
- 6 host-adapted capabilities: file shell, Quick Look, Live Text/scan, ink, background scheduling, Rust ABI.
- iPadOS multi-window, Pencil pressure/tilt and multi-format drag-and-drop.

Actual state:

- iOS imports 7 of the 21: PDFKit, Vision, WebKit, UniformTypeIdentifiers, CryptoTokenKit, LocalAuthentication, Network. WebKit is preview-only. The other 14 are absent.
- File shell is partial: `UIDocumentPickerViewController` is present; `UIDocumentBrowserViewController` and open-in-place are absent.
- Live Text/scan is partial: document camera is present; `ImageAnalysisInteraction` is absent.
- Ink is partial: `PKCanvasView` is present; `PKToolPicker`, page overlay and persistence are absent.
- Background scheduling is partial: refresh submit only; no `BGProcessingTaskRequest` and no handler.
- Rust ABI is absent: the iOS bridge is a stub.
- iPadOS multi-window uses a single shared `@StateObject` across `WindowGroup`s, so documents do not have independent scene state.
- Drag-and-drop accepts any file URL and passes it to `PDFDocument(url:)`; `.md`, `.docx`, `.rtf` and images do not convert and can fail silently.
- `KeychainSigningKeyStore` is listed as a shared module but is defined only in `FeReaderNativeApp.swift`.
- `SwiftDataRecentsStore` is listed as shared but is only exercised by tests; no production recents path uses it.
- `apple-platform-parity.json` has no schema or checker. `grep` finds no script referencing it. `platform_parity_matrix_check.py` validates a different matrix.
- CI typechecks `FeReaderMobileShell.swift` as a standalone file; it never compiles it with `FeReaderShared`, links `fe_reader_uniffi`, or builds an app target.
- `docs/platform-parity-matrix.json` records iOS as `plan-only`, which contradicts the stronger “1:1 Shared” language in the Track CF spec table.

## 7. Additional useful frameworks, kits and APIs

These are not required to make the existing claims true, but they are relevant to the product and should be evaluated or explicitly deferred. Priority is implementation order, not user importance.

### P0 — shared correctness, diagnostics and export

| API | Why it is useful | Platforms |
|---|---|---|
| `OSLog` / `Logger` | Privacy-safe structured diagnostics, signposts and support bundles without logging document text | macOS, iOS |
| `MetricKit` | Hang, energy, launch and thermal diagnostics for performance budgets | macOS, iOS where available |
| `UserNotifications` | Opt-in completion/failure notifications for long OCR, scan, index and export jobs | macOS, iOS |
| `CoreTransferable` + `ShareLink` | Type-safe share/export of PDFs, review packets and extracted text | macOS, iOS |
| `QuickLookThumbnailing` | Consistent recents/attachment thumbnails in the app, not only the extension | macOS, iOS |
| `NSFileCoordinator` | Safe coordinated reads/writes for open-in-place and iCloud-adjacent files | macOS, iOS |
| `NSUserActivity` / Handoff | Opt-in “continue reading” across the user's Apple devices | macOS, iOS |
| `SMAppService` | Login-item and background-maintenance registration on modern macOS | macOS |
| `SFSafariViewController` | Isolated browser for checked external links on iOS | iOS |
| `UIAccessibility` | VoiceOver labels, traits, custom actions and rotor support | iOS/iPadOS |
| `PDFPageOverlayViewProvider` + `PKToolPicker` | Ink directly over PDF pages with a native tool palette and save path | iPadOS, macOS PDFKit |
| `DataScannerViewController` + `ImageAnalysisInteraction` | Camera Live Text, data detectors and barcode capture beyond a single rendered page | iOS/iPadOS |
| `BGProcessingTaskRequest` + registered `BGTaskScheduler` handler | Long scans/OCR/indexing with system-managed scheduling and power awareness | iOS/iPadOS |
| `UIDocumentBrowserViewController` + security-scoped URLs | Open-in-place document workflow and stable file grants | iOS/iPadOS |
| `AppIntents` + `AppShortcutsProvider` | Shortcuts/Siri parity with the macOS intent surface | iOS/iPadOS |
| `CoreSpotlight`, `NaturalLanguage`, `Translation` | Local search, entity extraction and translation parity | iOS/iPadOS |
| `CryptoKit` + `Security` | Shared hashing, receipt verification and Keychain-backed signing keys | iOS/iPadOS |
| `PDFKit` search, outline, annotations and forms | Core reader parity beyond open/view | iOS/iPadOS |
| `NWBrowser` + `NWConnection` or `MultipeerConnectivity` | Real local review discovery and packet exchange, not advertisement only | macOS, iOS |
| `WidgetKit`, Quick Look and Share extensions | Recents/glanceable status, previews and inbound document flows | iOS/iPadOS; macOS packaging |
| `CoreImage` document enhancement | Perspective correction, contrast and scan cleanup on iOS | iOS/iPadOS |
| `Vision` document recognition | Structured document/table recognition where OS availability allows | macOS, iOS |

### P1 — accessibility, capture and workflow depth

| API | Why it is useful | Platforms |
|---|---|---|
| `AVSpeechSynthesizer` | Read-aloud for accessibility and proofreading; no cloud dependency | macOS, iOS |
| `TranslationSession` | Programmatic translation flows beyond the system presentation sheet | macOS, iOS |
| `ImageAnalyzer` / `RecognizeDocumentsRequest` | Higher-quality Live Text and structured document extraction | macOS, iOS |
| `Speech` dictation | Hands-free annotation and form entry, opt-in only | macOS, iOS |
| `Foundation Models` | Optional local summary/Q&A parity on supported iOS versions | iOS 26+ where available |
| `Metal` / `MetalFX` | Real accelerated rendering/upscaling, or remove the probe claims | macOS, iOS where available |
| `PaperKit` | Vector/callout markup beyond freehand ink | macOS, iPadOS |
| `SpatialPreview` / `RealityKit` | 3D/USDZ attachment preview for engineering/CAD PDFs | macOS, visionOS-adjacent |
| `GroupActivities` / `MultipeerConnectivity` | Local review sessions and shared viewing without cloud services | macOS, iOS/iPadOS |
| `StoreKit` | Only if the product adds paid workflow packs or subscriptions | macOS, iOS |

### P2 — explicitly excluded or deferred

- `CloudKit` and other cloud sync: intentionally excluded by the local-first product rule.
- Server-side analytics, telemetry or remote OCR: excluded; diagnostics remain opt-in and local.
- HealthKit, HomeKit, PassKit, ARKit, WeatherKit and similar domain kits: not product-relevant.
- Default-on local ML/RAG/LLM: excluded in early waves; Foundation Models and Speech remain opt-in and gated.

## 8. Risk and design constraints

- **Safety:** mobile mutations must stay plan-only until patch-plan ID, document hash, policy evaluation, approval token and audit receipt are implemented at the mobile boundary.
- **Privacy:** no document text in logs, Spotlight metadata, notifications or diagnostics without explicit opt-in. Recents and review packets are privacy-sensitive.
- **Availability:** deployment targets differ. Every framework must be guarded with `#available`/`canImport`; no contract claim may rely on a symbol that only exists in a newer SDK.
- **Packaging:** app extensions need real bundles, Info.plists, entitlements, signing and app-group configuration. Source targets that are never bundled do not count as implemented.
- **Architecture:** `FeReaderShared` and Apple adapters stay outside `fe_reader_core`. No UI, platform, renderer, AI or plugin dependency may enter core.
- **API governance:** new UniFFI/C surfaces require compatibility notes, versioning decisions and generated-binding snapshot checks.

## 9. Recommended sequencing

1. Make the contract truthful and add the checker; do not implement against a false matrix.
2. Wire `FeReaderShared` into both hosts and delete duplicate logic.
3. Generate and link UniFFI, replace the fake bridge, and decide the C ABI/XPC path.
4. Complete macOS packaging and remove probe-only claims.
5. Build a real iOS app target and close the high-value reader/host gaps.
6. Add diagnostics, accessibility, performance and UI smoke coverage.
7. Evaluate optional frontier APIs behind feature gates.

## 10. Exit criteria for the gap analysis

This gap analysis is closed when:

- Every row above has an explicit implemented, partial, deferred-external-gate or excluded status in the parity contract.
- The contract checker fails on drift.
- Track CF no longer presents target architecture as achieved parity.
- Track CG's R1–R6 acceptance criteria pass and the remaining items are recorded as external gates or intentional exclusions.

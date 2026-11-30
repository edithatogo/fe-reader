# Plan: Track CF — iOS & iPadOS Native App & Shared Apple Platform Parity

> Post-implementation audit (2026-11-30): the checked items below delivered scaffolding and typechecked utilities, not verified parity. Neither host imports `FeReaderShared`, the iOS UniFFI bridge is a local stub and the iOS shell has no app target. Closure is tracked by [Track CG](../../tracks/track-CG-apple-platform-abi-parity-remediation/spec.md) and its [gap analysis](../../tracks/track-CG-apple-platform-abi-parity-remediation/gap-analysis.md).

## Phase CF1: Multiplatform Swift Package & Parity Contract
- [x] Define `contracts/apple-platform-parity.json` mapping 1:1 shared Apple frameworks, UIKit/AppKit host adapters, and `fe_reader_uniffi` ABI boundaries.
- [x] Extend `native/macos/Package.swift` to declare `.iOS(.v17)` alongside `.macOS(.v14)` and guard macOS-only bookmark options in `FeReaderShared.swift`.
- [x] Share `DocumentConversionKind`, `MarkdownHtmlRenderer`, `LinkSafetyInspector`, `LocalReviewPacket`, and `SwiftDataRecentsStore` across macOS, iOS, and iPadOS (`FeReaderShared` typechecked on `arm64-apple-ios17.0-simulator` + `swift test` 6/6 passing on macOS).

## Phase CF2: `fe_reader_uniffi` XCFramework & `UniFfiMobileBridge`
- [x] Add `scripts/build_ios_xcframework.sh` for building `fe_reader_uniffi` (`aarch64-apple-ios`, `aarch64-apple-ios-sim`) into `FeReaderUniFFI.xcframework`.
- [x] Implement `PlanOnlyUniFfiMobileBridge` in `native/ios/FeReaderMobileShell.swift` enforcing plan-only semantics (`approvedForApply: false`) across `FeOperationIntent` actions.

## Phase CF3: iOS & iPadOS SwiftUI / UIKit Shell & Platform Adapters
- [x] Wire `UIDocumentPickerViewController`, `PDFKit` (`PDFView`), and `NavigationSplitView` (`FeReaderIosRootView`) in `native/ios/FeReaderMobileShell.swift`.
- [x] Add `WKWebView` Markdown/HTML preview (`IosMarkdownWebViewRepresentable`) + `PDFPage(image:)` multi-page scan saving (`saveScannedImagesAsPDF`).
- [x] Integrate `Vision` (`VNRecognizeTextRequest` + `VNDetectBarcodesRequest`), `VisionKit` (`VNDocumentCameraViewController`), `QuickLook` (`QLPreviewController`), `BackgroundTasks` (`BGAppRefreshTaskRequest`), `CryptoTokenKit` (`TKTokenWatcher`), `LocalAuthentication` (`LAContext`), and `Network` (`NWListener`).

## Phase CF4: iPadOS Enhancements & Verification
- [x] Add iPadOS `PencilKit` (`PKCanvasView`) markup overlay (`IosPencilKitCanvasRepresentable`) in `native/ios/FeReaderMobileShell.swift`.
- [x] Add iPadOS multi-window (`FeReaderIosScene` `WindowGroup`) side-by-side PDF + Markdown preview and `.onDrop(of: [.fileURL])` drag-and-drop.
- [x] Add iOS/iPadOS simulator `swiftc -typecheck -warnings-as-errors` checks to `.github/workflows/09-platform-tests.yml` (XCUITest target deferred to Xcode project generation).

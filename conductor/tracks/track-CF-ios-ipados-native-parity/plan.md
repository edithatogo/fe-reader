# Plan: Track CF — iOS & iPadOS Native App & Shared Apple Platform Parity

## Phase CF1: Multiplatform Swift Package & Parity Contract
- [x] Define `contracts/apple-platform-parity.json` mapping 1:1 shared Apple frameworks, UIKit/AppKit host adapters, and `fe_reader_uniffi` ABI boundaries.
- [x] Extend `native/macos/Package.swift` to declare `.iOS(.v17)` alongside `.macOS(.v14)` and guard macOS-only bookmark options in `FeReaderShared.swift`.
- [x] Share `DocumentConversionKind`, `MarkdownHtmlRenderer`, `LinkSafetyInspector`, `LocalReviewPacket`, and `SwiftDataRecentsStore` across macOS, iOS, and iPadOS (`FeReaderShared` typechecked on `arm64-apple-ios17.0-simulator` + `swift test` 6/6 passing on macOS).

## Phase CF2: `fe_reader_uniffi` XCFramework & `UniFfiMobileBridge`
- [ ] Build `fe_reader_uniffi` static/XCFramework slices (`aarch64-apple-ios`, `aarch64-apple-ios-sim`) via `scripts/` with API compatibility tracking.
- [ ] Implement concrete `UniFfiMobileBridge` in `native/ios/` replacing `Process`-based CLI calls for `inspect`, `metadata`, `lab`, `accessibility`, and `FeOperationIntent -> PatchPlan -> Verify -> AuditReceipt`.

## Phase CF3: iOS & iPadOS SwiftUI / UIKit Shell & Platform Adapters
- [x] Wire `UIDocumentPickerViewController`, `PDFKit` (`PDFView`), and `NavigationSplitView` (`FeReaderIosRootView`) in `native/ios/FeReaderMobileShell.swift`.
- [x] Add `WKWebView` Markdown/HTML preview (`IosMarkdownWebViewRepresentable`) + `PDFPage(image:)` multi-page scan saving (`saveScannedImagesAsPDF`).
- [x] Integrate `Vision` (`VNRecognizeTextRequest` + `VNDetectBarcodesRequest`), `VisionKit` (`VNDocumentCameraViewController`), `QuickLook` (`QLPreviewController`), `BackgroundTasks` (`BGAppRefreshTaskRequest`), `CryptoTokenKit` (`TKTokenWatcher`), `LocalAuthentication` (`LAContext`), and `Network` (`NWListener`).

## Phase CF4: iPadOS Enhancements & Verification
- [x] Add iPadOS `PencilKit` (`PKCanvasView`) markup overlay (`IosPencilKitCanvasRepresentable`) in `native/ios/FeReaderMobileShell.swift`.
- [ ] Add iPadOS multi-window (`WindowGroup`) side-by-side PDF + Markdown preview and `UIDropInteraction` drag-and-drop.
- [ ] Add iOS/iPadOS simulator build + XCUITest smoke checks in `.github/workflows/09-platform-tests.yml`.

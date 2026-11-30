# Plan: Track CF — iOS & iPadOS Native App & Shared Apple Platform Parity

## Phase CF1: Multiplatform Swift Package & Parity Contract
- [x] Define `contracts/apple-platform-parity.json` mapping 1:1 shared Apple frameworks, UIKit/AppKit host adapters, and `fe_reader_uniffi` ABI boundaries.
- [ ] Extend `native/macos/Package.swift` (or extract a root `Package.swift` for `FeReaderShared`) to declare `.iOS(.v17)` alongside `.macOS(.v14)`.
- [ ] Share `DocumentConversionKind`, `MarkdownHtmlRenderer`, `LinkSafetyInspector`, `LocalReviewPacket`, and `SwiftDataRecentsStore` across macOS, iOS, and iPadOS with `swift test` parity.

## Phase CF2: `fe_reader_uniffi` XCFramework & `UniFfiMobileBridge`
- [ ] Build `fe_reader_uniffi` static/XCFramework slices (`aarch64-apple-ios`, `aarch64-apple-ios-sim`) via `scripts/` with API compatibility tracking.
- [ ] Implement concrete `UniFfiMobileBridge` in `native/ios/` replacing `Process`-based CLI calls for `inspect`, `metadata`, `lab`, `accessibility`, and `FeOperationIntent -> PatchPlan -> Verify -> AuditReceipt`.

## Phase CF3: iOS & iPadOS SwiftUI / UIKit Shell & Platform Adapters
- [ ] Wire `UIDocumentBrowserViewController` + `PDFKit` (`PDFView`) + `UIViewRepresentable` in `native/ios/FeReaderMobileShell.swift`.
- [ ] Add `WKWebView` Markdown source preview + `createPDF` and `NSAttributedString` (`.rtf`, `.docx`, `.html`) + `PDFPage(image:)` conversion.
- [ ] Integrate `VisionKit` (`VNDocumentCameraViewController` + `ImageAnalysisInteraction`), `QuickLook` (`QLPreviewController`), `BackgroundTasks` (`BGTaskScheduler`), `CryptoTokenKit` (`TKTokenWatcher`), `LocalAuthentication` (Face ID / Touch ID), and `Network` (`NWListener` / `NWConnection`).

## Phase CF4: iPadOS Enhancements & Verification
- [ ] Add iPadOS `PencilKit` (`PKCanvasView` + `PKToolPicker`) Apple Pencil markup over PDF pages committed via `PatchPlan`.
- [ ] Add iPadOS multi-window (`WindowGroup`) side-by-side PDF + Markdown preview and `UIDropInteraction` drag-and-drop.
- [ ] Add iOS/iPadOS simulator build + XCUITest smoke checks in `.github/workflows/09-platform-tests.yml`.

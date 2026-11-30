# Plan: Track CE — Frontier Apple Kits & Markdown Source Preview

## Phase CE1: Existing Framework Format Expansion, Markdown Preview & Document UX Kits (Unblocked)
- [x] Unlock additional formats in already-imported frameworks (`WebKitPdfExporter` + `NSAttributedString` for `.md`, `.rtf`, `.rtfd`, `.docx`, `.odt`, `.webarchive`, `.svg`; `PDFPage(image:)` for multi-page `.tiff`/`.heic`/`.png`/`.jpg`; `QuickLookCoordinator` for non-PDF attachments).
- [x] Enable `Vision` `VNDetectBarcodesRequest` (QR/barcode extraction) on the current PDF page.
- [x] Add Markdown source preview mode (`WKWebView` + `MarkdownHtmlRenderer`) with one-click PDF export via `WebKitPdfExporter` (`Track H` / `Track AA` / `Pack AF` alignment).
- [x] Enable `Vision` `VNDetectDocumentSegmentationRequest` (deskew/crop photographed imports) and `VisionKit` (`ImageAnalysisOverlayView` / `ImageAnalyzer`) Live Text & data detectors on rendered/scanned PDF pages.
- [x] Add `ImageCaptureCore` scanner discovery (`ICDeviceBrowser`) and `TipKit` contextual feature tips.
- [x] Add `LinkSecurity` / `LinkSafetyInspector` URI inspection warning before opening external links from PDFs.
- [ ] Migrate `runCli` `Process` calls (`inspect`, `metadata`, `lab`, `accessibility`, `scrub`) to in-process `fe_reader_ffi` / `fe_reader_c_abi` (deferred pending Rust C-ABI expansion + API compatibility snapshot).

## Phase CE2: Hardware Token Signing, PaperKit & BackgroundTasks (Depends on CE1)
- [x] Add `CryptoTokenKit` (`TKTokenWatcher`) hardware-token identity discovery for `KeychainCmsSigner`.
- [ ] Add `PaperKit` vector/callout markup overlay committed via `PatchPlan -> Apply -> Verify -> AuditReceipt` (compile-probed via `#if canImport(PaperKit)`).
- [x] Add `BackgroundTasks` + thermal/low-power budget check for offline batch OCR/optimization (`Track AC`).

## Phase CE3: Frontier AI & Beyond-Frontier Spatial/Graphics (Opt-In, Gated by `Track AH` & `AGENTS.md`)
- [x] Opt-in `Speech`, `MetalFX`, `SpatialPreview`, and `Network` (`NWListener` Bonjour, replacing deprecated `MultipeerConnectivity` in macOS 27.0) local-network review-packet advertising (`toggleLocalPeerReview` + `probeFrontierCapabilities`); full LLM/3D viewers remain gated behind `Track AH` / `AGENTS.md`.

## Phase CE4: Release Hardening, End-to-End Kit Workflows & Packaging
- [x] Harden interactive external-link confirmation (`NSAlert` pre-flight gate before `NSWorkspace.shared.open`) using `LinkSafetyInspector` rules.
- [x] Replace `BackgroundTasks` placeholder with real macOS `NSBackgroundActivityScheduler` utility scheduling (`com.edithatogo.fe-reader.offline-maintenance`) respecting Low Power & thermal state.
- [x] Extend `CryptoTokenKit` (`TKTokenWatcher`) with `SecItemCopyMatching` hardware identity (`kSecClassIdentity` + `kSecAttrTokenID`) lookup for `KeychainCmsSigner`.
- [x] Expand `FeReaderSharedTests` coverage for `MarkdownHtmlRenderer`, `LinkSafetyInspector`, and `LocalReviewPacket` edge cases (6 unit tests passing) and add accessibility identifiers for XCUITest readiness.
- [x] End-to-end `ICScannerDevice` capture session (`ImageCaptureCore` `ICScannerDeviceDelegate`) + `NWConnection` JSON review-packet receiver (`Network`).
- [ ] External release gate: bundle `fe-reader` CLI + extensions (`Thumbnail`, `Widget`, `XPCWorker`) into a hardened-runtime, Developer ID-signed, Apple-notarized `.app` / `.dmg`.

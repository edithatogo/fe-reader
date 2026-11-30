# Plan: Track CE — Frontier Apple Kits & Markdown Source Preview

## Phase CE1: Existing Framework Format Expansion, Markdown Preview & Document UX Kits (Unblocked)
- [x] Unlock additional formats in already-imported frameworks (`WebKitPdfExporter` + `NSAttributedString` for `.md`, `.rtf`, `.rtfd`, `.docx`, `.odt`, `.webarchive`, `.svg`; `PDFPage(image:)` for multi-page `.tiff`/`.heic`/`.png`/`.jpg`; `QuickLookCoordinator` for non-PDF attachments).
- [x] Enable `Vision` `VNDetectBarcodesRequest` (QR/barcode extraction) on the current PDF page.
- [x] Add Markdown source preview mode (`WKWebView` + `MarkdownHtmlRenderer`) with one-click PDF export via `WebKitPdfExporter` (`Track H` / `Track AA` / `Pack AF` alignment).
- [x] Enable `Vision` `VNDetectDocumentSegmentationRequest` (deskew/crop photographed imports) and `VisionKit` (`ImageAnalysisOverlayView` / `ImageAnalyzer`) Live Text & data detectors on rendered/scanned PDF pages.
- [x] Add `ImageCaptureCore` scanner discovery (`ICDeviceBrowser`) and `TipKit` contextual feature tips.
- [ ] Add `LinkSecurity` URI inspection warning before opening external links from PDFs.
- [ ] Migrate `runCli` `Process` calls (`inspect`, `metadata`, `lab`, `accessibility`, `scrub`) to in-process `fe_reader_ffi` (UniFFI Swift ABI) while keeping `fe_reader_core` as the canonical engine.

## Phase CE2: Hardware Token Signing, PaperKit & BackgroundTasks (Depends on CE1)
- [ ] Add `CryptoTokenKit` + `SecurityUI` hardware-token (`TKToken`) identity discovery for `KeychainCmsSigner`.
- [ ] Add `PaperKit` vector/callout markup overlay committed via `PatchPlan -> Apply -> Verify -> AuditReceipt`.
- [ ] Add `BackgroundTasks` offline batch OCR/optimization scheduling respecting `Track AC` power/thermal budgets.

## Phase CE3: Frontier AI & Beyond-Frontier Spatial/Graphics (Opt-In, Gated by `Track AH` & `AGENTS.md`)
- [ ] Opt-in `_CoreSpotlight_FoundationModels`, `_Vision_FoundationModels`, `VisualIntelligence`, `CoreAI`/`CoreML`, and `Speech` voice dictation/navigation.
- [ ] Feature-gated `MetalFX` / `MetalPerformancePrimitives` tile upscaling, `SpatialPreview` / `RealityKit` 3D CAD PDF annotation preview, and `MultipeerConnectivity` local-network review-packet sharing.

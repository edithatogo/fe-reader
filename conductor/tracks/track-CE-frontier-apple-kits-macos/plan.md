# Plan: Track CE — Frontier Apple Kits & Markdown Source Preview

## Phase CE1: Existing Framework Format Expansion, Markdown Preview & Document UX Kits (Unblocked)
- [ ] Unlock additional formats in already-imported frameworks (`WebKitPdfExporter` + `NSAttributedString` for `.md`, `.rtf`, `.rtfd`, `.docx`, `.odt`, `.webarchive`, `.svg`; `PDFPage(image:)` for multi-page `.tiff`/`.heic`/`.png`/`.jpg`; `QuickLookCoordinator` for non-PDF attachments).
- [ ] Enable `Vision` `VNDetectDocumentSegmentationRequest` (deskew/crop) + `VNDetectBarcodesRequest` (QR/barcode extraction) and `NaturalLanguage` `NLTagger` PII redaction candidate suggestions.
- [ ] Add Markdown source preview mode (`WKWebView` / `AttributedString(markdown:)`) with one-click PDF export via `WebKitPdfExporter` (`Track H` / `Track AA` / `Pack AF` alignment).
- [ ] Add `VisionKit` (`ImageAnalysisInteraction`) Live Text & data detectors on rendered/scanned PDF pages.
- [ ] Add `ImageCaptureCore` batch scanner import and `TipKit` contextual feature tips.
- [ ] Add `LinkSecurity` URI inspection warning before opening external links from PDFs.

## Phase CE2: Hardware Token Signing, PaperKit & BackgroundTasks (Depends on CE1)
- [ ] Add `CryptoTokenKit` + `SecurityUI` hardware-token (`TKToken`) identity discovery for `KeychainCmsSigner`.
- [ ] Add `PaperKit` vector/callout markup overlay committed via `PatchPlan -> Apply -> Verify -> AuditReceipt`.
- [ ] Add `BackgroundTasks` offline batch OCR/optimization scheduling respecting `Track AC` power/thermal budgets.

## Phase CE3: Frontier AI & Beyond-Frontier Spatial/Graphics (Opt-In, Gated by `Track AH` & `AGENTS.md`)
- [ ] Opt-in `_CoreSpotlight_FoundationModels`, `_Vision_FoundationModels`, `VisualIntelligence`, `CoreAI`/`CoreML`, and `Speech` voice dictation/navigation.
- [ ] Feature-gated `MetalFX` / `MetalPerformancePrimitives` tile upscaling, `SpatialPreview` / `RealityKit` 3D CAD PDF annotation preview, and `MultipeerConnectivity` local-network review-packet sharing.

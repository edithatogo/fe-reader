# Spec: Track CE — Frontier Apple Kits & Markdown Source Preview

## Goal

Incorporate the remaining macOS 27.2 SDK frameworks (document/UX, security/hardware tokens, frontier on-device AI, and beyond-frontier spatial/collaboration), unlock underutilized formats and capabilities in already-imported Apple frameworks, and add a local Markdown source previewer aligned with `Track H`, `Track AA`, and `Pack AF` (Source Pipelines)—all gated by `AGENTS.md` local-first, AI-governance, and `OperationIntent -> PatchPlan -> Verify -> AuditReceipt` rules.

## Existing Imported Frameworks: Underutilized Formats & Capabilities
- **`AppKit` (`NSAttributedString`):** Already imported; natively reads `.rtf`, `.rtfd`, `.doc`, `.docx` (`.officeOpenXML`), `.odt` (`.openDocumentText`), and `.webarchive` for direct preview and print/PDF conversion beyond plain text/HTML.
- **`WebKit` (`WKWebView`):** Currently wraps non-HTML text in `<pre>`-style `white-space:pre-wrap`; can natively render `.md` (via lightweight HTML/CSS), `.webarchive`, and `.svg` with local asset loading via `loadFileURL(_:allowingReadAccessTo:)` before `createPDF`.
- **`PDFKit` + `AppKit` (`NSImage` / `PDFPage(image:)`):** Can ingest single- and multi-page `.tiff`, `.heic`, `.png`, `.jpg`, `.webp`, and `.gif` directly into multi-page PDFs.
- **`Vision`:** Currently uses `VNRecognizeTextRequest` only; also supports `VNDetectDocumentSegmentationRequest` (auto-crop/deskew photographed pages) and `VNDetectBarcodesRequest` (QR/barcode extraction).
- **`QuickLookUI` (`QLPreviewPanel`):** Currently previews only the active PDF URL; can preview source/office/3D attachments (`.md`, `.docx`, `.xlsx`, `.pptx`, `.usdz`, `.rtf`, `.csv`) inside Fe Reader.

## Existing Functions: Apple API / ABI Migration Guidance
- **Migrate/Upgrade to Apple Frameworks (`FeReaderNativeApp.swift`):**
  - `convertFileToPDF()` → Upgrade from `[.html, .plainText]` `<pre>` wrapper to multi-format `AppKit` (`NSAttributedString` for `.rtf`/`.rtfd`/`.doc`/`.docx`/`.odt`/`.webarchive`), `WebKit` (`.md`/`.html`/`.svg`), and `PDFKit` (`PDFPage(image:)` for `.png`/`.jpg`/`.heic`/`.tiff`/`.webp`/`.gif`).
  - `openDocument(at:)` / `handleDrop(providers:)` → Route `.md`/`.markdown` files into a live `WKWebView` Markdown Source Previewer with one-click `createPDF`.
  - `recognizeTextOnCurrentPage()` → Complement with `VNDetectBarcodesRequest` (QR/barcode extraction) and `VNDetectDocumentSegmentationRequest` (deskewed scan import).
- **Keep in `fe_reader_core`, Migrate Transport ABI (`Process` → `fe_reader_ffi` UniFFI):**
  - `inspectDocument()`, `inspectMetadata()`, `validateDocument()`, `auditAccessibility()`, `planMetadataScrub()`, `redactLiteralTerm()`, `rotateCurrentPage90()`, `deleteCurrentPage()` must **stay** in `fe_reader_core` to preserve `OperationIntent -> PatchPlan -> Verify -> AuditReceipt`; migrate their `runCli` `Process` invocations to in-process `fe_reader_ffi` (UniFFI Swift ABI) calls.

## Framework Roles & Value

### Near-Term Document, Markup & UX Kits
- **VisionKit (`ImageAnalysisInteraction`):** Live Text selection and built-in data detectors (dates, URLs, phone numbers) directly on scanned PDF pages without manual OCR export.
- **PaperKit (+ `PencilKit`):** Vector shapes, callouts, and ink markup over PDF pages, persisted through `PatchPlan -> Apply -> Verify`.
- **ImageCaptureCore:** Direct USB/network flatbed and sheet-fed scanner ingestion for multi-page batch scanning into Fe Reader.
- **TipKit (`_Intents_TipKit`):** Contextual onboarding hints for Touch ID redaction gates, Searchable PDF export, and Shortcuts.
- **BackgroundTasks:** Power/thermal-aware offline batch OCR, indexing, and optimization (`Track AC`).
- **WKWebView + Source Markdown Viewer:** Live `.md` source preview alongside one-click `WKWebView.createPDF` export (`Track H` / `Track AA` / `Pack AF` source-linked authoring).

### Security & Hardware Token Kits
- **CryptoTokenKit & SecurityUI:** Smartcard / PIV / YubiKey hardware-token PDF signing (`TKToken`) extending `KeychainCmsSigner` + `/ByteRange`.
- **LinkSecurity:** Pre-flight safety checks on external URLs embedded in untrusted PDFs before opening in a browser.

### Frontier On-Device AI (Opt-In, Gated by `Track AH` & `AGENTS.md`)
- **`_CoreSpotlight_FoundationModels` & `_Vision_FoundationModels`:** Local semantic search and multi-page document/figure Q&A without cloud uploads.
- **VisualIntelligence:** On-device entity/diagram understanding for embedded PDF figures.
- **CoreAI / CoreML / MLCompute:** Quantized local layout, table, and formula extraction models.
- **Speech:** Offline voice dictation for annotations and hands-free accessibility navigation.

### Beyond-Frontier Graphics, Spatial & Offline Collaboration (Feature-Gated)
- **MetalFX & MetalPerformancePrimitives:** GPU-accelerated tile upscaling and smooth high-DPI zoom.
- **SpatialPreview (`_SpatialPreview_USDKit`) & RealityKit:** Native 3D previewing for engineering/CAD PDFs with embedded 3D/USDZ annotations.
- **MultipeerConnectivity & GroupActivities:** Peer-to-peer local-network review-packet sharing (`Track AB`) with zero cloud servers.

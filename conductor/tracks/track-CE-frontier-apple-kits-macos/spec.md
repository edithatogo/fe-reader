# Spec: Track CE — Frontier Apple Kits & Markdown Source Preview

## Goal

Incorporate the remaining macOS 27.2 SDK frameworks (document/UX, security/hardware tokens, frontier on-device AI, and beyond-frontier spatial/collaboration) plus a local Markdown source previewer aligned with `Track H`, `Track AA`, and `Track AF`—all gated by `AGENTS.md` local-first and `OperationIntent -> PatchPlan -> Verify -> AuditReceipt` rules.

## Framework Roles & Value

### Near-Term Document, Markup & UX Kits
- **VisionKit (`ImageAnalysisInteraction`):** Live Text selection and built-in data detectors (dates, URLs, phone numbers) directly on scanned PDF pages without manual OCR export.
- **PaperKit (+ `PencilKit`):** Vector shapes, callouts, and ink markup over PDF pages, persisted through `PatchPlan -> Apply -> Verify`.
- **ImageCaptureCore:** Direct USB/network flatbed and sheet-fed scanner ingestion for multi-page batch scanning into Fe Reader.
- **TipKit (`_Intents_TipKit`):** Contextual onboarding hints for Touch ID redaction gates, Searchable PDF export, and Shortcuts.
- **BackgroundTasks:** Power/thermal-aware offline batch OCR, indexing, and optimization (`Track AC`).
- **WKWebView + Source Markdown Viewer:** Live `.md` source preview alongside one-click `WKWebView.createPDF` export (`Track AA` / `Track AF` source-linked authoring).

### Security & Hardware Token Kits
- **CryptoTokenKit & SecurityUI:** Smartcard / PIV / YubiKey hardware-token PDF signing (`TKToken`) extending `KeychainCmsSigner` + `/ByteRange`.
- **LinkSecurity:** Pre-flight safety checks on external URLs embedded in untrusted PDFs before opening in a browser.

### Frontier On-Device AI (Opt-In, Gated by `Track M` / `Track AH`)
- **`_CoreSpotlight_FoundationModels` & `_Vision_FoundationModels`:** Local semantic search and multi-page document/figure Q&A without cloud uploads.
- **VisualIntelligence:** On-device entity/diagram understanding for embedded PDF figures.
- **CoreAI / CoreML / MLCompute:** Quantized local layout, table, and formula extraction models.
- **Speech:** Offline voice dictation for annotations and hands-free accessibility navigation.

### Beyond-Frontier Graphics, Spatial & Offline Collaboration (Feature-Gated)
- **MetalFX & MetalPerformancePrimitives:** GPU-accelerated tile upscaling and smooth high-DPI zoom.
- **SpatialPreview (`_SpatialPreview_USDKit`) & RealityKit:** Native 3D previewing for engineering/CAD PDFs with embedded 3D/USDZ annotations.
- **MultipeerConnectivity & GroupActivities:** Peer-to-peer local-network review-packet sharing (`Track AB`) with zero cloud servers.

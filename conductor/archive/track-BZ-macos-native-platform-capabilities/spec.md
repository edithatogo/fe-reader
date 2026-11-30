# Spec: Track BZ — macOS Native Platform Capabilities

## Goal

Adopt macOS-native frameworks in `native/macos/FeReaderNativeApp.swift` where they improve reader ergonomics, offline intelligence, and security—while preserving `fe_reader_core` purity, local-first privacy, and the `OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt` mutation pipeline.

## Framework Evaluation

### Adopted (Core & Safe-by-Default)
- **SwiftUI / AppKit / PDFKit / Core Graphics (Quartz 2D) / Core Animation:** Native reader shell, `PDFView`, `PDFThumbnailView`, `NSPrintOperation`, `NSDocumentController` recents, `NSWindow` tabbing.
- **Vision / VisionKit:** Offline `VNRecognizeTextRequest` OCR on rendered `PDFPage` images.
- **WKWebView (WebKit):** Offline HTML/Markdown/Text to PDF conversion via `WKWebView.createPDF`.
- **LocalAuthentication / Security (Keychain):** Touch ID / system authentication gate for high-risk mutations (`Redact`, `Delete Page`) and Keychain storage for Ed25519 receipt-signing keys.
- **NaturalLanguage (`NLTagger`):** On-device NER (`PersonalName`, `OrganizationName`, `PlaceName`) for redaction candidate discovery.
- **CoreSpotlight:** Local-only Spotlight indexing of user-opened PDFs (opt-in / privacy-preserving).
- **QuickLookUI / QuickLookThumbnailing:** Native Quick Look previewing.
- **AppIntents:** Read-only Shortcuts actions (`InspectPdfIntent`).

### Feature-Gated / Frontier (Opt-in Only, Local-First)
- **FoundationModels / CoreAI / MLX / Translation / Evaluations:** Strictly opt-in, on-device only, read-only summarization/translation with zero cloud upload and no auto-mutation (`AGENTS.md` compliance).
- **PaperKit / PencilKit:** Future freehand/Apple Pencil markup adapter, gated behind `PatchPlan` persistence.
- **SwiftData / WidgetKit / Spatial Preview / XPC:** Deferred to dedicated app-extension / daemon tracks (multi-target Xcode bundle required for WidgetKit/XPC services).

### Explicitly Excluded (Out of Scope / Policy-Rejected)
- **CloudKit:** Excluded from default enablement (local-first privacy rule).
- **EndpointSecurity / NetworkExtension / Virtualization / Containerization / vmnet / Music Understanding / Managed Background Assets:** Not applicable to a local-first PDF workflow app.

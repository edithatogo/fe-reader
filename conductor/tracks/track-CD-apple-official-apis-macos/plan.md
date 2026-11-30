# Plan: Track CD — macOS Official Apple APIs & Searchable PDFs

## Phase CD1: Persistent File Grants & App Structure (Foundation)
- [ ] Add Security-Scoped Bookmarks (`URL.bookmarkData(options: .withSecurityScope)` and `startAccessingSecurityScopedResource()`) to `SavedRecentRecord` / `SwiftDataRecentsStore` in `FeReaderShared`.
- [ ] Move policy and opt-in toggles (Touch ID gate, Spotlight indexing, Save-in-place, On-device AI summary) into a native macOS `Settings` scene (`Cmd+,`).

## Phase CD2: Searchable PDF & Continuity Camera Ingestion (Depends on CD1)
- [ ] Implement `SearchablePdfBuilder` using `Vision` (`VNRecognizedTextObservation`) + `CoreGraphics` (`CGPDFContext` with `kCGTextInvisible`) and wire **Make Searchable PDF…** (copy-only output).
- [ ] Implement Continuity Camera (`NSServicesMenuRequestor` / `validRequestor(forSendType:returnType:)`) for **Import from iPhone or iPad → Scan Documents**, feeding into `PDFDocument` and `SearchablePdfBuilder`.

## Phase CD3: System Discovery & Shortcuts (Depends on CD1)
- [ ] Add `AppShortcutsProvider` (`AppIntents`) so `InspectPdfIntent` surfaces automatically in **Shortcuts.app** and **Spotlight**.

## Phase CD4: Keychain Signing & Opt-in Structured AI (Depends on CD1 & Track CB)
- [ ] Add local Keychain certificate signing (`SecItemCopyMatching` `kSecClassIdentity` + `CMSEncoder` + `fe_reader_pdf_model` incremental `/ByteRange` writer) gated behind explicit user confirmation and Touch ID.
- [ ] Add opt-in `FoundationModels` `@Generable` structured citation-backed Q&A over extracted PDF text (read-only, off by default).

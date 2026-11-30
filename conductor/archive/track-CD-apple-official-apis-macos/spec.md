# Spec: Track CD — macOS Official Apple APIs & Searchable PDFs

## Goal

Integrate official Apple frameworks into the macOS app (`FeReaderShared` and `FeReaderNativeApp.swift`) in strict dependency order, preserving local-first privacy, `fe_reader_core` purity, and explicit user approval for all file writes.

## Sequencing & Dependencies
1. **Phase CD1 (Foundation):** Security-Scoped Bookmarks in `SwiftDataRecentsStore` + native `Settings` scene (`Cmd+,`).
2. **Phase CD2 (OCR & Ingestion):** `Vision` + `CGPDFContext` invisible text-layer Searchable PDF export, followed by Continuity Camera (`NSServicesMenuRequestor`) scan ingestion.
3. **Phase CD3 (System Integration):** `AppShortcutsProvider` (`AppIntents`) for Spotlight/Shortcuts discovery.
4. **Phase CD4 (Signing & Opt-in AI):** Keychain `SecIdentity` + `CMSEncoder` incremental `/ByteRange` PDF signing, and opt-in `FoundationModels` `@Generable` citation-backed Q&A.

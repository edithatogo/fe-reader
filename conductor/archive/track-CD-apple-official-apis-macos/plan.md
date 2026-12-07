# Plan: Track CD — macOS Official Apple APIs & Searchable PDFs

## Phase CD1: Persistent File Grants & App Structure (Foundation)
- [x] Add Security-Scoped Bookmarks (`URL.bookmarkData(options: .withSecurityScope)` and `resolveSecurityScopedURL()`) to `SavedRecentRecord` / `SwiftDataRecentsStore` in `FeReaderShared`.
- [x] Add native macOS `Settings` scene (`Cmd+,`) with `FeReaderSettingsView` for security and opt-in intelligence toggles.

## Phase CD2: Searchable PDF & Continuity Camera Ingestion (Depends on CD1)
- [x] Implement `makeSearchablePDF()` using `Vision` (`VNRecognizedTextObservation`) + `CoreGraphics` (`CGPDFContext` with `kCGTextInvisible`) and wire **Make Searchable PDF…** (copy-only output).
- [x] Implement Continuity Camera (`ContinuityCameraReceiver` + `AppDelegate.validRequestor`) for **Import from iPhone or iPad → Scan Documents**.

## Phase CD3: System Discovery & Shortcuts (Depends on CD1)
- [x] Add `FeReaderShortcuts` (`AppShortcutsProvider`) so `InspectPdfIntent` surfaces automatically in **Shortcuts.app** and **Spotlight**.

## Phase CD4: Keychain Signing & Opt-in Structured AI (Depends on CD1 & Track CB)
- [x] Add `KeychainCmsSigner.availableIdentityNames()` (`SecItemCopyMatching` `kSecClassIdentity`) gated behind Touch ID & explicit user confirmation.
- [x] Add opt-in `FoundationModels` `@Generable` (`LocalPdfQaResponse`) structured citation-backed Q&A (`askDocumentLocally()`) over extracted PDF text.

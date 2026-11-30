# Spec: Track CF — iOS & iPadOS Native App & Shared Apple Platform Parity

## Goal

Bring Fe Reader's macOS native capabilities (`FeReaderNativeApp.swift` + `FeReaderShared`) to **iOS** and **iPadOS** (`native/ios/FeReaderMobileShell.swift`) under a shared multiplatform Swift architecture and explicit `fe_reader_uniffi` ABI boundary, governed by [apple-platform-parity.json](../../../contracts/apple-platform-parity.json).

## App-to-App Mapping (`macOS` ↔ `iOS` / `iPadOS`)

| Layer | macOS (`native/macos/`) | iOS / iPadOS (`native/ios/`) | Parity Mode |
| --- | --- | --- | --- |
| **Shared Logic & Models** | `FeReaderShared` | `FeReaderShared` (multiplatform SPM) | **1:1 Shared** |
| **PDF, OCR, Barcodes, Deskew** | `PDFKit`, `Vision`, `CoreImage`, `Metal` | `PDFKit`, `Vision`, `CoreImage`, `Metal` | **1:1 Shared** |
| **Conversion & Preview** | `WebKit` (`createPDF`), `UniformTypeIdentifiers` | `WebKit` (`createPDF`), `UniformTypeIdentifiers` | **1:1 Shared** |
| **Security, Tokens, Network** | `CryptoKit`, `Security`, `CryptoTokenKit`, `LocalAuthentication`, `Network` | `CryptoKit`, `Security`, `CryptoTokenKit`, `LocalAuthentication`, `Network` | **1:1 Shared** |
| **NLP, Translation, AI, Tips** | `NaturalLanguage`, `Translation`, `CoreSpotlight`, `TipKit`, `AppIntents`, `Speech`, `FoundationModels` | `NaturalLanguage`, `Translation`, `CoreSpotlight`, `TipKit`, `AppIntents`, `Speech`, `FoundationModels` | **1:1 Shared** |
| **Document Picker & Alerts** | `AppKit` (`NSOpenPanel`, `NSAlert`, `NSImage`) | `UIKit` (`UIDocumentBrowserViewController`, `UIAlertController`, `UIImage`) | **Host Adapter** |
| **Quick Look** | `QuickLookUI` (`QLPreviewPanel`) | `QuickLook` (`QLPreviewController`) | **Host Adapter** |
| **Scanning & Live Text** | `ImageCaptureCore` (`ICScannerDevice`) + `ImageAnalysisOverlayView` | `VisionKit` (`VNDocumentCameraViewController` + `ImageAnalysisInteraction`) | **Host Adapter** |
| **Ink Markup** | `FreehandInkNSView` / `PaperKit` | `PencilKit` (`PKCanvasView` + `PKToolPicker`) | **Host Adapter (iPadOS Apple Pencil)** |
| **Background Work** | `Foundation` (`NSBackgroundActivityScheduler`) | `BackgroundTasks` (`BGAppRefreshTaskRequest` / `BGProcessingTaskRequest`) | **Host Adapter** |
| **Rust Core ABI** | `fe-reader` CLI (`Process`) / `fe_reader_c_abi` | `fe_reader_uniffi` XCFramework (`UniFfiMobileBridge`) | **Mandatory In-Process ABI** |

## Post-implementation audit (2026-11-30)

This table is the **target architecture**, not a verified statement of current parity. A read-only audit found that neither host imports `FeReaderShared`, the iOS `UniFfiMobileBridge` is a local stub rather than generated UniFFI, most “1:1 Shared” framework rows are absent on iOS, and the iOS shell is typechecked but not built as an app target. Track CF therefore remains in progress; remediation is owned by [Track CG](../../tracks/track-CG-apple-platform-abi-parity-remediation/spec.md) with the detailed [gap analysis](../../tracks/track-CG-apple-platform-abi-parity-remediation/gap-analysis.md).

## Non-Negotiable Rules
- iOS/iPadOS cannot spawn `Process`; all `inspect`, `metadata`, `lab`, `accessibility`, `metadata scrub`, and `PatchPlan` executions must route through `fe_reader_uniffi`.
- `fe_reader_core` remains pure Rust (`AGENTS.md`); platform UI/system types stay in `native/ios/` and `native/macos/`.

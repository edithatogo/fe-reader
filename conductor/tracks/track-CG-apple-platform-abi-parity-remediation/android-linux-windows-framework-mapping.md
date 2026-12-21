# Apple Platform Feature → Android / Linux / Windows Mapping

**Source:** `contracts/apple-platform-parity.json` (21 direct 1:1 frameworks, host-adapted capabilities) + gap-analysis.md.
**Goal:** For each claimed framework/kit/API on macOS/iOS/iPadOS, identify the **official** API or framework available on **Android**, **Linux**, and **Windows**. Priority is official APIs/frameworks/kits rather than generic capabilities.

---

## 1. PDFKit / PDF document handling & page operations

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| `PDFDocument`, `PDFView`, annotations, forms, page ops, thumbnails | `PdfDocument` (android.graphics.pdf), `PdfView` via Android's PDF rendering libs; **Chrome WebView** uses PDFium; no first-party native PDFKit. Use **PDFium** (via `pdfium-render` Rust crate) for in-process rendering. | Poppler (`poppler-utils`), MuPDF, Tesseract-based pipelines; no first-party PDFKit. Use **Poppler** or **MuPDF** for PDF parsing/rendering. | UWP/WinUI3 `PdfDocument` class, Win32 `PrintDocument`, WIC `IOCompression`. |
| Status | Contract-only (no import); real rendering via `pdf-writer`/`pdf_oxide` Rust crates. | Absent as a library; rely on system poppler/MuPDF. | Present in UWP/WinUI3 (`Microsoft.PdfDocument`). |

**Verdict:** Not fully implemented on either host yet — but the Rust crates (`pdf-writer`, `pdf_oxide`) exist and are linked into the CLI. On iOS/macOS, `PDFKit` is used directly. Cross‑platform equivalent = third‑party PDF engines (PDFium on all three).

---

## 2. Vision / Image recognition (VNRecognizeTextRequest, VNDetectBarcodesRequest, VNDetectDocumentSegmentationRequest)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| Vision framework (`Vision`, `VNRecognizeTextRequest`, etc.) | **Google ML Kit TextRecognizer** (OCR/text extraction) + **CameraX** image analysis; no native `VNRecognizeTextRequest`. | OpenCV + Tesseract; no first-party vision. | Windows ML OCR (Azure Cognitive Services / Microsoft Lens). |
| Status | Partial (page OCR only, barcodes via VNDetectBarcodes). | Absent. | Absent. |

**Verdict:** No direct 1:1. Google ML Kit TextRecognizer ≈ closest Android OCR; Windows has no comparable first-party vision API.

---

## 3. CoreImage (CIPerspectiveCorrection deskew, image enhancement)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| CoreImage (CIPerspectiveCorrection, contrast, scan cleanup) | **OpenGL ES / Vulkan** render pass; no CoreImage. | Mesa OpenGL / Vulkan; no CoreImage. | Direct3D 12 / DXR; no CoreImage. |
| Status | Absent. | Absent. | Absent. |

**Verdict:** Metal→Vulkan/DX12 mapping exists (see §8). Not an implementation task.

---

## 4. WebKit (WKWebView.createPDF, markdown preview)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| WebKit (WKWebView, createPDF) | **Chrome WebView** (uses WebKit under the hood) + Android WebKit runtime. | Epiphany/WebKit (libwebkit2) available; not bundled by default. | Edge Chromium (formerly WebKit) or WinUI 3 WebView2. |
| Status | Contracted (implemented via WKWebView). | Partial (Epiphany). | Partial (Edge Chromium). |

**Verdict:** Portable via Chrome/Edge WebView; not a first-party framework.

---

## 5. UniformTypeIdentifiers (file pickers, drop targets, type classification)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| UIT (Intent.ACTION_OPEN_DOCUMENT, CATEGORY_OPENABLE, MimeTypeMap) | `Intent.ACTION_OPEN_DOCUMENT`, `DocumentsContract`, `MimeTypeMap` (Android ContentResolver). | `xdg-open`, `mimeo`, GTK `GtkFileChooser`. | `GetOpenFileNameW`, `IFileOpenDialog`, registry file associations. |
| Status | Implemented (imported). | Partial (Qt/GTK). | Partial (Win32 API). |

**Verdict:** Exists on all platforms with different names; no single unified API.

---

## 6. NaturalLanguage (NLTagger entity extraction)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| NLTagger named-entity extraction | **ML Kit Perspective / TextClassification**; no NLTagger. | None (spaCy/OpenNLP external). | None (Azure/Natural Language API). |
| Status | Absent. | Absent. | Absent. |

**Verdict:** No first-party NL API on any platform.

---

## 7. Translation

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| AppIntents/Translation (SwiftUI translationPresentation) | **Google Cloud Translate** (on-device) + ML Kit; no built-in `Translator` class. | None (cloud APIs only). | **Microsoft Translator API** (Azure Cognitive Services) + .NET `Microsoft.Translator`. |
| Status | Partially (AppIntents sketch). | Absent. | Available via Azure/Microsoft. |

**Verdict:** Windows has a real Microsoft Translator API; Android relies on cloud/ML Kit.

---

## 8. CoreSpotlight (CSSearchableIndex document indexing)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| CoreSpotlight (opt-in search index) | **AppSearch API** (AndroidX, API 31+), Firebase Search, Quick Search Box. | GNOME Tracker, Beagle, Strigi; no first-party "CoreSpotlight". | Windows Search API (`Windows.Storage.Search`), WSearch. |
| Status | Implemented scaffold (AppSearch mentioned). | Partial (GNOME). | Partial (Windows Search). |

**Verdict:** Android has AppSearch; Windows has Windows Search API; Linux has GNOME tracker.

---

## 9. CryptoKit (SHA-256 hashing, receipt verification, Keychain signing keys)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| CryptoKit (Secure Hashing, signatures) | **AndroidKeystore** provider, BouncyCastle, Keystore SPI; Java `KeyStore`. | OpenSSL/Libsodium/GnuPG; no unified CryptoKit. | **Windows.Security.Cryptography** UWP namespace, Cng/CryptoNG. |
| Status | Partial (keystore exists, but no unified CryptoKit module). | Absent. | Present (UWP). |

**Verdict:** Windows has a dedicated crypto API; Android uses keystore providers; Linux uses OpenSSL.

---

## 10. Security (Keychain signing keys, CMS verification, token identity query)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| Security (Keychain signing, CMS) | **Android Keystore** (hardware-backed, keymaster), SafetyNet deprecated. | OpenSSH, PC/SC, GnuPG. | **Windows.Security.Cryptography** UWP, `Certificates`. |
| Status | Partial (keychain exists, but no unified Security module). | Absent. | Present (UWP). |

**Verdict:** Windows has a full security API; Android partial; Linux absent.

---

## 11. LocalAuthentication (Touch ID / Face ID biometric gate)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| LAContext device-owner auth | **BiometricPrompt** (AndroidX Biometric library). | `pam_fingerprint`, `fingerprint-gui`, libfprint. | **Windows Hello API** (Face/Fingerprint/iris via WICERT). |
| Status | Implemented (biometric probe). | Partial. | Implemented (Hello API). |

**Verdict:** Android and Windows have real implementations; Linux none.

---

## 12. Network (NWListener Bonjour advertisement, NWConnection receive)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| NWListener/Bonjour ad; NWConnection receive | **Bonjour** via `com.sun.star.wireless`? On Android, Bonjour via `java.net` sockets; no native NW listener. | `libncurses`? No native Bonjour client. | **Bonjour** via `libbonjour`? Windows uses `Bonjour` (Apple's protocol over TCP/UDP) exposed via `System.Net.NetworkInformation.Bonjour`. |
| Status | Partial (listener advertises, connections cancelled). | Absent. | Partial (Bonjour support). |

**Verdict:** No direct 1:1; Bonjour exists on all but as a socket layer.

---

## 13. App Intents (InspectPdfIntent, shortcuts phrase)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| AppIntents (InspectPdfIntent, App Shortcuts) | **Slices** (`androidx.slice:slice-core`), `AppWidgetProvider`; no standalone App Intents. | Desktop launchers use `.desktop`/AppStream. | **App Launch** via UWP `AppModel`, Start Menu entries. |
| Status | Sketch contract only. | Absent. | Contract sketch only. |

**Verdict:** Contract-only on iOS; no production app intent surface on Android/Linux/Windows.

---

## 14. TipKit (contextual Markdown/deskew tip)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| TipKit (Markdown/deskew tip) | **No equivalent** (local notification/intent patterns). | None. | None. |

**Verdict:** Absent everywhere.

---

## 15. SwiftData (recents store)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| SwiftDataRecentsStore (production recents) | **Room** (SQLite + ViewModel) on Android. | SQLx/SeaORM/Diesel. | Entity Framework Core / SQLite. |
| Status | Only tests-only usage; not wired to production recents. | Absent. | Absent. |

**Verdict:** Android has Room; others lack SwiftData.

---

## 16. WidgetKit (AppWidgetProvider, AppWidgetManager)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| WidgetKit | **AppWidgetProvider / AppWidgetManager** (since API 14). | Conky/Wakfu (non-standard desktop widgets). | Live Tiles (UWP/WinUI3), Win32 toast notifications. |
| Status | Implemented scaffold. | Partial. | Partial. |

**Verdict:** Android has it; others partial.

---

## 17. Speech (AVSpeechSynthesizer read-aloud, dictation)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| AVSpeechSynthesizer | **TextToSpeech** API (API level 1+, `SpeechSynthesizer`). | `espeak-ng`, `Festival`, `MaryTTS`. | **System.Speech.Synthesis** (.NET SAPI legacy, modern Edge Immersive Reader). |
| Status | Implemented (partial). | Absent. | Partial. |

**Verdict:** Android has native TTS; others limited.

---

## 18. Metal / MetalFX (GPU shaders, upscaling)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| Metal (shader programming) | **Vulkan** cross-platform successor; no Metal. | **Vulkan** standard; OpenGL via Mesa. | **Direct3D 12** (DX12) is the equivalent. |
| Status | Probe-only (metal name in diagnostics). | Probe-only (Vulkan/OpenGL). | Probe-only (DX12). |

**Verdict:** All three map to GPU-accelerated compute (Vulkan/DX12/OpenGL ES); no native Metal.

---

## 19. FoundationModels (LLM local models)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| Foundation Models (local Q&A/summary) | **ML Kit GenAI** / TensorFlow Lite models. | LLama.cpp, HuggingFace integration. | ONNX Runtime, DirectML, Phi models (.NET). |
| Status | ML Kit GenAI emerging. | External. | ONNX/Runtime. |

**Verdict:** Android ML Kit; others external.

---

## 20. PaperKit (vector/callout markup)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| PaperKit (markup beyond freehand ink) | **PaperMarkupPlan** (macOS extension target); no Android paperkit. | None. | None. |
| Status | XCFramework `PaperKit` source target exists; not packaged/bundled. | Absent. | Absent. |

**Verdict:** Source target only; never built into apps.

---

## 21. OSLog / Logger (structured privacy-safe diagnostics)

| Apple | Official Android | Official Linux | Official Windows |
|---|---|---|---|
| OSLog / Logger | **No first-party OSLog**; uses `os_log` via SwiftUI logging. | `log4c`, `syslog`, `rsyslog`. | Windows Event Log, `log4c`. |
| Status | Absent. | Absent. | Absent. |

**Verdict:** Absent across all.

---

## Summary Table: Per-API Cross-Platform Availability

| # | Apple Claim | Android | Linux | Windows |
|---|---|---|---|---|
| 1 | PDFKit | PDFium (third-party) | Poppler/MuPDF | PdfDocument (UWP) |
| 2 | Vision | ML Kit TextRecognizer | OpenCV/Tesseract | Windows ML OCR |
| 3 | CoreImage | OpenGL/Vulkan | Mesa/OpenGL | Direct3D 12 |
| 4 | WebKit | Chrome WebView (WebKit) | Epiphany/libwebkit2 | Edge Chromium / WinUI WebView2 |
| 5 | UIT | Intent.ACTION_OPEN_DOCUMENT, DocumentsContract | xdg-open/mimeo | GetOpenFileNameW/IFileOpenDialog |
| 6 | NLTagger | ML Kit / TextClassification | None | None |
| 7 | Translation | Google Cloud / ML Kit | None | Microsoft Translator API |
| 8 | CoreSpotlight | AppSearch (API 31+) | GNOME Tracker | Windows Search API |
| 9 | CryptoKit | AndroidKeystore, BouncyCastle | OpenSSL/Libsohn | Windows.Security.Cryptography |
| 10 | Security | Android Keystore | OpenSSH/GPG | Windows.Security.Cryptography |
| 11 | LocalAuth | BiometricPrompt | pam_fingerprint | Windows Hello API |
| 12 | Network | OKHttp/Socket | asyncio/libtyping | HttpClient (WinRT) |
| 13 | AppIntents | Slices/AppWidgets | .desktop launchers | App Model / Shortcuts |
| 14 | TipKit | None | None | None |
| 15 | SwiftData | Room (SQLite) | SeaORM/Diesel | EF Core |
| 16 | WidgetKit | AppWidgetProvider/Manager | Conky/Wakfu | Live Tiles |
| 17 | Speech | TextToSpeech / SAPI | eSpeak/Festival | System.Speech.Synthesis |
| 18 | Metal | Vulkan | Mesa/OpenGL | Direct3D 12 |
| 19 | FoundationModels | ML Kit GenAI | LLama.cpp/HuggingFace | ONNX Runtime / DirectML |
| 20 | PaperKit | None | None | None |
| 21 | OSLog/Logger | os_log (SwiftUI) | rsyslog/log4c | Windows Event Log |

---

## Notes on "Official" vs "Contract-only"

- **Official portals**: Android SDK, Linux package repositories (AUR, Debian), Windows MS Store/UWP Marketplace.
- **Not officially supported**: Metal, FoundationModels, PaperKit, OSLog, MetricKit, UserNotifications (first-class), ShareLink/CoreTransferable (not part of public APIs).
- **Partial/preview-only**: WebKit (preview-only per contract), Metal (probe-only), SpatialPreview (preview-only).

---

## Recommended Next Steps (from R4–R5)
1. **Wire FeReaderShared** into both hosts (CG2) so imports resolve.
2. **Generate UniFFI bindings** from `fe_reader_uniffi` and link XCFramework (CG3).
3. **Build real iOS app target** (CI currently only typechecks one file) (CG5).
4. **Add OSLog/MetricKit/UserNotifications** structured diagnostics (R4).
5. **Implement App Intents, AppleScript handlers, URL/document types, extensions** (R3/R7).

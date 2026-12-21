# Frontier Feature Survey — Bleeding Edge, SOTA, Frontier, Beyond Frontier, Preview

**Purpose:** A second pass over the surface areas identified in the Apple platform parity audit (Track CF/CG) extended across all five native target platforms (macOS, iOS/iPadOS, Android, Linux, Windows). Classifies capabilities into:

- **Bleeding Edge** — unstable, advisory, disabled-by-default GPU/AI/plugin lanes
- **SOTA** — state-of-the-art shipping APIs (MetalFX, PDFium, Vision, Foundation Models, Windows Hello, AppSearch)
- **Frontier** — feature-gated preview lanes (`frontier_intelligence_preview`, `rendering_performance_promotion`, frontier CI)
- **Beyond Frontier** — speculative capabilities not yet governed
- **Preview** — `preview`-stability contracts, preview release channels, preview features

**Grounding:** All surface areas must be consistent with `docs/bleeding-edge-policy.md`, `docs/frontier-intelligence-governance.md`, `docs/rendering-performance-promotion.md`, `docs/api-compatibility-governance.md`, `docs/feature-flag-runtime-capabilities.md`, `docs/launch-limitations-support.md`, and the `frontier_intelligence_preview`/`rendering_performance_promotion` preview contracts.

---

## 1. Gate model (from repo policy)

| Gate level | Blocks PR/stable? | Examples |
|---|---|---|
| P0 hard | Yes | compile, clippy, schemas, architecture boundaries, security policy |
| P1 hard after baseline | Yes | performance budgets, visual regression, API snapshots |
| Advisory | No | fuzz smoke, differential oracles, platform packaging smoke |
| Frontier | No, scheduled/manual | nightly Rust, Miri, sanitizers, GPU experiments, PGO/BOLT |
| Release hard | Yes on tags | SBOM, attestations, signed artifacts, release evidence, semver/API compat |

Rule: **No frontier feature becomes a default feature; no bleeding-edge dependency enters `main` without an ADR, owner, rollback plan and exit criteria.** `fe_reader_core` stays pure — no Tauri, PDFium, MCP, WASM, AI, UI or platform crates.

---

## 2. Bleeding-edge features

Bleeding edge = `next` / `experiments/*` branches; advisory; disabled by default; never in core.

### 2.1 GPU rendering frontier

| Surface | Crate/feature | Apple | Android | Linux | Windows | Status |
|---|---|---|---|---|---|---|
| `wgpu` | `wgpu = "29.0.3"` (optional) | Metal/DX12 backend | Vulkan/OpenGL ES backend | Vulkan/Mesa backend | Direct3D 12 backend | Advisory, disabled |
| `vello` | `vello = "0.8.0"` (optional) | Metal | Vulkan | Vulkan | DX12 | Advisory, disabled |
| `skia-safe` | `skia-safe = "0.93.1"` (optional) | GPU compositor | GPU compositor | GPU compositor | GPU compositor | Advisory, disabled |
| `pdfium-render` | `pdfium-render = "0.9.1"` | Worker subprocess, `rendering_performance_promotion` | Worker subprocess | Worker subprocess | Worker subprocess | Isolated adapter |
| `fe_reader_render_gpu` | optional compositor/overlay experiments | Metal/DX12 | Vulkan/OpenGL ES | Vulkan/Mesa | DX12 | Frontier lane |

**Constraint:** CPU/PDFium-safe rendering is always the required fallback. GPU paths stay disabled until visual regression + differential oracle + power/thermal evidence exists.

### 2.2 Frontier CI / toolchain lane

| Surface | Apple | Android | Linux | Windows | Status |
|---|---|---|---|---|---|
| Nightly Rust (`toolchain-annual`) | `nightly` | `nightly` | `nightly` | `nightly` | Scheduled/manual, `continue-on-error` |
| Miri | yes | yes | yes | yes | Advisory smoke |
| Sanitizers (ASan/UBSan/TSan) | yes | yes | yes | yes | Advisory smoke |
| Fuzz campaigns (`cargo fuzz`) | yes | yes | yes | yes | Advisory smoke |
| PGO/BOLT build-speed | macOS only primarily | Linux | Windows | Advisory, per-track budget |
| GPU frontier smoke | Metal | Vulkan | Vulkan/Mesa | DX12 | Advisory smoke |

### 2.3 Bleeding-edge plugin runtime

| Surface | Apple | Android | Linux | Windows | Status |
|---|---|---|---|---|---|
| `extism` (WASM) | deferred until non-vulnerable Wasmtime | deferred | deferred | deferred | Deferred |
| `wasmtime` v44.0.1 optional | optional | optional | optional | optional | Gate: Component Model needed |
| Plugin host (`fe_reader_plugin_host`) | scaffold only | scaffold | scaffold | scaffold | No Wave 0 runtime dep |

---

## 3. SOTA features (state-of-the-art shipping APIs)

SOTA = first-party platform APIs that represent current best practice on that OS.

### 3.1 Apple SOTA (macOS / iOS / iPadOS)

| Capability | Apple SOTA API | macOS | iOS/iPadOS | Cross-platform equivalent |
|---|---|---|---|---|
| PDF rendering | `PDFKit` | SOTA | SOTA (partial) | PDFium / Poppler / WinUI `PdfDocument` |
| OCR / text detection | `Vision` (VNRecognizeTextRequest, VNDetectBarcodesRequest) | SOTA | SOTA (partial) | ML Kit (Android), Windows ML (Windows) |
| Live Text / overlay | `VisionKit` (`ImageAnalysisInteraction`, `ImageAnalysisOverlayView`) | SOTA | SOTA | None native |
| Image enhancement / deskew | `CoreImage` (`CIPerspectiveCorrection`) | SOTA | Absent | OpenGL/Vulkan/DX12 compute |
| GPU acceleration | `Metal`, `MetalFX` | SOTA | Absent | Vulkan/DX12 |
| Document scan | `VisionKit` (`VNDocumentCameraViewController`) | SOTA | SOTA | CameraX + image processing |
| Ink markup | `PencilKit` (`PKCanvasView`, `PKToolPicker`) | PaperKit (partial) | SOTA (partial) | None native |
| Local ML | `Foundation Models` | SOTA (macOS 15+, iOS 18+) | SOTA (iOS 18+) | ML Kit GenAI / ONNX |
| Biometrics | `LocalAuthentication` | SOTA | SOTA | BiometricPrompt / Windows Hello |
| Bonjour networking | `Network` (`NWListener`) | SOTA | SOTA | Bonjour via socket layer |
| App automation | `AppIntents` | SOTA | SOTA (sketch) | Slices/AppWidgets / App Model |
| Document indexing | `CoreSpotlight` | SOTA | Absent | AppSearch / Windows Search |
| Widgets | `WidgetKit` | SOTA | Absent | AppWidgetManager / Live Tiles |
| Quick Look | `QuickLookUI` + `QuickLookThumbnailing` | SOTA | SOTA | System preview handlers |
| Scanning hardware | `ImageCaptureCore` (`ICScannerDevice`) | SOTA | Absent | SANE / WIA |
| Speech | `Speech` / `AVSpeechSynthesizer` | SOTA probe | Absent | TextToSpeech / SAPI |
| Signing keys | `Security` + `CryptoTokenKit` + `CryptoKit` | SOTA | Absent | Android Keystore / Windows.Security.Cryptography |
| NLP | `NaturalLanguage` | SOTA | Absent | ML Kit / spaCy |

### 3.2 Android SOTA

| Capability | Android SOTA API | Apple equivalent | Windows equivalent | Linux equivalent |
|---|---|---|---|---|
| PDF rendering | PDFium via `androidx.pdf` / Chrome WebView | PDFKit | `PdfDocument` (UWP) | Poppler/MuPDF |
| OCR | ML Kit TextRecognizer | Vision | Windows ML | Tesseract/OpenCV |
| Live text overlay | None direct | VisionKit ImageAnalysisInteraction | None | None |
| Deskew/enhancement | OpenGL ES/Vulkan compute | CoreImage | Direct3D 12 | Mesa/OpenGL |
| Document scanner | CameraX + image processing | VNDocumentCameraViewController | Windows Camera | V4L2 |
| Ink markup | None native (custom canvas) | PencilKit | None native | None |
| Biometrics | BiometricPrompt (AndroidX) | LocalAuthentication | Windows Hello | pam_fingerprint |
| Document indexing | AppSearch (API 31+) | CoreSpotlight | Windows Search | GNOME Tracker |
| Widgets | AppWidgetProvider/Manager | WidgetKit | Live Tiles | Conky/Wakfu |
| File picker | `Intent.ACTION_OPEN_DOCUMENT`, DocumentsController | UIT/DocumentsController | IFileOpenDialog | xdg-open |
| Security | Android Keystore | Security/CryptoKit | Windows.Security.Cryptography | OpenSSL/GPG |
| TTS | TextToSpeech | AVSpeechSynthesizer | SAPI | espeak-ng |
| ML | ML Kit GenAI / TensorFlow Lite | Foundation Models | ONNX Runtime | Candle/Burn |

### 3.3 Windows SOTA

| Capability | Windows SOTA API | Apple equivalent | Android equivalent | Linux equivalent |
|---|---|---|---|---|
| PDF rendering | `PdfDocument` (UWP/WinUI3) | PDFKit | PDFium | Poppler/MuPDF |
| OCR | Windows ML / Azure Cognitive | Vision | ML Kit | Tesseract/OpenCV |
| Live text overlay | None direct | VisionKit | None | None |
| Deskew/enhancement | Direct3D 12 | CoreImage | Vulkan/OpenGL ES | Mesa/OpenGL |
| Document scanner | Windows Camera API | VNDocumentCameraViewController | CameraX | V4L2 |
| Ink markup | None native | PencilKit | None | None |
| Biometrics | Windows Hello | LocalAuthentication | BiometricPrompt | pam_fingerprint |
| Document indexing | Windows Search API | CoreSpotlight | AppSearch | GNOME Tracker |
| Widgets | Live Tiles (UWP) | WidgetKit | AppWidgetProvider | Conky/Wakfu |
| File picker | `IFileOpenDialog`, WinRT | UIT | DocumentsController | xdg-open |
| Security | Windows.Security.Cryptography | Security/CryptoKit | Android Keystore | OpenSSL/GPG |
| TTS | SAPI / System.Speech | AVSpeechSynthesizer | TextToSpeech | espeak-ng |
| ML | ONNX Runtime / DirectML / Phi | Foundation Models | ML Kit | Candle/Burn |

### 3.4 Linux SOTA

| Capability | Linux SOTA API | Apple equivalent | Android equivalent | Windows equivalent |
|---|---|---|---|---|
| PDF rendering | Poppler / MuPDF | PDFKit | PDFium | `PdfDocument` |
| OCR | Tesseract / OpenCV | Vision | ML Kit | Windows ML |
| Live text overlay | None direct | VisionKit | None | None |
| Deskew/enhancement | Mesa OpenGL / Vulkan | CoreImage | Vulkan/OpenGL ES | Direct3D 12 |
| Document scanner | V4L2 | VNDocumentCameraViewController | CameraX | Windows Camera |
| Ink markup | None native | PencilKit | None | None |
| Biometrics | pam_fingerprint / libfprint | LocalAuthentication | BiometricPrompt | Windows Hello |
| Document indexing | GNOME Tracker | CoreSpotlight | AppSearch | Windows Search |
| Widgets | Conky / Wakfu | WidgetKit | AppWidgetProvider | Live Tiles |
| File picker | xdg-open / GtkFileChooser | UIT | DocumentsController | IFileOpenDialog |
| Security | OpenSSH / GPG | Security/CryptoKit | Android Keystore | Windows.Security.Cryptography |
| TTS | espeak-ng / Festival | AVSpeechSynthesizer | TextToSpeech | SAPI |
| ML | Candle / Burn / HuggingFace | Foundation Models | ML Kit | ONNX Runtime |

---

## 4. Frontier features (feature-gated preview lanes)

Frontier = governed preview features, disabled by default, behind explicit feature gates.

### 4.1 `frontier_intelligence_preview` (local ML/RAG/LLM)

| Feature | Gate ID | Default | Platforms | Preview contract |
|---|---|---|---|---|
| Local NER redaction assist | `frontier_intelligence_preview.local_suggestions` | disabled | All | `frontier-intelligence-governance.preview.json` |
| Local embeddings (semantic search) | `frontier_intelligence_preview.grounded_qa` | disabled | All | same |
| Grounded Q&A | `frontier_intelligence_preview.grounded_qa` | disabled | All | same |
| Workflow suggestion | not yet flagged | disabled | All | future flag |
| Conversion repair | not yet flagged | disabled | All | future flag |

**Rollback:** disable gate, purge model cache + vector indexes, fall back to deterministic extraction/search/workflows.

**Promotion evidence required:** privacy review, security review, synthetic/public eval report, resource budget report, explicit opt-in UI+CLI, ADR approval, rollback plan.

### 4.2 `rendering_performance_promotion` (GPU/frontier rendering)

| Feature | Gate ID | Default | Platforms | Preview contract |
|---|---|---|---|---|
| GPU compositor | `rendering_performance_promotion` | disabled | macOS (Metal), Windows (DX12), Linux/Android (Vulkan) | `rendering-performance-promotion.preview.json` |
| wgpu/vello/skia render path | same | disabled | All | same |
| Power/thermal render loop | same | disabled | All | same |

**Promotion evidence required:** CPU render smoke, visual regression smoke, differential oracle smoke, performance budget manifest, platform startup/memory/power summary, GPU frontier smoke (if GPU claimed).

**Rollback:** disable GPU/frontier renderers, retain CPU/PDFium-safe rendering.

### 4.3 Frontier CI (nightly/experiments)

| Experiment | Gate | Default | Platforms |
|---|---|---|---|
| Rust nightly | frontier CI | continue-on-error | All |
| Miri | frontier CI | advisory | All |
| Sanitizers | frontier CI | advisory | All |
| Fuzz | frontier CI | advisory | All |
| PGO/BOLT | frontier CI | advisory | macOS/Linux/Windows |
| GPU frontier smoke | frontier CI | advisory | Metal/Vulkan/DX12 |

---

## 5. Beyond frontier (speculative, not yet governed)

These are intentionally unflagged — no ADR, no feature flag, no rollback plan. Listed for awareness only; must not enter core or stable branches without full frontier governance.

| Speculative area | Description | Platforms of interest | Governance required |
|---|---|---|---|
| Federated document search | Cross-device local index sync without cloud | macOS, iOS, Android, Linux, Windows | Opt-in collaboration gate |
| Real-time collaboration | Multi-user PDF annotation sessions | macOS, iOS, Windows | `opt_in_collaboration_sync` |
| WebAssembly in-browser reader | Tauri → browser WASM build | All (browser) | `ecosystem_integrations_marketplace` |
| Quantum-resistant signing | Post-quantum key exchange for doc signatures | All | Security review ADR |
| Neural rendering / upscaling | ML-based PDF page upscaling | macOS (MetalFX), Windows (DX12) | `rendering_performance_promotion` |
| AR/VR document viewing | VisionOS-adjacent spatial PDF viewing | visionOS (via SpatialPreview probe) | Feature gate ADR |
| Federated ML training | Distributed local model training | All | Privacy/security ADR |
| Agentic workflow automation | LLM-driven document processing agents | All | `frontier_intelligence_preview` + policy |

---

## 6. Preview features (preview-stability contracts & channels)

Preview = `preview` stability level per `docs/api-compatibility-governance.md`; breaking changes require explicit migration notes.

| Preview surface | Stability | Platform | Contract file | Current status |
|---|---|---|---|---|
| UniFFI facade (`fe_reader_uniffi`) | `preview`, read-only/plan-only | macOS, iOS | `contracts/snapshots/frontier/wave6.frontier-policy.preview.json` | No apply path; mutation approval not yet wired |
| C ABI fallback (`fe_reader_c_abi`) | `preview`, `extern "C"` | All (P/Invoke) | `contracts/snapshots/c-abi/fe_reader_c_abi.facade.json` | Version probe only; no operation calls |
| .NET/NuGet wrapper (`FeReader.Native`) | `preview`, P/Invoke | Windows/.NET | `docs/developer-ecosystem-sdk.md` | Managed metadata only, no native runtime assets |
| Mobile smoke bindings (Android/iOS) | `preview`, read-only/plan-only | Android, iOS | API compat governance | Adapter-only; no mutation-capable mobile API |
| Forms contract (`fill_form_field`, `flatten_form_fields`) | `preview`, plan-only | All | API compat governance | Wave 3; no stable apply path |
| `paper_markup` payload field | `preview` (additive intent, source-breaking literals) | macOS | Track CE | Migration note required in next minor release |
| Marketing release channel | `technical preview` | All | `docs/marketing-readiness.md` | Release line is technical preview until marketing gate passes |
| Desktop release artifacts | `v0.1.0-preview.1` | macOS, Windows, Linux | `docs/desktop-distribution-publication.md` | Prerelease placeholders only |
| Ecosystem/marketplace metadata | `preview` | All | `contracts/snapshots/ecosystem/ecosystem-integrations-marketplace.preview.json` | Metadata fixtures only |
| Collaboration/sync | `preview` | All | `contracts/snapshots/collaboration/opt-in-collaboration-sync.preview.json` | Deferred until opt-in gate passes |
| Metadata provenance | `provenance_preview` | All | `docs/metadata-standards-preflight.md` | C2PA/Content Credentials preview |

---

## 7. Cross-platform frontier summary

| Category | Apple SOTA | Android SOTA | Linux SOTA | Windows SOTA | Frontier gate | Preview? |
|---|---|---|---|---|---|---|
| PDF rendering | PDFKit | PDFium/WebView | Poppler/MuPDF | `PdfDocument` | GPU render | Yes (rendering promotion) |
| OCR | Vision | ML Kit | Tesseract | Windows ML | Local ML | Yes (intelligence preview) |
| Image deskew/enhance | CoreImage | OpenGL/Vulkan | Mesa/OpenGL | Direct3D 12 | GPU render | Yes |
| Ink markup | PencilKit | None | None | None | — | No |
| Biometrics | LocalAuth | BiometricPrompt | libfprint | Windows Hello | — | No |
| Doc indexing | CoreSpotlight | AppSearch | GNOME Tracker | Windows Search | — | No |
| Widgets | WidgetKit | AppWidgetManager | Conky | Live Tiles | — | No |
| Local ML | Foundation Models | ML Kit GenAI | Candle/Burn | ONNX/DirectML | `frontier_intelligence_preview` | Yes |
| GPU compute | MetalFX | Vulkan | Mesa/Vulkan | DX12 | `rendering_performance_promotion` | Yes |
| File types | UIT | DocumentsController | xdg-open | IFileOpenDialog | — | No |
| Speech | AVSpeechSynthesizer | TextToSpeech | espeak-ng | SAPI | — | No |

---

## 8. Recommendations for Track CG

1. **Keep bleeding-edge lanes disabled by default** — no `wgpu`/`vello`/`skia-safe`/`extism` imports into `fe_reader_core`; gate behind `rendering_performance_promotion` / `frontier_plugin`.
2. **Validate preview contracts before claiming parity** — `apple-platform-parity.json` should not claim `direct_1_to_1` for frameworks that are `probe-only` (Metal, MetalFX, PaperKit, LinkSecurity, SpatialPreview, Speech on iOS/macOS).
3. **Add Apple-specific preview checks** — `#available(iOS 18.0, macOS 15.0, *)` guards around `FoundationModels`; `#available(iOS 17.0, *)` around `AppIntents`/`AppShortcuts`.
4. **Record rollback plans** for every frontier flag promoted on Apple platforms (disable → deterministic fallback, purge local models/indexes).
5. **Mark preview-release channel** (`v0.1.0-preview.1`) separately from stable in CI packaging smoke tests; do not ship mobile store packages until `mobile_public_launch` gate passes.
6. **Do not enable ML/RAG defaults** on any platform — `frontier_intelligence_preview` stays `disabled` until privacy + security + evaluation evidence exists.

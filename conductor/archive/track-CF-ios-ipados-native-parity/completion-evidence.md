# Completion Evidence: Track CF — iOS & iPadOS Native App & Shared Apple Platform Parity

## Closure scope

Track CF closes as a **planning and typechecked-scaffold track**. It does **not** close with a claim of
verified macOS ↔ iOS/iPadOS parity. The 2026-11-30 post-implementation audit recorded in
`plan.md`/`spec.md` remains authoritative:

- neither host imports `FeReaderShared` as a production dependency;
- the iOS `PlanOnlyUniFfiMobileBridge` is a local stub, not generated UniFFI;
- there is no iOS/iPadOS app target or simulator UI build;
- most "1:1 shared" framework rows are absent on iOS;
- the macOS C ABI and UniFFI operation paths were not exercised by contract tests.

Verified parity, Xcode app packaging, generated UniFFI bindings, simulator UI tests and store
submission are owned by
[Track CG](../track-CG-apple-platform-abi-parity-remediation/spec.md) and its
[gap analysis](../track-CG-apple-platform-abi-parity-remediation/gap-analysis.md).

## Delivered in CF

- `contracts/apple-platform-parity.json` (now marked `target_architecture_with_known_gaps`).
- `.iOS(.v17)` in `native/macos/Package.swift` with macOS-only bookmark guards.
- Shared `DocumentConversionKind`, `MarkdownHtmlRenderer`, `LinkSafetyInspector`,
  `LocalReviewPacket` and `SwiftDataRecentsStore` utilities with 10 passing `swift test` cases.
- `scripts/build_ios_xcframework.sh` and `PlanOnlyUniFfiMobileBridge` plan-only semantics.
- iOS shell scaffolding: PDFKit document picking, Markdown/HTML preview, scanned-image PDF creation,
  Vision OCR/barcodes, VisionKit document camera, QuickLook, BackgroundTasks request,
  CryptoTokenKit discovery, LocalAuthentication, Bonjour advertising, PencilKit canvas and
  multi-window drag-and-drop.
- iOS simulator `swiftc -typecheck -warnings-as-errors` checks in
  `.github/workflows/09-platform-tests.yml`.

## Deferred external gates

- Xcode-generated iOS/iPadOS app target and extension packaging.
- Generated UniFFI Swift bindings and a linked device/simulator XCFramework.
- Simulator/device launch smoke test and XCUITest target.
- App Store and TestFlight submission.

## Review and validation evidence

- `swift test --package-path native/macos` — 10/10 passing.
- `xcrun --sdk iphonesimulator swiftc -typecheck -warnings-as-errors -target arm64-apple-ios17.0-simulator native/macos/Sources/FeReaderShared/*.swift` — passed.
- `python3 scripts/mobile_smoke_bindings_check.py` and `python3 scripts/mobile_public_launch_check.py` — passed.
- `python3 scripts/platform_parity_matrix_check.py` — passed.
- `python3 scripts/conductor_lifecycle_check.py` — passed.

Closure is a handoff to Track CG; no cross-platform parity claim is made by this evidence.

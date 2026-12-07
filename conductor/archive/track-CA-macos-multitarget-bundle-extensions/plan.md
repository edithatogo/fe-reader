# Plan: Track CA — macOS Multi-Target Bundle & Extensions

## Phase CA1: Multi-Target SwiftPM Package & Shared Module
- [x] Add `native/macos/Package.swift` defining `FeReaderShared`, `FeReaderXPCWorker`, `FeReaderThumbnailExtension`, and `FeReaderWidgetExtension` targets.
- [x] Extract `FeReaderShared` (`FeReaderInspectorXPCProtocol`, `LocalRecentsStore`, `SharedRecentRecord`).

## Phase CA2: Out-of-Process XPC Inspection Worker & Extensions
- [x] Implement `FeReaderXPCWorker` (`NSXPCListener`) for isolated read-only PDF inspection/security scanning.
- [x] Implement `FeReaderThumbnailExtension` (`QLThumbnailProvider` via `QuickLookThumbnailing` + `PDFKit`) and `FeReaderWidgetExtension` (`WidgetKit` recent-documents widget).
- [x] Update `script/build_and_run.sh` to build and bundle `FeReaderXPCWorker` and verify `swift build` passes for all targets.

## Phase CA3: Xcode 27.2 SwiftData Persistence & Bundle Signing
- [x] Enable `SwiftData` (`@Model SavedRecentRecord` and local-only `SwiftDataRecentsStore` with `cloudKitDatabase: .none`) and `FeReaderSharedTests` verified via `swift test --package-path native/macos` and `xcodebuild -list` under Xcode 27.2.
- [ ] Deferred external gate: Apple Developer provisioning profiles and notarized `.appex` distribution signing require Apple Developer credentials.

# Plan: Track CA — macOS Multi-Target Bundle & Extensions

## Phase CA1: Multi-Target SwiftPM Package & Shared Module
- [x] Add `native/macos/Package.swift` defining `FeReaderShared`, `FeReaderXPCWorker`, `FeReaderThumbnailExtension`, and `FeReaderWidgetExtension` targets.
- [x] Extract `FeReaderShared` (`FeReaderInspectorXPCProtocol`, `LocalRecentsStore`, `SharedRecentRecord`).

## Phase CA2: Out-of-Process XPC Inspection Worker & Extensions
- [x] Implement `FeReaderXPCWorker` (`NSXPCListener`) for isolated read-only PDF inspection/security scanning.
- [x] Implement `FeReaderThumbnailExtension` (`QLThumbnailProvider` via `QuickLookThumbnailing` + `PDFKit`) and `FeReaderWidgetExtension` (`WidgetKit` recent-documents widget).
- [x] Update `script/build_and_run.sh` to build and bundle `FeReaderXPCWorker` and verify `swift build --package-path native/macos --build-system native` passes for all targets.

## Phase CA3: External Xcode / `.appex` Signing Gate
- [ ] Deferred external gate: Full `.appex` bundle packaging, provisioning profiles, and `xcodebuild` archive require `Xcode.app` (host currently has Command Line Tools only) and Apple Developer signing.

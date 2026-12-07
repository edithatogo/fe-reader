# Spec: Track CA — macOS Multi-Target Bundle & Extensions

## Goal

Transition `native/macos/` from a single-file `swiftc` script target to a multi-target Swift Package (`Package.swift`) with an out-of-process XPC inspection worker, `QuickLookThumbnailing` provider, `WidgetKit` recent-documents widget, and persistent local recents store, while keeping `xcodebuild`/`.appex` signing explicitly gated on `Xcode.app`.

# Completion Evidence: track-BT-mobile-shell-parity

- Completion scope: Added `plan_mobile_workflow_action` UniFFI export in `crates/fe_reader_uniffi`, Android Kotlin wrapper `native/android/FeReaderMobileShell.kt`, iOS SwiftUI wrapper `native/ios/FeReaderMobileShell.swift`, `scripts/mobile_shell_smoke.py`, and updated `docs/platform-parity-matrix.json` mobile evidence.
- Review evidence: Verified with `cargo test -p fe_reader_uniffi`, `scripts/mobile_smoke_bindings_check.py`, `scripts/mobile_shell_smoke.py`, and `scripts/platform_parity_matrix_check.py`.
- Deferred external gates: Android emulator runtime, iOS Simulator Xcode project build, and Play Store / App Store submission remain external gates (`plan-only` / `external-gate` in `docs/platform-parity-matrix.json`; unchecked plan items are not active implementation tasks).

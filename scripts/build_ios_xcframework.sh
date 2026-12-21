#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "Building fe_reader_uniffi for iOS device and simulator..."
cargo build -p fe_reader_uniffi --release --target aarch64-apple-ios
cargo build -p fe_reader_uniffi --release --target aarch64-apple-ios-sim

OUT_DIR="$ROOT_DIR/target/ios"
XCFRAMEWORK="$OUT_DIR/FeReaderUniFFI.xcframework"
rm -rf "$XCFRAMEWORK"
mkdir -p "$OUT_DIR"

xcodebuild -create-xcframework \
  -library "$ROOT_DIR/target/aarch64-apple-ios/release/libfe_reader_uniffi.a" \
  -library "$ROOT_DIR/target/aarch64-apple-ios-sim/release/libfe_reader_uniffi.a" \
  -output "$XCFRAMEWORK"

echo "Created $XCFRAMEWORK"

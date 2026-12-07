#!/usr/bin/env bash
# Assemble, sign and notarize the macOS Fe Reader app bundle.
#
# The script always produces an unsigned development shell when the toolchain is available, then
# records whether the public release gate could complete. Strict release automation can set
# FE_REQUIRE_SIGNING=1 to fail when Developer ID credentials are missing.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${FE_VERSION:-$(git describe --tags --always --dirty 2>/dev/null || echo 0.0.0-dev)}"
BUNDLE="${FE_APP_BUNDLE:-$ROOT/target/macos-bundle/FeReader.app}"
EVIDENCE_DIR="$ROOT/target/release-evidence"
EVIDENCE="$EVIDENCE_DIR/macos-packaging-ce4.json"
ENTITLEMENTS="$ROOT/packaging/macos/entitlements/app-sandbox.plist"
DMG="${FE_DMG_PATH:-$ROOT/target/macos-bundle/FeReader-$VERSION.dmg}"
REQUIRE_SIGNING="${FE_REQUIRE_SIGNING:-0}"
SIGN_IDENTITY="${FE_MACOS_SIGN_IDENTITY:-}"
NOTARY_PROFILE="${FE_MACOS_NOTARY_PROFILE:-}"

mkdir -p "$EVIDENCE_DIR"

if [[ -z "$SIGN_IDENTITY" ]]; then
  SIGN_IDENTITY="$(security find-identity -v -p codesigning 2>/dev/null | awk -F'"' '/Developer ID Application/ {print $2; exit}')"
fi
IDENTITY_COUNT="$(security find-identity -v -p codesigning 2>/dev/null | awk '/valid identities found/ {print $1}' | tail -1)"
IDENTITY_COUNT="${IDENTITY_COUNT:-0}"

assemble_shell() {
  mkdir -p "$BUNDLE/Contents/MacOS" "$BUNDLE/Contents/Resources" "$BUNDLE/Contents/XPCServices"
  cargo build --release -p fe_reader_cli -p fe_reader_c_abi
  swift build --package-path native/macos -c release --product FeReaderXPCWorker

  local target
  target="$(uname -m)-apple-macosx14.0"
  xcrun swiftc -O -warnings-as-errors -parse-as-library -module-name FeReader -target "$target" \
    -framework AppKit -framework CryptoKit -framework Foundation -framework PDFKit \
    -framework Security -framework WebKit \
    native/macos/Sources/FeReaderShared/*.swift native/macos/FeReaderNativeApp.swift \
    -o "$BUNDLE/Contents/MacOS/FeReader"

  cp target/release/fe-reader "$BUNDLE/Contents/Resources/fe-reader"
  cp target/release/libfe_reader_c_abi.dylib "$BUNDLE/Contents/Resources/libfe_reader_c_abi.dylib"

  local xpc_bin
  xpc_bin="$(swift build --package-path native/macos -c release --show-bin-path)/FeReaderXPCWorker"
  local xpc="$BUNDLE/Contents/XPCServices/FeReaderXPCWorker.xpc"
  mkdir -p "$xpc/Contents/MacOS"
  cp "$xpc_bin" "$xpc/Contents/MacOS/FeReaderXPCWorker"
  cat > "$xpc/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.edithatogo.fe-reader.xpc-inspector</string>
  <key>CFBundleExecutable</key><string>FeReaderXPCWorker</string>
  <key>CFBundlePackageType</key><string>XPC!</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
</dict>
</plist>
PLIST
  cp "$ENTITLEMENTS" "$xpc/Contents/FeReaderXPCWorker.entitlements"

  cat > "$BUNDLE/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>FeReader</string>
  <key>CFBundleIdentifier</key><string>com.edithatogo.fe-reader</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>Fe Reader</string>
  <key>CFBundleDisplayName</key><string>Fe Reader</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSHumanReadableCopyright</key><string>Fe Reader</string>
</dict>
</plist>
PLIST
}

sign_nested() {
  codesign --force --options runtime --timestamp \
    --entitlements "$ENTITLEMENTS" \
    --sign "$SIGN_IDENTITY" "$BUNDLE/Contents/Resources/fe-reader"
  codesign --force --options runtime --timestamp \
    --sign "$SIGN_IDENTITY" "$BUNDLE/Contents/Resources/libfe_reader_c_abi.dylib"
  codesign --force --options runtime --timestamp \
    --entitlements "$BUNDLE/Contents/XPCServices/FeReaderXPCWorker.xpc/Contents/FeReaderXPCWorker.entitlements" \
    --sign "$SIGN_IDENTITY" "$BUNDLE/Contents/XPCServices/FeReaderXPCWorker.xpc"
  codesign --force --options runtime --timestamp \
    --entitlements "$ENTITLEMENTS" \
    --sign "$SIGN_IDENTITY" "$BUNDLE"
}

assemble_shell

STATUS="blocked"
DETAIL="Developer ID signing identity and/or notary profile are unavailable on this host"
SIGNED=false
NOTARIZED=false

if [[ -n "$SIGN_IDENTITY" && -n "$NOTARY_PROFILE" ]]; then
  sign_nested
  codesign --verify --deep --strict --verbose=2 "$BUNDLE"

  rm -f "$BUNDLE.zip"
  ditto -c -k --keepParent "$BUNDLE" "$BUNDLE.zip"
  xcrun notarytool submit "$BUNDLE.zip" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$BUNDLE"

  rm -f "$DMG"
  hdiutil create -volname "Fe Reader" -srcfolder "$BUNDLE" -ov -format UDZO "$DMG"
  codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$DMG"
  xcrun notarytool submit "$DMG" --keychain-profile "$NOTARY_PROFILE" --wait
  xcrun stapler staple "$DMG"
  spctl --assess --type execute --verbose=2 "$BUNDLE"
  spctl --assess --type install --verbose=2 "$DMG"

  STATUS="pass"
  DETAIL="Hardened-runtime Developer ID signature, notarization and stapling completed"
  SIGNED=true
  NOTARIZED=true
fi

python3 - "$EVIDENCE" "$STATUS" "$DETAIL" "$BUNDLE" "$DMG" "$SIGN_IDENTITY" "$IDENTITY_COUNT" "$SIGNED" "$NOTARIZED" <<'PY'
import hashlib
import json
import pathlib
import sys

evidence_path, status, detail, bundle, dmg, identity, identity_count, signed, notarized = sys.argv[1:]
bundle_path = pathlib.Path(bundle)
dmg_path = pathlib.Path(dmg)

def digest(path: pathlib.Path) -> str | None:
    if not path.is_file():
        return None
    return hashlib.sha256(path.read_bytes()).hexdigest()

payload = {
    "check": "macos_packaging_ce4",
    "status": status,
    "detail": detail,
    "version": pathlib.Path(bundle_path, "Contents/Info.plist").exists(),
    "bundle_path": str(bundle_path),
    "dmg_path": str(dmg_path) if dmg_path.exists() else None,
    "dmg_sha256": digest(dmg_path),
    "signing_identity": identity or None,
    "codesigning_identities_found": int(identity_count),
    "signed": signed == "true",
    "notarized": notarized == "true",
    "bundled": {
        "cli": pathlib.Path(bundle_path, "Contents/Resources/fe-reader").is_file(),
        "c_abi_dylib": pathlib.Path(bundle_path, "Contents/Resources/libfe_reader_c_abi.dylib").is_file(),
        "xpc_worker": pathlib.Path(bundle_path, "Contents/XPCServices/FeReaderXPCWorker.xpc").is_dir(),
        "thumbnail_extension": any(pathlib.Path(bundle_path, "Contents").glob("PlugIns/*Thumbnail*.appex")),
        "widget_extension": any(pathlib.Path(bundle_path, "Contents").glob("PlugIns/*Widget*.appex")),
    },
    "external_gates": [
        "Developer ID Application certificate in the login keychain",
        "notarytool keychain profile for Apple notarization",
        "Xcode-generated Thumbnail and Widget .appex bundles",
    ],
}
pathlib.Path(evidence_path).write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
print(f"macOS packaging: {status} ({evidence_path})")
PY

if [[ "$STATUS" != "pass" && "$REQUIRE_SIGNING" == "1" ]]; then
  echo "macOS packaging gate blocked: $DETAIL" >&2
  exit 2
fi

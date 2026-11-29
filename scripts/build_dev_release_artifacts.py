#!/usr/bin/env python3
"""Build unsigned/dev release artifact bundles under target/release-artifacts/ with SHA-256 checksums."""
from __future__ import annotations

import hashlib
import json
import pathlib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT_DIR = ROOT / "target/release-artifacts"


def zip_paths(out_zip: pathlib.Path, sources: list[pathlib.Path]) -> None:
    with zipfile.ZipFile(out_zip, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for src in sources:
            if src.is_file():
                zf.write(src, arcname=src.relative_to(ROOT).as_posix())
            elif src.is_dir():
                for child in sorted(src.rglob("*")):
                    if child.is_file() and "node_modules" not in child.parts and "target" not in child.parts:
                        zf.write(child, arcname=child.relative_to(ROOT).as_posix())


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    h.update(path.read_bytes())
    return h.hexdigest()


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    targets = [
        ("web_local_pwa", "fe-reader-web-pwa-dev.zip", [ROOT / "apps/web-pwa"]),
        ("browser_extension", "fe-reader-browser-extension-dev.zip", [ROOT / "apps/browser-extension"]),
        ("desktop_tauri", "fe-reader-desktop-tauri-src-dev.zip", [ROOT / "apps/desktop-tauri"]),
        ("mobile_wrappers", "fe-reader-mobile-wrappers-dev.zip", [ROOT / "native/android", ROOT / "native/ios"]),
    ]

    artifacts = []
    checksum_lines = []
    for target_id, filename, paths in targets:
        out_zip = OUT_DIR / filename
        zip_paths(out_zip, paths)
        digest = sha256_file(out_zip)
        checksum_lines.append(f"{digest}  {filename}")
        artifacts.append(
            {
                "target": target_id,
                "filename": filename,
                "byte_len": out_zip.stat().st_size,
                "sha256_hex": digest,
                "signed": False,
                "notarized": False,
                "public_release": False,
            }
        )

    (OUT_DIR / "SHA256SUMS.txt").write_text("\n".join(checksum_lines) + "\n", encoding="utf-8")
    manifest = {
        "manifest_version": "0.1.0",
        "artifact_class": "development_unsigned",
        "registry_status_source": "packaging/registry-status.yaml",
        "artifacts": artifacts,
    }
    (OUT_DIR / "dev-artifact-manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8"
    )
    print(f"dev release artifacts: ok ({len(artifacts)} bundles)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

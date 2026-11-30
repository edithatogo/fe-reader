# Spec: Track CB — Signed Documents Inspection & macOS Verification

## Goal

Add read-only PDF digital signature inspection (`/Sig`, `/ByteRange`, `/Contents`) in `fe_reader_pdf_model` and `fe-reader signatures`, plus macOS-native PKCS#7/CMS cryptographic & trust verification via `Security.framework` (`CMSDecoder`) in `FeReaderNativeApp.swift`.

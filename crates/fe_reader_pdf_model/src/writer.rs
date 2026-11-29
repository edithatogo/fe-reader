//! Mode-strict metadata write pipeline (`Apply` + `Verify` stages).
//!
//! `IncrementalAppend` appends a classic xref/trailer revision after the untouched original
//! bytes so existing signatures and byte ranges stay verifiable. `FullRewrite` and
//! `SanitizingRewrite` rewrite the file as one clean revision.
//! Limitation: incremental append is refused for cross-reference-stream documents and for
//! `/Info` entries that are not simple strings, names, numbers, booleans or references.

use fe_reader_core::{DocumentFingerprint, VerificationStatus, WriteMode};
use lopdf::{Dictionary, Document, Object, xref::XrefType};
use std::fs;
use std::path::Path;

/// Errors from the metadata write pipeline.
#[derive(Debug, thiserror::Error)]
pub enum PdfWriteError {
    /// The input bytes do not match the fingerprint the plan was approved against.
    #[error("document fingerprint does not match the approved plan")]
    FingerprintMismatch,
    /// The requested write mode cannot apply a mutation or is unsupported for this file.
    #[error("unsupported write mode: {0}")]
    UnsupportedWriteMode(String),
    /// Request fields are invalid.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// PDF parsing or serialisation failed.
    #[error("pdf error: {0}")]
    Pdf(String),
    /// Post-apply verification failed.
    #[error("verification failed: {0}")]
    VerificationFailed(String),
    /// Filesystem failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// Approved metadata update request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataApplyRequest {
    /// Fingerprint the plan was approved against.
    pub expected_fingerprint: DocumentFingerprint,
    /// `/Info` key (PDF name without the slash), e.g. `Title`.
    pub key: String,
    /// New string value.
    pub value: String,
    /// Persistence strategy.
    pub write_mode: WriteMode,
}

/// Result of an applied and verified metadata update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataApplyResult {
    /// Resulting document bytes.
    pub output_bytes: Vec<u8>,
    /// Fingerprint of the input.
    pub fingerprint_before: DocumentFingerprint,
    /// Fingerprint of the output.
    pub fingerprint_after: DocumentFingerprint,
    /// Write mode used.
    pub write_mode: WriteMode,
    /// True when the output begins with the exact original bytes.
    pub preserved_original_prefix: bool,
    /// Verification outcome.
    pub verification_status: VerificationStatus,
}

fn pdf_err(err: impl std::fmt::Display) -> PdfWriteError {
    PdfWriteError::Pdf(err.to_string())
}

fn escape_string(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![b'('];
    for &b in bytes {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.push(b')');
    out
}

fn serialize_value(object: &Object) -> Result<Vec<u8>, PdfWriteError> {
    Ok(match object {
        Object::String(bytes, _) => escape_string(bytes),
        Object::Name(name) => [b"/".as_slice(), name].concat(),
        Object::Integer(n) => n.to_string().into_bytes(),
        Object::Boolean(b) => b.to_string().into_bytes(),
        Object::Reference((id, gen_)) => format!("{id} {gen_} R").into_bytes(),
        _ => {
            return Err(PdfWriteError::UnsupportedWriteMode(
                "incremental append supports only simple /Info entries".into(),
            ));
        }
    })
}

fn last_startxref(bytes: &[u8]) -> Result<u64, PdfWriteError> {
    let text = String::from_utf8_lossy(bytes);
    let idx = text
        .rfind("startxref")
        .ok_or_else(|| PdfWriteError::InvalidInput("missing startxref".into()))?;
    text[idx + "startxref".len()..]
        .split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| PdfWriteError::InvalidInput("unreadable startxref".into()))
}

fn info_dictionary(doc: &Document) -> Option<(lopdf::ObjectId, Dictionary)> {
    let id = doc.trailer.get(b"Info").ok()?.as_reference().ok()?;
    Some((id, doc.get_dictionary(id).ok()?.clone()))
}

fn verify_value(bytes: &[u8], key: &str, value: &str) -> Result<(), PdfWriteError> {
    let doc = Document::load_mem(bytes).map_err(pdf_err)?;
    let (_, info) = info_dictionary(&doc)
        .ok_or_else(|| PdfWriteError::VerificationFailed("missing /Info".into()))?;
    let stored = info
        .get(key.as_bytes())
        .ok()
        .and_then(|o| o.as_str().ok())
        .ok_or_else(|| PdfWriteError::VerificationFailed("key not readable".into()))?;
    if stored == value.as_bytes() {
        Ok(())
    } else {
        Err(PdfWriteError::VerificationFailed("value mismatch".into()))
    }
}

fn append_incremental(input: &[u8], key: &str, value: &str) -> Result<Vec<u8>, PdfWriteError> {
    let doc = Document::load_mem(input).map_err(pdf_err)?;
    if matches!(
        doc.reference_table.cross_reference_type,
        XrefType::CrossReferenceStream
    ) {
        return Err(PdfWriteError::UnsupportedWriteMode(
            "incremental append is not supported for xref-stream documents".into(),
        ));
    }
    let root = doc
        .trailer
        .get(b"Root")
        .map_err(pdf_err)?
        .as_reference()
        .map_err(pdf_err)?;
    let (info_id, mut info) =
        info_dictionary(&doc).unwrap_or(((doc.max_id + 1, 0), Dictionary::new()));
    info.set(
        key.as_bytes().to_vec(),
        Object::string_literal(value.as_bytes().to_vec()),
    );
    let size = doc.max_id.max(info_id.0) + 1;
    let prev = last_startxref(input)?;

    let mut out = input.to_vec();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    let info_offset = out.len();
    out.extend(format!("{} {} obj\n<<", info_id.0, info_id.1).into_bytes());
    for (name, object) in info.iter() {
        out.extend(b" /");
        out.extend(name);
        out.push(b' ');
        out.extend(serialize_value(object)?);
    }
    out.extend(b" >>\nendobj\n");
    let xref_offset = out.len();
    out.extend(
        format!(
            "xref\n{} 1\n{:010} {:05} n \ntrailer\n<< /Size {} /Root {} {} R /Info {} {} R /Prev {} >>\nstartxref\n{}\n%%EOF\n",
            info_id.0, info_offset, info_id.1, size, root.0, root.1, info_id.0, info_id.1, prev,
            xref_offset
        )
        .into_bytes(),
    );
    Ok(out)
}

fn rewrite(input: &[u8], key: &str, value: &str) -> Result<Vec<u8>, PdfWriteError> {
    let mut doc = Document::load_mem(input).map_err(pdf_err)?;
    let info_id = match info_dictionary(&doc) {
        Some((id, _)) => id,
        None => {
            let id = doc.add_object(Dictionary::new());
            doc.trailer.set("Info", Object::Reference(id));
            id
        }
    };
    doc.get_dictionary_mut(info_id).map_err(pdf_err)?.set(
        key.as_bytes().to_vec(),
        Object::string_literal(value.as_bytes().to_vec()),
    );
    doc.prune_objects();
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(pdf_err)?;
    Ok(out)
}

/// Applies an approved metadata update to in-memory PDF bytes and verifies the result.
///
/// # Errors
///
/// Returns an error on fingerprint mismatch, invalid request, unsupported write mode,
/// PDF failure, or failed post-apply verification.
pub fn apply_metadata_update_bytes(
    input: &[u8],
    request: &MetadataApplyRequest,
) -> Result<MetadataApplyResult, PdfWriteError> {
    let fingerprint_before = DocumentFingerprint::from_bytes(input);
    if fingerprint_before != request.expected_fingerprint {
        return Err(PdfWriteError::FingerprintMismatch);
    }
    if request.key.is_empty()
        || !request
            .key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(PdfWriteError::InvalidInput(
            "key must be a simple PDF name".into(),
        ));
    }
    let output_bytes = match request.write_mode {
        WriteMode::NoWrite => {
            return Err(PdfWriteError::UnsupportedWriteMode(
                "NoWrite cannot apply a mutation".into(),
            ));
        }
        WriteMode::IncrementalAppend => append_incremental(input, &request.key, &request.value)?,
        WriteMode::FullRewrite | WriteMode::SanitizingRewrite => {
            rewrite(input, &request.key, &request.value)?
        }
    };
    verify_value(&output_bytes, &request.key, &request.value)?;
    let preserved_original_prefix = output_bytes.starts_with(input);
    if request.write_mode == WriteMode::IncrementalAppend && !preserved_original_prefix {
        return Err(PdfWriteError::VerificationFailed(
            "incremental append altered original bytes".into(),
        ));
    }
    Ok(MetadataApplyResult {
        fingerprint_after: DocumentFingerprint::from_bytes(&output_bytes),
        output_bytes,
        fingerprint_before,
        write_mode: request.write_mode,
        preserved_original_prefix,
        verification_status: VerificationStatus::Passed,
    })
}

/// Applies an approved metadata update from `input_path` to `output_path` atomically
/// (temp file in the output directory, then rename).
///
/// # Errors
///
/// Returns an error from [`apply_metadata_update_bytes`] or the filesystem.
pub fn apply_metadata_update_path(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    request: &MetadataApplyRequest,
) -> Result<MetadataApplyResult, PdfWriteError> {
    let result = apply_metadata_update_bytes(&fs::read(input_path)?, request)?;
    let output_path = output_path.as_ref();
    let mut tmp = output_path.as_os_str().to_os_string();
    tmp.push(format!(".{}.fe-tmp", std::process::id()));
    let tmp_path = Path::new(&tmp);
    fs::write(tmp_path, &result.output_bytes)?;
    if let Err(err) = fs::rename(tmp_path, output_path) {
        let _ = fs::remove_file(tmp_path);
        return Err(err.into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/corpus/basic/text-search-fixture.pdf"
        ))
        .unwrap()
    }

    fn request(input: &[u8], mode: WriteMode) -> MetadataApplyRequest {
        MetadataApplyRequest {
            expected_fingerprint: DocumentFingerprint::from_bytes(input),
            key: "Title".into(),
            value: "Approved (title)".into(),
            write_mode: mode,
        }
    }

    #[test]
    fn rejects_fingerprint_mismatch_and_no_write() {
        let input = fixture();
        let mut bad = request(&input, WriteMode::IncrementalAppend);
        bad.expected_fingerprint = DocumentFingerprint::from_bytes(b"other");
        assert!(matches!(
            apply_metadata_update_bytes(&input, &bad),
            Err(PdfWriteError::FingerprintMismatch)
        ));
        assert!(matches!(
            apply_metadata_update_bytes(&input, &request(&input, WriteMode::NoWrite)),
            Err(PdfWriteError::UnsupportedWriteMode(_))
        ));
    }

    #[test]
    fn incremental_append_preserves_original_bytes() {
        let input = fixture();
        let result =
            apply_metadata_update_bytes(&input, &request(&input, WriteMode::IncrementalAppend))
                .unwrap();
        assert!(result.preserved_original_prefix);
        assert!(result.output_bytes.starts_with(&input));
        assert_eq!(result.verification_status, VerificationStatus::Passed);
        assert_ne!(result.fingerprint_before, result.fingerprint_after);
        let timeline = crate::inspect_timeline_bytes(&result.output_bytes).unwrap();
        assert!(timeline.revisions.iter().any(|r| r.incremental_update));
    }

    #[test]
    fn sanitizing_rewrite_produces_single_clean_revision() {
        let input = fixture();
        let result =
            apply_metadata_update_bytes(&input, &request(&input, WriteMode::SanitizingRewrite))
                .unwrap();
        assert!(!result.preserved_original_prefix);
        assert!(!String::from_utf8_lossy(&result.output_bytes).contains("/Prev"));
        verify_value(&result.output_bytes, "Title", "Approved (title)").unwrap();
    }
}

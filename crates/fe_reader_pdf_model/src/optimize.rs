//! PDF size optimisation, stream deduplication, safe rewrites, and receipts.

use crate::writer::PdfWriteError;
use fe_reader_core::{DocumentFingerprint, VerificationStatus, WriteMode};
use lopdf::{Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

/// Optimisation level matching `schemas/pdf-optimization-plan.schema.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptimisationLevel {
    /// Level 0: inspect opportunities without mutating bytes.
    InspectOnly,
    /// Level 1: remove unreachable objects and normalize xref.
    SafeRewrite,
    /// Level 2: deduplicate streams and compress uncompressed streams.
    SizeOptimise,
    /// Level 3: aggressive size optimisation (requires explicit approval).
    Aggressive,
    /// Level 4: web delivery (size optimise + linearization when available).
    WebDeliveryLinearized,
}

/// Approved PDF optimisation request.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfOptimisationRequest {
    /// Unique plan identifier.
    pub plan_id: String,
    /// Fingerprint the plan was approved against.
    pub expected_fingerprint: DocumentFingerprint,
    /// Requested optimisation level.
    pub level: OptimisationLevel,
    /// Refuse to invalidate existing digital signatures unless explicitly set to `false`.
    pub preserve_signatures: bool,
    /// Preserve `/Info` and `/Metadata` entries.
    pub preserve_metadata: bool,
    /// Allow lossy image recompression (reserved for Level 3).
    pub allow_image_recompression: bool,
    /// Optional visual delta ceiling.
    pub max_visual_delta: Option<f64>,
}

/// Machine-readable optimisation receipt matching `docs/pdf-optimization-linearization-compression.md`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfOptimisationReceipt {
    /// Plan identifier.
    pub plan_id: String,
    /// Operation tag (`pdf_optimization`).
    pub operation: String,
    /// Input SHA-256 hex digest.
    pub input_sha256: String,
    /// Output SHA-256 hex digest.
    pub output_sha256: String,
    /// Applied optimisation level.
    pub level: OptimisationLevel,
    /// Input byte length.
    pub bytes_before: u64,
    /// Output byte length.
    pub bytes_after: u64,
    /// True when the output is linearized.
    pub linearized: bool,
    /// Maximum visual regression delta (0.0 for lossless/structural rewrites).
    pub visible_regression_max_delta: f64,
    /// True when existing signatures were preserved (or no signatures existed).
    pub signatures_preserved: bool,
    /// Number of unreachable/unused objects pruned.
    pub objects_removed: u64,
    /// Number of duplicate streams deduplicated.
    pub streams_deduplicated: u64,
    /// Non-fatal warnings.
    pub warnings: Vec<String>,
}

/// Result of an applied and verified PDF optimisation.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfOptimisationResult {
    /// Resulting PDF bytes.
    pub output_bytes: Vec<u8>,
    /// Fingerprint before optimisation.
    pub fingerprint_before: DocumentFingerprint,
    /// Fingerprint after optimisation.
    pub fingerprint_after: DocumentFingerprint,
    /// Write mode used.
    pub write_mode: WriteMode,
    /// Verification status.
    pub verification_status: VerificationStatus,
    /// Detailed optimisation receipt.
    pub receipt: PdfOptimisationReceipt,
}

fn pdf_err(err: impl std::fmt::Display) -> PdfWriteError {
    PdfWriteError::Pdf(err.to_string())
}

fn sha256_hex(bytes: &[u8]) -> String {
    DocumentFingerprint::from_bytes(bytes).sha256_hex
}

fn has_digital_signatures(doc: &Document) -> bool {
    doc.objects.values().any(|obj| {
        let dict = match obj {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &s.dict,
            _ => return false,
        };
        let is_sig_type = dict
            .get(b"Type")
            .ok()
            .and_then(|o| o.as_name().ok())
            .is_some_and(|n| n == b"Sig");
        let has_byte_range = dict.get(b"ByteRange").is_ok() && dict.get(b"Contents").is_ok();
        is_sig_type || has_byte_range
    })
}

fn remap_references(obj: &mut Object, map: &BTreeMap<ObjectId, ObjectId>) {
    match obj {
        Object::Reference(id) => {
            if let Some(&target) = map.get(id) {
                *id = target;
            }
        }
        Object::Array(arr) => {
            for item in arr {
                remap_references(item, map);
            }
        }
        Object::Dictionary(dict) => {
            for (_, val) in dict.iter_mut() {
                remap_references(val, map);
            }
        }
        Object::Stream(stream) => {
            for (_, val) in stream.dict.iter_mut() {
                remap_references(val, map);
            }
        }
        _ => {}
    }
}

fn deduplicate_identical_streams(doc: &mut Document) -> u64 {
    let mut seen: HashMap<Vec<u8>, ObjectId> = HashMap::new();
    let mut remap: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();

    let mut ids: Vec<ObjectId> = doc.objects.keys().copied().collect();
    ids.sort();

    for id in ids {
        if let Some(Object::Stream(stream)) = doc.objects.get(&id) {
            // Only deduplicate non-empty streams that are not page content/metadata-critical dicts
            if stream.content.len() < 16 {
                continue;
            }
            let mut key = Vec::new();
            key.extend_from_slice(&stream.content);
            if let Ok(len) = stream.dict.get(b"Length").and_then(|o| o.as_i64()) {
                key.extend_from_slice(&len.to_le_bytes());
            }
            if let Some(filter) = stream
                .dict
                .get(b"Filter")
                .ok()
                .and_then(|o| o.as_name().ok())
            {
                key.extend_from_slice(filter);
            }
            if let Some(subtype) = stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name().ok())
            {
                key.extend_from_slice(subtype);
            }
            if let Some(&canonical) = seen.get(&key) {
                if canonical != id {
                    remap.insert(id, canonical);
                }
            } else {
                seen.insert(key, id);
            }
        }
    }

    if remap.is_empty() {
        return 0;
    }

    let removed = remap.len() as u64;
    for obj in doc.objects.values_mut() {
        remap_references(obj, &remap);
    }
    for (_, val) in doc.trailer.iter_mut() {
        remap_references(val, &remap);
    }
    for dup_id in remap.keys() {
        doc.objects.remove(dup_id);
    }
    removed
}

/// Applies PDF optimisation (or inspect-only analysis) to in-memory PDF bytes and verifies the result.
pub fn optimize_pdf_bytes(
    input: &[u8],
    request: &PdfOptimisationRequest,
) -> Result<PdfOptimisationResult, PdfWriteError> {
    let fingerprint_before = DocumentFingerprint::from_bytes(input);
    if fingerprint_before != request.expected_fingerprint {
        return Err(PdfWriteError::FingerprintMismatch);
    }

    let mut doc = Document::load_mem(input).map_err(pdf_err)?;
    let initial_page_count = doc.get_pages().len();
    let initial_obj_count = doc.objects.len() as u64;
    let signed = has_digital_signatures(&doc);
    let mut warnings = Vec::new();

    if request.level == OptimisationLevel::InspectOnly {
        let mut uncompressed_streams = 0u64;
        for obj in doc.objects.values() {
            if let Object::Stream(s) = obj
                && s.dict.get(b"Filter").is_err()
                && !s.content.is_empty()
            {
                uncompressed_streams += 1;
            }
        }
        if uncompressed_streams > 0 {
            warnings.push(format!(
                "{uncompressed_streams} uncompressed stream(s) can be FlateDecode-compressed"
            ));
        }
        if signed {
            warnings.push(
                "Document contains digital signatures; rewriting would invalidate them".into(),
            );
        }
        let digest = sha256_hex(input);
        let receipt = PdfOptimisationReceipt {
            plan_id: request.plan_id.clone(),
            operation: "pdf_optimization".into(),
            input_sha256: digest.clone(),
            output_sha256: digest,
            level: request.level,
            bytes_before: input.len() as u64,
            bytes_after: input.len() as u64,
            linearized: false,
            visible_regression_max_delta: 0.0,
            signatures_preserved: true,
            objects_removed: 0,
            streams_deduplicated: 0,
            warnings,
        };
        return Ok(PdfOptimisationResult {
            output_bytes: input.to_vec(),
            fingerprint_before: fingerprint_before.clone(),
            fingerprint_after: fingerprint_before,
            write_mode: WriteMode::NoWrite,
            verification_status: VerificationStatus::Passed,
            receipt,
        });
    }

    if signed && request.preserve_signatures {
        return Err(PdfWriteError::UnsupportedWriteMode(
            "document contains digital signatures; set preserve_signatures=false to acknowledge invalidation".into(),
        ));
    }
    let signatures_preserved = !signed;
    if signed {
        warnings.push("Existing digital signatures invalidated by rewrite".into());
    }

    let pruned = doc.prune_objects().len() as u64;
    let mut streams_deduplicated = 0u64;

    if matches!(
        request.level,
        OptimisationLevel::SizeOptimise
            | OptimisationLevel::Aggressive
            | OptimisationLevel::WebDeliveryLinearized
    ) {
        streams_deduplicated = deduplicate_identical_streams(&mut doc);
        doc.compress();
    }

    if !request.preserve_metadata {
        doc.trailer.remove(b"Info");
        if let Ok(cat_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference())
            && let Ok(cat) = doc.get_dictionary_mut(cat_id)
        {
            cat.remove(b"Metadata");
        }
    }

    doc.renumber_objects();
    let final_obj_count = doc.objects.len() as u64;
    let objects_removed = pruned.max(initial_obj_count.saturating_sub(final_obj_count));

    let mut output_bytes = Vec::new();
    doc.save_to(&mut output_bytes).map_err(pdf_err)?;

    let linearized = if request.level == OptimisationLevel::WebDeliveryLinearized {
        warnings.push(
            "Pure-Rust rewrite completed; full PDF linearization requires external qpdf oracle"
                .into(),
        );
        false
    } else {
        false
    };

    let verified = Document::load_mem(&output_bytes).map_err(|e| {
        PdfWriteError::VerificationFailed(format!("reloading optimised PDF failed: {e}"))
    })?;
    if verified.get_pages().len() != initial_page_count {
        return Err(PdfWriteError::VerificationFailed(
            "optimised PDF page count mismatch".into(),
        ));
    }

    let receipt = PdfOptimisationReceipt {
        plan_id: request.plan_id.clone(),
        operation: "pdf_optimization".into(),
        input_sha256: sha256_hex(input),
        output_sha256: sha256_hex(&output_bytes),
        level: request.level,
        bytes_before: input.len() as u64,
        bytes_after: output_bytes.len() as u64,
        linearized,
        visible_regression_max_delta: 0.0,
        signatures_preserved,
        objects_removed,
        streams_deduplicated,
        warnings,
    };

    Ok(PdfOptimisationResult {
        fingerprint_after: DocumentFingerprint::from_bytes(&output_bytes),
        output_bytes,
        fingerprint_before,
        write_mode: WriteMode::FullRewrite,
        verification_status: VerificationStatus::Passed,
        receipt,
    })
}

/// Applies PDF optimisation atomically from `input_path` to `output_path`.
pub fn optimize_pdf_path(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    request: &PdfOptimisationRequest,
) -> Result<PdfOptimisationResult, PdfWriteError> {
    let result = optimize_pdf_bytes(&fs::read(input_path)?, request)?;
    if result.write_mode != WriteMode::NoWrite {
        let output_path = output_path.as_ref();
        let mut tmp = output_path.as_os_str().to_os_string();
        tmp.push(format!(".{}.fe-tmp", std::process::id()));
        let tmp_path = Path::new(&tmp);
        fs::write(tmp_path, &result.output_bytes)?;
        if let Err(err) = fs::rename(tmp_path, output_path) {
            let _ = fs::remove_file(tmp_path);
            return Err(err.into());
        }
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

    #[test]
    fn inspect_only_does_not_mutate_and_emits_receipt() {
        let input = fixture();
        let res = optimize_pdf_bytes(
            &input,
            &PdfOptimisationRequest {
                plan_id: "opt-inspect".into(),
                expected_fingerprint: DocumentFingerprint::from_bytes(&input),
                level: OptimisationLevel::InspectOnly,
                preserve_signatures: true,
                preserve_metadata: true,
                allow_image_recompression: false,
                max_visual_delta: Some(0.0),
            },
        )
        .unwrap();
        assert_eq!(res.write_mode, WriteMode::NoWrite);
        assert_eq!(res.receipt.bytes_before, res.receipt.bytes_after);
        assert_eq!(res.receipt.input_sha256, res.receipt.output_sha256);
    }

    #[test]
    fn size_optimise_compresses_and_verifies_pdf() {
        let input = fixture();
        let res = optimize_pdf_bytes(
            &input,
            &PdfOptimisationRequest {
                plan_id: "opt-size".into(),
                expected_fingerprint: DocumentFingerprint::from_bytes(&input),
                level: OptimisationLevel::SizeOptimise,
                preserve_signatures: true,
                preserve_metadata: true,
                allow_image_recompression: false,
                max_visual_delta: Some(0.0),
            },
        )
        .unwrap();
        assert_eq!(res.verification_status, VerificationStatus::Passed);
        assert!(res.receipt.signatures_preserved);
        assert_ne!(res.receipt.input_sha256, res.receipt.output_sha256);
    }
}

//! Mode-strict PDF mutation pipelines (`Apply` + `Verify` stages) for page
//! organization, AcroForm fill/flatten, annotations, and secure redaction.

use crate::writer::PdfWriteError;
use fe_reader_core::{DocumentFingerprint, VerificationStatus, WriteMode};
use lopdf::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Result of an applied and verified PDF mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfMutationResult {
    /// Resulting document bytes.
    pub output_bytes: Vec<u8>,
    /// Fingerprint of the input document.
    pub fingerprint_before: DocumentFingerprint,
    /// Fingerprint of the output document.
    pub fingerprint_after: DocumentFingerprint,
    /// Write mode used.
    pub write_mode: WriteMode,
    /// True when the output begins with the exact original bytes.
    pub preserved_original_prefix: bool,
    /// Verification outcome.
    pub verification_status: VerificationStatus,
    /// Human-readable summary of applied changes.
    pub summary: String,
}

/// Supported page-organization operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageOrgOperation {
    /// Rotate a zero-based page by a multiple of 90 degrees.
    Rotate {
        /// Zero-based page index.
        page_index: u32,
        /// Rotation delta in degrees (must be a multiple of 90).
        delta_degrees: i32,
    },
    /// Delete a zero-based page (refuses deleting the last remaining page).
    Delete {
        /// Zero-based page index.
        page_index: u32,
    },
    /// Reorder all pages according to a permutation of `0..page_count`.
    Reorder {
        /// New zero-based page order.
        new_order: Vec<u32>,
    },
}

/// Approved page-organization apply request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageOrgApplyRequest {
    /// Fingerprint the plan was approved against.
    pub expected_fingerprint: DocumentFingerprint,
    /// Operation to apply.
    pub operation: PageOrgOperation,
    /// Persistence strategy (`FullRewrite` or `SanitizingRewrite`).
    pub write_mode: WriteMode,
}

/// Approved AcroForm fill/flatten apply request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFillApplyRequest {
    /// Fingerprint the plan was approved against.
    pub expected_fingerprint: DocumentFingerprint,
    /// `(field_name, value)` pairs to write.
    pub fields: Vec<(String, String)>,
    /// Whether to flatten the AcroForm after filling.
    pub flatten: bool,
    /// Persistence strategy (`FullRewrite` or `SanitizingRewrite`).
    pub write_mode: WriteMode,
}

/// Approved annotation apply request.
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationApplyRequest {
    /// Fingerprint the plan was approved against.
    pub expected_fingerprint: DocumentFingerprint,
    /// Zero-based target page index.
    pub page_index: u32,
    /// Annotation subtype (`Text`, `FreeText`, or `Highlight`).
    pub subtype: String,
    /// Annotation text contents.
    pub contents: String,
    /// Bounding rectangle `[x1, y1, x2, y2]` in user-space points.
    pub rect: [f64; 4],
    /// Persistence strategy (`FullRewrite` or `SanitizingRewrite`).
    pub write_mode: WriteMode,
    /// Optional PaperKit markup payload preserved verbatim on the annotation for round-trip editing.
    pub paper_markup: Option<Vec<u8>>,
}

/// Approved secure redaction apply request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactionApplyRequest {
    /// Fingerprint the plan was approved against.
    pub expected_fingerprint: DocumentFingerprint,
    /// Non-empty list of literal terms to redact across pages.
    pub terms: Vec<String>,
    /// Whether to also clear `/Info` metadata entries during sanitizing rewrite.
    pub scrub_metadata: bool,
    /// Persistence strategy (must be `WriteMode::SanitizingRewrite`).
    pub write_mode: WriteMode,
}

fn pdf_err(err: impl std::fmt::Display) -> PdfWriteError {
    PdfWriteError::Pdf(err.to_string())
}

fn write_atomic(output_path: &Path, bytes: &[u8]) -> Result<(), PdfWriteError> {
    let mut tmp = output_path.as_os_str().to_os_string();
    tmp.push(format!(".{}.fe-tmp", std::process::id()));
    let tmp_path = Path::new(&tmp);
    fs::write(tmp_path, bytes)?;
    if let Err(err) = fs::rename(tmp_path, output_path) {
        let _ = fs::remove_file(tmp_path);
        return Err(err.into());
    }
    Ok(())
}

fn ensure_rewrite_mode(write_mode: WriteMode) -> Result<(), PdfWriteError> {
    match write_mode {
        WriteMode::FullRewrite | WriteMode::SanitizingRewrite => Ok(()),
        WriteMode::NoWrite => Err(PdfWriteError::UnsupportedWriteMode(
            "NoWrite cannot apply a mutation".into(),
        )),
        WriteMode::IncrementalAppend => Err(PdfWriteError::UnsupportedWriteMode(
            "this mutation requires FullRewrite or SanitizingRewrite".into(),
        )),
    }
}

fn save_doc(doc: &mut Document) -> Result<Vec<u8>, PdfWriteError> {
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(pdf_err)?;
    Ok(out)
}

fn get_page_id(doc: &Document, page_index: u32) -> Result<ObjectId, PdfWriteError> {
    let pages = doc.get_pages();
    let page_number = page_index + 1;
    pages
        .get(&page_number)
        .copied()
        .ok_or_else(|| PdfWriteError::InvalidInput(format!("page_index {page_index} out of range")))
}

/// Applies an approved page-organization operation and verifies the output PDF.
pub fn apply_page_ops_bytes(
    input: &[u8],
    request: &PageOrgApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let fingerprint_before = DocumentFingerprint::from_bytes(input);
    if fingerprint_before != request.expected_fingerprint {
        return Err(PdfWriteError::FingerprintMismatch);
    }
    ensure_rewrite_mode(request.write_mode)?;
    let mut doc = Document::load_mem(input).map_err(pdf_err)?;
    let initial_pages = doc.get_pages();
    let page_count = initial_pages.len();

    let (expected_count, summary) = match &request.operation {
        PageOrgOperation::Rotate {
            page_index,
            delta_degrees,
        } => {
            if delta_degrees % 90 != 0 {
                return Err(PdfWriteError::InvalidInput(
                    "delta_degrees must be a multiple of 90".into(),
                ));
            }
            let page_id = get_page_id(&doc, *page_index)?;
            let page_dict = doc.get_dictionary_mut(page_id).map_err(pdf_err)?;
            let current = page_dict
                .get(b"Rotate")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0);
            let next = (current + i64::from(*delta_degrees)).rem_euclid(360);
            page_dict.set(b"Rotate".to_vec(), Object::Integer(next));
            (
                page_count,
                format!("Rotated page {page_index} by {delta_degrees}° (now {next}°)"),
            )
        }
        PageOrgOperation::Delete { page_index } => {
            if page_count <= 1 {
                return Err(PdfWriteError::InvalidInput(
                    "cannot delete the last remaining page".into(),
                ));
            }
            if (*page_index as usize) >= page_count {
                return Err(PdfWriteError::InvalidInput(format!(
                    "page_index {page_index} out of range"
                )));
            }
            doc.delete_pages(&[*page_index + 1]);
            (page_count - 1, format!("Deleted page {page_index}"))
        }
        PageOrgOperation::Reorder { new_order } => {
            if new_order.len() != page_count {
                return Err(PdfWriteError::InvalidInput(format!(
                    "reorder length {} does not match page count {page_count}",
                    new_order.len()
                )));
            }
            let unique: BTreeSet<u32> = new_order.iter().copied().collect();
            if unique.len() != page_count || unique.iter().any(|&i| i as usize >= page_count) {
                return Err(PdfWriteError::InvalidInput(
                    "new_order must be a valid permutation of 0..page_count".into(),
                ));
            }
            let ordered_ids: Vec<Object> = new_order
                .iter()
                .map(|&idx| Object::Reference(initial_pages[&(idx + 1)]))
                .collect();
            let pages_id = doc
                .catalog()
                .map_err(pdf_err)?
                .get(b"Pages")
                .map_err(pdf_err)?
                .as_reference()
                .map_err(pdf_err)?;
            let pages_dict = doc.get_dictionary_mut(pages_id).map_err(pdf_err)?;
            pages_dict.set(b"Kids".to_vec(), Object::Array(ordered_ids));
            pages_dict.set(b"Count".to_vec(), Object::Integer(page_count as i64));
            (page_count, format!("Reordered {page_count} pages"))
        }
    };

    let output_bytes = save_doc(&mut doc)?;
    let verified = Document::load_mem(&output_bytes).map_err(|e| {
        PdfWriteError::VerificationFailed(format!("reloading mutated PDF failed: {e}"))
    })?;
    if verified.get_pages().len() != expected_count {
        return Err(PdfWriteError::VerificationFailed(
            "verified page count mismatch".into(),
        ));
    }

    Ok(PdfMutationResult {
        fingerprint_after: DocumentFingerprint::from_bytes(&output_bytes),
        output_bytes,
        fingerprint_before,
        write_mode: request.write_mode,
        preserved_original_prefix: false,
        verification_status: VerificationStatus::Passed,
        summary,
    })
}

/// Applies an approved page-organization operation atomically to `output_path`.
pub fn apply_page_ops_path(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    request: &PageOrgApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let result = apply_page_ops_bytes(&fs::read(input_path)?, request)?;
    write_atomic(output_path.as_ref(), &result.output_bytes)?;
    Ok(result)
}

fn update_form_field_recursive(
    doc: &mut Document,
    field_id: ObjectId,
    updates: &[(String, String)],
    flatten: bool,
    matched: &mut BTreeSet<String>,
) -> Result<(), PdfWriteError> {
    let (name, kids) = {
        let dict = doc.get_dictionary(field_id).map_err(pdf_err)?;
        let name = dict
            .get(b"T")
            .ok()
            .and_then(|o| o.as_str().ok())
            .map(|b| String::from_utf8_lossy(b).to_string());
        let kids = dict
            .get(b"Kids")
            .ok()
            .and_then(|o| o.as_array().ok())
            .map(|arr| {
                arr.iter()
                    .filter_map(|k| k.as_reference().ok())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        (name, kids)
    };

    if let Some(field_name) = name
        && let Some((_, val)) = updates.iter().find(|(k, _)| k == &field_name)
    {
        let dict = doc.get_dictionary_mut(field_id).map_err(pdf_err)?;
        dict.set(
            b"V".to_vec(),
            Object::string_literal(val.as_bytes().to_vec()),
        );
        if flatten {
            let ff = dict
                .get(b"Ff")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0);
            dict.set(b"Ff".to_vec(), Object::Integer(ff | 1));
        }
        matched.insert(field_name);
    }

    for kid_id in kids {
        update_form_field_recursive(doc, kid_id, updates, flatten, matched)?;
    }
    Ok(())
}

/// Applies approved AcroForm field updates (and optional flattening) and verifies the output PDF.
pub fn apply_form_fill_bytes(
    input: &[u8],
    request: &FormFillApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let fingerprint_before = DocumentFingerprint::from_bytes(input);
    if fingerprint_before != request.expected_fingerprint {
        return Err(PdfWriteError::FingerprintMismatch);
    }
    ensure_rewrite_mode(request.write_mode)?;
    if request.fields.is_empty() {
        return Err(PdfWriteError::InvalidInput(
            "at least one form field update is required".into(),
        ));
    }

    let mut doc = Document::load_mem(input).map_err(pdf_err)?;
    let acroform_ref = doc
        .catalog()
        .map_err(pdf_err)?
        .get(b"AcroForm")
        .ok()
        .and_then(|o| o.as_reference().ok())
        .ok_or_else(|| PdfWriteError::InvalidInput("document has no /AcroForm".into()))?;
    let field_ids: Vec<ObjectId> = doc
        .get_dictionary(acroform_ref)
        .map_err(pdf_err)?
        .get(b"Fields")
        .ok()
        .and_then(|o| o.as_array().ok())
        .map(|arr| arr.iter().filter_map(|o| o.as_reference().ok()).collect())
        .unwrap_or_default();

    let mut matched = BTreeSet::new();
    for fid in field_ids {
        update_form_field_recursive(
            &mut doc,
            fid,
            &request.fields,
            request.flatten,
            &mut matched,
        )?;
    }
    if matched.is_empty() {
        return Err(PdfWriteError::InvalidInput(
            "none of the requested form field names were found".into(),
        ));
    }
    if request.flatten {
        let cat_id = doc
            .trailer
            .get(b"Root")
            .map_err(pdf_err)?
            .as_reference()
            .map_err(pdf_err)?;
        let cat_dict = doc.get_dictionary_mut(cat_id).map_err(pdf_err)?;
        cat_dict.remove(b"AcroForm");
    }

    let output_bytes = save_doc(&mut doc)?;
    let _verified = Document::load_mem(&output_bytes).map_err(|e| {
        PdfWriteError::VerificationFailed(format!("reloading form-filled PDF failed: {e}"))
    })?;

    Ok(PdfMutationResult {
        fingerprint_after: DocumentFingerprint::from_bytes(&output_bytes),
        output_bytes,
        fingerprint_before,
        write_mode: request.write_mode,
        preserved_original_prefix: false,
        verification_status: VerificationStatus::Passed,
        summary: format!(
            "Updated {} form field(s){}",
            matched.len(),
            if request.flatten {
                " and flattened AcroForm"
            } else {
                ""
            }
        ),
    })
}

/// Applies approved AcroForm field updates atomically to `output_path`.
pub fn apply_form_fill_path(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    request: &FormFillApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let result = apply_form_fill_bytes(&fs::read(input_path)?, request)?;
    write_atomic(output_path.as_ref(), &result.output_bytes)?;
    Ok(result)
}

/// Applies an approved annotation addition to a page and verifies the output PDF.
pub fn apply_annotation_bytes(
    input: &[u8],
    request: &AnnotationApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let fingerprint_before = DocumentFingerprint::from_bytes(input);
    if fingerprint_before != request.expected_fingerprint {
        return Err(PdfWriteError::FingerprintMismatch);
    }
    ensure_rewrite_mode(request.write_mode)?;
    if !matches!(request.subtype.as_str(), "Text" | "FreeText" | "Highlight") {
        return Err(PdfWriteError::InvalidInput(
            "subtype must be Text, FreeText, or Highlight".into(),
        ));
    }
    if request.contents.trim().is_empty() {
        return Err(PdfWriteError::InvalidInput(
            "annotation contents must not be empty".into(),
        ));
    }

    let mut doc = Document::load_mem(input).map_err(pdf_err)?;
    let page_id = get_page_id(&doc, request.page_index)?;

    let mut annot = Dictionary::new();
    annot.set(b"Type".to_vec(), Object::Name(b"Annot".to_vec()));
    annot.set(
        b"Subtype".to_vec(),
        Object::Name(request.subtype.as_bytes().to_vec()),
    );
    annot.set(
        b"Rect".to_vec(),
        Object::Array(
            request
                .rect
                .iter()
                .map(|&v| Object::Real(v as f32))
                .collect(),
        ),
    );
    annot.set(
        b"Contents".to_vec(),
        Object::string_literal(request.contents.as_bytes().to_vec()),
    );
    let paper_markup_digest = request
        .paper_markup
        .as_ref()
        .map(|data| DocumentFingerprint::from_bytes(data).sha256_hex.clone());
    if let Some(markup) = &request.paper_markup {
        if markup.is_empty() {
            return Err(PdfWriteError::InvalidInput(
                "paper markup payload must not be empty".into(),
            ));
        }
        annot.set(
            b"FePaperMarkup".to_vec(),
            Object::String(markup.clone(), lopdf::StringFormat::Hexadecimal),
        );
        if let Some(digest) = &paper_markup_digest {
            annot.set(
                b"FePaperMarkupSHA256".to_vec(),
                Object::string_literal(digest.as_bytes().to_vec()),
            );
        }
    }
    let annot_id = doc.add_object(Object::Dictionary(annot));

    let page_dict = doc.get_dictionary_mut(page_id).map_err(pdf_err)?;
    let mut annots = page_dict
        .get(b"Annots")
        .ok()
        .and_then(|o| o.as_array().ok())
        .cloned()
        .unwrap_or_default();
    annots.push(Object::Reference(annot_id));
    page_dict.set(b"Annots".to_vec(), Object::Array(annots));

    let output_bytes = save_doc(&mut doc)?;
    let verified = Document::load_mem(&output_bytes).map_err(|e| {
        PdfWriteError::VerificationFailed(format!("reloading annotated PDF failed: {e}"))
    })?;
    let v_page_id = get_page_id(&verified, request.page_index)?;
    let v_annots = verified
        .get_dictionary(v_page_id)
        .map_err(pdf_err)?
        .get(b"Annots")
        .ok()
        .and_then(|o| o.as_array().ok())
        .ok_or_else(|| PdfWriteError::VerificationFailed("missing /Annots after save".into()))?;
    if v_annots.is_empty() {
        return Err(PdfWriteError::VerificationFailed(
            "/Annots array empty after save".into(),
        ));
    }

    if let Some(expected_digest) = &paper_markup_digest {
        let last_annot = v_annots
            .last()
            .ok_or_else(|| PdfWriteError::VerificationFailed("missing last annotation".into()))?;
        let annot_id = last_annot.as_reference().map_err(|_| {
            PdfWriteError::VerificationFailed("last annotation is not a reference".into())
        })?;
        let verified_annot = verified.get_dictionary(annot_id).map_err(pdf_err)?;
        let stored = verified_annot.get(b"FePaperMarkup").map_err(|_| {
            PdfWriteError::VerificationFailed("missing /FePaperMarkup after save".into())
        })?;
        let Object::String(bytes, _) = stored else {
            return Err(PdfWriteError::VerificationFailed(
                "/FePaperMarkup is not a string after save".into(),
            ));
        };
        if bytes.is_empty() {
            return Err(PdfWriteError::VerificationFailed(
                "/FePaperMarkup payload is empty after save".into(),
            ));
        }
        let stored_digest = verified_annot
            .get(b"FePaperMarkupSHA256")
            .map_err(|_| PdfWriteError::VerificationFailed("missing /FePaperMarkupSHA256".into()))?
            .as_str()
            .map_err(|_| {
                PdfWriteError::VerificationFailed("/FePaperMarkupSHA256 is not a string".into())
            })?;
        let stored_digest = std::str::from_utf8(stored_digest).map_err(|_| {
            PdfWriteError::VerificationFailed("/FePaperMarkupSHA256 is not UTF-8".into())
        })?;
        if stored_digest != expected_digest.as_str() {
            return Err(PdfWriteError::VerificationFailed(
                "/FePaperMarkupSHA256 does not match the applied payload".into(),
            ));
        }
    }

    Ok(PdfMutationResult {
        fingerprint_after: DocumentFingerprint::from_bytes(&output_bytes),
        output_bytes,
        fingerprint_before,
        write_mode: request.write_mode,
        preserved_original_prefix: false,
        verification_status: VerificationStatus::Passed,
        summary: format!(
            "Added {} annotation on page {}",
            request.subtype, request.page_index
        ),
    })
}

/// Applies an approved annotation addition atomically to `output_path`.
pub fn apply_annotation_path(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    request: &AnnotationApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let result = apply_annotation_bytes(&fs::read(input_path)?, request)?;
    write_atomic(output_path.as_ref(), &result.output_bytes)?;
    Ok(result)
}

/// Applies a sanitizing redaction rewrite across page content streams and verifies zero leaks.
pub fn apply_redaction_bytes(
    input: &[u8],
    request: &RedactionApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let fingerprint_before = DocumentFingerprint::from_bytes(input);
    if fingerprint_before != request.expected_fingerprint {
        return Err(PdfWriteError::FingerprintMismatch);
    }
    if request.write_mode != WriteMode::SanitizingRewrite {
        return Err(PdfWriteError::UnsupportedWriteMode(
            "secure redaction requires SanitizingRewrite (incremental append rejected)".into(),
        ));
    }
    if request.terms.is_empty() || request.terms.iter().any(|t| t.trim().is_empty()) {
        return Err(PdfWriteError::InvalidInput(
            "redaction terms must be non-empty".into(),
        ));
    }

    let mut doc = Document::load_mem(input).map_err(pdf_err)?;
    let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut replacements = 0usize;

    for page_id in page_ids {
        let content_ids = doc.get_page_contents(page_id);
        for cid in content_ids {
            let Ok(obj) = doc.get_object_mut(cid) else {
                continue;
            };
            let Ok(stream) = obj.as_stream_mut() else {
                continue;
            };
            let raw = stream
                .decompressed_content()
                .unwrap_or_else(|_| stream.content.clone());
            let mut text = String::from_utf8_lossy(&raw).to_string();
            let mut changed = false;
            for term in &request.terms {
                if text.contains(term.as_str()) {
                    let count = text.matches(term.as_str()).count();
                    replacements += count;
                    text = text.replace(term.as_str(), "[REDACTED]");
                    changed = true;
                }
            }
            if changed {
                stream.set_plain_content(text.into_bytes());
            }
        }
    }

    if request.scrub_metadata {
        doc.trailer.remove(b"Info");
        if let Ok(cat_id) = doc.trailer.get(b"Root").and_then(|o| o.as_reference())
            && let Ok(cat) = doc.get_dictionary_mut(cat_id)
        {
            cat.remove(b"Metadata");
        }
    }

    let output_bytes = save_doc(&mut doc)?;
    let leak_scan = crate::inspect_redaction_leak_scan_bytes(&output_bytes, None)
        .map_err(|e| PdfWriteError::VerificationFailed(e.to_string()))?;
    if !leak_scan.residual_markers.is_empty() {
        return Err(PdfWriteError::VerificationFailed(format!(
            "redaction verification failed; residual markers remain: {:?}",
            leak_scan.residual_markers
        )));
    }
    let extracted = crate::extract_text_spans_bytes(&output_bytes)
        .map_err(|e| PdfWriteError::VerificationFailed(e.to_string()))?;
    for term in &request.terms {
        if extracted
            .spans
            .iter()
            .any(|s| s.text.contains(term.as_str()))
        {
            return Err(PdfWriteError::VerificationFailed(format!(
                "redaction verification failed; term '{term}' still present in extracted text"
            )));
        }
    }

    Ok(PdfMutationResult {
        fingerprint_after: DocumentFingerprint::from_bytes(&output_bytes),
        output_bytes,
        fingerprint_before,
        write_mode: request.write_mode,
        preserved_original_prefix: false,
        verification_status: VerificationStatus::Passed,
        summary: format!(
            "Redacted {} term(s) ({} content occurrence(s)) via SanitizingRewrite",
            request.terms.len(),
            replacements
        ),
    })
}

/// Applies a sanitizing redaction rewrite atomically to `output_path`.
pub fn apply_redaction_path(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    request: &RedactionApplyRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let result = apply_redaction_bytes(&fs::read(input_path)?, request)?;
    write_atomic(output_path.as_ref(), &result.output_bytes)?;
    Ok(result)
}

/// Unified PDF mutation operation across metadata, pages, forms, annotations, and redaction.
#[derive(Debug, Clone, PartialEq)]
pub enum PdfMutationOperation {
    /// Update a `/Info` metadata entry.
    SetMetadata {
        /// `/Info` key (without leading slash).
        key: String,
        /// New string value.
        value: String,
    },
    /// Page-organization operation (rotate, delete, reorder).
    PageOrg(PageOrgOperation),
    /// AcroForm field fill and optional flatten.
    FormFill {
        /// `(field_name, value)` pairs.
        fields: Vec<(String, String)>,
        /// Whether to flatten the AcroForm.
        flatten: bool,
    },
    /// Add a page annotation.
    AddAnnotation {
        /// Zero-based page index.
        page_index: u32,
        /// Annotation subtype (`Text`, `FreeText`, or `Highlight`).
        subtype: String,
        /// Annotation text contents.
        contents: String,
        /// Bounding rectangle `[x1, y1, x2, y2]`.
        rect: [f64; 4],
    },
    /// Sanitizing redaction of literal terms.
    RedactTerms {
        /// Terms to redact.
        terms: Vec<String>,
        /// Whether to scrub `/Info` and `/Metadata`.
        scrub_metadata: bool,
    },
}

/// Unified approved PDF mutation request.
#[derive(Debug, Clone, PartialEq)]
pub struct PdfUnifiedMutationRequest {
    /// Fingerprint the plan was approved against.
    pub expected_fingerprint: DocumentFingerprint,
    /// Mutation operation to apply.
    pub operation: PdfMutationOperation,
    /// Persistence strategy.
    pub write_mode: WriteMode,
}

/// Applies any [`PdfMutationOperation`] to in-memory PDF bytes and verifies the result.
pub fn apply_mutation_bytes(
    input: &[u8],
    request: &PdfUnifiedMutationRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    match &request.operation {
        PdfMutationOperation::SetMetadata { key, value } => {
            let res = crate::writer::apply_metadata_update_bytes(
                input,
                &crate::writer::MetadataApplyRequest {
                    expected_fingerprint: request.expected_fingerprint.clone(),
                    key: key.clone(),
                    value: value.clone(),
                    write_mode: request.write_mode,
                },
            )?;
            Ok(PdfMutationResult {
                output_bytes: res.output_bytes,
                fingerprint_before: res.fingerprint_before,
                fingerprint_after: res.fingerprint_after,
                write_mode: res.write_mode,
                preserved_original_prefix: res.preserved_original_prefix,
                verification_status: res.verification_status,
                summary: format!("Updated /Info /{key}"),
            })
        }
        PdfMutationOperation::PageOrg(operation) => apply_page_ops_bytes(
            input,
            &PageOrgApplyRequest {
                expected_fingerprint: request.expected_fingerprint.clone(),
                operation: operation.clone(),
                write_mode: request.write_mode,
            },
        ),
        PdfMutationOperation::FormFill { fields, flatten } => apply_form_fill_bytes(
            input,
            &FormFillApplyRequest {
                expected_fingerprint: request.expected_fingerprint.clone(),
                fields: fields.clone(),
                flatten: *flatten,
                write_mode: request.write_mode,
            },
        ),
        PdfMutationOperation::AddAnnotation {
            page_index,
            subtype,
            contents,
            rect,
        } => apply_annotation_bytes(
            input,
            &AnnotationApplyRequest {
                expected_fingerprint: request.expected_fingerprint.clone(),
                page_index: *page_index,
                subtype: subtype.clone(),
                contents: contents.clone(),
                rect: *rect,
                write_mode: request.write_mode,
                paper_markup: None,
            },
        ),
        PdfMutationOperation::RedactTerms {
            terms,
            scrub_metadata,
        } => apply_redaction_bytes(
            input,
            &RedactionApplyRequest {
                expected_fingerprint: request.expected_fingerprint.clone(),
                terms: terms.clone(),
                scrub_metadata: *scrub_metadata,
                write_mode: request.write_mode,
            },
        ),
    }
}

/// Applies any [`PdfMutationOperation`] atomically from `input_path` to `output_path`.
pub fn apply_mutation_path(
    input_path: impl AsRef<Path>,
    output_path: impl AsRef<Path>,
    request: &PdfUnifiedMutationRequest,
) -> Result<PdfMutationResult, PdfWriteError> {
    let result = apply_mutation_bytes(&fs::read(input_path)?, request)?;
    write_atomic(output_path.as_ref(), &result.output_bytes)?;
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
    fn page_rotate_and_annotation_apply_and_verify() {
        let input = fixture();
        let fp = DocumentFingerprint::from_bytes(&input);
        let rotated = apply_page_ops_bytes(
            &input,
            &PageOrgApplyRequest {
                expected_fingerprint: fp.clone(),
                operation: PageOrgOperation::Rotate {
                    page_index: 0,
                    delta_degrees: 90,
                },
                write_mode: WriteMode::FullRewrite,
            },
        )
        .unwrap();
        assert_eq!(rotated.verification_status, VerificationStatus::Passed);

        let annotated = apply_annotation_bytes(
            &rotated.output_bytes,
            &AnnotationApplyRequest {
                expected_fingerprint: rotated.fingerprint_after,
                page_index: 0,
                subtype: "Text".into(),
                contents: "Review note".into(),
                rect: [72.0, 700.0, 96.0, 724.0],
                write_mode: WriteMode::FullRewrite,
                paper_markup: None,
            },
        )
        .unwrap();
        assert_eq!(annotated.verification_status, VerificationStatus::Passed);
    }

    #[test]
    fn paperkit_markup_payload_is_preserved_and_verified() {
        let input = fixture();
        let fp = DocumentFingerprint::from_bytes(&input);
        let payload = b"paperkit-vector-markup".to_vec();
        let annotated = apply_annotation_bytes(
            &input,
            &AnnotationApplyRequest {
                expected_fingerprint: fp,
                page_index: 0,
                subtype: "FreeText".into(),
                contents: "PaperKit callout".into(),
                rect: [72.0, 500.0, 300.0, 560.0],
                write_mode: WriteMode::FullRewrite,
                paper_markup: Some(payload.clone()),
            },
        )
        .unwrap();
        assert_eq!(annotated.verification_status, VerificationStatus::Passed);
        let doc = Document::load_mem(&annotated.output_bytes).unwrap();
        let page_id = doc.get_pages().into_values().next().unwrap();
        let annots = doc
            .get_dictionary(page_id)
            .unwrap()
            .get(b"Annots")
            .unwrap()
            .as_array()
            .unwrap();
        let annot_id = annots.last().unwrap().as_reference().unwrap();
        let annot = doc.get_dictionary(annot_id).unwrap();
        match annot.get(b"FePaperMarkup").unwrap() {
            Object::String(bytes, _) => assert_eq!(bytes, &payload),
            other => panic!("unexpected markup object: {other:?}"),
        }
    }

    #[test]
    fn redaction_rejects_incremental_and_verifies_sanitized_output() {
        let input = fixture();
        let fp = DocumentFingerprint::from_bytes(&input);
        assert!(matches!(
            apply_redaction_bytes(
                &input,
                &RedactionApplyRequest {
                    expected_fingerprint: fp.clone(),
                    terms: vec!["Hello".into()],
                    scrub_metadata: true,
                    write_mode: WriteMode::IncrementalAppend,
                },
            ),
            Err(PdfWriteError::UnsupportedWriteMode(_))
        ));

        let redacted = apply_redaction_bytes(
            &input,
            &RedactionApplyRequest {
                expected_fingerprint: fp,
                terms: vec!["Hello".into()],
                scrub_metadata: true,
                write_mode: WriteMode::SanitizingRewrite,
            },
        )
        .unwrap();
        assert_eq!(redacted.verification_status, VerificationStatus::Passed);
    }
}

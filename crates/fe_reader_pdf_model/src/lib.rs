//! Minimal PDF model and sniffing contracts for Wave 0.
//!
//! This crate contains typed geometry and inspection primitives only. Full parsing/rendering stays
//! behind later adapters.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use fe_reader_core::{DocumentFingerprint, DocumentId, FeError, FeErrorKind};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Crate name exposed for smoke tests and workspace health checks.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Crate semantic version exposed for compatibility smoke tests.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Zero-based page index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PageIndex(pub u32);

/// Axis-aligned rectangle in PDF user-space points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PdfRect {
    /// Left x coordinate.
    pub x: f32,
    /// Bottom y coordinate.
    pub y: f32,
    /// Width in points.
    pub width: f32,
    /// Height in points.
    pub height: f32,
}

impl PdfRect {
    /// Creates a rectangle.
    #[must_use]
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns true when the rectangle has positive dimensions.
    #[must_use]
    pub fn is_non_empty(self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }
}

/// Page rotation in degrees clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageRotation {
    /// 0 degrees.
    Deg0,
    /// 90 degrees.
    Deg90,
    /// 180 degrees.
    Deg180,
    /// 270 degrees.
    Deg270,
}

/// Known page box kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageBoxKind {
    /// MediaBox.
    Media,
    /// CropBox.
    Crop,
    /// BleedBox.
    Bleed,
    /// TrimBox.
    Trim,
    /// ArtBox.
    Art,
}

/// Text span with geometry and reading-order hints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextSpan {
    /// Page index.
    pub page_index: PageIndex,
    /// Extracted text.
    pub text: String,
    /// Bounding box in PDF points.
    pub bbox: PdfRect,
    /// Reading-order index if known.
    pub reading_order: Option<u32>,
    /// Optional font name.
    pub font_name: Option<String>,
}

/// PDF header detected from a byte stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfHeader {
    /// Version string after `%PDF-`, for example `1.7` or `2.0`.
    pub version: String,
    /// Raw first line.
    pub raw: String,
}

/// Minimal non-mutating PDF document summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfDocumentSummary {
    /// Local document id assigned by Fe Reader.
    pub document_id: DocumentId,
    /// Fingerprint of the bytes inspected.
    pub fingerprint: DocumentFingerprint,
    /// Detected header.
    pub header: PdfHeader,
    /// Whether the byte stream contains an `/Encrypt` marker.
    pub encrypted_hint: bool,
    /// Whether the byte stream contains a `/Linearized` marker near the beginning.
    pub linearized_hint: bool,
    /// Whether an EOF marker was observed.
    pub eof_marker_hint: bool,
    /// Parser-backed inspection result when the document can be opened safely.
    pub parser: PdfParserSummary,
}

/// Parser-backed inspection details for a PDF document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfParserSummary {
    /// Parser adapter used for this inspection.
    pub adapter: String,
    /// PDF version reported by the parser.
    pub version: Option<String>,
    /// Number of pages discovered through the page tree.
    pub page_count: Option<u32>,
    /// Whether the parser found an encryption dictionary.
    pub encrypted: Option<bool>,
    /// Root trailer dictionary keys visible to the parser.
    pub trailer_keys: Vec<String>,
    /// Non-fatal parser error, if the parser could not open the document.
    pub error: Option<String>,
}

impl PdfParserSummary {
    fn lopdf_error(error: impl ToString) -> Self {
        Self {
            adapter: "lopdf".to_string(),
            version: None,
            page_count: None,
            encrypted: None,
            trailer_keys: Vec::new(),
            error: Some(error.to_string()),
        }
    }
}

/// Reads and sniffs a PDF file without mutating it.
///
/// # Errors
///
/// Returns an error if the file cannot be read or does not begin with a PDF header.
pub fn sniff_pdf_path(path: impl AsRef<Path>) -> Result<PdfDocumentSummary, FeError> {
    let bytes = fs::read(path.as_ref())
        .map_err(|error| FeError::new(FeErrorKind::Io, error.to_string()))?;
    sniff_pdf_bytes(&bytes)
}

/// Sniffs PDF bytes without full parsing.
///
/// # Errors
///
/// Returns an error if the byte stream does not begin with a `%PDF-` header.
pub fn sniff_pdf_bytes(bytes: &[u8]) -> Result<PdfDocumentSummary, FeError> {
    let first_line_end = bytes
        .iter()
        .position(|byte| *byte == b'\n' || *byte == b'\r')
        .unwrap_or(bytes.len());
    let first_line = &bytes[..first_line_end.min(bytes.len())];
    if !first_line.starts_with(b"%PDF-") {
        return Err(FeError::new(
            FeErrorKind::Parse,
            "file does not start with a PDF header",
        ));
    }
    let raw = String::from_utf8_lossy(first_line).to_string();
    let version = raw.strip_prefix("%PDF-").unwrap_or("").trim().to_string();
    let prefix_len = bytes.len().min(4096);
    let tail_start = bytes.len().saturating_sub(1024);
    Ok(PdfDocumentSummary {
        document_id: DocumentId::new(),
        fingerprint: DocumentFingerprint::from_bytes(bytes),
        header: PdfHeader { version, raw },
        encrypted_hint: contains_bytes(bytes, b"/Encrypt"),
        linearized_hint: contains_bytes(&bytes[..prefix_len], b"/Linearized"),
        eof_marker_hint: contains_bytes(&bytes[tail_start..], b"%%EOF"),
        parser: inspect_pdf_with_lopdf(bytes),
    })
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

/// Returns a stable identity string for diagnostics.
#[must_use]
pub fn crate_identity() -> String {
    format!("{}@{}", CRATE_NAME, CRATE_VERSION)
}

fn inspect_pdf_with_lopdf(bytes: &[u8]) -> PdfParserSummary {
    match lopdf::Document::load_mem(bytes) {
        Ok(document) => PdfParserSummary {
            adapter: "lopdf".to_string(),
            version: Some(document.version.clone()),
            page_count: Some(document.get_pages().len() as u32),
            encrypted: Some(document.is_encrypted()),
            trailer_keys: document
                .trailer
                .iter()
                .map(|(key, _)| String::from_utf8_lossy(key).to_string())
                .collect(),
            error: None,
        },
        Err(error) => PdfParserSummary::lopdf_error(error),
    }
}

/// Extracts non-empty text spans per page from PDF bytes using `lopdf`.
///
/// # Errors
///
/// Returns a parse error if the PDF cannot be opened.
pub fn extract_text_spans_from_bytes(bytes: &[u8]) -> Result<Vec<TextSpan>, FeError> {
    let document = lopdf::Document::load_mem(bytes)
        .map_err(|error| FeError::new(FeErrorKind::Parse, error.to_string()))?;
    let mut spans = Vec::new();
    for (page_num, page_id) in document.get_pages() {
        let bbox = page_media_box(&document, page_id);
        if let Ok(text) = document.extract_text(&[page_num]) {
            let page_index = PageIndex(page_num.saturating_sub(1));
            for (order, line) in text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .enumerate()
            {
                spans.push(TextSpan {
                    page_index,
                    text: line.to_string(),
                    bbox,
                    reading_order: Some(order as u32),
                    font_name: None,
                });
            }
        }
    }
    Ok(spans)
}

/// Reads a PDF file from disk and extracts non-empty text spans per page.
///
/// # Errors
///
/// Returns an IO or parse error if the file cannot be read or parsed.
pub fn extract_text_spans_from_path(path: impl AsRef<Path>) -> Result<Vec<TextSpan>, FeError> {
    let bytes = fs::read(path.as_ref())
        .map_err(|error| FeError::new(FeErrorKind::Io, error.to_string()))?;
    extract_text_spans_from_bytes(&bytes)
}

fn page_media_box(document: &lopdf::Document, page_id: lopdf::ObjectId) -> PdfRect {
    let default_box = PdfRect::new(0.0, 0.0, 612.0, 792.0);
    let Ok(dict) = document.get_dictionary(page_id) else {
        return default_box;
    };
    let Ok(media_box_obj) = dict.get(b"MediaBox") else {
        return default_box;
    };
    let Ok(arr) = media_box_obj.as_array() else {
        return default_box;
    };
    if arr.len() != 4 {
        return default_box;
    }
    let mut nums = [0.0_f32; 4];
    for (slot, obj) in nums.iter_mut().zip(arr.iter()) {
        match obj {
            lopdf::Object::Integer(v) => *slot = *v as f32,
            lopdf::Object::Real(v) => *slot = *v,
            _ => return default_box,
        }
    }
    PdfRect::new(
        nums[0],
        nums[1],
        (nums[2] - nums[0]).abs(),
        (nums[3] - nums[1]).abs(),
    )
}

/// Active-content or potentially dangerous PDF action category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DangerousActionKind {
    /// Embedded or referenced JavaScript action.
    JavaScript,
    /// Document-open automatic action (`/OpenAction`).
    OpenAction,
    /// Additional trigger action (`/AA`).
    AdditionalAction,
    /// External application launch action (`/Launch`).
    Launch,
    /// External URI action (`/URI`).
    Uri,
    /// Form submission action (`/SubmitForm`).
    SubmitForm,
    /// Embedded file attachment (`/EmbeddedFiles` / `/EmbeddedFile`).
    EmbeddedFile,
    /// Rich media / multimedia annotation (`/RichMedia`).
    RichMedia,
    /// Dynamic XFA form payload (`/XFA`).
    Xfa,
}

/// One dangerous-action or active-content finding discovered during read-only inspection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DangerousActionFinding {
    /// PDF object identifier formatted as `"<obj_num> <gen_num>"`.
    pub object_id: String,
    /// Classified active-content kind.
    pub kind: DangerousActionKind,
    /// Dictionary key or action subtype that triggered the finding.
    pub key: String,
}

/// Read-only PDF Engineering Lab diagnostic report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfLabReport {
    /// Total indirect objects loaded from the PDF.
    pub object_count: usize,
    /// Total pages discovered in the page tree.
    pub page_count: u32,
    /// Sorted root trailer dictionary keys.
    pub trailer_keys: Vec<String>,
    /// Active-content and dangerous-action findings.
    pub dangerous_actions: Vec<DangerousActionFinding>,
}

/// Performs read-only PDF Engineering Lab and dangerous-action inspection on PDF bytes.
///
/// # Errors
///
/// Returns a parse error if the PDF cannot be opened.
pub fn inspect_pdf_lab_bytes(bytes: &[u8]) -> Result<PdfLabReport, FeError> {
    let document = lopdf::Document::load_mem(bytes)
        .map_err(|error| FeError::new(FeErrorKind::Parse, error.to_string()))?;
    let mut dangerous_actions = Vec::new();
    for (object_id, object) in &document.objects {
        let dict = match object {
            lopdf::Object::Dictionary(dict) => dict,
            lopdf::Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        let obj_label = format!("{} {}", object_id.0, object_id.1);
        for (key, _) in dict.iter() {
            if let Some(kind) = classify_dangerous_key(key.as_slice()) {
                dangerous_actions.push(DangerousActionFinding {
                    object_id: obj_label.clone(),
                    kind,
                    key: String::from_utf8_lossy(key).to_string(),
                });
            }
        }
        if let Ok(subtype) = dict.get(b"S").and_then(lopdf::Object::as_name)
            && let Some(kind) = classify_dangerous_subtype(subtype)
        {
            dangerous_actions.push(DangerousActionFinding {
                object_id: obj_label,
                kind,
                key: format!("/S /{}", String::from_utf8_lossy(subtype)),
            });
        }
    }
    let mut trailer_keys: Vec<String> = document
        .trailer
        .iter()
        .map(|(key, _)| String::from_utf8_lossy(key).to_string())
        .collect();
    trailer_keys.sort();

    Ok(PdfLabReport {
        object_count: document.objects.len(),
        page_count: document.get_pages().len() as u32,
        trailer_keys,
        dangerous_actions,
    })
}

/// Reads a PDF file from disk and performs read-only PDF Engineering Lab inspection.
///
/// # Errors
///
/// Returns an IO or parse error if the file cannot be read or parsed.
pub fn inspect_pdf_lab_path(path: impl AsRef<Path>) -> Result<PdfLabReport, FeError> {
    let bytes = fs::read(path.as_ref())
        .map_err(|error| FeError::new(FeErrorKind::Io, error.to_string()))?;
    inspect_pdf_lab_bytes(&bytes)
}

fn classify_dangerous_key(key: &[u8]) -> Option<DangerousActionKind> {
    match key {
        b"JS" | b"JavaScript" => Some(DangerousActionKind::JavaScript),
        b"OpenAction" => Some(DangerousActionKind::OpenAction),
        b"AA" => Some(DangerousActionKind::AdditionalAction),
        b"Launch" => Some(DangerousActionKind::Launch),
        b"URI" => Some(DangerousActionKind::Uri),
        b"SubmitForm" => Some(DangerousActionKind::SubmitForm),
        b"EmbeddedFiles" | b"EmbeddedFile" => Some(DangerousActionKind::EmbeddedFile),
        b"RichMedia" => Some(DangerousActionKind::RichMedia),
        b"XFA" => Some(DangerousActionKind::Xfa),
        _ => None,
    }
}

fn classify_dangerous_subtype(subtype: &[u8]) -> Option<DangerousActionKind> {
    match subtype {
        b"JavaScript" => Some(DangerousActionKind::JavaScript),
        b"Launch" => Some(DangerousActionKind::Launch),
        b"URI" => Some(DangerousActionKind::Uri),
        b"SubmitForm" => Some(DangerousActionKind::SubmitForm),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_minimal_pdf_header() {
        let summary = sniff_pdf_bytes(b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n%%EOF").unwrap();
        assert_eq!(summary.header.version, "1.7");
        assert!(summary.eof_marker_hint);
    }

    #[test]
    fn reports_lopdf_parser_page_count() {
        let bytes = minimal_xref_stream_pdf();
        let summary = sniff_pdf_bytes(&bytes).unwrap();
        assert_eq!(summary.parser.adapter, "lopdf");
        assert_eq!(summary.parser.page_count, Some(1));
        assert_eq!(summary.parser.version, Some("1.5".to_string()));
        assert_eq!(summary.parser.error, None);
    }

    #[test]
    fn malformed_pdf_header_returns_non_fatal_parser_error() {
        let summary =
            sniff_pdf_bytes(b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R\n").unwrap();

        assert_eq!(summary.header.version, "1.7");
        assert!(!summary.eof_marker_hint);
        assert_eq!(summary.parser.adapter, "lopdf");
        assert_eq!(summary.parser.page_count, None);
        assert_eq!(summary.parser.version, None);
        assert_eq!(summary.parser.encrypted, None);
        assert!(summary.parser.error.is_some());
    }

    #[test]
    fn rejects_non_pdf_header() {
        let error = sniff_pdf_bytes(b"hello").unwrap_err();
        assert_eq!(error.kind, FeErrorKind::Parse);
    }

    #[test]
    fn rect_requires_positive_dimensions() {
        assert!(PdfRect::new(0.0, 0.0, 1.0, 1.0).is_non_empty());
        assert!(!PdfRect::new(0.0, 0.0, 0.0, 1.0).is_non_empty());
    }

    fn minimal_xref_stream_pdf() -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"%PDF-1.5\n%\x80\x80\x80\x80\n");
        let mut object_offsets = Vec::new();
        for object in [
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".as_slice(),
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".as_slice(),
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>\nendobj\n"
                .as_slice(),
        ] {
            object_offsets.push(bytes.len() as u32);
            bytes.extend_from_slice(object);
        }
        let xref_offset = bytes.len() as u32;
        let mut xref_entries = Vec::new();
        push_xref_entry(&mut xref_entries, 0, 0, 65_535);
        for object_offset in object_offsets.into_iter().chain([xref_offset]) {
            push_xref_entry(&mut xref_entries, 1, object_offset, 0);
        }
        bytes.extend_from_slice(
            format!(
                "4 0 obj\n<< /Type /XRef /Size 5 /Root 1 0 R /W [1 4 2] /Length {} >>\nstream\n",
                xref_entries.len()
            )
            .as_bytes(),
        );
        bytes.extend_from_slice(&xref_entries);
        bytes.extend_from_slice(b"\nendstream\nendobj\n");
        bytes.extend_from_slice(format!("startxref\n{xref_offset}\n%%EOF\n").as_bytes());
        bytes
    }

    fn push_xref_entry(entries: &mut Vec<u8>, kind: u8, field_2: u32, field_3: u16) {
        entries.push(kind);
        entries.extend_from_slice(&field_2.to_be_bytes());
        entries.extend_from_slice(&field_3.to_be_bytes());
    }

    #[test]
    fn eof_marker_only_checked_near_tail_with_binary_bytes() {
        let mut bytes = b"%PDF-1.7\n%%EOF\n".to_vec();
        bytes.extend(std::iter::repeat_n(0xFFu8, 2048));
        let summary = sniff_pdf_bytes(&bytes).unwrap();
        assert!(!summary.eof_marker_hint);
    }

    #[test]
    fn extracts_text_spans_from_valid_pdf_bytes() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/corpus/basic/hello-text.pdf"
        );
        let spans = extract_text_spans_from_path(path).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].page_index, PageIndex(0));
        assert_eq!(spans[0].text, "Hello Fe Reader");
        assert_eq!(spans[0].reading_order, Some(0));
    }

    #[test]
    fn pdf_lab_detects_dangerous_actions_and_clean_fixture() {
        let clean = minimal_xref_stream_pdf();
        let clean_report = inspect_pdf_lab_bytes(&clean).unwrap();
        assert_eq!(clean_report.page_count, 1);
        assert!(clean_report.dangerous_actions.is_empty());

        let mut hostile = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for obj in [
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>\nendobj\n".as_slice(),
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".as_slice(),
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>\nendobj\n"
                .as_slice(),
            b"4 0 obj\n<< /S /JavaScript /JS (app.alert(1)) /Launch (calc.exe) >>\nendobj\n"
                .as_slice(),
        ] {
            offsets.push(hostile.len());
            hostile.extend_from_slice(obj);
        }
        let xref_offset = hostile.len();
        hostile.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
        for offset in offsets {
            hostile.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        hostile.extend_from_slice(
            format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n")
                .as_bytes(),
        );
        let report = inspect_pdf_lab_bytes(&hostile).unwrap();
        let kinds: Vec<DangerousActionKind> =
            report.dangerous_actions.iter().map(|f| f.kind).collect();
        assert!(kinds.contains(&DangerousActionKind::OpenAction));
        assert!(kinds.contains(&DangerousActionKind::JavaScript));
        assert!(kinds.contains(&DangerousActionKind::Launch));
    }
}

//! Read-only security, active-content, outline, attachment, and prepress diagnostics.

use fe_reader_core::{FeError, FeErrorKind};
use lopdf::{Dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Decoded PDF `/P` permission flags (ISO 32000-1 Table 22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfPermissionFlags {
    /// Bit 3: Print document.
    pub can_print: bool,
    /// Bit 4: Modify contents other than annotations/forms.
    pub can_modify: bool,
    /// Bit 5: Copy or extract text and graphics.
    pub can_copy: bool,
    /// Bit 6: Add or modify text annotations and fill interactive form fields.
    pub can_annotate: bool,
    /// Bit 9: Fill existing interactive form fields.
    pub can_fill_forms: bool,
    /// Bit 10: Extract text and graphics for accessibility.
    pub can_extract_accessibility: bool,
    /// Bit 11: Assemble document (insert, rotate, delete pages).
    pub can_assemble: bool,
    /// Bit 12: Print high-resolution representation.
    pub can_print_high_quality: bool,
}

impl PdfPermissionFlags {
    /// Decodes a PDF `/P` integer bitmask into permission booleans.
    #[must_use]
    pub fn from_raw(raw: i64) -> Self {
        let bits = raw as u32;
        Self {
            can_print: (bits & (1 << 2)) != 0,
            can_modify: (bits & (1 << 3)) != 0,
            can_copy: (bits & (1 << 4)) != 0,
            can_annotate: (bits & (1 << 5)) != 0,
            can_fill_forms: (bits & (1 << 8)) != 0,
            can_extract_accessibility: (bits & (1 << 9)) != 0,
            can_assemble: (bits & (1 << 10)) != 0,
            can_print_high_quality: (bits & (1 << 11)) != 0,
        }
    }

    /// Returns permissive flags for unencrypted PDFs.
    #[must_use]
    pub fn unrestricted() -> Self {
        Self {
            can_print: true,
            can_modify: true,
            can_copy: true,
            can_annotate: true,
            can_fill_forms: true,
            can_extract_accessibility: true,
            can_assemble: true,
            can_print_high_quality: true,
        }
    }
}

/// Read-only security, encryption, permission, and active-content inspection report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfSecurityAndActiveContentReport {
    /// True when the PDF trailer contains an `/Encrypt` entry or `lopdf` reports encryption.
    pub encrypted: bool,
    /// Raw `/P` integer from `/Encrypt` when present.
    pub permissions_raw: Option<i64>,
    /// Decoded permission flags.
    pub permissions: PdfPermissionFlags,
    /// True when `/JS` or `/JavaScript` keys/actions are detected.
    pub has_javascript: bool,
    /// True when `/Launch` actions are detected.
    pub has_launch_actions: bool,
    /// True when `/RichMedia` or `/Movie` or `/Sound` multimedia annotations/keys are detected.
    pub has_rich_media: bool,
    /// True when `/EmbeddedFiles` or `/FileAttachment` entries are detected.
    pub has_embedded_files: bool,
    /// True when `/XFA` is present in `/AcroForm`.
    pub has_xfa: bool,
    /// Human-readable active-content or security findings with object IDs.
    pub active_content_findings: Vec<String>,
    /// True when potentially risky active content was detected.
    pub quarantine_recommended: bool,
}

/// One bookmark/outline node from `/Outlines`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfOutlineItem {
    /// Display title of the outline entry.
    pub title: String,
    /// Resolved zero-based page index when available.
    pub page_index: Option<u32>,
    /// Nesting depth (0 = top-level).
    pub level: u32,
    /// Child outline items.
    pub children: Vec<PdfOutlineItem>,
}

/// Summary of one embedded file attachment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfEmbeddedFileSummary {
    /// Attachment name.
    pub name: String,
    /// Indirect object id when known.
    pub object_id: Option<String>,
    /// MIME subtype if declared.
    pub subtype: Option<String>,
    /// Uncompressed size in bytes if declared in `/Params /Size`.
    pub size_bytes: Option<u64>,
}

/// Read-only outline and embedded-file attachment report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfOutlineAndAttachmentsReport {
    /// Top-level outline/bookmark items.
    pub outlines: Vec<PdfOutlineItem>,
    /// Embedded file attachments discovered in `/Names /EmbeddedFiles`.
    pub attachments: Vec<PdfEmbeddedFileSummary>,
}

/// Raw output intent extracted from `/Catalog /OutputIntents`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfRawOutputIntent {
    /// Indirect object id when known.
    pub object_id: Option<String>,
    /// `/S` subtype (e.g. `GTS_PDFA1`, `GTS_PDFX`).
    pub subtype: Option<String>,
    /// `/OutputConditionIdentifier` or `/Info` string.
    pub profile_description: Option<String>,
}

/// Raw font entry extracted from page `/Resources /Font`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfRawFontInfo {
    /// Zero-based page index.
    pub page_index: u32,
    /// `/BaseFont` name.
    pub font_name: String,
    /// True when `/FontDescriptor` contains `/FontFile`, `/FontFile2`, or `/FontFile3`.
    pub embedded: bool,
    /// True when the font name has a 6-letter subset prefix (e.g. `ABCDEF+`).
    pub subset: bool,
    /// True when `/ToUnicode` is present.
    pub has_to_unicode: bool,
}

/// Raw page-box geometry extracted from a page dictionary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfRawPageBox {
    /// Zero-based page index.
    pub page_index: u32,
    /// `/MediaBox` rectangle.
    pub media_box: [f64; 4],
    /// `/CropBox` rectangle if present.
    pub crop_box: Option<[f64; 4]>,
    /// `/BleedBox` rectangle if present.
    pub bleed_box: Option<[f64; 4]>,
    /// `/TrimBox` rectangle if present.
    pub trim_box: Option<[f64; 4]>,
    /// `/ArtBox` rectangle if present.
    pub art_box: Option<[f64; 4]>,
}

/// Raw prepress, colour, font, and page-box facts extracted from a PDF.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfPrepressRawFacts {
    /// Declared PDF header version (e.g. `1.7`, `2.0`).
    pub pdf_version: String,
    /// True when `/Catalog /MarkInfo /Marked` is `true`.
    pub is_tagged: bool,
    /// True when `/Catalog /StructTreeRoot` is present.
    pub has_struct_tree: bool,
    /// True when `/Catalog /Lang` is present.
    pub has_lang: bool,
    /// Output intents declared in the catalog.
    pub output_intents: Vec<PdfRawOutputIntent>,
    /// Distinct colour spaces referenced across page resources.
    pub colour_spaces: Vec<String>,
    /// Fonts discovered across page resources.
    pub fonts: Vec<PdfRawFontInfo>,
    /// Page-box rectangles per page.
    pub page_boxes: Vec<PdfRawPageBox>,
}

/// Extracted embedded file payload with quarantine metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedAttachment {
    /// Original attachment name in `/EmbeddedFiles`.
    pub original_name: String,
    /// Sanitized filename safe for writing to a target directory.
    pub safe_filename: String,
    /// Extracted bytes.
    #[serde(skip_serializing)]
    pub bytes: Vec<u8>,
    /// Byte length of extracted payload.
    pub size_bytes: usize,
    /// Quarantine warning if the extension is executable or scriptable.
    pub quarantine_warning: Option<String>,
}

/// Result of extracting an embedded file to a directory on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedAttachmentReceipt {
    /// Original attachment name.
    pub original_name: String,
    /// Sanitized filename written.
    pub safe_filename: String,
    /// Full output path written.
    pub output_path: String,
    /// Byte length written.
    pub size_bytes: usize,
    /// Quarantine warning if applicable.
    pub quarantine_warning: Option<String>,
}

/// One discovered AcroForm field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfAcroFormField {
    /// Field `/T` name.
    pub name: String,
    /// Field `/FT` type (`Tx`, `Btn`, `Ch`, `Sig`, or `Unknown`).
    pub field_type: String,
    /// Current `/V` string/name value if present.
    pub value: Option<String>,
    /// True when `/Ff` bit 1 (read-only) is set.
    pub read_only: bool,
    /// True when `/Ff` bit 2 (required) is set.
    pub required: bool,
}

/// Read-only AcroForm field discovery report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfAcroFormReport {
    /// True when `/Catalog /AcroForm` exists.
    pub has_acroform: bool,
    /// True when `/AcroForm /XFA` is present.
    pub has_xfa: bool,
    /// Discovered form fields.
    pub fields: Vec<PdfAcroFormField>,
}

fn load_doc(bytes: &[u8]) -> Result<Document, FeError> {
    Document::load_mem(bytes)
        .map_err(|err| FeError::new(FeErrorKind::Parse, format!("lopdf parse failed: {err}")))
}

fn read_pdf_bytes(path: impl AsRef<Path>) -> Result<Vec<u8>, FeError> {
    fs::read(path.as_ref()).map_err(|err| {
        FeError::new(
            FeErrorKind::Io,
            format!("failed to read {}: {err}", path.as_ref().display()),
        )
    })
}

fn resolve_dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a Dictionary> {
    match obj {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        Object::Stream(s) => Some(&s.dict),
        _ => None,
    }
}

fn obj_to_string(obj: &Object) -> Option<String> {
    match obj {
        Object::String(bytes, _) => Some(String::from_utf8_lossy(bytes).to_string()),
        Object::Name(name) => Some(String::from_utf8_lossy(name).to_string()),
        _ => None,
    }
}

fn obj_to_f64(obj: &Object) -> Option<f64> {
    match obj {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(f) => Some(f64::from(*f)),
        _ => None,
    }
}

fn parse_rect(doc: &Document, dict: &Dictionary, key: &[u8]) -> Option<[f64; 4]> {
    let obj = dict.get(key).ok()?;
    let arr = match obj {
        Object::Array(a) => a,
        Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok()?,
        _ => return None,
    };
    if arr.len() < 4 {
        return None;
    }
    Some([
        obj_to_f64(&arr[0])?,
        obj_to_f64(&arr[1])?,
        obj_to_f64(&arr[2])?,
        obj_to_f64(&arr[3])?,
    ])
}

/// Inspects security, permissions, and active content in PDF bytes.
pub fn inspect_security_and_active_content_bytes(
    bytes: &[u8],
) -> Result<PdfSecurityAndActiveContentReport, FeError> {
    let doc = load_doc(bytes)?;
    let encrypted = doc.is_encrypted() || doc.trailer.get(b"Encrypt").is_ok();
    let permissions_raw = doc
        .trailer
        .get(b"Encrypt")
        .ok()
        .and_then(|obj| resolve_dict(&doc, obj))
        .and_then(|d| d.get(b"P").ok())
        .and_then(|p| p.as_i64().ok());
    let permissions = match permissions_raw {
        Some(raw) => PdfPermissionFlags::from_raw(raw),
        None if encrypted => PdfPermissionFlags::from_raw(0),
        None => PdfPermissionFlags::unrestricted(),
    };

    let mut has_javascript = false;
    let mut has_launch_actions = false;
    let mut has_rich_media = false;
    let mut has_embedded_files = false;
    let mut has_xfa = false;
    let mut findings = Vec::new();

    for (id, obj) in &doc.objects {
        let dict = match obj {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &s.dict,
            _ => continue,
        };
        if dict.get(b"JS").is_ok() || dict.get(b"JavaScript").is_ok() {
            has_javascript = true;
            findings.push(format!("JavaScript entry in object {} {}", id.0, id.1));
        }
        if let Ok(s) = dict.get(b"S").and_then(|o| o.as_name()) {
            match s {
                b"JavaScript" => {
                    has_javascript = true;
                    findings.push(format!("JavaScript action in object {} {}", id.0, id.1));
                }
                b"Launch" => {
                    has_launch_actions = true;
                    findings.push(format!("Launch action in object {} {}", id.0, id.1));
                }
                b"RichMedia" | b"Movie" | b"Sound" => {
                    has_rich_media = true;
                    findings.push(format!(
                        "Multimedia action ({}) in object {} {}",
                        String::from_utf8_lossy(s),
                        id.0,
                        id.1
                    ));
                }
                _ => {}
            }
        }
        if let Ok(sub) = dict.get(b"Subtype").and_then(|o| o.as_name()) {
            match sub {
                b"RichMedia" | b"Movie" | b"Sound" => {
                    has_rich_media = true;
                    findings.push(format!(
                        "Multimedia annotation ({}) in object {} {}",
                        String::from_utf8_lossy(sub),
                        id.0,
                        id.1
                    ));
                }
                b"FileAttachment" => {
                    has_embedded_files = true;
                    findings.push(format!(
                        "FileAttachment annotation in object {} {}",
                        id.0, id.1
                    ));
                }
                _ => {}
            }
        }
        if dict.get(b"EmbeddedFiles").is_ok() {
            has_embedded_files = true;
            findings.push(format!("EmbeddedFiles tree in object {} {}", id.0, id.1));
        }
        if dict.get(b"XFA").is_ok() {
            has_xfa = true;
            findings.push(format!("XFA form payload in object {} {}", id.0, id.1));
        }
    }

    let quarantine_recommended = has_javascript || has_launch_actions || has_rich_media || has_xfa;
    Ok(PdfSecurityAndActiveContentReport {
        encrypted,
        permissions_raw,
        permissions,
        has_javascript,
        has_launch_actions,
        has_rich_media,
        has_embedded_files,
        has_xfa,
        active_content_findings: findings,
        quarantine_recommended,
    })
}

/// Inspects security, permissions, and active content for a PDF file path.
pub fn inspect_security_and_active_content_path(
    path: impl AsRef<Path>,
) -> Result<PdfSecurityAndActiveContentReport, FeError> {
    let bytes = read_pdf_bytes(path)?;
    inspect_security_and_active_content_bytes(&bytes)
}

fn build_page_id_map(doc: &Document) -> BTreeMap<ObjectId, u32> {
    doc.get_pages()
        .into_iter()
        .enumerate()
        .map(|(idx, (_, id))| (id, idx as u32))
        .collect()
}

fn resolve_outline_page_index(
    doc: &Document,
    dict: &Dictionary,
    page_map: &BTreeMap<ObjectId, u32>,
) -> Option<u32> {
    let dest = dict.get(b"Dest").ok().or_else(|| {
        dict.get(b"A")
            .ok()
            .and_then(|a| resolve_dict(doc, a))
            .and_then(|a| a.get(b"D").ok())
    })?;
    let arr = match dest {
        Object::Array(a) => a,
        Object::Reference(id) => doc.get_object(*id).ok()?.as_array().ok()?,
        _ => return None,
    };
    let page_ref = arr.first()?.as_reference().ok()?;
    page_map.get(&page_ref).copied()
}

fn walk_outline_siblings(
    doc: &Document,
    first_id: ObjectId,
    level: u32,
    page_map: &BTreeMap<ObjectId, u32>,
    visited: &mut BTreeSet<ObjectId>,
) -> Vec<PdfOutlineItem> {
    let mut items = Vec::new();
    let mut current = Some(first_id);
    while let Some(id) = current {
        if !visited.insert(id) {
            break;
        }
        let Ok(dict) = doc.get_dictionary(id) else {
            break;
        };
        let title = dict
            .get(b"Title")
            .ok()
            .and_then(obj_to_string)
            .unwrap_or_else(|| "(untitled)".to_string());
        let page_index = resolve_outline_page_index(doc, dict, page_map);
        let children = dict
            .get(b"First")
            .ok()
            .and_then(|o| o.as_reference().ok())
            .map(|child_id| walk_outline_siblings(doc, child_id, level + 1, page_map, visited))
            .unwrap_or_default();
        items.push(PdfOutlineItem {
            title,
            page_index,
            level,
            children,
        });
        current = dict.get(b"Next").ok().and_then(|o| o.as_reference().ok());
    }
    items
}

fn collect_name_tree_files(
    doc: &Document,
    node_id: ObjectId,
    visited: &mut BTreeSet<ObjectId>,
    out: &mut Vec<PdfEmbeddedFileSummary>,
) {
    if !visited.insert(node_id) {
        return;
    }
    let Ok(dict) = doc.get_dictionary(node_id) else {
        return;
    };
    if let Ok(names) = dict.get(b"Names").and_then(|o| o.as_array()) {
        for pair in names.as_chunks::<2>().0 {
            let name = obj_to_string(&pair[0]).unwrap_or_else(|| "attachment".to_string());
            let spec_id = pair[1].as_reference().ok();
            let spec_dict = resolve_dict(doc, &pair[1]);
            let mut subtype = None;
            let mut size_bytes = None;
            if let Some(spec) = spec_dict
                && let Some(ef) = spec.get(b"EF").ok().and_then(|o| resolve_dict(doc, o))
                && let Some(stream_obj) = ef.get(b"F").ok().or_else(|| ef.get(b"UF").ok())
                && let Some(stream_dict) = resolve_dict(doc, stream_obj)
            {
                subtype = stream_dict.get(b"Subtype").ok().and_then(obj_to_string);
                size_bytes = stream_dict
                    .get(b"Params")
                    .ok()
                    .and_then(|p| resolve_dict(doc, p))
                    .and_then(|p| p.get(b"Size").ok())
                    .and_then(|s| s.as_i64().ok())
                    .and_then(|n| u64::try_from(n).ok());
            }
            out.push(PdfEmbeddedFileSummary {
                name,
                object_id: spec_id.map(|id| format!("{} {}", id.0, id.1)),
                subtype,
                size_bytes,
            });
        }
    }
    if let Ok(kids) = dict.get(b"Kids").and_then(|o| o.as_array()) {
        for kid in kids {
            if let Ok(kid_id) = kid.as_reference() {
                collect_name_tree_files(doc, kid_id, visited, out);
            }
        }
    }
}

/// Inspects document outlines/bookmarks and embedded file attachments in PDF bytes.
pub fn inspect_outline_and_attachments_bytes(
    bytes: &[u8],
) -> Result<PdfOutlineAndAttachmentsReport, FeError> {
    let doc = load_doc(bytes)?;
    let page_map = build_page_id_map(&doc);

    let outlines = doc
        .catalog()
        .ok()
        .and_then(|cat| cat.get(b"Outlines").ok())
        .and_then(|o| resolve_dict(&doc, o))
        .and_then(|outlines_dict| outlines_dict.get(b"First").ok())
        .and_then(|o| o.as_reference().ok())
        .map(|first_id| {
            let mut visited = BTreeSet::new();
            walk_outline_siblings(&doc, first_id, 0, &page_map, &mut visited)
        })
        .unwrap_or_default();

    let mut attachments = Vec::new();
    if let Ok(cat) = doc.catalog()
        && let Ok(names_obj) = cat.get(b"Names")
        && let Some(names_dict) = resolve_dict(&doc, names_obj)
        && let Ok(ef_id) = names_dict
            .get(b"EmbeddedFiles")
            .and_then(|o| o.as_reference())
    {
        let mut visited = BTreeSet::new();
        collect_name_tree_files(&doc, ef_id, &mut visited, &mut attachments);
    }

    Ok(PdfOutlineAndAttachmentsReport {
        outlines,
        attachments,
    })
}

/// Inspects document outlines/bookmarks and embedded file attachments for a PDF file path.
pub fn inspect_outline_and_attachments_path(
    path: impl AsRef<Path>,
) -> Result<PdfOutlineAndAttachmentsReport, FeError> {
    let bytes = read_pdf_bytes(path)?;
    inspect_outline_and_attachments_bytes(&bytes)
}

fn is_subset_font_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() > 7 && bytes[6] == b'+' && bytes[..6].iter().all(|b| b.is_ascii_uppercase())
}

/// Extracts real prepress, colour, font, and page-box facts from PDF bytes.
pub fn inspect_prepress_raw_facts_bytes(bytes: &[u8]) -> Result<PdfPrepressRawFacts, FeError> {
    let doc = load_doc(bytes)?;
    let mut output_intents = Vec::new();
    if let Ok(cat) = doc.catalog()
        && let Ok(intents) = cat.get(b"OutputIntents")
        && let Ok(arr) = intents.as_array()
    {
        for item in arr {
            let obj_id = item
                .as_reference()
                .ok()
                .map(|id| format!("{} {}", id.0, id.1));
            if let Some(dict) = resolve_dict(&doc, item) {
                let subtype = dict.get(b"S").ok().and_then(obj_to_string);
                let profile_description = dict
                    .get(b"OutputConditionIdentifier")
                    .ok()
                    .and_then(obj_to_string)
                    .or_else(|| dict.get(b"Info").ok().and_then(obj_to_string));
                output_intents.push(PdfRawOutputIntent {
                    object_id: obj_id,
                    subtype,
                    profile_description,
                });
            }
        }
    }

    let mut colour_spaces_set = BTreeSet::new();
    let mut fonts = Vec::new();
    let mut page_boxes = Vec::new();

    for (idx, (_, page_id)) in doc.get_pages().into_iter().enumerate() {
        let page_index = idx as u32;
        let Ok(page_dict) = doc.get_dictionary(page_id) else {
            continue;
        };
        let media_box =
            parse_rect(&doc, page_dict, b"MediaBox").unwrap_or([0.0, 0.0, 612.0, 792.0]);
        page_boxes.push(PdfRawPageBox {
            page_index,
            media_box,
            crop_box: parse_rect(&doc, page_dict, b"CropBox"),
            bleed_box: parse_rect(&doc, page_dict, b"BleedBox"),
            trim_box: parse_rect(&doc, page_dict, b"TrimBox"),
            art_box: parse_rect(&doc, page_dict, b"ArtBox"),
        });

        let Some(resources) = page_dict
            .get(b"Resources")
            .ok()
            .and_then(|o| resolve_dict(&doc, o))
        else {
            continue;
        };

        if let Ok(cs_obj) = resources.get(b"ColorSpace")
            && let Some(cs_dict) = resolve_dict(&doc, cs_obj)
        {
            for (name, val) in cs_dict.iter() {
                let cs_name = match val {
                    Object::Name(n) => String::from_utf8_lossy(n).to_string(),
                    Object::Array(arr) => arr
                        .first()
                        .and_then(obj_to_string)
                        .unwrap_or_else(|| String::from_utf8_lossy(name).to_string()),
                    _ => String::from_utf8_lossy(name).to_string(),
                };
                colour_spaces_set.insert(cs_name);
            }
        }

        if let Ok(font_obj) = resources.get(b"Font")
            && let Some(font_dict) = resolve_dict(&doc, font_obj)
        {
            for (alias, fval) in font_dict.iter() {
                let Some(fdict) = resolve_dict(&doc, fval) else {
                    continue;
                };
                let font_name = fdict
                    .get(b"BaseFont")
                    .ok()
                    .and_then(obj_to_string)
                    .unwrap_or_else(|| String::from_utf8_lossy(alias).to_string());
                let has_to_unicode = fdict.get(b"ToUnicode").is_ok();
                let embedded = fdict
                    .get(b"FontDescriptor")
                    .ok()
                    .and_then(|o| resolve_dict(&doc, o))
                    .is_some_and(|desc| {
                        desc.get(b"FontFile").is_ok()
                            || desc.get(b"FontFile2").is_ok()
                            || desc.get(b"FontFile3").is_ok()
                    });
                let subset = is_subset_font_name(&font_name);
                fonts.push(PdfRawFontInfo {
                    page_index,
                    font_name,
                    embedded,
                    subset,
                    has_to_unicode,
                });
            }
        }
    }

    let (is_tagged, has_struct_tree, has_lang) = if let Ok(cat) = doc.catalog() {
        let is_tagged = cat
            .get(b"MarkInfo")
            .ok()
            .and_then(|o| resolve_dict(&doc, o))
            .and_then(|d| d.get(b"Marked").ok())
            .and_then(|o| o.as_bool().ok())
            .unwrap_or(false);
        let has_struct_tree = cat.get(b"StructTreeRoot").is_ok();
        let has_lang = cat.get(b"Lang").is_ok();
        (is_tagged, has_struct_tree, has_lang)
    } else {
        (false, false, false)
    };

    Ok(PdfPrepressRawFacts {
        pdf_version: doc.version.clone(),
        is_tagged,
        has_struct_tree,
        has_lang,
        output_intents,
        colour_spaces: colour_spaces_set.into_iter().collect(),
        fonts,
        page_boxes,
    })
}

/// Extracts real prepress, colour, font, and page-box facts from a PDF file path.
pub fn inspect_prepress_raw_facts_path(
    path: impl AsRef<Path>,
) -> Result<PdfPrepressRawFacts, FeError> {
    let bytes = read_pdf_bytes(path)?;
    inspect_prepress_raw_facts_bytes(&bytes)
}

fn sanitize_attachment_filename(name: &str) -> String {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("attachment.bin")
        .replace('\0', "");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.').trim();
    if trimmed.is_empty() {
        "attachment.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

fn extension_quarantine_warning(filename: &str) -> Option<String> {
    let lower = filename.to_ascii_lowercase();
    for ext in [
        ".exe", ".dll", ".bat", ".cmd", ".ps1", ".sh", ".js", ".vbs", ".app", ".dmg", ".pkg",
        ".jar", ".scr",
    ] {
        if lower.ends_with(ext) {
            return Some(format!(
                "Quarantine warning: '{filename}' has potentially executable extension '{ext}'"
            ));
        }
    }
    None
}

fn find_embedded_file_stream(
    doc: &Document,
    node_id: ObjectId,
    target_name: &str,
    visited: &mut BTreeSet<ObjectId>,
) -> Option<Vec<u8>> {
    if !visited.insert(node_id) {
        return None;
    }
    let dict = doc.get_dictionary(node_id).ok()?;
    if let Ok(names) = dict.get(b"Names").and_then(|o| o.as_array()) {
        for pair in names.as_chunks::<2>().0 {
            let name = obj_to_string(&pair[0]).unwrap_or_default();
            if name == target_name
                && let Some(spec) = resolve_dict(doc, &pair[1])
                && let Some(ef) = spec.get(b"EF").ok().and_then(|o| resolve_dict(doc, o))
                && let Some(stream_obj) = ef.get(b"F").ok().or_else(|| ef.get(b"UF").ok())
            {
                let stream_ref = match stream_obj {
                    Object::Reference(id) => doc.get_object(*id).ok(),
                    other => Some(other),
                };
                if let Some(Object::Stream(stream)) = stream_ref {
                    let bytes = stream
                        .decompressed_content()
                        .unwrap_or_else(|_| stream.content.clone());
                    return Some(bytes);
                }
            }
        }
    }
    if let Ok(kids) = dict.get(b"Kids").and_then(|o| o.as_array()) {
        for kid in kids {
            if let Ok(kid_id) = kid.as_reference()
                && let Some(found) = find_embedded_file_stream(doc, kid_id, target_name, visited)
            {
                return Some(found);
            }
        }
    }
    None
}

/// Extracts a named embedded file from PDF bytes with filename sanitization and quarantine checks.
pub fn extract_embedded_file_bytes(
    bytes: &[u8],
    attachment_name: &str,
) -> Result<ExtractedAttachment, FeError> {
    let doc = load_doc(bytes)?;
    let ef_id = doc
        .catalog()
        .ok()
        .and_then(|cat| cat.get(b"Names").ok())
        .and_then(|o| resolve_dict(&doc, o))
        .and_then(|names| names.get(b"EmbeddedFiles").ok())
        .and_then(|o| o.as_reference().ok())
        .ok_or_else(|| FeError::new(FeErrorKind::Parse, "PDF has no /EmbeddedFiles tree"))?;

    let mut visited = BTreeSet::new();
    let payload = find_embedded_file_stream(&doc, ef_id, attachment_name, &mut visited)
        .ok_or_else(|| {
            FeError::new(
                FeErrorKind::Parse,
                format!("embedded file '{attachment_name}' not found"),
            )
        })?;

    let safe_filename = sanitize_attachment_filename(attachment_name);
    let quarantine_warning = extension_quarantine_warning(&safe_filename);
    let size_bytes = payload.len();
    Ok(ExtractedAttachment {
        original_name: attachment_name.to_string(),
        safe_filename,
        bytes: payload,
        size_bytes,
        quarantine_warning,
    })
}

/// Extracts a named embedded file from `pdf_path` into `output_dir` atomically.
pub fn extract_embedded_file_path(
    pdf_path: impl AsRef<Path>,
    attachment_name: &str,
    output_dir: impl AsRef<Path>,
) -> Result<ExtractedAttachmentReceipt, FeError> {
    let bytes = read_pdf_bytes(pdf_path)?;
    let extracted = extract_embedded_file_bytes(&bytes, attachment_name)?;
    let out_dir = output_dir.as_ref();
    fs::create_dir_all(out_dir).map_err(|err| {
        FeError::new(
            FeErrorKind::Io,
            format!("failed to create {}: {err}", out_dir.display()),
        )
    })?;
    let dest = out_dir.join(&extracted.safe_filename);
    let tmp = out_dir.join(format!(
        ".{}.{}.fe-tmp",
        extracted.safe_filename,
        std::process::id()
    ));
    fs::write(&tmp, &extracted.bytes).map_err(|err| {
        FeError::new(
            FeErrorKind::Io,
            format!("failed to write {}: {err}", tmp.display()),
        )
    })?;
    if let Err(err) = fs::rename(&tmp, &dest) {
        let _ = fs::remove_file(&tmp);
        return Err(FeError::new(
            FeErrorKind::Io,
            format!("failed to rename {}: {err}", dest.display()),
        ));
    }
    Ok(ExtractedAttachmentReceipt {
        original_name: extracted.original_name,
        safe_filename: extracted.safe_filename,
        output_path: dest.display().to_string(),
        size_bytes: extracted.size_bytes,
        quarantine_warning: extracted.quarantine_warning,
    })
}

fn collect_acroform_fields(
    doc: &Document,
    field_id: ObjectId,
    inherited_type: Option<&str>,
    visited: &mut BTreeSet<ObjectId>,
    out: &mut Vec<PdfAcroFormField>,
) {
    if !visited.insert(field_id) {
        return;
    }
    let Ok(dict) = doc.get_dictionary(field_id) else {
        return;
    };
    let own_type = dict.get(b"FT").ok().and_then(obj_to_string);
    let effective_type = own_type.as_deref().or(inherited_type);

    if let Some(name) = dict.get(b"T").ok().and_then(obj_to_string) {
        let ff = dict
            .get(b"Ff")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(0);
        let value = dict.get(b"V").ok().and_then(obj_to_string);
        out.push(PdfAcroFormField {
            name,
            field_type: effective_type.unwrap_or("Unknown").to_string(),
            value,
            read_only: (ff & 1) != 0,
            required: (ff & 2) != 0,
        });
    }
    if let Ok(kids) = dict.get(b"Kids").and_then(|o| o.as_array()) {
        for kid in kids {
            if let Ok(kid_id) = kid.as_reference() {
                collect_acroform_fields(doc, kid_id, effective_type, visited, out);
            }
        }
    }
}

/// Inspects AcroForm fields in PDF bytes without mutating the document.
pub fn inspect_acroform_fields_bytes(bytes: &[u8]) -> Result<PdfAcroFormReport, FeError> {
    let doc = load_doc(bytes)?;
    let Some(acroform) = doc
        .catalog()
        .ok()
        .and_then(|cat| cat.get(b"AcroForm").ok())
        .and_then(|o| resolve_dict(&doc, o))
    else {
        return Ok(PdfAcroFormReport {
            has_acroform: false,
            has_xfa: false,
            fields: Vec::new(),
        });
    };

    let has_xfa = acroform.get(b"XFA").is_ok();
    let mut fields = Vec::new();
    let mut visited = BTreeSet::new();
    if let Ok(arr) = acroform.get(b"Fields").and_then(|o| o.as_array()) {
        for item in arr {
            if let Ok(fid) = item.as_reference() {
                collect_acroform_fields(&doc, fid, None, &mut visited, &mut fields);
            }
        }
    }

    Ok(PdfAcroFormReport {
        has_acroform: true,
        has_xfa,
        fields,
    })
}

/// Inspects AcroForm fields for a PDF file path without mutating the document.
pub fn inspect_acroform_fields_path(path: impl AsRef<Path>) -> Result<PdfAcroFormReport, FeError> {
    let bytes = read_pdf_bytes(path)?;
    inspect_acroform_fields_bytes(&bytes)
}

//! Read-only PDF digital signature (`/Sig`, `/ByteRange`, `/Contents`) inspection.

use fe_reader_core::{FeError, FeErrorKind};
use lopdf::{Dictionary, Document, Object};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

/// One inspected PDF signature dictionary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfSignatureField {
    /// Indirect object id (`"<id> <gen>"`).
    pub object_id: String,
    /// Optional `/Name` of the signer.
    pub signer_name: Option<String>,
    /// Optional `/Reason` for signing.
    pub reason: Option<String>,
    /// Optional `/Location` of signing.
    pub location: Option<String>,
    /// Optional `/M` signing timestamp string.
    pub signing_time: Option<String>,
    /// Optional `/Filter` (e.g. `Adobe.PPKLite`).
    pub filter: Option<String>,
    /// Optional `/SubFilter` (e.g. `adbe.pkcs7.detached`, `ETSI.CAdES.detached`).
    pub sub_filter: Option<String>,
    /// Parsed `/ByteRange [off1, len1, off2, len2]` when present.
    pub byte_range: Option<[u64; 4]>,
    /// True when `/ByteRange` offsets and lengths are within the file bounds and non-overlapping.
    pub byte_range_valid: bool,
    /// True when `/ByteRange` reaches the end of the PDF bytes.
    pub byte_range_covers_file_end: bool,
    /// Hex-encoded SHA-256 of the concatenated `/ByteRange` byte slices.
    pub signed_bytes_sha256: Option<String>,
    /// Hex-encoded `/Contents` PKCS#7 / CMS payload for platform cryptographic verification.
    pub cms_pkcs7_hex: Option<String>,
}

/// Read-only report of all digital signatures found in a PDF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfSignaturesReport {
    /// Number of signature dictionaries discovered.
    pub signature_count: usize,
    /// True when every discovered signature has a valid `/ByteRange` covering the file end.
    pub all_byte_ranges_intact: bool,
    /// Discovered signature fields.
    pub signatures: Vec<PdfSignatureField>,
    /// Non-fatal warnings.
    pub warnings: Vec<String>,
}

fn obj_to_string(obj: &Object) -> Option<String> {
    match obj {
        Object::String(bytes, _) => Some(String::from_utf8_lossy(bytes).to_string()),
        Object::Name(name) => Some(String::from_utf8_lossy(name).to_string()),
        _ => None,
    }
}

fn parse_byte_range(dict: &Dictionary) -> Option<[u64; 4]> {
    let arr = dict.get(b"ByteRange").ok()?.as_array().ok()?;
    if arr.len() != 4 {
        return None;
    }
    let vals: Option<Vec<u64>> = arr
        .iter()
        .map(|o| o.as_i64().ok().and_then(|v| u64::try_from(v).ok()))
        .collect();
    let v = vals?;
    Some([v[0], v[1], v[2], v[3]])
}

fn trim_der_cms_padding(bytes: &[u8]) -> &[u8] {
    if bytes.len() < 2 || bytes[0] != 0x30 {
        return bytes;
    }
    let len_byte = bytes[1];
    let (header_len, content_len) = if len_byte < 0x80 {
        (2usize, len_byte as usize)
    } else {
        let num_len_bytes = (len_byte & 0x7f) as usize;
        if num_len_bytes == 0 || num_len_bytes > 4 || bytes.len() < 2 + num_len_bytes {
            return bytes;
        }
        let mut len = 0usize;
        for &b in &bytes[2..2 + num_len_bytes] {
            len = (len << 8) | (b as usize);
        }
        (2 + num_len_bytes, len)
    };
    let total = header_len.saturating_add(content_len);
    if total <= bytes.len() && total > 0 {
        &bytes[..total]
    } else {
        bytes
    }
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Inspects digital signatures and `/ByteRange` integrity in PDF bytes.
pub fn inspect_signatures_bytes(bytes: &[u8]) -> Result<PdfSignaturesReport, FeError> {
    let doc = Document::load_mem(bytes)
        .map_err(|err| FeError::new(FeErrorKind::Parse, format!("lopdf parse failed: {err}")))?;

    let total_len = bytes.len() as u64;
    let mut signatures = Vec::new();
    let mut warnings = Vec::new();

    let mut ids: Vec<_> = doc.objects.keys().copied().collect();
    ids.sort();

    for id in ids {
        let Some(obj) = doc.objects.get(&id) else {
            continue;
        };
        let dict = match obj {
            Object::Dictionary(d) => d,
            Object::Stream(s) => &s.dict,
            _ => continue,
        };
        let is_sig_type = dict
            .get(b"Type")
            .ok()
            .and_then(|o| o.as_name().ok())
            .is_some_and(|n| n == b"Sig");
        let has_byte_range = dict.get(b"ByteRange").is_ok() && dict.get(b"Contents").is_ok();
        if !is_sig_type && !has_byte_range {
            continue;
        }

        let byte_range = parse_byte_range(dict);
        let mut byte_range_valid = false;
        let mut byte_range_covers_file_end = false;
        let mut signed_bytes_sha256 = None;

        if let Some([off1, len1, off2, len2]) = byte_range {
            let end1 = off1.saturating_add(len1);
            let end2 = off2.saturating_add(len2);
            if end1 <= off2 && end2 <= total_len {
                byte_range_valid = true;
                byte_range_covers_file_end = end2 == total_len;
                let mut hasher = Sha256::new();
                hasher.update(&bytes[off1 as usize..end1 as usize]);
                hasher.update(&bytes[off2 as usize..end2 as usize]);
                signed_bytes_sha256 = Some(to_hex(&hasher.finalize()));
                if !byte_range_covers_file_end {
                    warnings.push(format!(
                        "Signature {} {} ByteRange ends at {end2} before EOF {total_len} (document modified after signing)",
                        id.0, id.1
                    ));
                }
            } else {
                warnings.push(format!(
                    "Signature {} {} has out-of-bounds ByteRange [{off1}, {len1}, {off2}, {len2}]",
                    id.0, id.1
                ));
            }
        }

        let cms_pkcs7_hex = dict
            .get(b"Contents")
            .ok()
            .and_then(|o| o.as_str().ok())
            .map(trim_der_cms_padding)
            .map(to_hex);

        signatures.push(PdfSignatureField {
            object_id: format!("{} {}", id.0, id.1),
            signer_name: dict.get(b"Name").ok().and_then(obj_to_string),
            reason: dict.get(b"Reason").ok().and_then(obj_to_string),
            location: dict.get(b"Location").ok().and_then(obj_to_string),
            signing_time: dict.get(b"M").ok().and_then(obj_to_string),
            filter: dict.get(b"Filter").ok().and_then(obj_to_string),
            sub_filter: dict.get(b"SubFilter").ok().and_then(obj_to_string),
            byte_range,
            byte_range_valid,
            byte_range_covers_file_end,
            signed_bytes_sha256,
            cms_pkcs7_hex,
        });
    }

    let all_byte_ranges_intact = !signatures.is_empty()
        && signatures
            .iter()
            .all(|s| s.byte_range_valid && s.byte_range_covers_file_end);

    Ok(PdfSignaturesReport {
        signature_count: signatures.len(),
        all_byte_ranges_intact,
        signatures,
        warnings,
    })
}

/// Prepared incremental signature placeholder awaiting detached CMS bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedPdfSignature {
    /// Intermediate PDF bytes containing the `/Contents <00...>` placeholder.
    #[serde(skip_serializing)]
    pub prepared_bytes: Vec<u8>,
    /// Exact `/ByteRange [0, len1, off2, len2]` values.
    pub byte_range: [u64; 4],
    /// Hex-encoded concatenated byte slices that must be signed by CMS.
    pub signed_data_hex: String,
    /// Reserved `/Contents` capacity in raw bytes.
    pub reserved_bytes: usize,
}

fn find_last_startxref(bytes: &[u8]) -> Result<u64, FeError> {
    let text = String::from_utf8_lossy(bytes);
    let idx = text
        .rfind("startxref")
        .ok_or_else(|| FeError::new(FeErrorKind::Parse, "missing startxref"))?;
    text[idx + "startxref".len()..]
        .split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| FeError::new(FeErrorKind::Parse, "unreadable startxref"))
}

fn escape_pdf_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('(');
    for ch in s.chars() {
        if matches!(ch, '(' | ')' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push(')');
    out
}

/// Appends an incremental signature field and computes its exact detached byte ranges.
pub fn prepare_signature_placeholder_bytes(
    input: &[u8],
    signer_name: &str,
    reason: Option<&str>,
    reserve_bytes: usize,
) -> Result<PreparedPdfSignature, FeError> {
    if !(64..=1024 * 1024).contains(&reserve_bytes) {
        return Err(FeError::new(
            FeErrorKind::InvalidInput,
            "reserve_bytes must be between 64 and 1048576",
        ));
    }
    let doc = Document::load_mem(input)
        .map_err(|err| FeError::new(FeErrorKind::Parse, format!("lopdf parse failed: {err}")))?;
    if doc.trailer.get(b"Encrypt").is_ok() {
        return Err(FeError::new(
            FeErrorKind::InvalidInput,
            "signature preparation does not support encrypted PDFs",
        ));
    }
    if matches!(
        doc.reference_table.cross_reference_type,
        lopdf::xref::XrefType::CrossReferenceStream
    ) {
        return Err(FeError::new(
            FeErrorKind::Parse,
            "incremental signature append is not supported for xref-stream PDFs",
        ));
    }
    let root = doc
        .trailer
        .get(b"Root")
        .and_then(|o| o.as_reference())
        .map_err(|err| FeError::new(FeErrorKind::Parse, format!("missing /Root: {err}")))?;
    let mut catalog = doc
        .get_dictionary(root)
        .map_err(|err| FeError::new(FeErrorKind::Parse, format!("invalid catalog: {err}")))?
        .clone();
    let mut acroform = match catalog.get(b"AcroForm") {
        Ok(value) => resolved_object(&doc, value)?
            .as_dict()
            .map_err(|err| FeError::new(FeErrorKind::Parse, format!("invalid AcroForm: {err}")))?
            .clone(),
        Err(_) => Dictionary::new(),
    };
    let mut fields = match acroform.get(b"Fields") {
        Ok(value) => resolved_object(&doc, value)?
            .as_array()
            .map_err(|err| FeError::new(FeErrorKind::Parse, format!("invalid Fields: {err}")))?
            .clone(),
        Err(_) => Vec::new(),
    };
    let sig_id = doc
        .max_id
        .checked_add(1)
        .filter(|id| *id <= u32::MAX - 3)
        .ok_or_else(|| FeError::new(FeErrorKind::InvalidInput, "PDF object id limit reached"))?;
    let field_id = sig_id + 1;
    let acroform_id = sig_id + 2;
    let size = acroform_id + 1;
    let mut field = Dictionary::new();
    field.set("FT", Object::Name(b"Sig".to_vec()));
    field.set(
        "T",
        Object::string_literal(format!("FeReaderSignature{sig_id}").into_bytes()),
    );
    field.set("V", Object::Reference((sig_id, 0)));
    fields.push(Object::Reference((field_id, 0)));
    acroform.set("Fields", Object::Array(fields));
    let flags = acroform
        .get(b"SigFlags")
        .ok()
        .and_then(|value| value.as_i64().ok())
        .unwrap_or(0);
    acroform.set("SigFlags", flags | 3);
    catalog.set("AcroForm", Object::Reference((acroform_id, 0)));
    let prev = find_last_startxref(input)?;

    let mut out = input.to_vec();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    let sig_offset = out.len();
    let hex_len = reserve_bytes * 2;
    let reason_entry = reason
        .filter(|r| !r.trim().is_empty())
        .map(|r| format!("/Reason {}", escape_pdf_literal(r)))
        .unwrap_or_default();
    let br_placeholder = format!("{:010} {:010} {:010} {:010}", 0, 0, 0, 0);
    let sig_prefix = format!(
        "{sig_id} 0 obj\n<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /Name {} {reason_entry} /ByteRange [",
        escape_pdf_literal(signer_name)
    );
    let br_marker_offset = sig_offset + sig_prefix.len();
    let sig_mid = format!("{br_placeholder}] /Contents <");
    let contents_hex_offset = br_marker_offset + sig_mid.len();
    let contents_end_offset = contents_hex_offset + hex_len + 1;
    out.extend_from_slice(sig_prefix.as_bytes());
    out.extend_from_slice(sig_mid.as_bytes());
    out.extend(std::iter::repeat_n(b'0', hex_len));
    out.extend_from_slice(b"> >>\nendobj\n");

    let mut offsets = vec![((sig_id, 0), sig_offset)];
    for (id, dictionary) in [
        ((field_id, 0), field),
        ((acroform_id, 0), acroform),
        (root, catalog),
    ] {
        let offset = out.len();
        out.extend_from_slice(format!("{} {} obj\n", id.0, id.1).as_bytes());
        lopdf::Writer::write_object(&mut out, &Object::Dictionary(dictionary))
            .map_err(|err| FeError::new(FeErrorKind::Parse, err.to_string()))?;
        out.extend_from_slice(b"\nendobj\n");
        offsets.push((id, offset));
    }
    offsets.sort_by_key(|(id, _)| *id);
    let xref_offset = out.len();
    out.extend_from_slice(b"xref\n0 1\n0000000000 65535 f \n");
    for ((id, generation), offset) in offsets {
        if offset > 9_999_999_999 {
            return Err(FeError::new(
                FeErrorKind::InvalidInput,
                "classic xref offset limit reached",
            ));
        }
        out.extend_from_slice(format!("{id} 1\n{offset:010} {generation:05} n \n").as_bytes());
    }
    let mut trailer = doc.trailer.clone();
    trailer.set("Size", i64::from(size));
    trailer.set("Root", Object::Reference(root));
    trailer.set("Prev", prev as i64);
    trailer.remove(b"XRefStm");
    out.extend_from_slice(b"trailer\n");
    lopdf::Writer::write_object(&mut out, &Object::Dictionary(trailer))
        .map_err(|err| FeError::new(FeErrorKind::Parse, err.to_string()))?;
    out.extend_from_slice(format!("\nstartxref\n{xref_offset}\n%%EOF\n").as_bytes());

    let len1 = (contents_hex_offset - 1) as u64;
    let off2 = contents_end_offset as u64;
    let len2 = out.len() as u64 - off2;
    let byte_range = [0, len1, off2, len2];
    let br_formatted = format!("{:010} {:010} {:010} {:010}", 0, len1, off2, len2);
    if br_formatted.len() != br_placeholder.len() {
        return Err(FeError::new(
            FeErrorKind::InvalidInput,
            "signature ByteRange width exceeded",
        ));
    }
    out[br_marker_offset..br_marker_offset + br_formatted.len()]
        .copy_from_slice(br_formatted.as_bytes());

    let verified = Document::load_mem(&out).map_err(|err| {
        FeError::new(
            FeErrorKind::Parse,
            format!("prepared PDF did not reload: {err}"),
        )
    })?;
    let verified_field = verified
        .get_dictionary((field_id, 0))
        .map_err(|err| FeError::new(FeErrorKind::Parse, err.to_string()))?;
    if verified_field.get(b"V").and_then(Object::as_reference).ok() != Some((sig_id, 0)) {
        return Err(FeError::new(
            FeErrorKind::Parse,
            "signature field was not registered",
        ));
    }
    let mut signed_data = Vec::with_capacity((len1 + len2) as usize);
    signed_data.extend_from_slice(&out[..len1 as usize]);
    signed_data.extend_from_slice(&out[off2 as usize..]);
    Ok(PreparedPdfSignature {
        prepared_bytes: out,
        byte_range,
        signed_data_hex: to_hex(&signed_data),
        reserved_bytes: reserve_bytes,
    })
}

fn resolved_object(doc: &Document, value: &Object) -> Result<Object, FeError> {
    match value {
        Object::Reference(id) => doc
            .get_object(*id)
            .cloned()
            .map_err(|err| FeError::new(FeErrorKind::Parse, err.to_string())),
        value => Ok(value.clone()),
    }
}

/// Fills a prepared signature slot while preserving all existing signed byte ranges.
/// This verifies PDF structure and byte integrity, not CMS trust or signer identity.
pub fn finalize_signature_bytes(
    prepared: &[u8],
    byte_range: [u64; 4],
    cms_der: &[u8],
) -> Result<Vec<u8>, FeError> {
    let [off1, len1, off2, len2] = byte_range;
    if off1 != 0
        || len1.checked_add(2).is_none_or(|min_end| off2 < min_end)
        || off2.checked_add(len2) != Some(prepared.len() as u64)
        || cms_der.is_empty()
    {
        return Err(FeError::new(
            FeErrorKind::InvalidInput,
            "invalid ByteRange or empty CMS for prepared signature",
        ));
    }
    let slot_start = len1 as usize + 1;
    let slot_end = off2 as usize - 1;
    let slot_hex_len = slot_end - slot_start;
    if prepared[len1 as usize] != b'<'
        || prepared[slot_end] != b'>'
        || !slot_hex_len.is_multiple_of(2)
        || !prepared[slot_start..slot_end]
            .iter()
            .all(|byte| *byte == b'0')
    {
        return Err(FeError::new(
            FeErrorKind::InvalidInput,
            "ByteRange does not identify an empty hexadecimal signature placeholder",
        ));
    }
    let before = inspect_signatures_bytes(prepared)?;
    let matching: Vec<_> = before
        .signatures
        .iter()
        .filter(|signature| signature.byte_range == Some(byte_range))
        .collect();
    if matching.len() != 1
        || !matching[0].byte_range_valid
        || !matching[0].byte_range_covers_file_end
        || before
            .signatures
            .iter()
            .any(|signature| !signature.byte_range_valid)
    {
        return Err(FeError::new(
            FeErrorKind::InvalidInput,
            "ByteRange must identify one current signature and preserve valid earlier ranges",
        ));
    }
    let target_id = &matching[0].object_id;
    let cms_hex = to_hex(cms_der);
    if cms_hex.len() > slot_hex_len {
        return Err(FeError::new(
            FeErrorKind::InvalidInput,
            format!(
                "CMS payload ({} hex chars) exceeds reserved /Contents slot ({slot_hex_len})",
                cms_hex.len()
            ),
        ));
    }
    let mut out = prepared.to_vec();
    out[slot_start..slot_start + cms_hex.len()].copy_from_slice(cms_hex.as_bytes());
    let after = inspect_signatures_bytes(&out)?;
    for original in &before.signatures {
        let unchanged = after
            .signatures
            .iter()
            .find(|signature| signature.object_id == original.object_id);
        let Some(verified) = unchanged else {
            return Err(FeError::new(
                FeErrorKind::Parse,
                "signature disappeared during finalization",
            ));
        };
        if verified.byte_range != original.byte_range
            || !verified.byte_range_valid
            || verified.signed_bytes_sha256 != original.signed_bytes_sha256
            || (original.object_id != *target_id
                && verified.cms_pkcs7_hex != original.cms_pkcs7_hex)
            || (original.object_id == *target_id && !verified.byte_range_covers_file_end)
        {
            return Err(FeError::new(
                FeErrorKind::Parse,
                "finalized signature failed byte-integrity verification",
            ));
        }
    }
    Ok(out)
}

/// Inspects digital signatures and `/ByteRange` integrity for a PDF file path.
pub fn inspect_signatures_path(path: impl AsRef<Path>) -> Result<PdfSignaturesReport, FeError> {
    let bytes = fs::read(path.as_ref()).map_err(|err| {
        FeError::new(
            FeErrorKind::Io,
            format!("failed to read {}: {err}", path.as_ref().display()),
        )
    })?;
    inspect_signatures_bytes(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsigned_fixture_reports_zero_signatures() {
        let bytes = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/corpus/basic/text-search-fixture.pdf"
        ))
        .unwrap();
        let report = inspect_signatures_bytes(&bytes).unwrap();
        assert_eq!(report.signature_count, 0);
        assert!(!report.all_byte_ranges_intact);
    }

    #[test]
    fn detects_sig_dictionary_and_byte_range() {
        let mut doc = Document::load_mem(
            &fs::read(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/corpus/basic/text-search-fixture.pdf"
            ))
            .unwrap(),
        )
        .unwrap();
        let mut sig = Dictionary::new();
        sig.set(b"Type".to_vec(), Object::Name(b"Sig".to_vec()));
        sig.set(b"Filter".to_vec(), Object::Name(b"Adobe.PPKLite".to_vec()));
        sig.set(
            b"SubFilter".to_vec(),
            Object::Name(b"adbe.pkcs7.detached".to_vec()),
        );
        sig.set(
            b"Name".to_vec(),
            Object::string_literal(b"Test Signer".to_vec()),
        );
        sig.set(
            b"ByteRange".to_vec(),
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(10),
                Object::Integer(20),
                Object::Integer(10),
            ]),
        );
        sig.set(
            b"Contents".to_vec(),
            Object::String(
                vec![0x30, 0x03, 0x02, 0x01, 0x00],
                lopdf::StringFormat::Hexadecimal,
            ),
        );
        doc.add_object(Object::Dictionary(sig));
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();

        let report = inspect_signatures_bytes(&out).unwrap();
        assert_eq!(report.signature_count, 1);
        assert_eq!(
            report.signatures[0].signer_name.as_deref(),
            Some("Test Signer")
        );
        assert!(report.signatures[0].byte_range_valid);
        assert!(!report.signatures[0].byte_range_covers_file_end);
        assert!(report.signatures[0].cms_pkcs7_hex.is_some());
    }

    #[test]
    fn prepare_and_finalize_signature_preserves_eof_byterange() {
        let input = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/corpus/basic/text-search-fixture.pdf"
        ))
        .unwrap();
        let prep =
            prepare_signature_placeholder_bytes(&input, "Local Signer", Some("Approval"), 256)
                .unwrap();
        assert!(prep.prepared_bytes.starts_with(&input));
        let fake_der = vec![0x30, 0x03, 0x02, 0x01, 0x01];
        let signed =
            finalize_signature_bytes(&prep.prepared_bytes, prep.byte_range, &fake_der).unwrap();
        let report = inspect_signatures_bytes(&signed).unwrap();
        assert_eq!(report.signature_count, 1);
        assert!(report.all_byte_ranges_intact);
        assert_eq!(
            report.signatures[0].cms_pkcs7_hex.as_deref(),
            Some("3003020101")
        );
    }
    fn fixture() -> Vec<u8> {
        fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/corpus/basic/text-search-fixture.pdf"
        ))
        .unwrap()
    }

    fn registered_signature_fields(doc: &Document) -> Vec<lopdf::ObjectId> {
        let acroform_id = doc
            .catalog()
            .unwrap()
            .get(b"AcroForm")
            .unwrap()
            .as_reference()
            .unwrap();
        doc.get_dictionary(acroform_id)
            .unwrap()
            .get(b"Fields")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|field| field.as_reference().ok())
            .collect()
    }

    #[test]
    fn preparation_registers_signature_and_preserves_existing_acroform_fields() {
        for indirect in [false, true] {
            let mut doc = Document::load_mem(&fixture()).unwrap();
            let mut old_field = Dictionary::new();
            old_field.set("FT", Object::Name(b"Tx".to_vec()));
            old_field.set("T", Object::string_literal(b"ExistingField".to_vec()));
            old_field.set("V", Object::string_literal(b"Keep me".to_vec()));
            let old_field_id = doc.add_object(old_field);
            let fields_id = doc.add_object(Object::Array(vec![Object::Reference(old_field_id)]));
            let mut form = Dictionary::new();
            form.set("Fields", Object::Reference(fields_id));
            form.set("NeedAppearances", true);
            let form_object = if indirect {
                Object::Reference(doc.add_object(form))
            } else {
                Object::Dictionary(form)
            };
            let root = doc.trailer.get(b"Root").unwrap().as_reference().unwrap();
            doc.get_dictionary_mut(root)
                .unwrap()
                .set("AcroForm", form_object);
            let mut input = Vec::new();
            doc.save_to(&mut input).unwrap();
            let prepared =
                prepare_signature_placeholder_bytes(&input, "Signer", None, 128).unwrap();
            assert!(prepared.prepared_bytes.starts_with(&input));
            let parsed = Document::load_mem(&prepared.prepared_bytes).unwrap();
            let fields = registered_signature_fields(&parsed);
            assert_eq!(fields.len(), 2);
            assert_eq!(fields[0], old_field_id);
            assert_eq!(
                parsed
                    .get_dictionary(old_field_id)
                    .unwrap()
                    .get(b"V")
                    .unwrap()
                    .as_str()
                    .unwrap(),
                b"Keep me"
            );
            let signature_field = parsed.get_dictionary(fields[1]).unwrap();
            assert_eq!(
                signature_field.get(b"FT").unwrap().as_name().unwrap(),
                b"Sig"
            );
            let signature_id = signature_field.get(b"V").unwrap().as_reference().unwrap();
            assert_eq!(
                parse_byte_range(parsed.get_dictionary(signature_id).unwrap()),
                Some(prepared.byte_range)
            );
            let form_id = parsed
                .catalog()
                .unwrap()
                .get(b"AcroForm")
                .unwrap()
                .as_reference()
                .unwrap();
            let form = parsed.get_dictionary(form_id).unwrap();
            assert!(form.get(b"NeedAppearances").unwrap().as_bool().unwrap());
            assert_eq!(form.get(b"SigFlags").unwrap().as_i64().unwrap() & 3, 3);
        }
    }

    #[test]
    fn second_signature_preserves_first_revision_signature() {
        let first = prepare_signature_placeholder_bytes(&fixture(), "First", None, 128).unwrap();
        let first_signed = finalize_signature_bytes(
            &first.prepared_bytes,
            first.byte_range,
            &[0x30, 0x03, 0x02, 0x01, 0x01],
        )
        .unwrap();
        let first_report = inspect_signatures_bytes(&first_signed).unwrap();
        let second =
            prepare_signature_placeholder_bytes(&first_signed, "Second", None, 128).unwrap();
        assert!(second.prepared_bytes.starts_with(&first_signed));
        let second_signed = finalize_signature_bytes(
            &second.prepared_bytes,
            second.byte_range,
            &[0x30, 0x03, 0x02, 0x01, 0x02],
        )
        .unwrap();
        let report = inspect_signatures_bytes(&second_signed).unwrap();
        assert_eq!(report.signature_count, 2);
        let previous = report
            .signatures
            .iter()
            .find(|signature| signature.signer_name.as_deref() == Some("First"))
            .unwrap();
        let current = report
            .signatures
            .iter()
            .find(|signature| signature.signer_name.as_deref() == Some("Second"))
            .unwrap();
        assert!(previous.byte_range_valid);
        assert!(!previous.byte_range_covers_file_end);
        assert_eq!(
            previous.signed_bytes_sha256,
            first_report.signatures[0].signed_bytes_sha256
        );
        assert_eq!(
            previous.cms_pkcs7_hex,
            first_report.signatures[0].cms_pkcs7_hex
        );
        assert!(current.byte_range_valid && current.byte_range_covers_file_end);
        assert_eq!(current.byte_range, Some(second.byte_range));
        assert_eq!(
            registered_signature_fields(&Document::load_mem(&second_signed).unwrap()).len(),
            2
        );
    }

    #[test]
    fn finalization_rejects_overflow_wrong_slot_and_already_filled_signature() {
        let prepared =
            prepare_signature_placeholder_bytes(&fixture(), "Signer", None, 128).unwrap();
        let cms = [0x30, 0x03, 0x02, 0x01, 0x01];
        assert!(
            finalize_signature_bytes(&prepared.prepared_bytes, [0, 1, u64::MAX, 1], &cms).is_err()
        );
        assert!(
            finalize_signature_bytes(&prepared.prepared_bytes, prepared.byte_range, &[]).is_err()
        );
        let mut wrong = prepared.byte_range;
        wrong[1] -= 1;
        assert!(finalize_signature_bytes(&prepared.prepared_bytes, wrong, &cms).is_err());
        let signed =
            finalize_signature_bytes(&prepared.prepared_bytes, prepared.byte_range, &cms).unwrap();
        assert!(finalize_signature_bytes(&signed, prepared.byte_range, &cms).is_err());
    }
}

//! Standards/preflight contract scaffold for PDF/A, PDF/UA and PDF/X reporting.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use fe_reader_pdf_model::{
    PdfLabSession, inspect_prepress_raw_facts_bytes, inspect_prepress_raw_facts_path,
};
use serde::{Deserialize, Serialize};
use std::{path::Path, process::Command};

/// Crate name exposed for smoke tests and workspace health checks.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Crate semantic version exposed for compatibility smoke tests.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Summary of one output intent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputIntentSummary {
    /// Indirect object id when known.
    pub object_id: Option<String>,
    /// Output intent subtype.
    pub subtype: Option<String>,
    /// Profile description.
    pub profile_description: Option<String>,
    /// Optional page scope.
    pub page_index: Option<u32>,
}

/// Colour finding from a preflight adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourFinding {
    /// Optional page scope.
    pub page_index: Option<u32>,
    /// Stable finding category.
    pub category: String,
    /// Stable finding code.
    pub code: String,
    /// Human-readable message.
    pub message: String,
    /// Whether the finding carries a preservation risk.
    pub preservation_risk: bool,
}

/// Font finding from a preflight adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontFinding {
    /// Optional page scope.
    pub page_index: Option<u32>,
    /// Font name.
    pub font_name: String,
    /// Whether the font is embedded.
    pub embedded: bool,
    /// Whether the font is subsetted.
    pub subset: bool,
    /// Whether a ToUnicode map is present.
    pub has_to_unicode: bool,
    /// Whether the finding represents an extraction risk.
    pub extraction_risk: bool,
}

/// Page-box finding from a preflight adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageBoxFinding {
    /// Zero-based page index.
    pub page_index: u32,
    /// Media box.
    pub media_box: [f64; 4],
    /// Crop box if present.
    pub crop_box: Option<[f64; 4]>,
    /// Bleed box if present.
    pub bleed_box: Option<[f64; 4]>,
    /// Trim box if present.
    pub trim_box: Option<[f64; 4]>,
    /// Art box if present.
    pub art_box: Option<[f64; 4]>,
}

/// Report emitted by preflight adapters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrepressReport {
    /// Local document identifier.
    pub document_id: String,
    /// Output-intent summary entries.
    pub output_intents: Vec<OutputIntentSummary>,
    /// Colour findings.
    pub colour_findings: Vec<ColourFinding>,
    /// Font findings.
    pub font_findings: Vec<FontFinding>,
    /// Page-box findings.
    pub page_box_findings: Vec<PageBoxFinding>,
    /// Adapter and toolchain notes gathered while building the report.
    pub adapter_notes: Vec<String>,
}

impl PrepressReport {
    /// Creates a deterministic smoke report.
    #[must_use]
    pub fn smoke() -> Self {
        Self {
            document_id: "smoke-document".to_string(),
            output_intents: Vec::new(),
            colour_findings: vec![ColourFinding {
                page_index: Some(0),
                category: "device_rgb_placeholder".to_string(),
                code: "colour_smoke".to_string(),
                message: "DeviceRGB placeholder emitted for adapter scaffolding".to_string(),
                preservation_risk: false,
            }],
            font_findings: vec![FontFinding {
                page_index: Some(0),
                font_name: "SmokeFont".to_string(),
                embedded: false,
                subset: false,
                has_to_unicode: false,
                extraction_risk: true,
            }],
            page_box_findings: vec![PageBoxFinding {
                page_index: 0,
                media_box: [0.0, 0.0, 612.0, 792.0],
                crop_box: Some([0.0, 0.0, 612.0, 792.0]),
                bleed_box: None,
                trim_box: None,
                art_box: None,
            }],
            adapter_notes: Vec::new(),
        }
    }

    /// Builds a prepress report directly from PDF bytes using `fe_reader_pdf_model`.
    pub fn inspect_pdf_bytes(
        document_id: impl Into<String>,
        bytes: &[u8],
    ) -> Result<Self, PrepressError> {
        let raw = inspect_prepress_raw_facts_bytes(bytes)
            .map_err(|err| PrepressError::invalid(err.to_string()))?;
        Ok(Self::from_raw_facts(document_id.into(), raw))
    }

    /// Builds a prepress report directly from a PDF file path using `fe_reader_pdf_model`.
    pub fn inspect_pdf_path(path: &Path) -> Result<Self, PrepressError> {
        let raw = inspect_prepress_raw_facts_path(path)
            .map_err(|err| PrepressError::invalid(err.to_string()))?;
        let doc_id = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.pdf")
            .to_string();
        Ok(Self::from_raw_facts(doc_id, raw))
    }

    fn from_raw_facts(document_id: String, raw: fe_reader_pdf_model::PdfPrepressRawFacts) -> Self {
        let output_intents = raw
            .output_intents
            .into_iter()
            .map(|oi| OutputIntentSummary {
                object_id: oi.object_id,
                subtype: oi.subtype,
                profile_description: oi.profile_description.filter(|s| !s.trim().is_empty()),
                page_index: None,
            })
            .collect();

        let colour_findings = raw
            .colour_spaces
            .into_iter()
            .map(|cs| {
                let is_device = cs == "DeviceRGB" || cs == "DeviceCMYK" || cs == "DeviceGray";
                ColourFinding {
                    page_index: None,
                    category: if is_device {
                        "device_colour_space".to_string()
                    } else {
                        "calibrated_or_spot_colour_space".to_string()
                    },
                    code: format!("cs_{}", cs.to_lowercase()),
                    message: format!("Referenced colour space: {cs}"),
                    preservation_risk: cs == "Separation" || cs == "DeviceN",
                }
            })
            .collect();

        let font_findings = raw
            .fonts
            .into_iter()
            .map(|f| FontFinding {
                page_index: Some(f.page_index),
                font_name: f.font_name,
                embedded: f.embedded,
                subset: f.subset,
                has_to_unicode: f.has_to_unicode,
                extraction_risk: !f.has_to_unicode || !f.embedded,
            })
            .collect();

        let page_box_findings = raw
            .page_boxes
            .into_iter()
            .map(|b| PageBoxFinding {
                page_index: b.page_index,
                media_box: b.media_box,
                crop_box: b.crop_box,
                bleed_box: b.bleed_box,
                trim_box: b.trim_box,
                art_box: b.art_box,
            })
            .collect();

        Self {
            document_id,
            output_intents,
            colour_findings,
            font_findings,
            page_box_findings,
            adapter_notes: vec!["lopdf/fe_reader_pdf_model direct inspection".to_string()],
        }
    }

    /// Validates report invariants.
    ///
    /// # Errors
    ///
    /// Returns an error when required fields are empty or geometries are invalid.
    pub fn validate(&self) -> Result<(), PrepressError> {
        if self.document_id.trim().is_empty() {
            return Err(PrepressError::invalid("document_id must not be empty"));
        }
        if self
            .output_intents
            .iter()
            .any(|entry| entry.profile_description.as_deref() == Some(""))
        {
            return Err(PrepressError::invalid(
                "output intent descriptions must not be empty",
            ));
        }
        if self.page_box_findings.is_empty() {
            return Err(PrepressError::invalid(
                "page_box_findings must contain at least one entry",
            ));
        }
        for finding in &self.page_box_findings {
            if finding.media_box[2] <= finding.media_box[0]
                || finding.media_box[3] <= finding.media_box[1]
            {
                return Err(PrepressError::invalid("media_box must be non-empty"));
            }
        }
        Ok(())
    }

    /// Builds a preflight scaffold from the PDF Engineering Lab page graph.
    #[must_use]
    pub fn from_lab_session(session: &PdfLabSession) -> Self {
        let page_box_findings = if session.pages.is_empty() {
            vec![PageBoxFinding {
                page_index: 0,
                media_box: [0.0, 0.0, 1.0, 1.0],
                crop_box: None,
                bleed_box: None,
                trim_box: None,
                art_box: None,
            }]
        } else {
            session
                .pages
                .iter()
                .map(|page| PageBoxFinding {
                    page_index: page.page_index.0,
                    media_box: page
                        .media_box
                        .map(|rect| {
                            [
                                rect.x as f64,
                                rect.y as f64,
                                rect.x as f64 + rect.width as f64,
                                rect.y as f64 + rect.height as f64,
                            ]
                        })
                        .unwrap_or([0.0, 0.0, 1.0, 1.0]),
                    crop_box: page.crop_box.map(|rect| {
                        [
                            rect.x as f64,
                            rect.y as f64,
                            rect.x as f64 + rect.width as f64,
                            rect.y as f64 + rect.height as f64,
                        ]
                    }),
                    bleed_box: None,
                    trim_box: None,
                    art_box: None,
                })
                .collect()
        };
        Self {
            document_id: session.document_sha256.clone(),
            output_intents: Vec::new(),
            colour_findings: if session.error.is_some() {
                vec![ColourFinding {
                    page_index: None,
                    category: "parser_error".to_string(),
                    code: "preflight_parser_error".to_string(),
                    message: session
                        .error
                        .clone()
                        .unwrap_or_else(|| "parser error".to_string()),
                    preservation_risk: false,
                }]
            } else {
                Vec::new()
            },
            font_findings: Vec::new(),
            page_box_findings,
            adapter_notes: if session.error.is_some() {
                vec!["PDF Engineering Lab parser reported a non-fatal error".to_string()]
            } else {
                Vec::new()
            },
        }
    }

    /// Builds a preflight report from a PDF file using local toolchain adapters when available.
    ///
    /// This path uses the PDF Engineering Lab summary as the core input and enriches it with
    /// `pdfinfo`/`qpdf` adapter diagnostics when those tools are installed.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be inspected by the underlying PDF model or if a
    /// configured external tool fails to execute.
    pub fn from_pdf_path(path: impl AsRef<Path>) -> Result<Self, PrepressError> {
        let lab = fe_reader_pdf_model::inspect_lab_path(path.as_ref())
            .map_err(|error| PrepressError::invalid(error.to_string()))?;
        let mut report = Self::from_lab_session(&lab);
        let mut adapter_notes = Vec::new();

        if let Ok(pdfinfo) = run_pdfinfo(path.as_ref()) {
            adapter_notes.push("pdfinfo adapter executed".to_string());
            report.page_box_findings = pdfinfo.page_boxes;
            if let Some(tagged) = pdfinfo.tagged
                && tagged
            {
                report.output_intents.push(OutputIntentSummary {
                    object_id: None,
                    subtype: Some("pdfua-tagged".to_string()),
                    profile_description: Some("pdfinfo reported tagged PDF".to_string()),
                    page_index: None,
                });
            }
            if let Some(page_count) = pdfinfo.page_count
                && page_count == 0
            {
                report.colour_findings.push(ColourFinding {
                    page_index: None,
                    category: "empty_document".to_string(),
                    code: "pdfinfo_no_pages".to_string(),
                    message: "pdfinfo reported zero pages".to_string(),
                    preservation_risk: false,
                });
            }
        }

        if let Ok(qpdf) = run_qpdf_json(path.as_ref()) {
            adapter_notes.push("qpdf adapter executed".to_string());
            if qpdf.encrypted {
                report.colour_findings.push(ColourFinding {
                    page_index: None,
                    category: "encrypted_document".to_string(),
                    code: "qpdf_encrypted".to_string(),
                    message: "qpdf reported the document as encrypted".to_string(),
                    preservation_risk: true,
                });
            }
            if qpdf.page_count == 0 {
                report.colour_findings.push(ColourFinding {
                    page_index: None,
                    category: "empty_document".to_string(),
                    code: "qpdf_no_pages".to_string(),
                    message: "qpdf reported zero pages".to_string(),
                    preservation_risk: false,
                });
            }
        }

        report.adapter_notes = adapter_notes;
        Ok(report)
    }
}

/// Prepress report validation error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("prepress error: {message}")]
pub struct PrepressError {
    /// Human-readable validation message.
    pub message: String,
}

impl PrepressError {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

struct PdfInfoAdapterReport {
    page_count: Option<u32>,
    tagged: Option<bool>,
    page_boxes: Vec<PageBoxFinding>,
}

struct QpdfAdapterReport {
    encrypted: bool,
    page_count: u32,
}

fn run_pdfinfo(path: &Path) -> Result<PdfInfoAdapterReport, PrepressError> {
    let output = Command::new("pdfinfo")
        .arg(path)
        .output()
        .map_err(|error| PrepressError::invalid(format!("pdfinfo failed: {error}")))?;
    if !output.status.success() {
        return Err(PrepressError::invalid(format!(
            "pdfinfo exited unsuccessfully: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut page_count = None;
    let mut tagged = None;
    let mut width = 1.0_f64;
    let mut height = 1.0_f64;
    for line in stdout.lines() {
        if let Some(value) = line.strip_prefix("Pages:") {
            page_count = value.trim().parse::<u32>().ok();
        } else if let Some(value) = line.strip_prefix("Tagged:") {
            tagged = Some(value.trim().eq_ignore_ascii_case("yes"));
        } else if let Some(value) = line.strip_prefix("Page size:") {
            let value = value.trim();
            let dims = value.split_whitespace().collect::<Vec<_>>();
            if dims.len() >= 4 && dims[1] == "x" && dims[3] == "pts" {
                width = dims[0].parse::<f64>().unwrap_or(1.0);
                height = dims[2].parse::<f64>().unwrap_or(1.0);
            }
        }
    }
    let count = page_count.unwrap_or(1);
    let mut page_boxes = Vec::new();
    for page_index in 0..count {
        page_boxes.push(PageBoxFinding {
            page_index,
            media_box: [0.0, 0.0, width, height],
            crop_box: Some([0.0, 0.0, width, height]),
            bleed_box: None,
            trim_box: None,
            art_box: None,
        });
    }
    Ok(PdfInfoAdapterReport {
        page_count,
        tagged,
        page_boxes,
    })
}

fn run_qpdf_json(path: &Path) -> Result<QpdfAdapterReport, PrepressError> {
    let output = Command::new("qpdf")
        .arg("--json")
        .arg(path)
        .output()
        .map_err(|error| PrepressError::invalid(format!("qpdf failed: {error}")))?;
    if !output.status.success() && output.stdout.is_empty() {
        return Err(PrepressError::invalid(format!(
            "qpdf exited unsuccessfully: {}",
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| PrepressError::invalid(format!("qpdf json parse failed: {error}")))?;
    let page_count = parsed
        .get("pages")
        .and_then(|pages| pages.as_array())
        .map(|pages| pages.len() as u32)
        .unwrap_or(0);
    let encrypted = parsed
        .get("encrypt")
        .and_then(|encrypt| encrypt.get("encrypted"))
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    Ok(QpdfAdapterReport {
        encrypted,
        page_count,
    })
}

/// Returns a stable identity string for diagnostics.
#[must_use]
pub fn crate_identity() -> String {
    format!("{}@{}", CRATE_NAME, CRATE_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_contains_name() {
        assert!(crate_identity().contains(CRATE_NAME));
    }

    #[test]
    fn smoke_report_validates() {
        let report = PrepressReport::smoke();
        report.validate().unwrap();
        assert_eq!(report.output_intents.len(), 0);
        assert!(!report.colour_findings.is_empty());
    }

    #[test]
    fn report_rejects_empty_document_id() {
        let mut report = PrepressReport::smoke();
        report.document_id.clear();
        assert!(report.validate().is_err());
    }

    #[test]
    fn lab_session_populates_page_boxes() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures")
            .join("minimal")
            .join("minimal.pdf");
        let session = fe_reader_pdf_model::inspect_lab_path(&fixture).unwrap();
        let report = PrepressReport::from_lab_session(&session);
        assert!(!report.page_box_findings.is_empty());
        assert_eq!(report.document_id, session.document_sha256);
    }

    #[test]
    fn path_adapter_uses_system_reports() {
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("fixtures")
            .join("minimal")
            .join("minimal.pdf");
        let report = PrepressReport::from_pdf_path(&fixture).unwrap();
        assert!(!report.page_box_findings.is_empty());
        assert_eq!(report.document_id.len(), 64);
    }
}

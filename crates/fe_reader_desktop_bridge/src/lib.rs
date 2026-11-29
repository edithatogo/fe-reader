//! Pure-Rust desktop shell bridge for Tauri v2 (Windows/Linux) and native shells.
//!
//! Hosts open/recents state, cached/cancellable `hayro` tile rendering, deterministic search,
//! `StructTreeRoot`/reading-order semantic overlay extraction, and policy-gated workflow
//! planning without depending on OS windowing or WebKit2GTK crates.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use fe_reader_accessibility::AccessibilityAuditReport;
use fe_reader_core::{
    OperationIntent, OperationKind, OperationSource, PatchOperation, PatchPlan, WriteMode,
};
use fe_reader_facade::{
    FacadeError, FacadeMetadataApplyRequest, FacadeMetadataApplyResponse,
    FacadeMetadataPlanResponse, FacadeOperationSpec, WorkflowFacade,
};
use fe_reader_metadata::{MetadataSnapshot, metadata_snapshot_path};
use fe_reader_pdf_model::{PageIndex, PdfDocumentSummary, PdfRect, extract_text_spans_path};
use fe_reader_render::{
    AccelerationPreference, ColorMode, PixelFormat, RenderBackend, RenderCancelToken,
    RenderTileCache, RenderTileRequest,
};
use fe_reader_render_hayro::HayroRenderBackend;
use fe_reader_search::{SearchHit, SearchQuery, search_spans};
use lopdf::Document;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Desktop bridge errors.
#[derive(Debug, thiserror::Error)]
pub enum DesktopBridgeError {
    /// Underlying facade error.
    #[error("{0}")]
    Facade(#[from] FacadeError),
    /// Render error.
    #[error("render failed: {0}")]
    Render(String),
    /// Document/model/audit error.
    #[error("{0}")]
    Model(String),
}

/// Recent document entry tracked by the desktop shell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentDocumentEntry {
    /// Local filesystem path.
    pub path: String,
    /// File basename for UI display.
    pub display_name: String,
    /// Document SHA-256 fingerprint.
    pub sha256_hex: String,
    /// Detected page count if available.
    pub page_count: Option<u32>,
}

/// Combined open-document snapshot returned to the desktop shell.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopOpenResponse {
    /// Document summary & fingerprint.
    pub summary: PdfDocumentSummary,
    /// Metadata snapshot.
    pub metadata: MetadataSnapshot,
    /// Accessibility audit report.
    pub accessibility: AccessibilityAuditReport,
    /// Updated recent documents list (capped at 10).
    pub recents: Vec<RecentDocumentEntry>,
}

/// Tile render payload separating binary pixel bytes from JSON metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopTileBinary {
    /// Deterministic cache key.
    pub cache_key: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixel format.
    pub pixel_format: PixelFormat,
    /// Raw RGBA8 pixel buffer (suitable for `tauri::ipc::Response` zero-JSON transfer).
    pub rgba_bytes: Vec<u8>,
}

/// Semantic ARIA overlay node derived from `/StructTreeRoot` or reading-order text spans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticOverlayNode {
    /// Stable node identifier.
    pub id: String,
    /// Zero-based page index.
    pub page_index: u32,
    /// ARIA role (`document`, `heading`, `paragraph`, `text`).
    pub role: String,
    /// Accessible text content.
    pub text: String,
    /// Optional bounding box in PDF points.
    pub bbox: Option<PdfRect>,
    /// True when `/StructTreeRoot` was present in the PDF catalog.
    pub from_struct_tree: bool,
}

/// Plan-only workflow action categories exposed by the desktop shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopWorkflowKind {
    /// Plan-only annotation placement.
    Annotation,
    /// Plan-only form field update.
    FormFill,
    /// Plan-only page organization (rotate/delete/reorder).
    PageOrganization,
    /// Plan-only secure redaction.
    Redaction,
    /// Plan-only format conversion.
    Conversion,
}

/// Desktop search response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopSearchResponse {
    /// Literal search hits.
    pub hits: Vec<SearchHit>,
    /// True when spans carried precise page geometry.
    pub precise_geometry: bool,
}

/// Stateful desktop shell bridge (one instance managed by Tauri `State<Mutex<_>>`).
#[derive(Debug)]
pub struct DesktopShellState {
    recents: VecDeque<RecentDocumentEntry>,
    tile_cache: RenderTileCache,
    max_recents: usize,
}

impl Default for DesktopShellState {
    fn default() -> Self {
        Self::new(64, 10)
    }
}

impl DesktopShellState {
    /// Creates a new desktop shell state with bounded tile cache and recents history.
    #[must_use]
    pub fn new(tile_cache_entries: usize, max_recents: usize) -> Self {
        Self {
            recents: VecDeque::new(),
            tile_cache: RenderTileCache::new(tile_cache_entries.max(1)),
            max_recents: max_recents.max(1),
        }
    }

    /// Returns the canonical workflow facade operation catalog.
    #[must_use]
    pub fn catalog() -> &'static [FacadeOperationSpec] {
        WorkflowFacade::catalog()
    }

    /// Returns current recent documents.
    #[must_use]
    pub fn recents(&self) -> Vec<RecentDocumentEntry> {
        self.recents.iter().cloned().collect()
    }

    /// Opens a local PDF, records it in recents, and gathers metadata + accessibility diagnostics.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or is not a PDF.
    pub fn open_document(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<DesktopOpenResponse, DesktopBridgeError> {
        let path_ref = path.as_ref();
        let summary = WorkflowFacade::inspect(path_ref)?;
        let metadata = metadata_snapshot_path(path_ref)
            .map_err(|err| DesktopBridgeError::Model(err.to_string()))?;
        let mut accessibility = AccessibilityAuditReport::from_pdf_path(path_ref)
            .map_err(|err| DesktopBridgeError::Model(err.to_string()))?;
        accessibility.surface_id = summary.document_id.to_string();

        let path_str = path_ref.to_string_lossy().into_owned();
        let display_name = path_ref
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("document.pdf")
            .to_string();
        self.recents.retain(|entry| entry.path != path_str);
        self.recents.push_front(RecentDocumentEntry {
            path: path_str,
            display_name,
            sha256_hex: summary.fingerprint.sha256_hex.clone(),
            page_count: summary.parser.page_count,
        });
        while self.recents.len() > self.max_recents {
            self.recents.pop_back();
        }

        Ok(DesktopOpenResponse {
            summary,
            metadata,
            accessibility,
            recents: self.recents(),
        })
    }

    /// Renders a tile via `hayro` using the LRU cache and cooperative cancellation token.
    ///
    /// # Errors
    ///
    /// Returns an error if cancelled, out of range, or unreadable.
    pub fn render_tile_binary(
        &mut self,
        path: impl AsRef<Path>,
        page_index: u32,
        tile_rect: PdfRect,
        scale: f32,
        rotation_degrees: i32,
        cancel: &RenderCancelToken,
    ) -> Result<DesktopTileBinary, DesktopBridgeError> {
        if cancel.is_cancelled() {
            return Err(DesktopBridgeError::Render("render cancelled".into()));
        }
        let summary = WorkflowFacade::inspect(path.as_ref())?;
        let request = RenderTileRequest {
            document_ref: format!("sha256:{}", summary.fingerprint.sha256_hex),
            page_index: PageIndex(page_index),
            tile_rect,
            scale,
            rotation_degrees,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        };
        let key = request.cache_key();
        if let Some(cached) = self.tile_cache.get(&key) {
            return Ok(DesktopTileBinary {
                cache_key: cached.cache_key.clone(),
                width: cached.width,
                height: cached.height,
                pixel_format: cached.pixel_format,
                rgba_bytes: cached.bytes.clone(),
            });
        }
        let backend = HayroRenderBackend::from_path(path.as_ref())
            .map_err(|err| DesktopBridgeError::Render(err.to_string()))?;
        let tile = backend
            .render_tile_cancellable(request, cancel)
            .map_err(|err| DesktopBridgeError::Render(err.to_string()))?;
        self.tile_cache.insert(tile.clone());
        Ok(DesktopTileBinary {
            cache_key: tile.cache_key,
            width: tile.width,
            height: tile.height,
            pixel_format: tile.pixel_format,
            rgba_bytes: tile.bytes,
        })
    }

    /// Runs deterministic in-document literal search.
    ///
    /// # Errors
    ///
    /// Returns an error if the PDF cannot be read.
    pub fn search_document(
        &self,
        path: impl AsRef<Path>,
        query: impl Into<String>,
        case_sensitive: bool,
    ) -> Result<DesktopSearchResponse, DesktopBridgeError> {
        let extraction = extract_text_spans_path(path.as_ref())
            .map_err(|err| DesktopBridgeError::Model(err.to_string()))?;
        let hits = search_spans(
            &extraction.spans,
            &SearchQuery {
                text: query.into(),
                case_sensitive,
            },
        );
        Ok(DesktopSearchResponse {
            hits,
            precise_geometry: extraction.precise_geometry,
        })
    }

    /// Extracts semantic ARIA overlay nodes from `/StructTreeRoot` (if present) and reading-order
    /// text spans for screen-reader accessibility parity.
    ///
    /// # Errors
    ///
    /// Returns an error if the PDF cannot be read.
    pub fn semantic_overlay(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<Vec<SemanticOverlayNode>, DesktopBridgeError> {
        let path_ref = path.as_ref();
        let has_struct_tree = Document::load(path_ref)
            .ok()
            .and_then(|doc| {
                let catalog_id = doc.trailer.get(b"Root").ok()?.as_reference().ok()?;
                let catalog = doc.get_dictionary(catalog_id).ok()?;
                Some(catalog.has(b"StructTreeRoot"))
            })
            .unwrap_or(false);
        let extraction = extract_text_spans_path(path_ref)
            .map_err(|err| DesktopBridgeError::Model(err.to_string()))?;
        Ok(extraction
            .spans
            .into_iter()
            .enumerate()
            .map(|(index, span)| SemanticOverlayNode {
                id: format!("node-{}-{}", span.page_index.0, index),
                page_index: span.page_index.0,
                role: if has_struct_tree {
                    "paragraph".to_string()
                } else {
                    "text".to_string()
                },
                text: span.text,
                bbox: Some(span.bbox),
                from_struct_tree: has_struct_tree,
            })
            .collect())
    }

    /// Plans a metadata update from the UI shell without mutating any document bytes.
    ///
    /// # Errors
    ///
    /// Returns an error if the PDF cannot be read.
    pub fn plan_metadata_update(
        &self,
        path: impl AsRef<Path>,
        key: impl Into<String>,
        value: impl Into<String>,
        write_mode: WriteMode,
    ) -> Result<FacadeMetadataPlanResponse, DesktopBridgeError> {
        Ok(WorkflowFacade::plan_metadata_update(
            OperationSource::Ui,
            path,
            key,
            value,
            write_mode,
        )?)
    }

    /// Plans a workflow action (annotations, forms, page org, redaction, conversion) without
    /// mutating any document bytes (`approved_for_apply` is always `false`).
    ///
    /// # Errors
    ///
    /// Returns an error if the PDF cannot be read.
    pub fn plan_workflow_action(
        &self,
        path: impl AsRef<Path>,
        kind: DesktopWorkflowKind,
    ) -> Result<PatchPlan, DesktopBridgeError> {
        let summary = WorkflowFacade::inspect(path)?;
        let (label, op) = match kind {
            DesktopWorkflowKind::Annotation => (
                "plan_annotation",
                PatchOperation::PlaceStamp {
                    page_index: 0,
                    stamp_ref: "annotation-draft".to_string(),
                },
            ),
            DesktopWorkflowKind::FormFill => (
                "plan_form_fill",
                PatchOperation::SetMetadata {
                    key: "FormDraft".to_string(),
                    value: "plan-only".to_string(),
                },
            ),
            DesktopWorkflowKind::PageOrganization => (
                "plan_page_organization",
                PatchOperation::RotatePages {
                    page_indexes: vec![0],
                    rotation_degrees: 90,
                },
            ),
            DesktopWorkflowKind::Redaction => (
                "plan_redaction",
                PatchOperation::RedactRegion {
                    page_index: 0,
                    region: "0,0,100,20".to_string(),
                },
            ),
            DesktopWorkflowKind::Conversion => ("plan_conversion", PatchOperation::Noop),
        };
        let intent = OperationIntent::mutation(
            OperationSource::Ui,
            summary.document_id,
            OperationKind::PlanMutation,
            label,
        )
        .with_document_fingerprint(summary.fingerprint);
        Ok(PatchPlan::draft(&intent, label, vec![op]))
    }

    /// Applies an approved metadata update from the UI shell with explicit plan id, hash, and
    /// approval token.
    ///
    /// # Errors
    ///
    /// Returns an error if policy, hash, or approval guards fail.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_metadata_update(
        &self,
        input_path: PathBuf,
        output_path: PathBuf,
        key: String,
        value: String,
        write_mode: WriteMode,
        plan_id: String,
        expected_sha256_hex: String,
        approval_token: String,
    ) -> Result<FacadeMetadataApplyResponse, DesktopBridgeError> {
        Ok(WorkflowFacade::apply_metadata_update(
            FacadeMetadataApplyRequest {
                source: OperationSource::Ui,
                input_path,
                output_path,
                key,
                value,
                write_mode,
                plan_id,
                expected_sha256_hex,
                approval_token,
                sign_key_bytes: None,
            },
        )?)
    }
}

/// Generates TypeScript IPC interface definitions aligned with the desktop bridge DTOs.
#[must_use]
pub fn export_ts_bindings() -> String {
    r#"// Generated from fe_reader_desktop_bridge contracts (ADR-0012 interim until tauri-specta 2.0 GA).
export interface RecentDocumentEntry {
  path: string;
  display_name: string;
  sha256_hex: string;
  page_count: number | null;
}

export interface SemanticOverlayNode {
  id: string;
  page_index: number;
  role: string;
  text: string;
  bbox: { x: number; y: number; width: number; height: number } | null;
  from_struct_tree: boolean;
}

export interface DesktopSearchHit {
  page_index: number;
  snippet: string;
}

export interface DesktopSearchResponse {
  hits: DesktopSearchHit[];
  precise_geometry: boolean;
}

export interface FacadeOperationSpec {
  operation_id: string;
  risk_level: string;
  mutating: boolean;
  summary: string;
}
"#
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/corpus/basic/text-search-fixture.pdf"
    );

    #[test]
    fn open_search_overlay_and_tile_render_work_end_to_end() {
        let mut state = DesktopShellState::default();
        let opened = state.open_document(FIXTURE).unwrap();
        assert_eq!(opened.recents.len(), 1);
        assert_eq!(opened.recents[0].display_name, "text-search-fixture.pdf");

        let search = state.search_document(FIXTURE, "Fe Reader", false).unwrap();
        assert!(!search.hits.is_empty());

        let overlay = state.semantic_overlay(FIXTURE).unwrap();
        assert!(!overlay.is_empty());

        let cancel = RenderCancelToken::new();
        let tile = state
            .render_tile_binary(
                FIXTURE,
                0,
                PdfRect::new(0.0, 0.0, 64.0, 64.0),
                1.0,
                0,
                &cancel,
            )
            .unwrap();
        assert_eq!(tile.width, 64);
        assert_eq!(tile.height, 64);
        assert_eq!(tile.rgba_bytes.len(), 64 * 64 * 4);

        let plan = state
            .plan_metadata_update(FIXTURE, "Title", "Desktop", WriteMode::IncrementalAppend)
            .unwrap();
        assert!(!plan.plan.approved_for_apply);

        for kind in [
            DesktopWorkflowKind::Annotation,
            DesktopWorkflowKind::FormFill,
            DesktopWorkflowKind::PageOrganization,
            DesktopWorkflowKind::Redaction,
            DesktopWorkflowKind::Conversion,
        ] {
            let wf_plan = state.plan_workflow_action(FIXTURE, kind).unwrap();
            assert!(!wf_plan.approved_for_apply);
            if kind == DesktopWorkflowKind::Redaction {
                assert_eq!(wf_plan.write_mode, WriteMode::SanitizingRewrite);
            }
        }
    }

    #[test]
    fn cancelled_tile_render_returns_error() {
        let mut state = DesktopShellState::default();
        let cancel = RenderCancelToken::new();
        cancel.cancel();
        let err = state
            .render_tile_binary(
                FIXTURE,
                0,
                PdfRect::new(0.0, 0.0, 64.0, 64.0),
                1.0,
                0,
                &cancel,
            )
            .unwrap_err();
        assert!(err.to_string().contains("cancelled"));
    }

    #[test]
    fn ts_bindings_contain_core_interfaces() {
        let ts = export_ts_bindings();
        assert!(ts.contains("RecentDocumentEntry"));
        assert!(ts.contains("SemanticOverlayNode"));
        assert!(ts.contains("DesktopSearchResponse"));
    }
}

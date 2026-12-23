//! Rendering contracts for Fe Reader.
//!
//! Production renderers live in adapter crates. The core renderer API is tile-based so desktop,
//! mobile and web viewers can share scheduling logic.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use fe_reader_pdf_model::{PageIndex, PdfRect};
use hayro::hayro_interpret::util::TransformExt;
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Crate name exposed for smoke tests and workspace health checks.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Crate semantic version exposed for compatibility smoke tests.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Pixel format for rendered buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PixelFormat {
    /// 8-bit RGBA.
    Rgba8,
    /// 8-bit BGRA.
    Bgra8,
    /// 8-bit grayscale.
    Gray8,
}

/// Render colour mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    /// Normal colour rendering.
    Normal,
    /// Grayscale rendering.
    Grayscale,
    /// High contrast rendering.
    HighContrast,
    /// Inverted colours for reading comfort.
    Inverted,
}

/// Hardware acceleration preference for render planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccelerationPreference {
    /// Let the adapter choose a safe default.
    Auto,
    /// Force deterministic CPU rendering.
    CpuOnly,
    /// Permit GPU compositing after policy and capability checks.
    GpuCompositing,
    /// Experimental vector GPU path. Frontier lane only.
    GpuVectorExperimental,
}

/// Request for one render tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderTileRequest {
    /// Stable document reference for cache isolation.
    pub document_ref: String,
    /// Page index.
    pub page_index: PageIndex,
    /// Tile rectangle in page coordinates.
    pub tile_rect: PdfRect,
    /// Scale multiplier.
    pub scale: f32,
    /// Clockwise page rotation in degrees.
    pub rotation_degrees: i32,
    /// Colour mode.
    pub color_mode: ColorMode,
    /// Requested acceleration policy.
    pub acceleration: AccelerationPreference,
}

impl RenderTileRequest {
    /// Creates a deterministic cache key for a tile request.
    #[must_use]
    pub fn cache_key(&self) -> String {
        format!(
            "{}:{}:{:.3}:{:.3}:{:.3}:{:.3}:{:.4}:{}:{:?}:{:?}",
            self.document_ref,
            self.page_index.0,
            self.tile_rect.x,
            self.tile_rect.y,
            self.tile_rect.width,
            self.tile_rect.height,
            self.scale,
            self.rotation_degrees,
            self.color_mode,
            self.acceleration
        )
    }

    /// Maximum pixel width or height for a single rendered tile.
    const MAX_TILE_DIMENSION_PX: u32 = 16_384;
    /// Maximum byte size for a single RGBA8 rendered tile (64 MiB).
    const MAX_TILE_BYTES: usize = 64 * 1024 * 1024;

    fn checked_pixel_dimensions(&self) -> Result<(u32, u32), RenderError> {
        if !self.tile_rect.x.is_finite()
            || !self.tile_rect.y.is_finite()
            || !self.tile_rect.width.is_finite()
            || !self.tile_rect.height.is_finite()
            || !self.tile_rect.is_non_empty()
        {
            return Err(RenderError::invalid_request(
                "tile_rect must be finite and non-empty",
            ));
        }
        if !self.scale.is_finite() || self.scale <= 0.0 {
            return Err(RenderError::invalid_request(
                "scale must be positive and finite",
            ));
        }
        let scaled_w = (f64::from(self.tile_rect.width) * f64::from(self.scale)).round();
        let scaled_h = (f64::from(self.tile_rect.height) * f64::from(self.scale)).round();
        if !scaled_w.is_finite()
            || !scaled_h.is_finite()
            || scaled_w <= 0.0
            || scaled_h <= 0.0
            || scaled_w > f64::from(Self::MAX_TILE_DIMENSION_PX)
            || scaled_h > f64::from(Self::MAX_TILE_DIMENSION_PX)
        {
            return Err(RenderError::invalid_request(
                "tile dimensions exceed maximum limit",
            ));
        }
        let w = scaled_w.max(1.0) as u32;
        let h = scaled_h.max(1.0) as u32;
        let byte_len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| RenderError::invalid_request("tile byte size overflow"))?;
        if byte_len > Self::MAX_TILE_BYTES {
            return Err(RenderError::invalid_request(
                "tile byte size exceeds maximum limit",
            ));
        }
        Ok((w, h))
    }

    /// Validates tile geometry and scale before dispatching to a renderer.
    ///
    /// # Errors
    ///
    /// Returns a render error if the tile request cannot be fulfilled safely.
    pub fn validate(&self) -> Result<(), RenderError> {
        if self.document_ref.trim().is_empty() {
            return Err(RenderError::invalid_request(
                "document_ref must not be empty",
            ));
        }
        self.checked_pixel_dimensions()?;
        if self.rotation_degrees.rem_euclid(90) != 0 {
            return Err(RenderError::invalid_request(
                "rotation_degrees must be a multiple of 90",
            ));
        }
        Ok(())
    }

    /// Computes validated pixel dimensions `(width, height)` for this tile request.
    ///
    /// # Errors
    ///
    /// Returns a render error if the request is invalid or exceeds the tile dimension/byte limits.
    pub fn pixel_dimensions(&self) -> Result<(u32, u32), RenderError> {
        self.validate()?;
        self.checked_pixel_dimensions()
    }
}

/// Rendered tile payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderedTile {
    /// Deterministic cache key for this tile.
    pub cache_key: String,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Pixel format.
    pub pixel_format: PixelFormat,
    /// Pixel bytes.
    pub bytes: Vec<u8>,
}

/// Renderer error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("render error: {message}")]
pub struct RenderError {
    /// Error message.
    pub message: String,
}

impl RenderError {
    /// Creates an invalid request error.
    #[must_use]
    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Creates an unavailable backend error.
    #[must_use]
    pub fn unavailable(backend_name: &str) -> Self {
        Self {
            message: format!("{backend_name} backend is unavailable in this build"),
        }
    }

    /// Creates a cancelled render error.
    #[must_use]
    pub fn cancelled() -> Self {
        Self {
            message: "render cancelled".to_string(),
        }
    }
}

/// Cooperative cancellation token for viewport tile render queues.
#[derive(Debug, Clone, Default)]
pub struct RenderCancelToken {
    cancelled: Arc<AtomicBool>,
}

impl RenderCancelToken {
    /// Creates an uncancelled token.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the associated render request as cancelled.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    /// Returns true once [`Self::cancel`] has been called.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

/// Abstract render backend.
pub trait RenderBackend: Send + Sync {
    /// Stable backend name for diagnostics.
    fn backend_name(&self) -> &'static str;

    /// Renders a tile.
    fn render_tile(&self, request: RenderTileRequest) -> Result<RenderedTile, RenderError>;

    /// Renders a tile while honouring cooperative cancellation.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::cancelled()`] if cancelled before completion, or any backend error.
    fn render_tile_cancellable(
        &self,
        request: RenderTileRequest,
        cancel: &RenderCancelToken,
    ) -> Result<RenderedTile, RenderError> {
        if cancel.is_cancelled() {
            return Err(RenderError::cancelled());
        }
        self.render_tile(request)
    }

    /// Renders a deterministic page thumbnail.
    ///
    /// # Errors
    ///
    /// Returns a render error if the backend cannot render the thumbnail.
    fn render_page_thumbnail(
        &self,
        document_ref: &str,
        page_index: PageIndex,
        max_px: u32,
    ) -> Result<RenderedTile, RenderError> {
        let side = max_px.max(1) as f32;
        self.render_tile(RenderTileRequest {
            document_ref: document_ref.to_string(),
            page_index,
            tile_rect: PdfRect::new(0.0, 0.0, side, side),
            scale: 1.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        })
    }
}

/// A deterministic placeholder renderer used by Wave 0 tests.
#[derive(Debug, Default, Clone)]
pub struct NullRenderBackend;

impl RenderBackend for NullRenderBackend {
    fn backend_name(&self) -> &'static str {
        "null"
    }

    fn render_tile(&self, request: RenderTileRequest) -> Result<RenderedTile, RenderError> {
        request.validate()?;
        let (width, height) = request.pixel_dimensions()?;
        let byte_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| RenderError::invalid_request("tile byte size overflow"))?;
        Ok(RenderedTile {
            cache_key: request.cache_key(),
            width,
            height,
            pixel_format: PixelFormat::Rgba8,
            bytes: vec![0; byte_len],
        })
    }
}

/// In-memory tile cache used by adapter smoke tests and UI scheduling prototypes.
#[derive(Debug, Clone)]
pub struct RenderTileCache {
    max_entries: usize,
    order: VecDeque<String>,
    tiles: HashMap<String, RenderedTile>,
}

impl RenderTileCache {
    /// Creates a tile cache with a fixed entry count.
    #[must_use]
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            order: VecDeque::new(),
            tiles: HashMap::new(),
        }
    }

    /// Inserts a rendered tile by its cache key, refreshing eviction order on insert/update
    /// (write-refreshed FIFO; `get` does not mutate order).
    pub fn insert(&mut self, tile: RenderedTile) {
        if self.tiles.contains_key(&tile.cache_key) {
            self.order.retain(|key| key != &tile.cache_key);
        }
        self.order.push_back(tile.cache_key.clone());
        self.tiles.insert(tile.cache_key.clone(), tile);
        while self.tiles.len() > self.max_entries {
            if let Some(oldest) = self.order.pop_front() {
                self.tiles.remove(&oldest);
            }
        }
    }

    /// Returns a cached tile.
    #[must_use]
    pub fn get(&self, cache_key: &str) -> Option<&RenderedTile> {
        self.tiles.get(cache_key)
    }

    /// Returns the number of cached tiles.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    /// Returns the aggregate byte length of cached tile buffers.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.tiles.values().map(|tile| tile.bytes.len()).sum()
    }

    /// Returns true when no tiles are cached.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
}

/// PNG-encoded page render produced by the pure-Rust `hayro` renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderedPng {
    /// Zero-based page index that was rendered.
    pub page_index: PageIndex,
    /// Rendered pixel width.
    pub width: u32,
    /// Rendered pixel height.
    pub height: u32,
    /// PNG file bytes.
    pub png_bytes: Vec<u8>,
}

/// Renders a single PDF page to PNG bytes using the pure-Rust `hayro` engine.
///
/// # Errors
///
/// Returns a render error if the scale is invalid, the PDF cannot be parsed, the page index is
/// out of range, the scaled dimensions exceed safety bounds, or PNG encoding fails.
pub fn render_pdf_page_png(
    pdf_bytes: Vec<u8>,
    page_index: PageIndex,
    scale: f32,
) -> Result<RenderedPng, RenderError> {
    if !scale.is_finite() || scale <= 0.0 || scale > 16.0 {
        return Err(RenderError::invalid_request(
            "scale must be finite and in (0.0, 16.0]",
        ));
    }
    let pdf = hayro::hayro_syntax::Pdf::new(pdf_bytes).map_err(|err| {
        RenderError::invalid_request(format!("failed to parse PDF for rendering: {err:?}"))
    })?;
    let page = pdf.pages().get(page_index.0 as usize).ok_or_else(|| {
        RenderError::invalid_request(format!("page index {} out of range", page_index.0))
    })?;

    let (raw_w, raw_h) = page.render_dimensions();
    let scaled_w = f64::from(raw_w) * f64::from(scale);
    let scaled_h = f64::from(raw_h) * f64::from(scale);
    let max_dim = f64::from(RenderTileRequest::MAX_TILE_DIMENSION_PX.min(u32::from(u16::MAX)));
    if !scaled_w.is_finite()
        || !scaled_h.is_finite()
        || scaled_w < 1.0
        || scaled_h < 1.0
        || scaled_w > max_dim
        || scaled_h > max_dim
    {
        return Err(RenderError::invalid_request(
            "scaled page dimensions exceed safety limits",
        ));
    }
    let byte_len = (scaled_w as usize)
        .checked_mul(scaled_h as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| RenderError::invalid_request("rendered page byte size overflow"))?;
    if byte_len > RenderTileRequest::MAX_TILE_BYTES {
        return Err(RenderError::invalid_request(
            "rendered page byte size exceeds safety limit",
        ));
    }

    let cache = hayro::RenderCache::new();
    let pixmap = hayro::render(
        page,
        &cache,
        &hayro::hayro_interpret::InterpreterSettings::default(),
        &hayro::RenderSettings::default(),
        &hayro::PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: hayro::vello_cpu::color::palette::css::WHITE,
        },
    );
    let width = u32::from(pixmap.width());
    let height = u32::from(pixmap.height());
    let png_bytes = pixmap
        .into_png()
        .map_err(|err| RenderError::invalid_request(format!("PNG encoding failed: {err}")))?;

    Ok(RenderedPng {
        page_index,
        width,
        height,
        png_bytes,
    })
}

/// Reads a PDF file from disk and renders one page to PNG bytes using `hayro`.
///
/// # Errors
///
/// Returns a render error if the file cannot be read or rendering fails.
pub fn render_pdf_path_png(
    path: impl AsRef<std::path::Path>,
    page_index: PageIndex,
    scale: f32,
) -> Result<RenderedPng, RenderError> {
    let bytes = std::fs::read(path.as_ref())
        .map_err(|err| RenderError::invalid_request(format!("failed to read PDF: {err}")))?;
    render_pdf_page_png(bytes, page_index, scale)
}

/// Pure-Rust `hayro` implementation of [`RenderBackend`] for tile-based rendering.
#[derive(Debug, Clone)]
pub struct HayroRenderBackend {
    pdf_bytes: Arc<Vec<u8>>,
}

impl HayroRenderBackend {
    /// Creates a `hayro` render backend from in-memory PDF bytes.
    #[must_use]
    pub fn from_bytes(pdf_bytes: Vec<u8>) -> Self {
        Self {
            pdf_bytes: Arc::new(pdf_bytes),
        }
    }

    /// Reads a PDF file from disk and creates a `hayro` render backend.
    ///
    /// # Errors
    ///
    /// Returns a render error if the file cannot be read.
    pub fn from_path(path: impl AsRef<std::path::Path>) -> Result<Self, RenderError> {
        let bytes = std::fs::read(path.as_ref())
            .map_err(|err| RenderError::invalid_request(format!("failed to read PDF: {err}")))?;
        Ok(Self::from_bytes(bytes))
    }
}

impl RenderBackend for HayroRenderBackend {
    fn backend_name(&self) -> &'static str {
        "hayro"
    }

    fn render_tile(&self, request: RenderTileRequest) -> Result<RenderedTile, RenderError> {
        request.validate()?;
        let (width, height) = request.pixel_dimensions()?;
        if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
            return Err(RenderError::invalid_request(
                "tile dimensions exceed hayro u16 limit",
            ));
        }

        let pdf = hayro::hayro_syntax::Pdf::new(Arc::clone(&self.pdf_bytes))
            .map_err(|err| RenderError::invalid_request(format!("failed to parse PDF: {err:?}")))?;
        let page = pdf
            .pages()
            .get(request.page_index.0 as usize)
            .ok_or_else(|| {
                RenderError::invalid_request(format!(
                    "page index {} out of range",
                    request.page_index.0
                ))
            })?;

        let cache = hayro::RenderCache::new();
        let transform = Affine::scale(f64::from(request.scale))
            * Affine::translate((
                -f64::from(request.tile_rect.x),
                -f64::from(request.tile_rect.y),
            ))
            * page.initial_transform(true).to_kurbo();
        let mut ctx = RenderContext::new(width as u16, height as u16);
        hayro::render_into(
            page,
            &cache,
            &hayro::hayro_interpret::InterpreterSettings::default(),
            &hayro::RenderSettings::default(),
            &mut ctx,
            transform,
        );
        ctx.flush();

        let mut pixmap = Pixmap::new(ctx.width(), ctx.height());
        ctx.render_with(
            &mut pixmap,
            &mut Resources::default(),
            RasterizerSettings {
                target_init: TargetInit::Clear(WHITE),
                ..Default::default()
            },
        );

        Ok(RenderedTile {
            cache_key: request.cache_key(),
            width,
            height,
            pixel_format: PixelFormat::Rgba8,
            bytes: pixmap.data_as_u8_slice().to_vec(),
        })
    }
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
    fn null_renderer_returns_sized_tile() {
        let backend = NullRenderBackend;
        let tile = backend
            .render_tile(RenderTileRequest {
                document_ref: "doc".to_string(),
                page_index: PageIndex(0),
                tile_rect: PdfRect::new(0.0, 0.0, 10.0, 10.0),
                scale: 2.0,
                rotation_degrees: 0,
                color_mode: ColorMode::Normal,
                acceleration: AccelerationPreference::CpuOnly,
            })
            .unwrap();
        assert_eq!(backend.backend_name(), "null");
        assert_eq!(tile.width, 20);
        assert_eq!(tile.height, 20);
        assert_eq!(tile.bytes.len(), 20 * 20 * 4);
        assert!(tile.cache_key.contains("doc:0"));
    }

    #[test]
    fn request_validation_rejects_bad_scale() {
        let request = RenderTileRequest {
            document_ref: "doc".to_string(),
            page_index: PageIndex(0),
            tile_rect: PdfRect::new(0.0, 0.0, 10.0, 10.0),
            scale: 0.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        };
        assert!(request.validate().is_err());
    }

    #[test]
    fn pixel_dimensions_preserve_rounding_and_all_request_guards() {
        let mut request = RenderTileRequest {
            document_ref: "doc".to_string(),
            page_index: PageIndex(0),
            tile_rect: PdfRect::new(0.0, 0.0, 10.6, 10.4),
            scale: 1.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        };
        assert_eq!(request.pixel_dimensions().unwrap(), (11, 10));
        request.document_ref = " ".to_string();
        assert!(request.pixel_dimensions().is_err());
        request.document_ref = "doc".to_string();
        request.rotation_degrees = 1;
        assert!(request.pixel_dimensions().is_err());
        request.rotation_degrees = 0;
        request.tile_rect = PdfRect::new(0.0, 0.0, 4096.0, 4097.0);
        assert!(request.pixel_dimensions().is_err());
    }

    #[test]
    fn tile_cache_evicts_oldest_entry() {
        let backend = NullRenderBackend;
        let mut cache = RenderTileCache::new(1);
        let first = backend
            .render_tile(RenderTileRequest {
                document_ref: "doc".to_string(),
                page_index: PageIndex(0),
                tile_rect: PdfRect::new(0.0, 0.0, 10.0, 10.0),
                scale: 1.0,
                rotation_degrees: 0,
                color_mode: ColorMode::Normal,
                acceleration: AccelerationPreference::CpuOnly,
            })
            .unwrap();
        let first_key = first.cache_key.clone();
        cache.insert(first);
        let second = backend
            .render_tile(RenderTileRequest {
                document_ref: "doc".to_string(),
                page_index: PageIndex(1),
                tile_rect: PdfRect::new(0.0, 0.0, 10.0, 10.0),
                scale: 1.0,
                rotation_degrees: 0,
                color_mode: ColorMode::Normal,
                acceleration: AccelerationPreference::CpuOnly,
            })
            .unwrap();
        let second_key = second.cache_key.clone();
        cache.insert(second);
        assert_eq!(cache.len(), 1);
        assert!(cache.get(&first_key).is_none());
        assert!(cache.get(&second_key).is_some());
    }

    #[test]
    fn cancellable_render_stops_when_token_is_cancelled() {
        let backend = NullRenderBackend;
        let token = RenderCancelToken::new();
        token.cancel();
        let err = backend
            .render_tile_cancellable(
                RenderTileRequest {
                    document_ref: "doc".to_string(),
                    page_index: PageIndex(0),
                    tile_rect: PdfRect::new(0.0, 0.0, 10.0, 10.0),
                    scale: 1.0,
                    rotation_degrees: 0,
                    color_mode: ColorMode::Normal,
                    acceleration: AccelerationPreference::CpuOnly,
                },
                &token,
            )
            .unwrap_err();
        assert!(err.message.contains("cancelled"));
    }

    #[test]
    fn request_validation_rejects_infinite_and_oversized_tiles() {
        let infinite = RenderTileRequest {
            document_ref: "doc".to_string(),
            page_index: PageIndex(0),
            tile_rect: PdfRect::new(0.0, 0.0, f32::INFINITY, 10.0),
            scale: 1.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        };
        assert!(infinite.validate().is_err());

        let oversized = RenderTileRequest {
            document_ref: "doc".to_string(),
            page_index: PageIndex(0),
            tile_rect: PdfRect::new(0.0, 0.0, 20_000.0, 10.0),
            scale: 1.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        };
        assert!(oversized.validate().is_err());
    }

    #[test]
    fn tile_cache_update_refreshes_lru_order() {
        let backend = NullRenderBackend;
        let mut cache = RenderTileCache::new(2);
        let req0 = RenderTileRequest {
            document_ref: "doc".to_string(),
            page_index: PageIndex(0),
            tile_rect: PdfRect::new(0.0, 0.0, 10.0, 10.0),
            scale: 1.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        };
        let req1 = RenderTileRequest {
            page_index: PageIndex(1),
            ..req0.clone()
        };
        let req2 = RenderTileRequest {
            page_index: PageIndex(2),
            ..req0.clone()
        };
        let t0 = backend.render_tile(req0.clone()).unwrap();
        let t1 = backend.render_tile(req1).unwrap();
        let t2 = backend.render_tile(req2).unwrap();
        let k0 = t0.cache_key.clone();
        let k1 = t1.cache_key.clone();
        let k2 = t2.cache_key.clone();

        cache.insert(t0);
        cache.insert(t1);
        cache.insert(backend.render_tile(req0).unwrap());
        cache.insert(t2);

        assert!(cache.get(&k0).is_some());
        assert!(cache.get(&k1).is_none());
        assert!(cache.get(&k2).is_some());
    }

    #[test]
    fn hayro_renders_minimal_fixture_to_valid_png() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/minimal/minimal.pdf"
        );
        let rendered = render_pdf_path_png(path, PageIndex(0), 0.5).unwrap();
        assert_eq!(rendered.page_index, PageIndex(0));
        assert!(rendered.width > 0);
        assert!(rendered.height > 0);
        assert!(
            rendered
                .png_bytes
                .starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
        );
    }

    #[test]
    fn hayro_rejects_out_of_range_page_and_bad_scale() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/minimal/minimal.pdf"
        );
        assert!(render_pdf_path_png(path, PageIndex(99), 1.0).is_err());
        assert!(render_pdf_path_png(path, PageIndex(0), 0.0).is_err());
        assert!(render_pdf_path_png(path, PageIndex(0), f32::NAN).is_err());
    }

    #[test]
    fn hayro_backend_renders_tile_and_caches_it() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/corpus/basic/hello-text.pdf"
        );
        let backend = HayroRenderBackend::from_path(path).unwrap();
        assert_eq!(backend.backend_name(), "hayro");

        let request = RenderTileRequest {
            document_ref: "hello-text".to_string(),
            page_index: PageIndex(0),
            tile_rect: PdfRect::new(0.0, 0.0, 100.0, 100.0),
            scale: 1.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        };
        let tile = backend.render_tile(request).unwrap();
        let cache_key = tile.cache_key.clone();
        assert_eq!(tile.width, 100);
        assert_eq!(tile.height, 100);
        assert_eq!(tile.bytes.len(), 100 * 100 * 4);

        let mut cache = RenderTileCache::new(4);
        cache.insert(tile);
        assert!(cache.get(&cache_key).is_some());
    }
}

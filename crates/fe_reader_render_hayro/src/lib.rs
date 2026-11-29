//! Pure-Rust CPU PDF rendering adapter backed by `hayro`.
//!
//! Provides a memory-safe, zero-FFI CPU baseline and differential oracle backend implementing
//! [`fe_reader_render::RenderBackend`] outside `fe_reader_core`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use fe_reader_render::{
    PixelFormat, RenderBackend, RenderCancelToken, RenderError, RenderTileRequest, RenderedTile,
};
use hayro::hayro_interpret::util::TransformExt;
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use std::path::Path;
use std::sync::Arc;

/// Crate name exposed for smoke tests and workspace health checks.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Crate semantic version exposed for compatibility smoke tests.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Pure-Rust `hayro` CPU render adapter.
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
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, RenderError> {
        let bytes = std::fs::read(path.as_ref())
            .map_err(|err| RenderError::invalid_request(format!("failed to read PDF: {err}")))?;
        Ok(Self::from_bytes(bytes))
    }

    fn render_internal(
        &self,
        request: RenderTileRequest,
        cancel: Option<&RenderCancelToken>,
    ) -> Result<RenderedTile, RenderError> {
        if cancel.is_some_and(RenderCancelToken::is_cancelled) {
            return Err(RenderError::cancelled());
        }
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

        if cancel.is_some_and(RenderCancelToken::is_cancelled) {
            return Err(RenderError::cancelled());
        }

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

impl RenderBackend for HayroRenderBackend {
    fn backend_name(&self) -> &'static str {
        "hayro"
    }

    fn render_tile(&self, request: RenderTileRequest) -> Result<RenderedTile, RenderError> {
        self.render_internal(request, None)
    }

    fn render_tile_cancellable(
        &self,
        request: RenderTileRequest,
        cancel: &RenderCancelToken,
    ) -> Result<RenderedTile, RenderError> {
        self.render_internal(request, Some(cancel))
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
    use fe_reader_pdf_model::{PageIndex, PdfRect};
    use fe_reader_render::{AccelerationPreference, ColorMode};
    use std::path::PathBuf;

    fn fixture_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/corpus/basic/text-search-fixture.pdf")
    }

    fn sample_request(page: u32) -> RenderTileRequest {
        RenderTileRequest {
            document_ref: "fixture".to_string(),
            page_index: PageIndex(page),
            tile_rect: PdfRect::new(0.0, 0.0, 128.0, 128.0),
            scale: 1.0,
            rotation_degrees: 0,
            color_mode: ColorMode::Normal,
            acceleration: AccelerationPreference::CpuOnly,
        }
    }

    #[test]
    fn renders_fixture_deterministically_with_non_zero_pixels() {
        let backend = HayroRenderBackend::from_path(fixture_path()).unwrap();
        assert_eq!(backend.backend_name(), "hayro");

        let first = backend.render_tile(sample_request(0)).unwrap();
        let second = backend.render_tile(sample_request(0)).unwrap();
        assert_eq!(first.width, 128);
        assert_eq!(first.height, 128);
        assert_eq!(first.pixel_format, PixelFormat::Rgba8);
        assert_eq!(first.bytes.len(), 128 * 128 * 4);
        assert!(!first.bytes.iter().all(|b| *b == 0));
        assert_eq!(first.bytes, second.bytes);
    }

    #[test]
    fn rejects_out_of_range_page() {
        let backend = HayroRenderBackend::from_path(fixture_path()).unwrap();
        let err = backend.render_tile(sample_request(99)).unwrap_err();
        assert!(err.message.contains("out of range"));
    }

    #[test]
    fn honours_cancel_token() {
        let backend = HayroRenderBackend::from_path(fixture_path()).unwrap();
        let token = RenderCancelToken::new();
        token.cancel();
        let err = backend
            .render_tile_cancellable(sample_request(0), &token)
            .unwrap_err();
        assert!(err.message.contains("cancelled"));
    }
}

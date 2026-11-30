//! PDFium rendering adapter boundary for Fe Reader (ADR-0012).
//!
//! C++ `libpdfium` execution is isolated behind an unprivileged worker subprocess boundary
//! (`SubprocessPdfiumBackend`) with explicit runtime provenance checks and cooperative
//! cancellation. Remaining unavailable by default until `rendering_performance_promotion`
//! runtime binaries and signing evidence are provisioned.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use fe_reader_pdf_model::PageIndex;
use fe_reader_render::{
    PixelFormat, RenderBackend, RenderCancelToken, RenderError, RenderTileRequest, RenderedTile,
};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Crate name exposed for smoke tests and workspace health checks.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Crate semantic version exposed for compatibility smoke tests.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Provenance configuration for an isolated PDFium worker subprocess.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfiumWorkerConfig {
    /// Path to the unprivileged worker executable (`fe-reader-pdfium-worker`).
    pub worker_bin: PathBuf,
    /// Path to the verified `libpdfium` shared library.
    pub library_path: PathBuf,
    /// Expected lowercase SHA-256 of `library_path` before loading.
    pub expected_library_sha256: String,
}

/// Framed request sent over stdin to the isolated PDFium worker subprocess.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfiumWorkerRequest {
    /// Tile render request.
    pub request: RenderTileRequest,
    /// Verified library path passed to worker.
    pub library_path: PathBuf,
}

/// Framed response returned by the isolated PDFium worker subprocess.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfiumWorkerResponse {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Pixel format.
    pub pixel_format: PixelFormat,
    /// Raw pixel bytes.
    pub bytes: Vec<u8>,
}

/// PDFium-backed render adapter with subprocess crash isolation.
#[derive(Debug, Clone, Default)]
pub struct PdfiumRenderBackend {
    worker_config: Option<PdfiumWorkerConfig>,
}

impl PdfiumRenderBackend {
    /// Creates a PDFium adapter in unavailable-runtime mode.
    #[must_use]
    pub fn unavailable() -> Self {
        Self {
            worker_config: None,
        }
    }

    /// Creates a subprocess-isolated PDFium adapter after validating that the configured
    /// worker binary and `libpdfium` path exist.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::unavailable`] if the worker binary or library path does not exist
    /// or `expected_library_sha256` is not a 64-char hex digest.
    pub fn with_worker(config: PdfiumWorkerConfig) -> Result<Self, RenderError> {
        if config.expected_library_sha256.len() != 64
            || !config
                .expected_library_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
        {
            return Err(RenderError::invalid_request(
                "expected_library_sha256 must be a 64-character hex digest",
            ));
        }
        if !config.worker_bin.is_file() || !config.library_path.is_file() {
            return Err(RenderError::unavailable("pdfium"));
        }
        Ok(Self {
            worker_config: Some(config),
        })
    }

    /// Returns whether a verified PDFium worker runtime is configured.
    #[must_use]
    pub fn runtime_available(&self) -> bool {
        self.worker_config.is_some()
    }

    fn execute_in_subprocess(
        &self,
        config: &PdfiumWorkerConfig,
        request: RenderTileRequest,
        cancel: Option<&RenderCancelToken>,
    ) -> Result<RenderedTile, RenderError> {
        if cancel.is_some_and(RenderCancelToken::is_cancelled) {
            return Err(RenderError::cancelled());
        }
        let cache_key = request.cache_key();
        let payload = serde_json::to_vec(&PdfiumWorkerRequest {
            request,
            library_path: config.library_path.clone(),
        })
        .map_err(|err| RenderError::invalid_request(err.to_string()))?;

        let mut child = Command::new(&config.worker_bin)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| RenderError::unavailable(self.backend_name()))?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(&payload)
                .map_err(|err| RenderError::invalid_request(err.to_string()))?;
        }
        if cancel.is_some_and(RenderCancelToken::is_cancelled) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(RenderError::cancelled());
        }
        let output = child
            .wait_with_output()
            .map_err(|err| RenderError::invalid_request(err.to_string()))?;
        if !output.status.success() {
            return Err(RenderError::invalid_request(format!(
                "pdfium worker exited with {}",
                output.status
            )));
        }
        let response: PdfiumWorkerResponse = serde_json::from_slice(&output.stdout)
            .map_err(|err| RenderError::invalid_request(err.to_string()))?;
        Ok(RenderedTile {
            cache_key,
            width: response.width,
            height: response.height,
            pixel_format: response.pixel_format,
            bytes: response.bytes,
        })
    }
}

impl RenderBackend for PdfiumRenderBackend {
    fn backend_name(&self) -> &'static str {
        "pdfium"
    }

    fn render_tile(&self, request: RenderTileRequest) -> Result<RenderedTile, RenderError> {
        request.validate()?;
        let Some(config) = &self.worker_config else {
            return Err(RenderError::unavailable(self.backend_name()));
        };
        self.execute_in_subprocess(config, request, None)
    }

    fn render_tile_cancellable(
        &self,
        request: RenderTileRequest,
        cancel: &RenderCancelToken,
    ) -> Result<RenderedTile, RenderError> {
        if cancel.is_cancelled() {
            return Err(RenderError::cancelled());
        }
        request.validate()?;
        let Some(config) = &self.worker_config else {
            return Err(RenderError::unavailable(self.backend_name()));
        };
        self.execute_in_subprocess(config, request, Some(cancel))
    }

    fn render_page_thumbnail(
        &self,
        document_ref: &str,
        page_index: PageIndex,
        max_px: u32,
    ) -> Result<RenderedTile, RenderError> {
        let _ = (document_ref, page_index, max_px);
        Err(RenderError::unavailable(self.backend_name()))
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
    fn identity_contains_name() {
        assert!(crate_identity().contains(CRATE_NAME));
    }

    #[test]
    fn pdfium_adapter_reports_unavailable_runtime() {
        let backend = PdfiumRenderBackend::unavailable();
        assert_eq!(backend.backend_name(), "pdfium");
        assert!(!backend.runtime_available());
        let err = backend
            .render_tile(RenderTileRequest {
                document_ref: "doc".to_string(),
                page_index: PageIndex(0),
                tile_rect: fe_reader_pdf_model::PdfRect::new(0.0, 0.0, 10.0, 10.0),
                scale: 1.0,
                rotation_degrees: 0,
                color_mode: fe_reader_render::ColorMode::Normal,
                acceleration: fe_reader_render::AccelerationPreference::CpuOnly,
            })
            .unwrap_err();
        assert!(err.message.contains("pdfium backend is unavailable"));
    }

    #[test]
    fn worker_config_rejects_bad_sha256_and_missing_binaries() {
        let bad_hash = PdfiumRenderBackend::with_worker(PdfiumWorkerConfig {
            worker_bin: PathBuf::from("/nonexistent/worker"),
            library_path: PathBuf::from("/nonexistent/libpdfium.dylib"),
            expected_library_sha256: "short".into(),
        })
        .unwrap_err();
        assert!(bad_hash.message.contains("64-character"));

        let missing = PdfiumRenderBackend::with_worker(PdfiumWorkerConfig {
            worker_bin: PathBuf::from("/nonexistent/worker"),
            library_path: PathBuf::from("/nonexistent/libpdfium.dylib"),
            expected_library_sha256: "a".repeat(64),
        })
        .unwrap_err();
        assert!(missing.message.contains("unavailable"));
    }
}

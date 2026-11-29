//! Shared workflow surface facade.
//!
//! One policy-gated entry point (stable operation IDs) for CLI, UniFFI, MCP, web and native
//! shells. Mutations follow `OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify ->
//! AuditReceipt`. External automation sources (MCP, automation, plugin, web) stay plan-only.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use fe_reader_core::{
    DocumentFingerprint, OperationIntent, OperationKind, OperationReceipt, OperationSource,
    PatchOperation, PatchPlan, PatchPlanId, RiskLevel, TransactionJournal, TransactionState,
    VerificationStatus, WriteMode,
};
use fe_reader_pdf_model::{MetadataApplyRequest, PdfDocumentSummary, apply_metadata_update_path};
use fe_reader_security::{PolicyAction, SecurityPolicy, evaluate_policy};
use fe_reader_storage::SignedReceiptEnvelope;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Facade errors.
#[derive(Debug, thiserror::Error)]
pub enum FacadeError {
    /// Security policy or missing approval guard denied the operation.
    #[error("denied: {0}")]
    Denied(String),
    /// Underlying document, write or storage failure.
    #[error("{0}")]
    Failed(String),
}

/// One stable facade operation.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct FacadeOperationSpec {
    /// Stable operation id.
    pub operation_id: &'static str,
    /// Risk level.
    pub risk_level: RiskLevel,
    /// True if the operation can change document bytes.
    pub mutating: bool,
    /// Short description.
    pub summary: &'static str,
}

const fn op(
    operation_id: &'static str,
    risk_level: RiskLevel,
    mutating: bool,
    summary: &'static str,
) -> FacadeOperationSpec {
    FacadeOperationSpec {
        operation_id,
        risk_level,
        mutating,
        summary,
    }
}

/// Canonical operation catalog.
pub const OPERATION_CATALOG: &[FacadeOperationSpec] = &[
    op(
        "fe.reader.open",
        RiskLevel::ReadOnly,
        false,
        "Open a local PDF",
    ),
    op(
        "fe.reader.render_tile",
        RiskLevel::ReadOnly,
        false,
        "Render one tile",
    ),
    op(
        "fe.reader.search",
        RiskLevel::ReadOnly,
        false,
        "Deterministic text search",
    ),
    op(
        "fe.diagnostics.inspect",
        RiskLevel::ReadOnly,
        false,
        "Inspect document",
    ),
    op(
        "fe.diagnostics.metadata",
        RiskLevel::ReadOnly,
        false,
        "Inspect metadata",
    ),
    op(
        "fe.diagnostics.accessibility",
        RiskLevel::ReadOnly,
        false,
        "Accessibility audit",
    ),
    op(
        "fe.diagnostics.prepress",
        RiskLevel::ReadOnly,
        false,
        "Prepress report",
    ),
    op(
        "fe.diagnostics.lab_inspect",
        RiskLevel::ReadOnly,
        false,
        "PDF lab inspection",
    ),
    op(
        "fe.workflow.metadata_plan",
        RiskLevel::DocumentMutation,
        false,
        "Plan a metadata update",
    ),
    op(
        "fe.workflow.metadata_apply",
        RiskLevel::DocumentMutation,
        true,
        "Apply an approved metadata update",
    ),
    op(
        "fe.workflow.receipt_verify",
        RiskLevel::ReadOnly,
        false,
        "Verify a signed receipt",
    ),
];

/// Plan-stage response (never mutates).
#[derive(Debug, Clone, Serialize)]
pub struct FacadeMetadataPlanResponse {
    /// Operation id.
    pub operation_id: &'static str,
    /// Intent.
    pub intent: OperationIntent,
    /// Draft plan (`approved_for_apply == false`).
    pub plan: PatchPlan,
    /// Document summary.
    pub summary: PdfDocumentSummary,
}

/// Approved apply request.
#[derive(Debug, Clone)]
pub struct FacadeMetadataApplyRequest {
    /// Requesting surface.
    pub source: OperationSource,
    /// Input PDF.
    pub input_path: PathBuf,
    /// Output PDF (written atomically).
    pub output_path: PathBuf,
    /// `/Info` key.
    pub key: String,
    /// New value.
    pub value: String,
    /// Persistence strategy.
    pub write_mode: WriteMode,
    /// Approved patch plan id.
    pub plan_id: String,
    /// SHA-256 of the input the plan was approved against.
    pub expected_sha256_hex: String,
    /// Explicit approval token.
    pub approval_token: String,
    /// Optional Ed25519 secret key to sign the receipt.
    pub sign_key_bytes: Option<[u8; 32]>,
}

/// Apply response.
#[derive(Debug, Clone, Serialize)]
pub struct FacadeMetadataApplyResponse {
    /// Operation id.
    pub operation_id: &'static str,
    /// Verified audit receipt.
    pub receipt: OperationReceipt,
    /// Signed receipt, when a key was supplied.
    pub signed_envelope: Option<SignedReceiptEnvelope>,
    /// True when original bytes were preserved (incremental append).
    pub preserved_original_prefix: bool,
    /// Output fingerprint.
    pub fingerprint_after: DocumentFingerprint,
}

/// Stateless workflow facade.
pub struct WorkflowFacade;

impl WorkflowFacade {
    /// Returns the stable operation catalog.
    #[must_use]
    pub fn catalog() -> &'static [FacadeOperationSpec] {
        OPERATION_CATALOG
    }

    /// Inspects a document (read-only).
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read as a PDF.
    pub fn inspect(path: impl AsRef<Path>) -> Result<PdfDocumentSummary, FacadeError> {
        fe_reader_pdf_model::sniff_pdf_path(path).map_err(|e| FacadeError::Failed(e.to_string()))
    }

    /// Plans a metadata update without writing anything.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read as a PDF.
    pub fn plan_metadata_update(
        source: OperationSource,
        path: impl AsRef<Path>,
        key: impl Into<String>,
        value: impl Into<String>,
        write_mode: WriteMode,
    ) -> Result<FacadeMetadataPlanResponse, FacadeError> {
        let summary = Self::inspect(path)?;
        let intent = OperationIntent::mutation(
            source,
            summary.document_id.clone(),
            OperationKind::PlanMutation,
            "metadata_plan",
        )
        .with_document_fingerprint(summary.fingerprint.clone());
        let mut plan = PatchPlan::draft(
            &intent,
            "metadata update plan",
            vec![PatchOperation::SetMetadata {
                key: key.into(),
                value: value.into(),
            }],
        );
        plan.write_mode = write_mode;
        Ok(FacadeMetadataPlanResponse {
            operation_id: "fe.workflow.metadata_plan",
            intent,
            plan,
            summary,
        })
    }

    /// Applies an approved metadata update and returns a verified (optionally signed) receipt.
    ///
    /// # Errors
    ///
    /// Returns [`FacadeError::Denied`] for external automation sources, a missing plan id or
    /// approval token, or a fingerprint mismatch; [`FacadeError::Failed`] for write failures.
    pub fn apply_metadata_update(
        request: FacadeMetadataApplyRequest,
    ) -> Result<FacadeMetadataApplyResponse, FacadeError> {
        if matches!(
            request.source,
            OperationSource::Mcp
                | OperationSource::Automation
                | OperationSource::Plugin
                | OperationSource::Web
        ) {
            return Err(FacadeError::Denied(
                "external automation surfaces are plan-only".into(),
            ));
        }
        let decision = evaluate_policy(
            &SecurityPolicy::default(),
            request.source.clone(),
            PolicyAction::ApplyMutation,
            RiskLevel::DocumentMutation,
        );
        if !decision.allowed {
            return Err(FacadeError::Denied(decision.reason));
        }
        if request.plan_id.trim().is_empty() || request.approval_token.trim().is_empty() {
            return Err(FacadeError::Denied(
                "plan_id and approval_token are required".into(),
            ));
        }
        let summary = Self::inspect(&request.input_path)?;
        if summary.fingerprint.sha256_hex != request.expected_sha256_hex {
            return Err(FacadeError::Denied(
                "document hash does not match approved plan".into(),
            ));
        }
        let applied = apply_metadata_update_path(
            &request.input_path,
            &request.output_path,
            &MetadataApplyRequest {
                expected_fingerprint: summary.fingerprint.clone(),
                key: request.key.clone(),
                value: request.value.clone(),
                write_mode: request.write_mode,
            },
        )
        .map_err(|e| FacadeError::Failed(e.to_string()))?;

        let intent = OperationIntent::mutation(
            request.source,
            summary.document_id.clone(),
            OperationKind::PlanMutation,
            "metadata_apply",
        )
        .with_document_fingerprint(summary.fingerprint.clone());
        let mut plan = PatchPlan::draft(
            &intent,
            "approved metadata update",
            vec![PatchOperation::SetMetadata {
                key: request.key,
                value: request.value,
            }],
        );
        plan.plan_id = PatchPlanId(request.plan_id);
        plan.write_mode = request.write_mode;
        let journal = TransactionJournal::planned(&plan)
            .transition(TransactionState::Verified, "metadata update verified");
        let receipt = OperationReceipt::verified(
            &intent,
            &plan,
            &journal,
            VerificationStatus::Passed,
            applied.fingerprint_after.clone(),
            "metadata update applied and verified",
        );
        let signed_envelope = request
            .sign_key_bytes
            .map(|key| SignedReceiptEnvelope::sign(receipt.clone(), &key, None))
            .transpose()
            .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Ok(FacadeMetadataApplyResponse {
            operation_id: "fe.workflow.metadata_apply",
            receipt,
            signed_envelope,
            preserved_original_prefix: applied.preserved_original_prefix,
            fingerprint_after: applied.fingerprint_after,
        })
    }

    /// Verifies a signed receipt envelope.
    ///
    /// # Errors
    ///
    /// Returns an error if the hash or signature does not verify.
    pub fn verify_receipt_envelope(envelope: &SignedReceiptEnvelope) -> Result<(), FacadeError> {
        envelope
            .verify()
            .map_err(|e| FacadeError::Failed(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/corpus/basic/text-search-fixture.pdf"
    );

    fn request(source: OperationSource, out: &str) -> FacadeMetadataApplyRequest {
        let summary = WorkflowFacade::inspect(FIXTURE).unwrap();
        FacadeMetadataApplyRequest {
            source,
            input_path: FIXTURE.into(),
            output_path: std::env::temp_dir().join(out),
            key: "Title".into(),
            value: "Facade".into(),
            write_mode: WriteMode::IncrementalAppend,
            plan_id: "plan-1".into(),
            expected_sha256_hex: summary.fingerprint.sha256_hex,
            approval_token: "approved".into(),
            sign_key_bytes: Some([9; 32]),
        }
    }

    #[test]
    fn catalog_lists_stable_ids_and_only_apply_mutates() {
        assert_eq!(OPERATION_CATALOG.len(), 11);
        let mutating: Vec<_> = OPERATION_CATALOG.iter().filter(|o| o.mutating).collect();
        assert_eq!(mutating.len(), 1);
        assert_eq!(mutating[0].operation_id, "fe.workflow.metadata_apply");
    }

    #[test]
    fn apply_denies_external_sources_and_missing_guards() {
        for source in [
            OperationSource::Mcp,
            OperationSource::Plugin,
            OperationSource::Web,
        ] {
            assert!(matches!(
                WorkflowFacade::apply_metadata_update(request(source, "fe-deny.pdf")),
                Err(FacadeError::Denied(_))
            ));
        }
        let mut no_token = request(OperationSource::Cli, "fe-deny.pdf");
        no_token.approval_token.clear();
        assert!(WorkflowFacade::apply_metadata_update(no_token).is_err());
        let mut bad_hash = request(OperationSource::Cli, "fe-deny.pdf");
        bad_hash.expected_sha256_hex = "00".repeat(32);
        assert!(WorkflowFacade::apply_metadata_update(bad_hash).is_err());
        assert!(!std::env::temp_dir().join("fe-deny.pdf").exists());
    }

    #[test]
    fn plan_then_apply_then_verify_receipt() {
        let plan = WorkflowFacade::plan_metadata_update(
            OperationSource::Cli,
            FIXTURE,
            "Title",
            "Facade",
            WriteMode::IncrementalAppend,
        )
        .unwrap();
        assert!(!plan.plan.approved_for_apply);

        let out = format!("fe-facade-{}.pdf", std::process::id());
        let response =
            WorkflowFacade::apply_metadata_update(request(OperationSource::Cli, &out)).unwrap();
        assert!(response.preserved_original_prefix);
        WorkflowFacade::verify_receipt_envelope(response.signed_envelope.as_ref().unwrap())
            .unwrap();
        std::fs::remove_file(std::env::temp_dir().join(out)).ok();
    }
}

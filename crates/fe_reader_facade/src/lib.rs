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
use fe_reader_pdf_model::{
    AnnotationApplyRequest, FormFillApplyRequest, MetadataApplyRequest, OptimisationLevel,
    PageOrgApplyRequest, PageOrgOperation, PdfDocumentSummary, PdfMutationOperation,
    PdfMutationResult, PdfOptimisationReceipt, PdfOptimisationRequest, PdfUnifiedMutationRequest,
    RedactionApplyRequest, apply_annotation_path, apply_form_fill_path, apply_metadata_update_path,
    apply_mutation_path, apply_page_ops_path, apply_redaction_path, optimize_pdf_path,
};
use fe_reader_security::{PolicyAction, SecurityPolicy, evaluate_policy};
use fe_reader_storage::SignedReceiptEnvelope;
use serde::Serialize;
use std::path::{Path, PathBuf};

mod signatures;
pub use signatures::*;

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
        "fe.workflow.signature_apply",
        RiskLevel::DocumentMutation,
        true,
        "Prepare or finalize an approved PDF signature",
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

    fn authorize_mutation(
        source: &OperationSource,
        risk: RiskLevel,
        plan_id: &str,
        approval_token: &str,
        input_path: &Path,
        expected_sha256_hex: &str,
    ) -> Result<PdfDocumentSummary, FacadeError> {
        if matches!(
            source,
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
            source.clone(),
            PolicyAction::ApplyMutation,
            risk,
        );
        if !decision.allowed {
            return Err(FacadeError::Denied(decision.reason));
        }
        if plan_id.trim().is_empty() || approval_token.trim().is_empty() {
            return Err(FacadeError::Denied(
                "plan_id and approval_token are required".into(),
            ));
        }
        let summary = Self::inspect(input_path)?;
        if summary.fingerprint.sha256_hex != expected_sha256_hex {
            return Err(FacadeError::Denied(
                "document hash does not match approved plan".into(),
            ));
        }
        Ok(summary)
    }

    fn build_mutation_response(
        ctx: MutationReceiptContext<'_>,
        applied: PdfMutationResult,
    ) -> Result<FacadeMutationResponse, FacadeError> {
        let intent = OperationIntent::mutation(
            ctx.source,
            ctx.summary.document_id,
            OperationKind::PlanMutation,
            ctx.intent_label,
        )
        .with_document_fingerprint(ctx.summary.fingerprint);
        let mut plan = PatchPlan::draft(&intent, ctx.plan_summary, ctx.operations);
        plan.plan_id = PatchPlanId(ctx.plan_id);
        plan.write_mode = applied.write_mode;
        let journal = TransactionJournal::planned(&plan)
            .transition(TransactionState::Verified, &applied.summary);
        let receipt = OperationReceipt::verified(
            &intent,
            &plan,
            &journal,
            VerificationStatus::Passed,
            applied.fingerprint_after.clone(),
            &applied.summary,
        );
        let signed_envelope = ctx
            .sign_key_bytes
            .map(|key| SignedReceiptEnvelope::sign(receipt.clone(), &key, None))
            .transpose()
            .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Ok(FacadeMutationResponse {
            operation_id: ctx.operation_id,
            summary: applied.summary,
            receipt,
            signed_envelope,
            preserved_original_prefix: applied.preserved_original_prefix,
            fingerprint_after: applied.fingerprint_after,
        })
    }

    /// Unified policy-gated mutation entrypoint for metadata, pages, forms, annotations, and redaction.
    pub fn apply_mutation(
        request: FacadeMutationRequest,
    ) -> Result<FacadeMutationResponse, FacadeError> {
        let is_redaction = matches!(request.operation, PdfMutationOperation::RedactTerms { .. });
        let risk = if is_redaction {
            RiskLevel::HighRisk
        } else {
            RiskLevel::DocumentMutation
        };
        let summary = Self::authorize_mutation(
            &request.source,
            risk,
            &request.plan_id,
            &request.approval_token,
            &request.input_path,
            &request.expected_sha256_hex,
        )?;
        let applied = apply_mutation_path(
            &request.input_path,
            &request.output_path,
            &PdfUnifiedMutationRequest {
                expected_fingerprint: summary.fingerprint.clone(),
                operation: request.operation,
                write_mode: request.write_mode,
            },
        )
        .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Self::build_mutation_response(
            MutationReceiptContext {
                operation_id: if is_redaction {
                    "fe.workflow.redaction_apply"
                } else {
                    "fe.workflow.mutation_apply"
                },
                intent_label: "mutation_apply",
                plan_summary: "approved unified mutation",
                source: request.source,
                summary,
                plan_id: request.plan_id,
                operations: vec![PatchOperation::Noop],
                sign_key_bytes: request.sign_key_bytes,
            },
            applied,
        )
    }

    /// Applies an approved PDF optimisation (or inspect-only analysis) and returns receipts.
    pub fn optimize_pdf(
        request: FacadeOptimizeRequest,
    ) -> Result<FacadeOptimizeResponse, FacadeError> {
        let summary = if request.level == OptimisationLevel::InspectOnly {
            Self::inspect(&request.input_path)?
        } else {
            Self::authorize_mutation(
                &request.source,
                RiskLevel::DocumentMutation,
                &request.plan_id,
                &request.approval_token,
                &request.input_path,
                &request.expected_sha256_hex,
            )?
        };
        let applied = optimize_pdf_path(
            &request.input_path,
            &request.output_path,
            &PdfOptimisationRequest {
                plan_id: request.plan_id.clone(),
                expected_fingerprint: summary.fingerprint.clone(),
                level: request.level,
                preserve_signatures: request.preserve_signatures,
                preserve_metadata: request.preserve_metadata,
                allow_image_recompression: false,
                max_visual_delta: Some(0.0),
            },
        )
        .map_err(|e| FacadeError::Failed(e.to_string()))?;

        let intent = OperationIntent::mutation(
            request.source,
            summary.document_id,
            OperationKind::PlanMutation,
            "pdf_optimize",
        )
        .with_document_fingerprint(summary.fingerprint);
        let mut plan = PatchPlan::draft(
            &intent,
            "approved pdf optimization",
            vec![PatchOperation::Noop],
        );
        plan.plan_id = PatchPlanId(request.plan_id);
        plan.write_mode = applied.write_mode;
        let journal = TransactionJournal::planned(&plan)
            .transition(TransactionState::Verified, "pdf optimization verified");
        let receipt = OperationReceipt::verified(
            &intent,
            &plan,
            &journal,
            VerificationStatus::Passed,
            applied.fingerprint_after.clone(),
            "pdf optimization completed",
        );
        let signed_envelope = request
            .sign_key_bytes
            .map(|key| SignedReceiptEnvelope::sign(receipt.clone(), &key, None))
            .transpose()
            .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Ok(FacadeOptimizeResponse {
            operation_id: "fe.workflow.pdf_optimize",
            optimization_receipt: applied.receipt,
            receipt,
            signed_envelope,
            fingerprint_after: applied.fingerprint_after,
        })
    }

    /// Applies an approved page-organization operation and returns a verified audit receipt.
    pub fn apply_page_ops(
        request: FacadePageOpsApplyRequest,
    ) -> Result<FacadeMutationResponse, FacadeError> {
        let summary = Self::authorize_mutation(
            &request.source,
            RiskLevel::DocumentMutation,
            &request.plan_id,
            &request.approval_token,
            &request.input_path,
            &request.expected_sha256_hex,
        )?;
        let applied = apply_page_ops_path(
            &request.input_path,
            &request.output_path,
            &PageOrgApplyRequest {
                expected_fingerprint: summary.fingerprint.clone(),
                operation: request.operation,
                write_mode: request.write_mode,
            },
        )
        .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Self::build_mutation_response(
            MutationReceiptContext {
                operation_id: "fe.workflow.page_ops_apply",
                intent_label: "page_ops_apply",
                plan_summary: "approved page organization",
                source: request.source,
                summary,
                plan_id: request.plan_id,
                operations: vec![PatchOperation::Noop],
                sign_key_bytes: request.sign_key_bytes,
            },
            applied,
        )
    }

    /// Applies an approved AcroForm fill/flatten operation and returns a verified audit receipt.
    pub fn apply_form_fill(
        request: FacadeFormFillApplyRequest,
    ) -> Result<FacadeMutationResponse, FacadeError> {
        let summary = Self::authorize_mutation(
            &request.source,
            RiskLevel::DocumentMutation,
            &request.plan_id,
            &request.approval_token,
            &request.input_path,
            &request.expected_sha256_hex,
        )?;
        let applied = apply_form_fill_path(
            &request.input_path,
            &request.output_path,
            &FormFillApplyRequest {
                expected_fingerprint: summary.fingerprint.clone(),
                fields: request.fields,
                flatten: request.flatten,
                write_mode: request.write_mode,
            },
        )
        .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Self::build_mutation_response(
            MutationReceiptContext {
                operation_id: "fe.workflow.form_fill_apply",
                intent_label: "form_fill_apply",
                plan_summary: "approved form fill",
                source: request.source,
                summary,
                plan_id: request.plan_id,
                operations: vec![PatchOperation::Noop],
                sign_key_bytes: request.sign_key_bytes,
            },
            applied,
        )
    }

    /// Applies an approved annotation addition and returns a verified audit receipt.
    pub fn apply_annotation(
        request: FacadeAnnotationApplyRequest,
    ) -> Result<FacadeMutationResponse, FacadeError> {
        let summary = Self::authorize_mutation(
            &request.source,
            RiskLevel::DocumentMutation,
            &request.plan_id,
            &request.approval_token,
            &request.input_path,
            &request.expected_sha256_hex,
        )?;
        let applied = apply_annotation_path(
            &request.input_path,
            &request.output_path,
            &AnnotationApplyRequest {
                expected_fingerprint: summary.fingerprint.clone(),
                page_index: request.page_index,
                subtype: request.subtype,
                contents: request.contents,
                rect: request.rect,
                write_mode: request.write_mode,
                paper_markup: request.paper_markup,
            },
        )
        .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Self::build_mutation_response(
            MutationReceiptContext {
                operation_id: "fe.workflow.annotation_apply",
                intent_label: "annotation_apply",
                plan_summary: "approved annotation addition",
                source: request.source,
                summary,
                plan_id: request.plan_id,
                operations: vec![PatchOperation::Noop],
                sign_key_bytes: request.sign_key_bytes,
            },
            applied,
        )
    }

    /// Applies an approved secure redaction rewrite and returns a verified audit receipt.
    pub fn apply_secure_redaction(
        request: FacadeRedactionApplyRequest,
    ) -> Result<FacadeMutationResponse, FacadeError> {
        let summary = Self::authorize_mutation(
            &request.source,
            RiskLevel::HighRisk,
            &request.plan_id,
            &request.approval_token,
            &request.input_path,
            &request.expected_sha256_hex,
        )?;
        let applied = apply_redaction_path(
            &request.input_path,
            &request.output_path,
            &RedactionApplyRequest {
                expected_fingerprint: summary.fingerprint.clone(),
                terms: request.terms,
                scrub_metadata: request.scrub_metadata,
                write_mode: request.write_mode,
            },
        )
        .map_err(|e| FacadeError::Failed(e.to_string()))?;
        Self::build_mutation_response(
            MutationReceiptContext {
                operation_id: "fe.workflow.redaction_apply",
                intent_label: "redaction_apply",
                plan_summary: "approved secure redaction",
                source: request.source,
                summary,
                plan_id: request.plan_id,
                operations: vec![PatchOperation::RedactRegion {
                    page_index: 0,
                    region: "sanitizing_rewrite".into(),
                }],
                sign_key_bytes: request.sign_key_bytes,
            },
            applied,
        )
    }
}

struct MutationReceiptContext<'a> {
    operation_id: &'static str,
    intent_label: &'a str,
    plan_summary: &'a str,
    source: OperationSource,
    summary: PdfDocumentSummary,
    plan_id: String,
    operations: Vec<PatchOperation>,
    sign_key_bytes: Option<[u8; 32]>,
}

/// Unified approved mutation request through the shared workflow facade.
#[derive(Debug, Clone)]
pub struct FacadeMutationRequest {
    /// Originating surface.
    pub source: OperationSource,
    /// Input PDF path.
    pub input_path: PathBuf,
    /// Output PDF path.
    pub output_path: PathBuf,
    /// Document hash the plan was approved against.
    pub expected_sha256_hex: String,
    /// Approved plan identifier.
    pub plan_id: String,
    /// Explicit approval token.
    pub approval_token: String,
    /// Mutation operation to apply.
    pub operation: PdfMutationOperation,
    /// Persistence strategy.
    pub write_mode: WriteMode,
    /// Optional 32-byte Ed25519 key for signing the receipt envelope.
    pub sign_key_bytes: Option<[u8; 32]>,
}

/// Approved page-organization apply request through the shared workflow facade.
#[derive(Debug, Clone)]
pub struct FacadePageOpsApplyRequest {
    /// Originating surface.
    pub source: OperationSource,
    /// Input PDF path.
    pub input_path: PathBuf,
    /// Output PDF path.
    pub output_path: PathBuf,
    /// Document hash the plan was approved against.
    pub expected_sha256_hex: String,
    /// Approved plan identifier.
    pub plan_id: String,
    /// Explicit approval token.
    pub approval_token: String,
    /// Page-organization operation.
    pub operation: PageOrgOperation,
    /// Persistence strategy.
    pub write_mode: WriteMode,
    /// Optional 32-byte Ed25519 key for signing the receipt envelope.
    pub sign_key_bytes: Option<[u8; 32]>,
}

/// Approved AcroForm fill/flatten apply request through the shared workflow facade.
#[derive(Debug, Clone)]
pub struct FacadeFormFillApplyRequest {
    /// Originating surface.
    pub source: OperationSource,
    /// Input PDF path.
    pub input_path: PathBuf,
    /// Output PDF path.
    pub output_path: PathBuf,
    /// Document hash the plan was approved against.
    pub expected_sha256_hex: String,
    /// Approved plan identifier.
    pub plan_id: String,
    /// Explicit approval token.
    pub approval_token: String,
    /// `(field_name, value)` pairs.
    pub fields: Vec<(String, String)>,
    /// Flatten AcroForm after filling.
    pub flatten: bool,
    /// Persistence strategy.
    pub write_mode: WriteMode,
    /// Optional 32-byte Ed25519 key for signing the receipt envelope.
    pub sign_key_bytes: Option<[u8; 32]>,
}

/// Approved annotation apply request through the shared workflow facade.
#[derive(Debug, Clone)]
pub struct FacadeAnnotationApplyRequest {
    /// Originating surface.
    pub source: OperationSource,
    /// Input PDF path.
    pub input_path: PathBuf,
    /// Output PDF path.
    pub output_path: PathBuf,
    /// Document hash the plan was approved against.
    pub expected_sha256_hex: String,
    /// Approved plan identifier.
    pub plan_id: String,
    /// Explicit approval token.
    pub approval_token: String,
    /// Zero-based page index.
    pub page_index: u32,
    /// Annotation subtype (`Text`, `FreeText`, or `Highlight`).
    pub subtype: String,
    /// Annotation contents.
    pub contents: String,
    /// Bounding rectangle `[x1, y1, x2, y2]`.
    pub rect: [f64; 4],
    /// Persistence strategy.
    pub write_mode: WriteMode,
    /// Optional PaperKit markup payload preserved on the annotation.
    pub paper_markup: Option<Vec<u8>>,
    /// Optional 32-byte Ed25519 key for signing the receipt envelope.
    pub sign_key_bytes: Option<[u8; 32]>,
}

/// Approved secure redaction apply request through the shared workflow facade.
#[derive(Debug, Clone)]
pub struct FacadeRedactionApplyRequest {
    /// Originating surface.
    pub source: OperationSource,
    /// Input PDF path.
    pub input_path: PathBuf,
    /// Output PDF path.
    pub output_path: PathBuf,
    /// Document hash the plan was approved against.
    pub expected_sha256_hex: String,
    /// Approved plan identifier.
    pub plan_id: String,
    /// Explicit approval token.
    pub approval_token: String,
    /// Terms to redact.
    pub terms: Vec<String>,
    /// Scrub `/Info` and `/Metadata` entries.
    pub scrub_metadata: bool,
    /// Persistence strategy (`SanitizingRewrite`).
    pub write_mode: WriteMode,
    /// Optional 32-byte Ed25519 key for signing the receipt envelope.
    pub sign_key_bytes: Option<[u8; 32]>,
}

/// Approved PDF optimisation request through the shared workflow facade.
#[derive(Debug, Clone)]
pub struct FacadeOptimizeRequest {
    /// Originating surface.
    pub source: OperationSource,
    /// Input PDF path.
    pub input_path: PathBuf,
    /// Output PDF path (ignored when `level == InspectOnly`).
    pub output_path: PathBuf,
    /// Document hash the plan was approved against.
    pub expected_sha256_hex: String,
    /// Approved plan identifier.
    pub plan_id: String,
    /// Explicit approval token (may be empty for `InspectOnly`).
    pub approval_token: String,
    /// Optimisation level.
    pub level: OptimisationLevel,
    /// Refuse to invalidate signatures unless set to `false`.
    pub preserve_signatures: bool,
    /// Preserve `/Info` and `/Metadata`.
    pub preserve_metadata: bool,
    /// Optional 32-byte Ed25519 key for signing the receipt envelope.
    pub sign_key_bytes: Option<[u8; 32]>,
}

/// Verified PDF optimisation response emitted by [`WorkflowFacade`].
#[derive(Debug, Clone, Serialize)]
pub struct FacadeOptimizeResponse {
    /// Stable operation id.
    pub operation_id: &'static str,
    /// Detailed before/after optimisation receipt.
    pub optimization_receipt: PdfOptimisationReceipt,
    /// Audit receipt.
    pub receipt: OperationReceipt,
    /// Optional signed receipt envelope.
    pub signed_envelope: Option<SignedReceiptEnvelope>,
    /// Resulting document fingerprint.
    pub fingerprint_after: DocumentFingerprint,
}

/// Verified mutation response emitted by [`WorkflowFacade`].
#[derive(Debug, Clone, Serialize)]
pub struct FacadeMutationResponse {
    /// Stable operation id.
    pub operation_id: &'static str,
    /// Human-readable summary of applied changes.
    pub summary: String,
    /// Audit receipt.
    pub receipt: OperationReceipt,
    /// Optional signed receipt envelope.
    pub signed_envelope: Option<SignedReceiptEnvelope>,
    /// True when original prefix was preserved.
    pub preserved_original_prefix: bool,
    /// Resulting document fingerprint.
    pub fingerprint_after: DocumentFingerprint,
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
        assert_eq!(OPERATION_CATALOG.len(), 12);
        let mutating: Vec<_> = OPERATION_CATALOG.iter().filter(|o| o.mutating).collect();
        assert_eq!(mutating.len(), 2);
        assert_eq!(mutating[0].operation_id, "fe.workflow.metadata_apply");
        assert_eq!(mutating[1].operation_id, "fe.workflow.signature_apply");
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

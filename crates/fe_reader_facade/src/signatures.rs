//! Approved PDF signature writes through the shared policy and transaction boundary.

use crate::{FacadeError, WorkflowFacade};
use fe_reader_core::{
    DocumentFingerprint, OperationIntent, OperationKind, OperationReceipt, OperationSource,
    PatchOperation, PatchPlan, PatchPlanId, RiskLevel, TransactionJournal, TransactionJournalEntry,
    TransactionJournalSidecar, TransactionPhase, TransactionState, VerificationStatus,
    write_transaction_sidecar,
};
use fe_reader_pdf_model::{
    PdfSignaturesReport, PreparedPdfSignature, finalize_signature_bytes, inspect_signatures_bytes,
    prepare_signature_placeholder_bytes,
};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The two approved stages of a detached PDF signature.
#[derive(Debug, Clone)]
pub enum FacadeSignatureOperation {
    /// Create a registered signature field and reserve its CMS payload.
    Prepare {
        /// Signer display name.
        signer_name: String,
        /// Optional signing reason.
        reason: Option<String>,
        /// Reserved CMS payload capacity.
        reserve_bytes: usize,
    },
    /// Fill the approved placeholder with externally generated CMS bytes.
    Finalize {
        /// Exact ranges returned by preparation.
        byte_range: [u64; 4],
        /// Externally generated DER CMS payload; no signing keys are handled here.
        cms_der: Vec<u8>,
    },
}

/// Approval and document identity required for either signing stage.
#[derive(Debug, Clone)]
pub struct FacadeSignatureRequest {
    /// Originating surface; external automation remains plan-only.
    pub source: OperationSource,
    /// Input PDF, or prepared PDF for finalization.
    pub input_path: PathBuf,
    /// Atomically persisted output PDF.
    pub output_path: PathBuf,
    /// SHA-256 of the exact input approved by the caller.
    pub expected_sha256_hex: String,
    /// Approved plan identifier.
    pub plan_id: String,
    /// Explicit approval token.
    pub approval_token: String,
    /// Signing stage and its concrete inputs.
    pub operation: FacadeSignatureOperation,
}

/// Verified PDF structure and audit evidence for one signing stage.
#[derive(Debug, Clone, Serialize)]
pub struct FacadeSignatureResponse {
    /// Stable facade operation id.
    pub operation_id: &'static str,
    /// The typed, approved operation plan.
    pub plan: PatchPlan,
    /// Audit receipt; verification covers byte integrity, not CMS trust.
    pub receipt: OperationReceipt,
    /// Durable recovery journal written before changing output bytes.
    pub journal_path: PathBuf,
    /// Detached bytes and ranges for preparation, absent after finalization.
    pub prepared: Option<PreparedPdfSignature>,
    /// Read-only structural signature inspection.
    pub signatures: PdfSignaturesReport,
}

fn failed(error: impl std::fmt::Display) -> FacadeError {
    FacadeError::Failed(error.to_string())
}

fn companion_path(output: &Path, transaction_id: &str, suffix: &str) -> PathBuf {
    let mut name = output.as_os_str().to_os_string();
    name.push(format!(".{transaction_id}.{suffix}"));
    PathBuf::from(name)
}

struct SignatureJournal {
    intent: OperationIntent,
    plan: PatchPlan,
    journal: TransactionJournal,
    sidecar: TransactionJournalSidecar,
    path: PathBuf,
}

impl SignatureJournal {
    fn checkpoint(&mut self, phase: TransactionPhase, note: &str) -> Result<(), FacadeError> {
        let entry = TransactionJournalEntry::for_plan(
            &self.journal.transaction_id,
            &self.intent,
            &self.plan,
            phase,
            self.sidecar.entries.len() as u64,
            note,
        );
        self.sidecar.append(entry).map_err(failed)?;
        write_transaction_sidecar(&self.path, &self.sidecar).map_err(failed)
    }
}

impl WorkflowFacade {
    /// Applies one signature stage after hash, plan, approval and policy checks.
    ///
    /// Writes a recovery journal before applying, verifies staged bytes, then atomically
    /// persists the PDF and emits an audit receipt. CMS trust verification is external.
    pub fn apply_signature(
        request: FacadeSignatureRequest,
    ) -> Result<FacadeSignatureResponse, FacadeError> {
        let operation = match &request.operation {
            FacadeSignatureOperation::Prepare {
                signer_name,
                reason,
                reserve_bytes,
            } => PatchOperation::PrepareSignature {
                signer_name: signer_name.clone(),
                reason: reason.clone(),
                reserve_bytes: *reserve_bytes,
            },
            FacadeSignatureOperation::Finalize {
                byte_range,
                cms_der,
            } => PatchOperation::FinalizeSignature {
                byte_range: *byte_range,
                cms_sha256_hex: DocumentFingerprint::from_bytes(cms_der).sha256_hex,
            },
        };
        let summary = Self::inspect(&request.input_path)?;
        let intent = OperationIntent::mutation(
            request.source.clone(),
            summary.document_id.clone(),
            OperationKind::PlanMutation,
            "signature_apply",
        )
        .with_document_fingerprint(summary.fingerprint.clone());
        let mut plan = PatchPlan::draft(
            &intent,
            "approved PDF signature stage; byte integrity only, no CMS trust assertion",
            vec![operation],
        );
        plan.plan_id = PatchPlanId(request.plan_id.clone());
        Self::authorize_mutation(
            &request.source,
            RiskLevel::DocumentMutation,
            &request.plan_id,
            &request.approval_token,
            &request.input_path,
            &request.expected_sha256_hex,
        )?;
        let input = fs::read(&request.input_path).map_err(failed)?;
        if DocumentFingerprint::from_bytes(&input) != summary.fingerprint
            || summary.fingerprint.sha256_hex != request.expected_sha256_hex
        {
            return Err(FacadeError::Denied(
                "document changed after approval".into(),
            ));
        }
        plan = plan.approved();
        let journal = TransactionJournal::planned(&plan);
        let path = companion_path(
            &request.output_path,
            &journal.transaction_id.0,
            "signature-journal.json",
        );
        let temp_path = companion_path(
            &request.output_path,
            &journal.transaction_id.0,
            "signature-tmp",
        );
        let mut sidecar = TransactionJournalSidecar::new();
        sidecar
            .append(TransactionJournalEntry::intent_received(
                &journal.transaction_id,
                &intent,
                "approved signature request received",
            ))
            .map_err(failed)?;
        let mut transaction = SignatureJournal {
            intent,
            plan,
            journal,
            sidecar,
            path,
        };
        transaction.checkpoint(
            TransactionPhase::PlanGenerated,
            "typed signature plan recorded",
        )?;
        transaction.checkpoint(
            TransactionPhase::Approved,
            "policy, approval token and input hash verified",
        )?;
        let mut temp_created = false;
        let mut persisted = false;
        let result = (|| {
            transaction.checkpoint(TransactionPhase::Applying, "staging signature output")?;
            let (output, prepared) = match &request.operation {
                FacadeSignatureOperation::Prepare {
                    signer_name,
                    reason,
                    reserve_bytes,
                } => {
                    let prepared = prepare_signature_placeholder_bytes(
                        &input,
                        signer_name,
                        reason.as_deref(),
                        *reserve_bytes,
                    )
                    .map_err(failed)?;
                    (prepared.prepared_bytes.clone(), Some(prepared))
                }
                FacadeSignatureOperation::Finalize {
                    byte_range,
                    cms_der,
                } => (
                    finalize_signature_bytes(&input, *byte_range, cms_der).map_err(failed)?,
                    None,
                ),
            };
            let mut staged = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp_path)
                .map_err(failed)?;
            temp_created = true;
            staged.write_all(&output).map_err(failed)?;
            staged.sync_all().map_err(failed)?;
            drop(staged);
            transaction.checkpoint(
                TransactionPhase::Verifying,
                "verifying staged PDF and input identity",
            )?;
            let staged_bytes = fs::read(&temp_path).map_err(failed)?;
            if staged_bytes != output {
                return Err(FacadeError::Failed(
                    "staged PDF bytes changed before commit".into(),
                ));
            }
            let signatures = inspect_signatures_bytes(&staged_bytes).map_err(failed)?;
            if DocumentFingerprint::from_bytes(&fs::read(&request.input_path).map_err(failed)?)
                != summary.fingerprint
            {
                return Err(FacadeError::Denied("document changed before commit".into()));
            }
            fs::rename(&temp_path, &request.output_path).map_err(failed)?;
            persisted = true;
            transaction.checkpoint(
                TransactionPhase::Committed,
                "PDF byte integrity verified and output committed",
            )?;
            Ok((
                DocumentFingerprint::from_bytes(&output),
                prepared,
                signatures,
            ))
        })();
        let (fingerprint_after, prepared, signatures) = match result {
            Ok(value) => value,
            Err(error) => {
                if temp_created && !persisted {
                    let _ = fs::remove_file(&temp_path);
                }
                let phase = if persisted {
                    TransactionPhase::RecoveryRequired
                } else {
                    TransactionPhase::Aborted
                };
                let _ = transaction.checkpoint(phase, &error.to_string());
                return Err(error);
            }
        };
        transaction.journal = transaction.journal.transition(
            TransactionState::Verified,
            "PDF structure and signed byte slices verified; CMS trust not evaluated",
        );
        let receipt = OperationReceipt::verified(
            &transaction.intent,
            &transaction.plan,
            &transaction.journal,
            VerificationStatus::Passed,
            fingerprint_after,
            "signature stage completed; verification covers PDF byte integrity, not signer trust",
        );
        Ok(FacadeSignatureResponse {
            operation_id: "fe.workflow.signature_apply",
            plan: transaction.plan,
            receipt,
            journal_path: transaction.path,
            prepared,
            signatures,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fe_reader_core::{TransactionId, read_transaction_sidecar};

    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/corpus/basic/text-search-fixture.pdf"
    );

    fn output_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fe-signatures-{}", TransactionId::new().0));
        fs::create_dir(&dir).unwrap();
        dir
    }

    fn request(output: &Path) -> FacadeSignatureRequest {
        FacadeSignatureRequest {
            source: OperationSource::Cli,
            input_path: FIXTURE.into(),
            output_path: output.into(),
            expected_sha256_hex: DocumentFingerprint::from_bytes(&fs::read(FIXTURE).unwrap())
                .sha256_hex,
            plan_id: "approved-signature-plan".into(),
            approval_token: "approved".into(),
            operation: FacadeSignatureOperation::Prepare {
                signer_name: "Test".into(),
                reason: None,
                reserve_bytes: 128,
            },
        }
    }

    #[test]
    fn signature_writes_deny_missing_guards_and_external_sources_without_artifacts() {
        let dir = output_dir();
        let base = request(&dir.join("denied.pdf"));
        let mut cases = Vec::new();
        for source in [
            OperationSource::Mcp,
            OperationSource::Automation,
            OperationSource::Plugin,
            OperationSource::Web,
        ] {
            cases.push(FacadeSignatureRequest {
                source,
                ..base.clone()
            });
        }
        cases.push(FacadeSignatureRequest {
            approval_token: String::new(),
            ..base.clone()
        });
        cases.push(FacadeSignatureRequest {
            plan_id: String::new(),
            ..base.clone()
        });
        cases.push(FacadeSignatureRequest {
            expected_sha256_hex: "00".repeat(32),
            ..base
        });
        for request in cases {
            assert!(matches!(
                WorkflowFacade::apply_signature(request),
                Err(FacadeError::Denied(_))
            ));
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn approved_signature_stages_emit_matching_receipts_and_committed_journals() {
        let dir = output_dir();
        let prepared_path = dir.join("prepared.pdf");
        let response = WorkflowFacade::apply_signature(request(&prepared_path)).unwrap();
        assert!(response.plan.approved_for_apply);
        assert!(matches!(
            response.plan.operations[0],
            PatchOperation::PrepareSignature { .. }
        ));
        assert_eq!(
            response.receipt.verification_status,
            VerificationStatus::Passed
        );
        let journal = read_transaction_sidecar(&response.journal_path).unwrap();
        assert_eq!(journal.latest().unwrap().phase, TransactionPhase::Committed);
        assert_eq!(
            journal.entries[0].transaction_id,
            response.receipt.transaction_id.as_ref().unwrap().0
        );
        let prepared = response.prepared.unwrap();
        let final_request = FacadeSignatureRequest {
            input_path: prepared_path.clone(),
            expected_sha256_hex: DocumentFingerprint::from_bytes(&fs::read(prepared_path).unwrap())
                .sha256_hex,
            operation: FacadeSignatureOperation::Finalize {
                byte_range: prepared.byte_range,
                cms_der: vec![0x30, 0x03, 0x02, 0x01, 0x01],
            },
            ..request(&dir.join("signed.pdf"))
        };
        let finalized = WorkflowFacade::apply_signature(final_request).unwrap();
        assert!(matches!(
            finalized.plan.operations[0],
            PatchOperation::FinalizeSignature { .. }
        ));
        assert_eq!(finalized.signatures.signature_count, 1);
        assert!(finalized.signatures.all_byte_ranges_intact);
        let journal = read_transaction_sidecar(&finalized.journal_path).unwrap();
        assert_eq!(journal.latest().unwrap().phase, TransactionPhase::Committed);
        assert!(!journal.recovery_required());
        assert_eq!(
            finalized.receipt.document_fingerprint_after.unwrap(),
            DocumentFingerprint::from_bytes(&fs::read(dir.join("signed.pdf")).unwrap())
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn invalid_signature_stage_preserves_existing_output_and_records_abort() {
        let dir = output_dir();
        let out = dir.join("existing.pdf");
        fs::write(&out, b"keep existing output").unwrap();
        let request = FacadeSignatureRequest {
            operation: FacadeSignatureOperation::Finalize {
                byte_range: [0, 1, u64::MAX, 1],
                cms_der: vec![1],
            },
            ..request(&out)
        };
        assert!(WorkflowFacade::apply_signature(request).is_err());
        assert_eq!(fs::read(&out).unwrap(), b"keep existing output");
        let journal_path = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.to_string_lossy().ends_with(".signature-journal.json"))
            .unwrap();
        let journal = read_transaction_sidecar(journal_path).unwrap();
        assert_eq!(journal.latest().unwrap().phase, TransactionPhase::Aborted);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::remove_dir_all(dir).unwrap();
    }
}

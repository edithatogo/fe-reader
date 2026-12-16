//! Fe Reader CLI Wave 0 harness.

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use fe_reader_accessibility::AccessibilityAuditReport;
use fe_reader_core::{
    OperationIntent, OperationKind, OperationSource, PatchOperation, PatchPlan, RiskLevel,
    TransactionId, TransactionJournalEntry, TransactionJournalSidecar, TransactionPhase,
    list_recovery_required_transaction_sidecars, read_transaction_sidecar,
    write_transaction_sidecar,
};
use fe_reader_facade::WorkflowFacade;
use fe_reader_metadata::{MetadataOperation, MetadataScrubMode};
use fe_reader_prepress::PrepressReport;
use fe_reader_render::RenderBackend;
use fe_reader_search::{SearchQuery, build_search_index_records, search_spans};
use fe_reader_security::{PdfActiveContentKind, evaluate_pdf_active_content_policy};
use fe_reader_security::{PolicyAction, SecurityPolicy, evaluate_policy};
use std::path::{Path, PathBuf};

#[cfg(feature = "mimalloc-allocator")]
#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Local-first PDF workflow platform CLI.
#[derive(Debug, Parser)]
#[command(name = "fe-reader", version, about = "Fe Reader Wave 0 CLI harness")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print build and contract information.
    Doctor,
    /// Inspect a PDF path without mutating it.
    Inspect {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect PDF metadata without mutating it.
    Metadata {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Diff two PDF metadata snapshots without mutating either document.
    MetadataDiff {
        /// Path to the before PDF file.
        before: String,
        /// Path to the after PDF file.
        after: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Plan a metadata scrub without applying document writes.
    MetadataScrub {
        /// Path to a PDF file.
        path: String,
        /// Scrub profile: preserve, clean-share, aggressive.
        #[arg(long, default_value = "clean-share")]
        profile: String,
        /// Require plan-only output. Apply is intentionally unavailable in Wave 2.
        #[arg(long)]
        plan_only: bool,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Generate a prepress report without mutating the document.
    Prepress {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Generate an accessibility audit report without mutating the document.
    Accessibility {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Persist or inspect transaction journals.
    Journal {
        #[command(subcommand)]
        command: JournalCommand,
    },
    /// Inspect platform adapter contracts without calling native platform APIs.
    Platform {
        #[command(subcommand)]
        command: PlatformCommand,
    },
    /// Inspect PDF internals without mutating or executing active content.
    Lab {
        #[command(subcommand)]
        command: LabCommand,
    },
    /// Render a PDF page to PNG using the pure-Rust hayro renderer.
    Render {
        /// Path to a PDF file.
        path: String,
        /// Zero-based page index.
        #[arg(long, default_value_t = 0)]
        page: u32,
        /// Scale multiplier.
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Optional output PNG path.
        #[arg(long)]
        out: Option<String>,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Extract deterministic text spans from a PDF without mutating it.
    ExtractText {
        /// Path to a PDF file.
        path: String,
        /// Optional zero-based page index filter.
        #[arg(long)]
        page: Option<u32>,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Search extracted text with deterministic literal matching.
    Search {
        /// Path to a PDF file.
        path: String,
        /// Literal query text.
        query: String,
        /// Match case exactly.
        #[arg(long)]
        case_sensitive: bool,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Render one deterministic tile through the render adapter boundary.
    RenderTile {
        /// Path to a PDF file.
        path: String,
        /// Zero-based page index.
        #[arg(long, default_value_t = 0)]
        page: u32,
        /// Tile left x coordinate in PDF points.
        #[arg(long, default_value_t = 0.0)]
        x: f32,
        /// Tile bottom y coordinate in PDF points.
        #[arg(long, default_value_t = 0.0)]
        y: f32,
        /// Tile width in PDF points.
        #[arg(long, default_value_t = 16.0)]
        width: f32,
        /// Tile height in PDF points.
        #[arg(long, default_value_t = 12.0)]
        height: f32,
        /// Scale multiplier.
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        /// Render backend (`null` or `hayro`).
        #[arg(long, default_value = "null")]
        backend: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Validate local JSON schemas and contract scaffolding.
    ValidateSchemas,
    /// List the stable shared workflow facade operations.
    FacadeList {
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Apply an approved metadata update (plan id, hash and approval token required).
    MetadataApply {
        /// Input PDF.
        path: String,
        /// Output PDF.
        #[arg(long)]
        out: String,
        /// `/Info` key.
        #[arg(long)]
        key: String,
        /// New value.
        #[arg(long)]
        value: String,
        /// Approved patch plan id.
        #[arg(long)]
        plan_id: String,
        /// SHA-256 of the input the plan was approved against.
        #[arg(long)]
        expected_sha256: String,
        /// Explicit approval token.
        #[arg(long)]
        approval_token: String,
        /// Write mode: incremental, full or sanitizing.
        #[arg(long, default_value = "incremental")]
        write_mode: String,
        /// Write the (signed, if a key is given) receipt JSON here.
        #[arg(long)]
        receipt_out: Option<String>,
        /// 64-hex Ed25519 secret key used to sign the receipt.
        #[arg(long)]
        sign_key_hex: Option<String>,
    },
    /// Verify a signed receipt envelope JSON file.
    ReceiptVerify {
        /// Signed receipt envelope path.
        path: String,
    },
    /// Explain the default security decision for a representative action.
    Policy {
        /// Action to evaluate: read, plan, apply, export, external-tool, automation, plugin, network.
        action: String,
        /// PDF active-content kind when action is `pdf-active-content`.
        #[arg(long)]
        kind: Option<String>,
        /// Source surface: ui, cli, mcp, automation, com, applescript, dbus,
        /// android-intent, ios-app-intent, web, browser-extension, local-api, plugin.
        #[arg(long, default_value = "cli")]
        source: String,
    },
    /// Inspect security, permissions, and active content without mutating the PDF.
    SecurityScan {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect document outlines (bookmarks) and embedded file attachments.
    Outline {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect digital signatures, ByteRange integrity, and CMS payloads without mutating the PDF.
    Signatures {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Append an incremental signature placeholder and emit ByteRange + signed bytes hex.
    SignPrepare {
        /// Input PDF path.
        path: String,
        /// Output prepared PDF path.
        #[arg(long = "out")]
        output: String,
        /// Signer display name.
        #[arg(long)]
        signer: String,
        /// Optional signing reason.
        #[arg(long)]
        reason: Option<String>,
        /// Reserved `/Contents` byte capacity.
        #[arg(long, default_value_t = 4096)]
        reserve_bytes: usize,
        /// Approved patch plan identifier.
        #[arg(long)]
        plan_id: String,
        /// SHA-256 of the exact input approved by the plan.
        #[arg(long)]
        expected_sha256: String,
        /// Explicit approval token.
        #[arg(long)]
        approval_token: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Finalize a prepared PDF signature with DER CMS/PKCS#7 hex bytes.
    SignFinalize {
        /// Prepared PDF path from `sign-prepare`.
        path: String,
        /// Final signed PDF path.
        #[arg(long = "out")]
        output: String,
        /// Comma-separated ByteRange `0,len1,off2,len2`.
        #[arg(long)]
        byte_range: String,
        /// Hex-encoded DER CMS/PKCS#7 bytes.
        #[arg(long)]
        cms_hex: String,
        /// Approved patch plan identifier.
        #[arg(long)]
        plan_id: String,
        /// SHA-256 of the exact input approved by the plan.
        #[arg(long)]
        expected_sha256: String,
        /// Explicit approval token.
        #[arg(long)]
        approval_token: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Extract a named embedded file attachment safely to a target directory.
    ExtractAttachment {
        /// Path to a PDF file.
        path: String,
        /// Attachment name from `/EmbeddedFiles`.
        #[arg(long)]
        name: String,
        /// Output directory path.
        #[arg(long = "out-dir")]
        out_dir: String,
        /// Explicit approval token required to extract an embedded file.
        #[arg(long)]
        approval_token: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect AcroForm fields without mutating the PDF.
    FormFields {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Apply an approved page-organization operation (rotate, delete, or reorder) to a new output file.
    PageOps {
        /// Input PDF path.
        path: String,
        /// Output PDF path.
        #[arg(long)]
        output: String,
        /// Rotate a 0-based page: `<page>:<degrees>` (e.g. `0:90`).
        #[arg(long)]
        rotate: Option<String>,
        /// Delete a 0-based page index.
        #[arg(long)]
        delete: Option<u32>,
        /// Reorder all pages as comma-separated 0-based indices (e.g. `1,0,2`).
        #[arg(long)]
        reorder: Option<String>,
        /// Explicit approval token required to apply the mutation.
        #[arg(long)]
        approval_token: String,
        /// Optional 64-hex Ed25519 secret key used to sign the receipt envelope.
        #[arg(long)]
        sign_key_hex: Option<String>,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Apply approved AcroForm field values (and optional flattening) to a new output file.
    FormFill {
        /// Input PDF path.
        path: String,
        /// Output PDF path.
        #[arg(long)]
        output: String,
        /// Field assignment `<name>=<value>` (repeatable).
        #[arg(long = "field")]
        fields: Vec<String>,
        /// Flatten AcroForm after filling.
        #[arg(long)]
        flatten: bool,
        /// Explicit approval token required to apply the mutation.
        #[arg(long)]
        approval_token: String,
        /// Optional 64-hex Ed25519 secret key used to sign the receipt envelope.
        #[arg(long)]
        sign_key_hex: Option<String>,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Add an approved annotation (`Text`, `FreeText`, or `Highlight`) to a new output file.
    Annotate {
        /// Input PDF path.
        path: String,
        /// Output PDF path.
        #[arg(long)]
        output: String,
        /// Zero-based page index.
        #[arg(long, default_value_t = 0)]
        page: u32,
        /// Annotation subtype (`Text`, `FreeText`, or `Highlight`).
        #[arg(long, default_value = "Text")]
        subtype: String,
        /// Annotation text contents.
        #[arg(long)]
        contents: String,
        /// Bounding rectangle `x1,y1,x2,y2`.
        #[arg(long, default_value = "72,700,220,730")]
        rect: String,
        /// Explicit approval token required to apply the mutation.
        #[arg(long)]
        approval_token: String,
        /// Approved patch plan identifier recorded in the audit receipt.
        #[arg(long, default_value = "cli-annotate")]
        plan_id: String,
        /// Optional PaperKit markup payload preserved on the annotation.
        #[arg(long)]
        markup_file: Option<String>,
        /// Optional 64-hex Ed25519 secret key used to sign the receipt envelope.
        #[arg(long)]
        sign_key_hex: Option<String>,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Apply an approved sanitizing redaction rewrite to a new output file.
    Redact {
        /// Input PDF path.
        path: String,
        /// Output PDF path.
        #[arg(long)]
        output: String,
        /// Literal term to redact (repeatable).
        #[arg(long = "term")]
        terms: Vec<String>,
        /// Also scrub `/Info` and `/Metadata`.
        #[arg(long)]
        scrub_metadata: bool,
        /// Explicit approval token required to apply the mutation.
        #[arg(long)]
        approval_token: String,
        /// Optional 64-hex Ed25519 secret key used to sign the receipt envelope.
        #[arg(long)]
        sign_key_hex: Option<String>,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect or apply PDF size optimisation and emit an optimisation receipt.
    Optimize {
        /// Input PDF path.
        path: String,
        /// Inspect optimisation opportunities without writing an output file.
        #[arg(long)]
        inspect: bool,
        /// Optimisation level: inspect-only, safe-rewrite, size-optimise, aggressive, web-delivery-linearized.
        #[arg(long, default_value = "size-optimise")]
        level: String,
        /// Output PDF path (required unless --inspect is set).
        #[arg(long = "out", alias = "output")]
        output: Option<String>,
        /// Acknowledge and allow invalidating existing digital signatures.
        #[arg(long)]
        allow_signature_invalidation: bool,
        /// Explicit approval token required for mutating levels.
        #[arg(long, default_value = "")]
        approval_token: String,
        /// Optional 64-hex Ed25519 secret key used to sign the receipt envelope.
        #[arg(long)]
        sign_key_hex: Option<String>,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum JournalCommand {
    /// Persist a no-op plan journal sidecar for a PDF.
    Plan {
        /// Path to a PDF file.
        path: String,
        /// Output journal sidecar path.
        #[arg(long)]
        out: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect a persisted journal sidecar without mutating it.
    Inspect {
        /// Journal sidecar path.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// List journal sidecars in a directory that require recovery inspection.
    Recoveries {
        /// Directory containing journal sidecars.
        dir: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum PlatformCommand {
    /// Run the recent-document default-deny smoke contract for all target platforms.
    RecentSmoke {
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Run the native automation read-only/default-deny smoke contract.
    AutomationSmoke {
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
enum LabCommand {
    /// Inspect object and page graph summary.
    Inspect {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect content-stream and text-map diagnostics.
    TextMap {
        /// Path to a PDF file.
        path: String,
        /// Zero-based page index.
        #[arg(long, default_value_t = 0)]
        page: u32,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect incremental revision history without mutating the document.
    Timeline {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Scan a redacted PDF for residual sensitive markers.
    RedactionScan {
        /// Path to a PDF file.
        path: String,
        /// Path to the associated receipt or plan artifact.
        #[arg(long)]
        receipt: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Run read-only PDF Engineering Lab and dangerous-action inspection.
    Summary {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
    let handle = std::thread::Builder::new()
        .name("fe-reader-main".to_string())
        .stack_size(8 * 1024 * 1024)
        .spawn(run_cli)
        .map_err(|e| anyhow::anyhow!("failed to spawn CLI thread: {e}"))?;
    match handle.join() {
        Ok(res) => res,
        Err(_) => bail!("fe-reader CLI thread panicked"),
    }
}

fn run_cli() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Doctor => {
            println!("fe-reader cli: {}", env!("CARGO_PKG_VERSION"));
            println!("core: {}", fe_reader_core::crate_identity());
            println!("pdf_model: {}", fe_reader_pdf_model::crate_identity());
            println!("security: {}", fe_reader_security::crate_identity());
        }
        Command::Inspect { path, json } => {
            let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
            let intent = OperationIntent::read_only(
                OperationSource::Cli,
                summary.document_id.clone(),
                "inspect",
            )
            .with_document_fingerprint(summary.fingerprint.clone());
            let plan = fe_reader_core::PatchPlan::draft(
                &intent,
                format!("inspect {path}"),
                vec![fe_reader_core::PatchOperation::Noop],
            );
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "summary": summary,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("PDF {} detected", summary.header.version);
                println!("sha256={}", summary.fingerprint.sha256_hex);
                println!("bytes={}", summary.fingerprint.byte_len);
                println!(
                    "page_count={}",
                    format_page_count(summary.parser.page_count)
                );
                println!("encrypted_hint={}", summary.encrypted_hint);
                println!("linearized_hint={}", summary.linearized_hint);
                println!("parser={}", summary.parser.adapter);
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::Metadata { path, json } => {
            let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
            let metadata = fe_reader_metadata::metadata_snapshot_path(&path)?;
            let intent = OperationIntent::read_only(
                OperationSource::Cli,
                summary.document_id.clone(),
                "metadata",
            )
            .with_document_fingerprint(summary.fingerprint.clone());
            let plan = PatchPlan::draft(
                &intent,
                format!("metadata {path}"),
                vec![PatchOperation::Noop],
            );
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "summary": summary,
                    "metadata": metadata.summary,
                    "snapshot": metadata,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!(
                    "title={}",
                    metadata
                        .summary
                        .document_info
                        .title
                        .as_deref()
                        .unwrap_or("")
                );
                println!(
                    "author={}",
                    metadata
                        .summary
                        .document_info
                        .author
                        .as_deref()
                        .unwrap_or("")
                );
                println!(
                    "xmp_metadata_present={}",
                    metadata.summary.xmp_metadata_present
                );
                println!("xmp_stream_count={}", metadata.summary.xmp_streams.len());
                println!(
                    "parser_error={}",
                    metadata.summary.parser_error.as_deref().unwrap_or("")
                );
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::MetadataDiff {
            before,
            after,
            json,
        } => {
            let before_summary = fe_reader_pdf_model::sniff_pdf_path(&before)?;
            let after_summary = fe_reader_pdf_model::sniff_pdf_path(&after)?;
            let diff = fe_reader_metadata::diff_metadata_paths(&before, &after)?;
            let intent = OperationIntent::read_only(
                OperationSource::Cli,
                before_summary.document_id.clone(),
                "metadata_diff",
            )
            .with_document_fingerprint(before_summary.fingerprint.clone());
            let plan = PatchPlan::draft(
                &intent,
                format!("metadata diff {before} {after}"),
                vec![PatchOperation::Noop],
            );
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "before_summary": before_summary,
                    "after_summary": after_summary,
                    "diff": diff,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("changes={}", diff.changes.len());
                println!("before_sha256={}", before_summary.fingerprint.sha256_hex);
                println!("after_sha256={}", after_summary.fingerprint.sha256_hex);
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::MetadataScrub {
            path,
            profile,
            plan_only,
            json,
        } => {
            if !plan_only {
                bail!("metadata-scrub is plan-only in Wave 2; pass --plan-only");
            }
            let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
            let metadata = fe_reader_metadata::metadata_snapshot_path(&path)?;
            let scrub_mode = MetadataScrubMode::parse_profile(&profile)?;
            let intent = if matches!(scrub_mode, MetadataScrubMode::ForensicPreserve) {
                OperationIntent::read_only(
                    OperationSource::Cli,
                    summary.document_id.clone(),
                    "metadata_scrub_forensic_preserve",
                )
            } else {
                OperationIntent::mutation(
                    OperationSource::Cli,
                    summary.document_id.clone(),
                    OperationKind::PlanMutation,
                    "metadata_scrub",
                )
            }
            .with_document_fingerprint(summary.fingerprint.clone());
            let plan = fe_reader_metadata::plan_metadata_operations(
                &intent,
                &[MetadataOperation::Scrub { mode: scrub_mode }],
            );
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "summary": summary,
                    "metadata": metadata.summary,
                    "profile": profile,
                    "plan_only": true,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("profile={profile}");
                println!("write_mode={:?}", plan.write_mode);
                println!("approved_for_apply={}", plan.approved_for_apply);
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::Prepress { path, json } => {
            let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
            let lab = fe_reader_pdf_model::inspect_lab_path(&path)?;
            let report = PrepressReport::inspect_pdf_path(Path::new(&path))
                .or_else(|_| PrepressReport::from_pdf_path(&path))?;
            let intent = OperationIntent::read_only(
                OperationSource::Cli,
                summary.document_id.clone(),
                "prepress",
            )
            .with_document_fingerprint(summary.fingerprint.clone());
            let plan = PatchPlan::draft(
                &intent,
                format!("prepress {path}"),
                vec![PatchOperation::Noop],
            );
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "summary": summary,
                    "lab": lab,
                    "report": report,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("document_id={}", report.document_id);
                println!("output_intents={}", report.output_intents.len());
                println!("colour_findings={}", report.colour_findings.len());
                println!("font_findings={}", report.font_findings.len());
                println!("page_box_findings={}", report.page_box_findings.len());
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::Accessibility { path, json } => {
            let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
            let mut report = AccessibilityAuditReport::from_pdf_path(&path)?;
            report.surface_id = summary.document_id.to_string();
            let extraction = fe_reader_pdf_model::extract_text_spans_path(&path)?;
            let intent = OperationIntent::read_only(
                OperationSource::Cli,
                summary.document_id.clone(),
                "accessibility",
            )
            .with_document_fingerprint(summary.fingerprint.clone());
            let plan = PatchPlan::draft(
                &intent,
                format!("accessibility {path}"),
                vec![PatchOperation::Noop],
            );
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "summary": summary,
                    "extraction": extraction,
                    "report": report,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("surface_id={}", report.surface_id);
                println!("targets={}", report.targets.len());
                println!("findings={}", report.findings.len());
                println!(
                    "wcag_target={}",
                    report.wcag_target.as_deref().unwrap_or("")
                );
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::Journal { command } => match command {
            JournalCommand::Plan { path, out, json } => {
                let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
                let intent = OperationIntent::new(
                    OperationSource::Cli,
                    summary.document_id.clone(),
                    OperationKind::PlanMutation,
                    "journal_plan",
                    fe_reader_core::RiskLevel::DocumentMutation,
                )
                .with_document_fingerprint(summary.fingerprint.clone());
                let plan = fe_reader_core::PatchPlan::draft(
                    &intent,
                    format!("journal plan {path}"),
                    vec![PatchOperation::Noop],
                );
                let transaction_id = TransactionId::new();
                let mut sidecar = TransactionJournalSidecar::new();
                sidecar.append(TransactionJournalEntry::intent_received(
                    &transaction_id,
                    &intent,
                    "intent received; no document bytes modified",
                ))?;
                sidecar.append(TransactionJournalEntry::for_plan(
                    &transaction_id,
                    &intent,
                    &plan,
                    TransactionPhase::PlanGenerated,
                    1,
                    "patch plan generated; no document bytes modified",
                ))?;
                write_transaction_sidecar(&out, &sidecar)?;
                if json {
                    let value = serde_json::json!({
                        "intent": intent,
                        "plan": plan,
                        "summary": summary,
                        "journal": sidecar,
                        "journal_path": out,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("journal_path={out}");
                    println!("transaction_id={}", transaction_id.0);
                    println!("plan_id={}", plan.plan_id.0);
                }
            }
            JournalCommand::Inspect { path, json } => {
                let sidecar = read_transaction_sidecar(&path)?;
                let latest = sidecar.latest().cloned();
                let recovery_required = sidecar.recovery_required();
                if json {
                    let value = serde_json::json!({
                        "journal": sidecar,
                        "latest": latest,
                        "recovery_required": recovery_required,
                        "journal_path": path,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("journal_path={path}");
                    println!("recovery_required={recovery_required}");
                    if let Some(entry) = latest {
                        println!("transaction_id={}", entry.transaction_id);
                        println!("phase={:?}", entry.phase);
                        println!("sequence={}", entry.sequence);
                    }
                }
            }
            JournalCommand::Recoveries { dir, json } => {
                let sidecars = list_recovery_required_transaction_sidecars(&dir)?;
                let recovery_count = sidecars.len();
                if json {
                    let value = serde_json::json!({
                        "directory": dir,
                        "recovery_required_count": recovery_count,
                        "journals": sidecars,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("directory={dir}");
                    println!("recovery_required_count={recovery_count}");
                    for sidecar in sidecars {
                        if let Some(entry) = sidecar.latest() {
                            println!(
                                "transaction_id={} phase={:?} sequence={}",
                                entry.transaction_id, entry.phase, entry.sequence
                            );
                        }
                    }
                }
            }
        },
        Command::Platform { command } => match command {
            PlatformCommand::RecentSmoke { json } => {
                let receipts = fe_reader_platform::wave1_recent_document_smoke()?;
                if json {
                    let value = serde_json::json!({
                        "contract": "platform_recent_document",
                        "status": "pass",
                        "mutation_applied": receipts.iter().any(|receipt| receipt.applied),
                        "receipt_count": receipts.len(),
                        "receipts": receipts,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("contract=platform_recent_document");
                    println!("status=pass");
                    println!("receipt_count={}", receipts.len());
                    println!(
                        "mutation_applied={}",
                        receipts.iter().any(|receipt| receipt.applied)
                    );
                }
            }
            PlatformCommand::AutomationSmoke { json } => {
                let receipts = fe_reader_platform::wave5_native_automation_smoke()?;
                if json {
                    let value = serde_json::json!({
                        "contract": "native_automation",
                        "status": "pass",
                        "mutation_applied": receipts.iter().any(|receipt| receipt.applied),
                        "receipt_count": receipts.len(),
                        "receipts": receipts,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("contract=native_automation");
                    println!("status=pass");
                    println!("receipt_count={}", receipts.len());
                    println!(
                        "mutation_applied={}",
                        receipts.iter().any(|receipt| receipt.applied)
                    );
                }
            }
        },
        Command::Lab { command } => match command {
            LabCommand::Summary { path, json } => {
                let report = fe_reader_pdf_model::inspect_pdf_lab_path(&path)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                } else {
                    println!(
                        "objects={} pages={} dangerous_actions={}",
                        report.object_count,
                        report.page_count,
                        report.dangerous_actions.len()
                    );
                    for finding in &report.dangerous_actions {
                        println!(
                            "finding object={} kind={:?} key={}",
                            finding.object_id, finding.kind, finding.key
                        );
                    }
                }
            }
            LabCommand::Inspect { path, json } => {
                let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
                let lab = fe_reader_pdf_model::inspect_lab_path(&path)?;
                let intent = OperationIntent::new(
                    OperationSource::Cli,
                    summary.document_id.clone(),
                    OperationKind::Custom("lab_inspect".to_string()),
                    "lab_inspect",
                    RiskLevel::ReadOnly,
                )
                .with_document_fingerprint(summary.fingerprint.clone());
                let plan = fe_reader_core::PatchPlan::draft(
                    &intent,
                    format!("lab inspect {path}"),
                    vec![PatchOperation::Noop],
                );
                if json {
                    let value = serde_json::json!({
                        "intent": intent,
                        "plan": plan,
                        "summary": summary,
                        "lab": lab,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("mode={}", lab.mode);
                    println!("objects={}", lab.object_count);
                    println!("streams={}", lab.stream_count);
                    println!("pages={}", lab.pages.len());
                    println!("findings={}", lab.findings.len());
                    println!("parser_error={}", lab.error.as_deref().unwrap_or(""));
                    println!("plan_id={}", plan.plan_id.0);
                }
            }
            LabCommand::TextMap { path, page, json } => {
                let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
                let text_map = fe_reader_pdf_model::inspect_text_map_path(
                    &path,
                    fe_reader_pdf_model::PageIndex(page),
                )?;
                let intent = OperationIntent::new(
                    OperationSource::Cli,
                    summary.document_id.clone(),
                    OperationKind::Custom("lab_text_map".to_string()),
                    "lab_text_map",
                    RiskLevel::ReadOnly,
                )
                .with_document_fingerprint(summary.fingerprint.clone());
                let plan = PatchPlan::draft(
                    &intent,
                    format!("lab text-map {path} page={page}"),
                    vec![PatchOperation::Noop],
                );
                if json {
                    let value = serde_json::json!({
                        "intent": intent,
                        "plan": plan,
                        "summary": summary,
                        "text_map": text_map,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("mode={}", text_map.mode);
                    println!("page_index={}", text_map.page_index.0);
                    println!("content_streams={}", text_map.content_streams.len());
                    println!("text_map_entries={}", text_map.text_map.len());
                    println!("findings={}", text_map.findings.len());
                    println!("parser_error={}", text_map.error.as_deref().unwrap_or(""));
                    println!("plan_id={}", plan.plan_id.0);
                }
            }
            LabCommand::Timeline { path, json } => {
                let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
                let timeline = fe_reader_pdf_model::inspect_timeline_path(&path)?;
                let intent = OperationIntent::new(
                    OperationSource::Cli,
                    summary.document_id.clone(),
                    OperationKind::Custom("lab_timeline".to_string()),
                    "lab_timeline",
                    RiskLevel::ReadOnly,
                )
                .with_document_fingerprint(summary.fingerprint.clone());
                let plan = PatchPlan::draft(
                    &intent,
                    format!("lab timeline {path}"),
                    vec![PatchOperation::Noop],
                );
                if json {
                    let value = serde_json::json!({
                        "intent": intent,
                        "plan": plan,
                        "summary": summary,
                        "timeline": timeline,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("revisions={}", timeline.revisions.len());
                    println!("findings={}", timeline.findings.len());
                    println!("parser_error={}", timeline.error.as_deref().unwrap_or(""));
                    println!("plan_id={}", plan.plan_id.0);
                }
            }
            LabCommand::RedactionScan {
                path,
                receipt,
                json,
            } => {
                let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
                let scan =
                    fe_reader_pdf_model::inspect_redaction_leak_scan_path(&path, Some(&receipt))?;
                let intent = OperationIntent::new(
                    OperationSource::Cli,
                    summary.document_id.clone(),
                    OperationKind::Custom("lab_redaction_scan".to_string()),
                    "lab_redaction_scan",
                    RiskLevel::ReadOnly,
                )
                .with_document_fingerprint(summary.fingerprint.clone());
                let plan = PatchPlan::draft(
                    &intent,
                    format!("lab redaction-scan {path} receipt={receipt}"),
                    vec![PatchOperation::Noop],
                );
                if json {
                    let value = serde_json::json!({
                        "intent": intent,
                        "plan": plan,
                        "summary": summary,
                        "scan": scan,
                    });
                    println!("{}", serde_json::to_string_pretty(&value)?);
                } else {
                    println!("markers={}", scan.residual_markers.join(","));
                    println!("findings={}", scan.findings.len());
                    println!("receipt_sha256={}", scan.receipt_sha256.unwrap_or_default());
                    println!("plan_id={}", plan.plan_id.0);
                }
            }
        },
        Command::Search {
            path,
            query,
            case_sensitive,
            json,
        } => {
            let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
            let extraction = fe_reader_pdf_model::extract_text_spans_path(&path)?;
            let text_summary = fe_reader_text::summarize_extracted_text(
                &extraction
                    .spans
                    .iter()
                    .map(|span| span.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
            let search_query = SearchQuery {
                text: query,
                case_sensitive,
            };
            let index_records = build_search_index_records(
                &format!("sha256:{}", summary.fingerprint.sha256_hex),
                &summary.fingerprint.sha256_hex,
                &extraction.spans,
                None,
            );
            let hits = search_spans(&extraction.spans, &search_query);
            let intent = OperationIntent::new(
                OperationSource::Cli,
                summary.document_id.clone(),
                OperationKind::Search,
                "search",
                fe_reader_core::RiskLevel::ReadOnly,
            )
            .with_document_fingerprint(summary.fingerprint.clone());
            let plan = fe_reader_core::PatchPlan::draft(
                &intent,
                format!("search {path}"),
                vec![PatchOperation::Noop],
            );
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "summary": summary,
                    "text": {
                        "extraction": extraction,
                        "summary": text_summary,
                    },
                    "query": search_query,
                    "index_records": index_records,
                    "hits": hits,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("hits={}", hits.len());
                println!("precise_geometry={}", extraction.precise_geometry);
                println!("parser_error={}", extraction.error.as_deref().unwrap_or(""));
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::RenderTile {
            path,
            page,
            x,
            y,
            width,
            height,
            scale,
            backend,
            json,
        } => {
            let summary = fe_reader_pdf_model::sniff_pdf_path(&path)?;
            let intent = OperationIntent::new(
                OperationSource::Cli,
                summary.document_id.clone(),
                OperationKind::Render,
                "render_tile",
                RiskLevel::ReadOnly,
            )
            .with_document_fingerprint(summary.fingerprint.clone());
            let plan = fe_reader_core::PatchPlan::draft(
                &intent,
                format!("render tile {path} page={page}"),
                vec![PatchOperation::Noop],
            );
            let request = fe_reader_render::RenderTileRequest {
                document_ref: format!("sha256:{}", summary.fingerprint.sha256_hex),
                page_index: fe_reader_pdf_model::PageIndex(page),
                tile_rect: fe_reader_pdf_model::PdfRect::new(x, y, width, height),
                scale,
                rotation_degrees: 0,
                color_mode: fe_reader_render::ColorMode::Normal,
                acceleration: fe_reader_render::AccelerationPreference::CpuOnly,
            };
            let (backend_name, tile) = match backend.as_str() {
                "null" => {
                    let renderer = fe_reader_render::NullRenderBackend;
                    let tile = renderer.render_tile(request.clone())?;
                    (renderer.backend_name(), tile)
                }
                "hayro" => {
                    let renderer = fe_reader_render_hayro::HayroRenderBackend::from_path(&path)?;
                    let tile = renderer.render_tile(request.clone())?;
                    (renderer.backend_name(), tile)
                }
                other => {
                    bail!("unsupported render backend '{other}'; expected 'null' or 'hayro'");
                }
            };
            let tile_sha256_hex =
                fe_reader_core::DocumentFingerprint::from_bytes(&tile.bytes).sha256_hex;
            if json {
                let value = serde_json::json!({
                    "intent": intent,
                    "plan": plan,
                    "summary": summary,
                    "render": {
                        "backend": backend_name,
                        "request": request,
                        "tile": {
                            "cache_key": tile.cache_key,
                            "width": tile.width,
                            "height": tile.height,
                            "pixel_format": tile.pixel_format,
                            "byte_len": tile.bytes.len(),
                            "all_zero": tile.bytes.iter().all(|byte| *byte == 0),
                            "sha256_hex": tile_sha256_hex,
                        },
                        "status": "pass",
                    },
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("backend={backend_name}");
                println!("page_index={page}");
                println!("width={}", tile.width);
                println!("height={}", tile.height);
                println!("pixel_format={:?}", tile.pixel_format);
                println!("byte_len={}", tile.bytes.len());
                println!("sha256_hex={tile_sha256_hex}");
                println!("cache_key={}", tile.cache_key);
                println!("plan_id={}", plan.plan_id.0);
            }
        }
        Command::FacadeList { json } => {
            let catalog = fe_reader_facade::WorkflowFacade::catalog();
            if json {
                println!("{}", serde_json::to_string_pretty(catalog)?);
            } else {
                for op in catalog {
                    println!(
                        "{} risk={:?} mutating={}",
                        op.operation_id, op.risk_level, op.mutating
                    );
                }
            }
        }
        Command::MetadataApply {
            path,
            out,
            key,
            value,
            plan_id,
            expected_sha256,
            approval_token,
            write_mode,
            receipt_out,
            sign_key_hex,
        } => {
            let write_mode = match write_mode.as_str() {
                "incremental" => fe_reader_core::WriteMode::IncrementalAppend,
                "full" => fe_reader_core::WriteMode::FullRewrite,
                "sanitizing" => fe_reader_core::WriteMode::SanitizingRewrite,
                other => bail!("unsupported write mode '{other}'"),
            };
            let sign_key_bytes = sign_key_hex
                .map(|hex| -> Result<[u8; 32]> {
                    let bytes = (0..hex.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(hex.get(i..i + 2).unwrap_or("zz"), 16))
                        .collect::<Result<Vec<u8>, _>>()?;
                    bytes
                        .try_into()
                        .map_err(|_| anyhow::anyhow!("sign key must be 64 hex characters"))
                })
                .transpose()?;
            let response = fe_reader_facade::WorkflowFacade::apply_metadata_update(
                fe_reader_facade::FacadeMetadataApplyRequest {
                    source: OperationSource::Cli,
                    input_path: path.into(),
                    output_path: out.into(),
                    key,
                    value,
                    write_mode,
                    plan_id,
                    expected_sha256_hex: expected_sha256,
                    approval_token,
                    sign_key_bytes,
                },
            )?;
            if let Some(receipt_path) = receipt_out {
                let body = match &response.signed_envelope {
                    Some(envelope) => serde_json::to_string_pretty(envelope)?,
                    None => serde_json::to_string_pretty(&response.receipt)?,
                };
                std::fs::write(receipt_path, body)?;
            }
            println!("{}", serde_json::to_string_pretty(&response)?);
        }
        Command::ReceiptVerify { path } => {
            let envelope: fe_reader_storage::SignedReceiptEnvelope =
                serde_json::from_slice(&std::fs::read(&path)?)?;
            fe_reader_facade::WorkflowFacade::verify_receipt_envelope(&envelope)?;
            println!("receipt verified: {}", envelope.canonical_sha256_hex);
        }
        Command::ValidateSchemas => {
            println!("schema validation is delegated to scripts/validate_schemas.py in Wave 0");
        }
        Command::Policy {
            action,
            kind,
            source,
        } => {
            if action == "pdf-active-content" {
                let kind = kind.as_deref().ok_or_else(|| {
                    anyhow::anyhow!("policy action pdf-active-content requires --kind")
                })?;
                let kind = parse_pdf_active_content_kind(kind)?;
                let decision = evaluate_pdf_active_content_policy(&SecurityPolicy::default(), kind);
                println!("{}", serde_json::to_string_pretty(&decision)?);
            } else {
                let action = parse_policy_action(&action)?;
                let source = parse_operation_source(&source)?;
                let decision = evaluate_policy(
                    &SecurityPolicy::default(),
                    source,
                    action,
                    fe_reader_core::RiskLevel::HighRisk,
                );
                println!("{}", serde_json::to_string_pretty(&decision)?);
            }
        }
        Command::SecurityScan { path, json } => {
            let report = fe_reader_pdf_model::inspect_security_and_active_content_path(&path)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("encrypted={}", report.encrypted);
                println!("has_javascript={}", report.has_javascript);
                println!("has_launch_actions={}", report.has_launch_actions);
                println!("has_rich_media={}", report.has_rich_media);
                println!("has_embedded_files={}", report.has_embedded_files);
                println!("has_xfa={}", report.has_xfa);
                println!("quarantine_recommended={}", report.quarantine_recommended);
            }
        }
        Command::Outline { path, json } => {
            let report = fe_reader_pdf_model::inspect_outline_and_attachments_path(&path)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("outlines={}", report.outlines.len());
                println!("attachments={}", report.attachments.len());
            }
        }
        Command::Signatures { path, json } => {
            let report = fe_reader_pdf_model::inspect_signatures_path(&path)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!("signature_count={}", report.signature_count);
                println!("all_byte_ranges_intact={}", report.all_byte_ranges_intact);
                for sig in &report.signatures {
                    println!(
                        "sig={} signer={:?} byte_range_valid={} covers_eof={}",
                        sig.object_id,
                        sig.signer_name,
                        sig.byte_range_valid,
                        sig.byte_range_covers_file_end
                    );
                }
            }
        }
        Command::SignPrepare {
            path,
            output,
            signer,
            reason,
            reserve_bytes,
            plan_id,
            expected_sha256,
            approval_token,
            json,
        } => {
            let response =
                WorkflowFacade::apply_signature(fe_reader_facade::FacadeSignatureRequest {
                    source: OperationSource::Cli,
                    input_path: path.into(),
                    output_path: output.clone().into(),
                    expected_sha256_hex: expected_sha256,
                    plan_id,
                    approval_token,
                    operation: fe_reader_facade::FacadeSignatureOperation::Prepare {
                        signer_name: signer,
                        reason,
                        reserve_bytes,
                    },
                })?;
            if json {
                println!("{}", serde_json::to_string_pretty(&response)?);
            } else {
                if let Some(prepared) = &response.prepared {
                    println!("prepared={output} byte_range={:?}", prepared.byte_range);
                }
                println!("journal={}", response.journal_path.display());
                println!("receipt={}", serde_json::to_string(&response.receipt)?);
            }
        }
        Command::SignFinalize {
            path,
            output,
            byte_range,
            cms_hex,
            plan_id,
            expected_sha256,
            approval_token,
            json,
        } => {
            let parts: Vec<u64> = byte_range
                .split(',')
                .map(|s| s.trim().parse::<u64>())
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if parts.len() != 4 {
                bail!("--byte-range must be 4 comma-separated integers");
            }
            let cms_der = (0..cms_hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(cms_hex.get(i..i + 2).unwrap_or("zz"), 16))
                .collect::<std::result::Result<Vec<u8>, _>>()?;
            let response =
                WorkflowFacade::apply_signature(fe_reader_facade::FacadeSignatureRequest {
                    source: OperationSource::Cli,
                    input_path: path.into(),
                    output_path: output.clone().into(),
                    expected_sha256_hex: expected_sha256,
                    plan_id,
                    approval_token,
                    operation: fe_reader_facade::FacadeSignatureOperation::Finalize {
                        byte_range: [parts[0], parts[1], parts[2], parts[3]],
                        cms_der,
                    },
                })?;
            if json {
                println!("{}", serde_json::to_string_pretty(&response)?);
            } else {
                println!(
                    "signed={output} signatures={}",
                    response.signatures.signature_count
                );
                println!("journal={}", response.journal_path.display());
                println!("receipt={}", serde_json::to_string(&response.receipt)?);
            }
        }
        Command::ExtractAttachment {
            path,
            name,
            out_dir,
            approval_token,
            json,
        } => {
            if approval_token.trim().is_empty() {
                bail!("approval_token is required to extract embedded files");
            }
            let receipt =
                fe_reader_pdf_model::extract_embedded_file_path(&path, &name, Path::new(&out_dir))?;
            if json {
                println!("{}", serde_json::to_string_pretty(&receipt)?);
            } else {
                println!(
                    "extracted={} path={} bytes={}",
                    receipt.safe_filename, receipt.output_path, receipt.size_bytes
                );
            }
        }
        Command::FormFields { path, json } => {
            let report = fe_reader_pdf_model::inspect_acroform_fields_path(&path)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                println!(
                    "has_acroform={} has_xfa={} fields={}",
                    report.has_acroform,
                    report.has_xfa,
                    report.fields.len()
                );
            }
        }
        Command::PageOps {
            path,
            output,
            rotate,
            delete,
            reorder,
            approval_token,
            sign_key_hex,
            json,
        } => {
            let summary = WorkflowFacade::inspect(&path)?;
            let sign_key_bytes = parse_sign_key_hex(sign_key_hex)?;
            let operation = if let Some(spec) = rotate {
                let (p, d) = spec
                    .split_once(':')
                    .ok_or_else(|| anyhow::anyhow!("--rotate must be <page>:<degrees>"))?;
                fe_reader_pdf_model::PageOrgOperation::Rotate {
                    page_index: p.parse()?,
                    delta_degrees: d.parse()?,
                }
            } else if let Some(page_index) = delete {
                fe_reader_pdf_model::PageOrgOperation::Delete { page_index }
            } else if let Some(order) = reorder {
                let new_order = order
                    .split(',')
                    .map(|s| s.trim().parse::<u32>())
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                fe_reader_pdf_model::PageOrgOperation::Reorder { new_order }
            } else {
                bail!("specify one of --rotate, --delete, or --reorder");
            };
            let res =
                WorkflowFacade::apply_page_ops(fe_reader_facade::FacadePageOpsApplyRequest {
                    source: OperationSource::Cli,
                    input_path: PathBuf::from(&path),
                    output_path: PathBuf::from(&output),
                    expected_sha256_hex: summary.fingerprint.sha256_hex,
                    plan_id: "cli-page-ops".into(),
                    approval_token,
                    operation,
                    write_mode: fe_reader_core::WriteMode::FullRewrite,
                    sign_key_bytes,
                })?;
            if json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!("{}", res.summary);
            }
        }
        Command::FormFill {
            path,
            output,
            fields,
            flatten,
            approval_token,
            sign_key_hex,
            json,
        } => {
            let summary = WorkflowFacade::inspect(&path)?;
            let sign_key_bytes = parse_sign_key_hex(sign_key_hex)?;
            let parsed_fields = fields
                .into_iter()
                .map(|entry| {
                    entry
                        .split_once('=')
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .ok_or_else(|| anyhow::anyhow!("--field must be <name>=<value>"))
                })
                .collect::<Result<Vec<_>>>()?;
            let res =
                WorkflowFacade::apply_form_fill(fe_reader_facade::FacadeFormFillApplyRequest {
                    source: OperationSource::Cli,
                    input_path: PathBuf::from(&path),
                    output_path: PathBuf::from(&output),
                    expected_sha256_hex: summary.fingerprint.sha256_hex,
                    plan_id: "cli-form-fill".into(),
                    approval_token,
                    fields: parsed_fields,
                    flatten,
                    write_mode: fe_reader_core::WriteMode::FullRewrite,
                    sign_key_bytes,
                })?;
            if json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!("{}", res.summary);
            }
        }
        Command::Annotate {
            path,
            output,
            page,
            subtype,
            contents,
            rect,
            approval_token,
            plan_id,
            markup_file,
            sign_key_hex,
            json,
        } => {
            let summary = WorkflowFacade::inspect(&path)?;
            let sign_key_bytes = parse_sign_key_hex(sign_key_hex)?;
            let paper_markup = markup_file
                .as_deref()
                .map(std::fs::read)
                .transpose()
                .map_err(|err| anyhow::anyhow!("failed to read --markup-file: {err}"))?;
            let coords: Vec<f64> = rect
                .split(',')
                .map(|s| s.trim().parse::<f64>())
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if coords.len() != 4 {
                bail!("--rect must have 4 comma-separated numbers");
            }
            let res =
                WorkflowFacade::apply_annotation(fe_reader_facade::FacadeAnnotationApplyRequest {
                    source: OperationSource::Cli,
                    input_path: PathBuf::from(&path),
                    output_path: PathBuf::from(&output),
                    expected_sha256_hex: summary.fingerprint.sha256_hex,
                    plan_id,
                    approval_token,
                    page_index: page,
                    subtype,
                    contents,
                    rect: [coords[0], coords[1], coords[2], coords[3]],
                    write_mode: fe_reader_core::WriteMode::FullRewrite,
                    paper_markup,
                    sign_key_bytes,
                })?;
            if json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!("{}", res.summary);
            }
        }
        Command::Redact {
            path,
            output,
            terms,
            scrub_metadata,
            approval_token,
            sign_key_hex,
            json,
        } => {
            let summary = WorkflowFacade::inspect(&path)?;
            let sign_key_bytes = parse_sign_key_hex(sign_key_hex)?;
            let res = WorkflowFacade::apply_secure_redaction(
                fe_reader_facade::FacadeRedactionApplyRequest {
                    source: OperationSource::Cli,
                    input_path: PathBuf::from(&path),
                    output_path: PathBuf::from(&output),
                    expected_sha256_hex: summary.fingerprint.sha256_hex,
                    plan_id: "cli-redact".into(),
                    approval_token,
                    terms,
                    scrub_metadata,
                    write_mode: fe_reader_core::WriteMode::SanitizingRewrite,
                    sign_key_bytes,
                },
            )?;
            if json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!("{}", res.summary);
            }
        }
        Command::Optimize {
            path,
            inspect,
            level,
            output,
            allow_signature_invalidation,
            approval_token,
            sign_key_hex,
            json,
        } => {
            let summary = WorkflowFacade::inspect(&path)?;
            let parsed_level = if inspect {
                fe_reader_pdf_model::OptimisationLevel::InspectOnly
            } else {
                match level.as_str() {
                    "inspect-only" | "inspect_only" => {
                        fe_reader_pdf_model::OptimisationLevel::InspectOnly
                    }
                    "safe-rewrite" | "safe_rewrite" => {
                        fe_reader_pdf_model::OptimisationLevel::SafeRewrite
                    }
                    "size-optimise" | "size_optimise" | "size-optimize" => {
                        fe_reader_pdf_model::OptimisationLevel::SizeOptimise
                    }
                    "aggressive" => fe_reader_pdf_model::OptimisationLevel::Aggressive,
                    "web-delivery-linearized" | "web_delivery_linearized" | "linearize" => {
                        fe_reader_pdf_model::OptimisationLevel::WebDeliveryLinearized
                    }
                    other => bail!("unknown optimization level: {other}"),
                }
            };
            let output_path = if parsed_level == fe_reader_pdf_model::OptimisationLevel::InspectOnly
            {
                PathBuf::from(&path)
            } else {
                PathBuf::from(output.ok_or_else(|| {
                    anyhow::anyhow!("--out <path> is required for mutating optimization")
                })?)
            };
            let sign_key_bytes = parse_sign_key_hex(sign_key_hex)?;
            let res = WorkflowFacade::optimize_pdf(fe_reader_facade::FacadeOptimizeRequest {
                source: OperationSource::Cli,
                input_path: PathBuf::from(&path),
                output_path,
                expected_sha256_hex: summary.fingerprint.sha256_hex,
                plan_id: "cli-optimize".into(),
                approval_token,
                level: parsed_level,
                preserve_signatures: !allow_signature_invalidation,
                preserve_metadata: true,
                sign_key_bytes,
            })?;
            if json {
                println!("{}", serde_json::to_string_pretty(&res)?);
            } else {
                println!(
                    "bytes_before={} bytes_after={} objects_removed={} streams_deduplicated={}",
                    res.optimization_receipt.bytes_before,
                    res.optimization_receipt.bytes_after,
                    res.optimization_receipt.objects_removed,
                    res.optimization_receipt.streams_deduplicated
                );
            }
        }
        Command::Render {
            path,
            page,
            scale,
            out,
            json,
        } => {
            let rendered = fe_reader_render::render_pdf_path_png(
                &path,
                fe_reader_pdf_model::PageIndex(page),
                scale,
            )?;
            let sha256_hex = fe_reader_core::sha256_hex(&rendered.png_bytes);
            if let Some(out_path) = &out {
                use std::io::Write;
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(out_path)?;
                file.write_all(&rendered.png_bytes)?;
            }
            if json {
                let value = serde_json::json!({
                    "page_index": rendered.page_index.0,
                    "width": rendered.width,
                    "height": rendered.height,
                    "png_bytes": rendered.png_bytes.len(),
                    "sha256_hex": sha256_hex,
                    "output_path": out,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!(
                    "rendered page={} size={}x{} png_bytes={} sha256={}",
                    rendered.page_index.0,
                    rendered.width,
                    rendered.height,
                    rendered.png_bytes.len(),
                    sha256_hex
                );
            }
        }
        Command::ExtractText { path, page, json } => {
            let mut spans = fe_reader_pdf_model::extract_text_spans_from_path(&path)?;
            if let Some(page_filter) = page {
                spans.retain(|span| span.page_index.0 == page_filter);
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&spans)?);
            } else {
                for span in &spans {
                    println!("page {}: {}", span.page_index.0, span.text);
                }
            }
        }
    }
    Ok(())
}

fn parse_sign_key_hex(sign_key_hex: Option<String>) -> Result<Option<[u8; 32]>> {
    sign_key_hex
        .map(|hex| -> Result<[u8; 32]> {
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(hex.get(i..i + 2).unwrap_or("zz"), 16))
                .collect::<Result<Vec<u8>, _>>()?;
            bytes
                .try_into()
                .map_err(|_| anyhow::anyhow!("sign_key_hex must be 64 hex chars"))
        })
        .transpose()
}

fn format_page_count(page_count: Option<u32>) -> String {
    page_count
        .map(|count| count.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn parse_policy_action(action: &str) -> Result<PolicyAction> {
    match action {
        "read" => Ok(PolicyAction::Read),
        "plan" => Ok(PolicyAction::PlanMutation),
        "apply" => Ok(PolicyAction::ApplyMutation),
        "export" => Ok(PolicyAction::Export),
        "external-tool" => Ok(PolicyAction::RunExternalTool),
        "automation" => Ok(PolicyAction::UseAutomation),
        "plugin" => Ok(PolicyAction::LoadPlugin),
        "network" => Ok(PolicyAction::NetworkAccess),
        _ => bail!("unknown policy action: {action}"),
    }
}

fn parse_operation_source(source: &str) -> Result<OperationSource> {
    match source {
        "ui" => Ok(OperationSource::Ui),
        "cli" => Ok(OperationSource::Cli),
        "mcp" => Ok(OperationSource::Mcp),
        "automation" | "com" | "windows-com" | "applescript" | "apple-script" | "dbus"
        | "d-bus" | "android-intent" | "android-intents" | "ios-app-intent" | "ios-app-intents" => {
            Ok(OperationSource::Automation)
        }
        "web" | "browser-extension" | "local-api" => Ok(OperationSource::Web),
        "plugin" => Ok(OperationSource::Plugin),
        _ => bail!("unknown operation source: {source}"),
    }
}

fn parse_pdf_active_content_kind(kind: &str) -> Result<PdfActiveContentKind> {
    match kind {
        "javascript" => Ok(PdfActiveContentKind::JavaScript),
        "launch" => Ok(PdfActiveContentKind::Launch),
        "remote-uri" | "remote_uri" => Ok(PdfActiveContentKind::RemoteUri),
        "rich-media" | "rich_media" => Ok(PdfActiveContentKind::RichMedia),
        "embedded-executable" | "embedded_executable" => {
            Ok(PdfActiveContentKind::EmbeddedExecutable)
        }
        "submit-form" | "submit_form" => Ok(PdfActiveContentKind::SubmitForm),
        _ => bail!("unknown PDF active-content kind: {kind}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_source_aliases_cover_integration_surfaces() {
        for source in [
            "com",
            "windows-com",
            "applescript",
            "dbus",
            "d-bus",
            "android-intent",
            "android-intents",
            "ios-app-intent",
            "ios-app-intents",
        ] {
            assert_eq!(
                parse_operation_source(source).unwrap(),
                OperationSource::Automation
            );
        }

        for source in ["web", "browser-extension", "local-api"] {
            assert_eq!(
                parse_operation_source(source).unwrap(),
                OperationSource::Web
            );
        }
    }

    #[test]
    fn policy_active_content_kind_aliases_cover_pdf_firewall_surface() {
        assert_eq!(
            parse_pdf_active_content_kind("javascript").unwrap(),
            PdfActiveContentKind::JavaScript
        );
        assert_eq!(
            parse_pdf_active_content_kind("launch").unwrap(),
            PdfActiveContentKind::Launch
        );
        assert_eq!(
            parse_pdf_active_content_kind("remote-uri").unwrap(),
            PdfActiveContentKind::RemoteUri
        );
        assert_eq!(
            parse_pdf_active_content_kind("rich-media").unwrap(),
            PdfActiveContentKind::RichMedia
        );
        assert_eq!(
            parse_pdf_active_content_kind("embedded-executable").unwrap(),
            PdfActiveContentKind::EmbeddedExecutable
        );
        assert_eq!(
            parse_pdf_active_content_kind("submit-form").unwrap(),
            PdfActiveContentKind::SubmitForm
        );
    }

    #[test]
    fn format_page_count_handles_known_and_unknown() {
        assert_eq!(format_page_count(Some(3)), "3");
        assert_eq!(format_page_count(None), "unknown");
    }

    #[test]
    fn parse_policy_action_accepts_known_actions_and_rejects_unknown() {
        assert_eq!(parse_policy_action("read").unwrap(), PolicyAction::Read);
        assert_eq!(
            parse_policy_action("plan").unwrap(),
            PolicyAction::PlanMutation
        );
        assert_eq!(
            parse_policy_action("apply").unwrap(),
            PolicyAction::ApplyMutation
        );
        assert_eq!(parse_policy_action("export").unwrap(), PolicyAction::Export);
        assert_eq!(
            parse_policy_action("external-tool").unwrap(),
            PolicyAction::RunExternalTool
        );
        assert_eq!(
            parse_policy_action("automation").unwrap(),
            PolicyAction::UseAutomation
        );
        assert_eq!(
            parse_policy_action("plugin").unwrap(),
            PolicyAction::LoadPlugin
        );
        assert_eq!(
            parse_policy_action("network").unwrap(),
            PolicyAction::NetworkAccess
        );
        assert!(parse_policy_action("unknown-action").is_err());
    }

    #[test]
    fn cli_parses_wave1_read_only_subcommands() {
        assert!(matches!(
            Cli::try_parse_from([
                "fe-reader",
                "render",
                "a.pdf",
                "--page",
                "1",
                "--scale",
                "2.0",
                "--json"
            ])
            .unwrap()
            .command,
            Command::Render {
                page: 1,
                json: true,
                ..
            }
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "fe-reader",
                "extract-text",
                "a.pdf",
                "--page",
                "0",
                "--json"
            ])
            .unwrap()
            .command,
            Command::ExtractText {
                page: Some(0),
                json: true,
                ..
            }
        ));
        assert!(matches!(
            Cli::try_parse_from([
                "fe-reader",
                "search",
                "a.pdf",
                "hello",
                "--case-sensitive",
                "--json"
            ])
            .unwrap()
            .command,
            Command::Search {
                case_sensitive: true,
                json: true,
                ..
            }
        ));
        assert!(matches!(
            Cli::try_parse_from(["fe-reader", "lab", "summary", "a.pdf", "--json"])
                .unwrap()
                .command,
            Command::Lab {
                command: LabCommand::Summary { json: true, .. }
            }
        ));
    }
    #[test]
    fn signing_cli_requires_the_plan_and_approved_document_hash() {
        assert!(
            Cli::try_parse_from([
                "fe-reader",
                "sign-prepare",
                "a.pdf",
                "--out",
                "prepared.pdf",
                "--signer",
                "Signer",
                "--approval-token",
                "approved",
            ])
            .is_err()
        );
        assert!(
            Cli::try_parse_from([
                "fe-reader",
                "sign-finalize",
                "prepared.pdf",
                "--out",
                "signed.pdf",
                "--byte-range",
                "0,1,2,3",
                "--cms-hex",
                "3003020101",
                "--approval-token",
                "approved",
            ])
            .is_err()
        );
        assert!(matches!(Cli::try_parse_from([
            "fe-reader", "sign-prepare", "a.pdf", "--out", "prepared.pdf",
            "--signer", "Signer", "--approval-token", "approved", "--plan-id", "plan-1",
            "--expected-sha256", "approved-input-hash",
        ]).unwrap().command, Command::SignPrepare { plan_id, expected_sha256, .. }
            if plan_id == "plan-1" && expected_sha256 == "approved-input-hash"));
    }
}

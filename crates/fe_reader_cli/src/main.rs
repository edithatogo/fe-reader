//! Fe Reader CLI Wave 0 harness.

use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use fe_reader_core::{OperationIntent, OperationSource};
use fe_reader_security::{PolicyAction, SecurityPolicy, evaluate_policy};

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
    /// Validate local JSON schemas and contract scaffolding.
    ValidateSchemas,
    /// Explain the default security decision for a representative action.
    Policy {
        /// Action to evaluate: read, plan, apply, export, external-tool, automation, plugin, network.
        action: String,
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
    /// Search extracted PDF text spans deterministically.
    Search {
        /// Path to a PDF file.
        path: String,
        /// Substring query to search for.
        query: String,
        /// Enable case-sensitive matching.
        #[arg(long)]
        case_sensitive: bool,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
    /// Run read-only PDF Engineering Lab and dangerous-action inspection.
    Lab {
        /// Path to a PDF file.
        path: String,
        /// Emit JSON output.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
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
        Command::ValidateSchemas => {
            println!("schema validation is delegated to scripts/validate_schemas.py in Wave 0");
        }
        Command::Policy { action } => {
            let action = parse_policy_action(&action)?;
            let decision = evaluate_policy(
                &SecurityPolicy::default(),
                OperationSource::Cli,
                action,
                fe_reader_core::RiskLevel::HighRisk,
            );
            println!("{}", serde_json::to_string_pretty(&decision)?);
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
                std::fs::write(out_path, &rendered.png_bytes)?;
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
        Command::Search {
            path,
            query,
            case_sensitive,
            json,
        } => {
            let spans = fe_reader_pdf_model::extract_text_spans_from_path(&path)?;
            let hits = fe_reader_search::search_spans(
                &spans,
                &fe_reader_search::SearchQuery {
                    text: query,
                    case_sensitive,
                },
            );
            if json {
                println!("{}", serde_json::to_string_pretty(&hits)?);
            } else {
                for hit in &hits {
                    println!(
                        "page {} offset {}: {}",
                        hit.page_index.0, hit.char_offset, hit.text
                    );
                }
            }
        }
        Command::Lab { path, json } => {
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
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
            Cli::try_parse_from(["fe-reader", "lab", "a.pdf", "--json"])
                .unwrap()
                .command,
            Command::Lab { json: true, .. }
        ));
    }
}

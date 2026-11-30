//! C ABI fallback for .NET and other native callers.
//!
//! The ABI is intentionally read-only or plan-only. It exposes identity and capability probes plus
//! local document inspection JSON used by native shells that must avoid spawning a CLI process.
//! It never exposes document mutation, apply, file writes, rendering, platform automation or plugin
//! hooks.

#![deny(unsafe_op_in_unsafe_fn)]
#![warn(missing_docs)]

use fe_reader_accessibility::AccessibilityAuditReport;
use fe_reader_core::{
    DocumentId, OperationIntent, OperationKind, OperationSource, PatchOperation, PatchPlan,
    RiskLevel, WriteMode,
};
use fe_reader_metadata::{MetadataOperation, MetadataScrubMode};
use serde_json::json;
use std::ffi::{CStr, CString, c_char, c_int};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Crate name exposed for smoke tests and workspace health checks.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Crate semantic version exposed for compatibility smoke tests.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// C ABI major version. Increment for breaking ABI layout changes.
pub const ABI_VERSION_MAJOR: u32 = 0;

/// C ABI minor version. Increment for additive ABI changes.
pub const ABI_VERSION_MINOR: u32 = 2;

/// C ABI patch version. Increment for compatible fixes.
pub const ABI_VERSION_PATCH: u32 = 0;

/// Status code returned by successful ABI calls.
pub const FE_READER_C_ABI_STATUS_OK: c_int = 0;

/// Status code returned for invalid input or unsupported operations.
pub const FE_READER_C_ABI_STATUS_UNSUPPORTED: c_int = 1;

/// Status code reserved for mutation/apply attempts that this fallback does not expose.
pub const FE_READER_C_ABI_STATUS_MUTATION_NOT_EXPOSED: c_int = 2;

macro_rules! contract_json_literal {
    () => {
        r#"{"surface":"c_abi","crate":"fe_reader_c_abi","version":"0.1.0","stability":"preview","mutation_policy":"read_only_or_plan_only","csharp_strategy":"p_invoke_fallback","exports":["fe_reader_c_abi_version_major","fe_reader_c_abi_version_minor","fe_reader_c_abi_version_patch","fe_reader_c_abi_contract_json","fe_reader_c_abi_supports_apply","fe_reader_c_abi_supports_plan_only","fe_reader_c_abi_plan_noop_contract"],"notes":["No apply path is exposed in Wave 0.","C# wrappers must preserve OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt."]}"#
    };
}

/// Static JSON contract exposed by the C ABI.
<<<<<<< HEAD
pub const CONTRACT_JSON: &str = r#"{
  "surface": "c_abi",
  "crate": "fe_reader_c_abi",
  "version": "0.1.0",
  "stability": "preview",
  "abi_version": {"major": 0, "minor": 2, "patch": 0},
  "mutation_policy": "read_only_or_plan_only",
  "csharp_strategy": "p_invoke_fallback",
  "exports": [
    "fe_reader_c_abi_version_major",
    "fe_reader_c_abi_version_minor",
    "fe_reader_c_abi_version_patch",
    "fe_reader_c_abi_contract_json",
    "fe_reader_c_abi_supports_apply",
    "fe_reader_c_abi_supports_plan_only",
    "fe_reader_c_abi_plan_noop_contract",
    "fe_reader_c_abi_inspect_json",
    "fe_reader_c_abi_metadata_json",
    "fe_reader_c_abi_lab_inspect_json",
    "fe_reader_c_abi_accessibility_json",
    "fe_reader_c_abi_metadata_scrub_plan_json",
    "fe_reader_c_abi_string_free"
  ],
  "notes": [
    "No apply path is exposed.",
    "Inspection exports are read-only and return local JSON.",
    "Metadata scrub export is plan-only and never writes document bytes.",
    "C# wrappers must preserve OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt."
  ]
}"#;
||||||| c255439
pub const CONTRACT_JSON: &str = r#"{"surface":"c_abi","crate":"fe_reader_c_abi","version":"0.1.0","stability":"preview","mutation_policy":"read_only_or_plan_only","csharp_strategy":"p_invoke_fallback","exports":["fe_reader_c_abi_version_major","fe_reader_c_abi_version_minor","fe_reader_c_abi_version_patch","fe_reader_c_abi_contract_json","fe_reader_c_abi_supports_apply","fe_reader_c_abi_supports_plan_only","fe_reader_c_abi_plan_noop_contract"],"notes":["No apply path is exposed in Wave 0.","C# wrappers must preserve OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt."]}"#;
const CONTRACT_JSON_NUL: &str = concat!(
    r#"{"surface":"c_abi","crate":"fe_reader_c_abi","version":"0.1.0","stability":"preview","mutation_policy":"read_only_or_plan_only","csharp_strategy":"p_invoke_fallback","exports":["fe_reader_c_abi_version_major","fe_reader_c_abi_version_minor","fe_reader_c_abi_version_patch","fe_reader_c_abi_contract_json","fe_reader_c_abi_supports_apply","fe_reader_c_abi_supports_plan_only","fe_reader_c_abi_plan_noop_contract"],"notes":["No apply path is exposed in Wave 0.","C# wrappers must preserve OperationIntent -> PatchPlan -> Review/Policy -> Apply -> Verify -> AuditReceipt."]}"#,
    "\0"
);
=======
pub const CONTRACT_JSON: &str = contract_json_literal!();
const CONTRACT_JSON_NUL: &str = concat!(contract_json_literal!(), "\0");
>>>>>>> backup/local-pre-sync-20261129

/// C ABI risk level values.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeReaderCAbiRiskLevel {
    /// Inspection only.
    ReadOnly = 0,
    /// Reversible local state change.
    LocalState = 1,
    /// PDF mutation that needs review.
    DocumentMutation = 2,
    /// High-risk mutation such as redaction or signing.
    HighRisk = 3,
}

/// C ABI write mode values.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeReaderCAbiWriteMode {
    /// No document bytes are written.
    NoWrite = 0,
    /// Append-only revision.
    IncrementalAppend = 1,
    /// Full document rewrite.
    FullRewrite = 2,
    /// Full rewrite intended to remove old revisions or unreachable sensitive content.
    SanitizingRewrite = 3,
}

/// Plan-only C ABI contract probe.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeReaderCAbiPlanContract {
    /// ABI major version used by this struct layout.
    pub abi_version_major: u32,
    /// Risk level encoded as `FeReaderCAbiRiskLevel`.
    pub risk_level: u32,
    /// Write mode encoded as `FeReaderCAbiWriteMode`.
    pub write_mode: u32,
    /// Whether this plan may be applied without further review.
    pub approved_for_apply: u32,
    /// Number of planned operations.
    pub operation_count: u32,
    /// Status code for this probe.
    pub status: c_int,
}

/// Returns the crate identity for Rust-side diagnostics.
#[must_use]
pub fn crate_identity() -> String {
    format!("{CRATE_NAME}@{CRATE_VERSION}")
}

/// Builds the Wave 0 no-op plan contract using the core mutation pipeline primitives.
#[must_use]
pub fn noop_plan_contract() -> FeReaderCAbiPlanContract {
    let intent = OperationIntent::read_only(
        OperationSource::Automation,
        DocumentId("c-abi-contract-probe".to_owned()),
        "c_abi_noop_contract",
    );
    let plan = PatchPlan::draft(&intent, "C ABI no-op contract", vec![PatchOperation::Noop]);

    FeReaderCAbiPlanContract {
        abi_version_major: ABI_VERSION_MAJOR,
        risk_level: c_abi_risk_level(plan.risk_level) as u32,
        write_mode: c_abi_write_mode(plan.write_mode) as u32,
        approved_for_apply: u32::from(plan.approved_for_apply),
        operation_count: plan.operations.len() as u32,
        status: FE_READER_C_ABI_STATUS_OK,
    }
}

/// Builds a read-only inspect JSON payload equivalent to `fe-reader inspect --json`.
///
/// # Errors
///
/// Returns an error string when the path cannot be read as a PDF.
pub fn inspect_json(path: impl AsRef<Path>) -> Result<String, String> {
    let path = path.as_ref();
    let summary = fe_reader_pdf_model::sniff_pdf_path(path).map_err(|err| err.to_string())?;
    let intent = OperationIntent::read_only(
        OperationSource::Automation,
        summary.document_id.clone(),
        "inspect",
    )
    .with_document_fingerprint(summary.fingerprint.clone());
    let plan = PatchPlan::draft(
        &intent,
        format!("inspect {}", path.display()),
        vec![PatchOperation::Noop],
    );
    serde_json::to_string_pretty(&json!({
        "intent": intent,
        "plan": plan,
        "summary": summary,
    }))
    .map_err(|err| err.to_string())
}

/// Builds a read-only metadata JSON payload equivalent to `fe-reader metadata --json`.
///
/// # Errors
///
/// Returns an error string when the path cannot be read as a PDF.
pub fn metadata_json(path: impl AsRef<Path>) -> Result<String, String> {
    let path = path.as_ref();
    let summary = fe_reader_pdf_model::sniff_pdf_path(path).map_err(|err| err.to_string())?;
    let metadata =
        fe_reader_metadata::metadata_snapshot_path(path).map_err(|err| err.to_string())?;
    let intent = OperationIntent::read_only(
        OperationSource::Automation,
        summary.document_id.clone(),
        "metadata",
    )
    .with_document_fingerprint(summary.fingerprint.clone());
    let plan = PatchPlan::draft(
        &intent,
        format!("metadata {}", path.display()),
        vec![PatchOperation::Noop],
    );
    serde_json::to_string_pretty(&json!({
        "intent": intent,
        "plan": plan,
        "summary": summary,
        "metadata": metadata.summary,
        "snapshot": metadata,
    }))
    .map_err(|err| err.to_string())
}

/// Builds a read-only PDF Engineering Lab inspect JSON payload.
///
/// # Errors
///
/// Returns an error string when the path cannot be read as a PDF.
pub fn lab_inspect_json(path: impl AsRef<Path>) -> Result<String, String> {
    let path = path.as_ref();
    let summary = fe_reader_pdf_model::sniff_pdf_path(path).map_err(|err| err.to_string())?;
    let lab = fe_reader_pdf_model::inspect_lab_path(path).map_err(|err| err.to_string())?;
    let intent = OperationIntent::new(
        OperationSource::Automation,
        summary.document_id.clone(),
        OperationKind::Custom("lab_inspect".to_owned()),
        "lab_inspect",
        RiskLevel::ReadOnly,
    )
    .with_document_fingerprint(summary.fingerprint.clone());
    let plan = PatchPlan::draft(
        &intent,
        format!("lab inspect {}", path.display()),
        vec![PatchOperation::Noop],
    );
    serde_json::to_string_pretty(&json!({
        "intent": intent,
        "plan": plan,
        "summary": summary,
        "lab": lab,
    }))
    .map_err(|err| err.to_string())
}

/// Builds a read-only accessibility audit JSON payload.
///
/// # Errors
///
/// Returns an error string when the path cannot be read as a PDF.
pub fn accessibility_json(path: impl AsRef<Path>) -> Result<String, String> {
    let path = path.as_ref();
    let summary = fe_reader_pdf_model::sniff_pdf_path(path).map_err(|err| err.to_string())?;
    let mut report =
        AccessibilityAuditReport::from_pdf_path(path).map_err(|err| err.to_string())?;
    report.surface_id = summary.document_id.to_string();
    let extraction =
        fe_reader_pdf_model::extract_text_spans_path(path).map_err(|err| err.to_string())?;
    let intent = OperationIntent::read_only(
        OperationSource::Automation,
        summary.document_id.clone(),
        "accessibility",
    )
    .with_document_fingerprint(summary.fingerprint.clone());
    let plan = PatchPlan::draft(
        &intent,
        format!("accessibility {}", path.display()),
        vec![PatchOperation::Noop],
    );
    serde_json::to_string_pretty(&json!({
        "intent": intent,
        "plan": plan,
        "summary": summary,
        "extraction": extraction,
        "report": report,
    }))
    .map_err(|err| err.to_string())
}

/// Builds a plan-only metadata scrub JSON payload equivalent to `fe-reader metadata-scrub --plan-only`.
///
/// # Errors
///
/// Returns an error string when the path cannot be read or the profile is unsupported.
pub fn metadata_scrub_plan_json(path: impl AsRef<Path>, profile: &str) -> Result<String, String> {
    let path = path.as_ref();
    let summary = fe_reader_pdf_model::sniff_pdf_path(path).map_err(|err| err.to_string())?;
    let metadata =
        fe_reader_metadata::metadata_snapshot_path(path).map_err(|err| err.to_string())?;
    let scrub_mode = MetadataScrubMode::parse_profile(profile).map_err(|err| err.to_string())?;
    let intent = if matches!(scrub_mode, MetadataScrubMode::ForensicPreserve) {
        OperationIntent::read_only(
            OperationSource::Automation,
            summary.document_id.clone(),
            "metadata_scrub_forensic_preserve",
        )
    } else {
        OperationIntent::mutation(
            OperationSource::Automation,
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
    serde_json::to_string_pretty(&json!({
        "intent": intent,
        "plan": plan,
        "summary": summary,
        "metadata": metadata.summary,
        "profile": profile,
        "plan_only": true,
    }))
    .map_err(|err| err.to_string())
}

/// Returns the C ABI major version.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_version_major() -> u32 {
    ABI_VERSION_MAJOR
}

/// Returns the C ABI minor version.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_version_minor() -> u32 {
    ABI_VERSION_MINOR
}

/// Returns the C ABI patch version.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_version_patch() -> u32 {
    ABI_VERSION_PATCH
}

/// Returns a null-terminated JSON contract string owned by the library for the process lifetime.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_contract_json() -> *const c_char {
    static CONTRACT: OnceLock<CString> = OnceLock::new();
    CONTRACT
        .get_or_init(|| CString::new(CONTRACT_JSON).expect("static contract JSON is NUL-free"))
        .as_ptr()
}

/// Returns whether this fallback ABI exposes an apply path.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_supports_apply() -> u32 {
    0
}

/// Returns whether this fallback ABI exposes plan-only probes.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_supports_plan_only() -> u32 {
    1
}

/// Returns the no-op plan contract probe.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_plan_noop_contract() -> FeReaderCAbiPlanContract {
    noop_plan_contract()
}

/// Runs read-only PDF inspection and writes a heap-allocated JSON string to `out_json`.
///
/// The caller owns `out_json` on success and must release it with
/// [`fe_reader_c_abi_string_free`]. On failure `out_json` receives a JSON `{"error": ...}` object
/// and the return status is [`FE_READER_C_ABI_STATUS_UNSUPPORTED`].
///
/// # Safety
///
/// `path` must be a valid null-terminated UTF-8 string. `out_json` must be a valid pointer to a
/// writable `char *` slot, or null.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_inspect_json(
    path: *const c_char,
    out_json: *mut *mut c_char,
) -> c_int {
    run_path_export(path, out_json, |p| inspect_json(p))
}

/// Runs read-only metadata inspection and writes a heap-allocated JSON string to `out_json`.
///
/// See [`fe_reader_c_abi_inspect_json`] for pointer ownership rules.
///
/// # Safety
///
/// `path` must be a valid null-terminated UTF-8 string. `out_json` must be a valid pointer to a
/// writable `char *` slot, or null.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_metadata_json(
    path: *const c_char,
    out_json: *mut *mut c_char,
) -> c_int {
    run_path_export(path, out_json, |p| metadata_json(p))
}

/// Runs read-only PDF Engineering Lab inspection and writes JSON to `out_json`.
///
/// See [`fe_reader_c_abi_inspect_json`] for pointer ownership rules.
///
/// # Safety
///
/// `path` must be a valid null-terminated UTF-8 string. `out_json` must be a valid pointer to a
/// writable `char *` slot, or null.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_lab_inspect_json(
    path: *const c_char,
    out_json: *mut *mut c_char,
) -> c_int {
    run_path_export(path, out_json, |p| lab_inspect_json(p))
}

/// Runs a read-only accessibility audit and writes JSON to `out_json`.
///
/// See [`fe_reader_c_abi_inspect_json`] for pointer ownership rules.
///
/// # Safety
///
/// `path` must be a valid null-terminated UTF-8 string. `out_json` must be a valid pointer to a
/// writable `char *` slot, or null.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_accessibility_json(
    path: *const c_char,
    out_json: *mut *mut c_char,
) -> c_int {
    run_path_export(path, out_json, |p| accessibility_json(p))
}

/// Plans a metadata scrub without writing document bytes and writes JSON to `out_json`.
///
/// See [`fe_reader_c_abi_inspect_json`] for pointer ownership rules.
///
/// # Safety
///
/// `path` and `profile` must be valid null-terminated UTF-8 strings. `out_json` must be a valid
/// pointer to a writable `char *` slot, or null.
#[unsafe(no_mangle)]
pub extern "C" fn fe_reader_c_abi_metadata_scrub_plan_json(
    path: *const c_char,
    profile: *const c_char,
    out_json: *mut *mut c_char,
) -> c_int {
    let result = c_path(path).and_then(|path| {
        let profile = c_string(profile)?;
        metadata_scrub_plan_json(&path, &profile)
    });
    export_result(out_json, result)
}

/// Frees a JSON string previously returned by this library.
///
/// # Safety
///
/// `text` must be a pointer returned by one of this crate's JSON exports and must not be freed
/// more than once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn fe_reader_c_abi_string_free(text: *mut c_char) {
    if text.is_null() {
        return;
    }
    unsafe {
        drop(CString::from_raw(text));
    }
}

fn run_path_export<F>(path: *const c_char, out_json: *mut *mut c_char, build: F) -> c_int
where
    F: Fn(&Path) -> Result<String, String>,
{
    let result = c_path(path).and_then(|path| build(&path));
    export_result(out_json, result)
}

fn export_result(out_json: *mut *mut c_char, result: Result<String, String>) -> c_int {
    match result {
        Ok(payload) => export_json(out_json, payload),
        Err(error) => {
            let payload = serde_json::to_string(&json!({
                "surface": "c_abi",
                "status": "error",
                "error": error,
            }))
            .unwrap_or_else(|_| {
                "{\"status\":\"error\",\"error\":\"serialization failure\"}".into()
            });
            let _ = export_json(out_json, payload);
            FE_READER_C_ABI_STATUS_UNSUPPORTED
        }
    }
}

fn export_json(out_json: *mut *mut c_char, payload: String) -> c_int {
    if out_json.is_null() {
        return FE_READER_C_ABI_STATUS_UNSUPPORTED;
    }
    let payload = payload.replace('\0', "");
    match CString::new(payload) {
        Ok(text) => {
            unsafe {
                *out_json = text.into_raw();
            }
            FE_READER_C_ABI_STATUS_OK
        }
        Err(_) => FE_READER_C_ABI_STATUS_UNSUPPORTED,
    }
}

fn c_path(pointer: *const c_char) -> Result<PathBuf, String> {
    let value = c_string(pointer)?;
    if value.is_empty() {
        return Err("path must not be empty".to_owned());
    }
    Ok(PathBuf::from(value))
}

fn c_string(pointer: *const c_char) -> Result<String, String> {
    if pointer.is_null() {
        return Err("string pointer must not be null".to_owned());
    }
    let cstr = unsafe { CStr::from_ptr(pointer) };
    cstr.to_str()
        .map(str::to_owned)
        .map_err(|_| "string must be valid UTF-8".to_owned())
}

fn c_abi_risk_level(risk_level: RiskLevel) -> FeReaderCAbiRiskLevel {
    match risk_level {
        RiskLevel::ReadOnly => FeReaderCAbiRiskLevel::ReadOnly,
        RiskLevel::LocalState => FeReaderCAbiRiskLevel::LocalState,
        RiskLevel::DocumentMutation => FeReaderCAbiRiskLevel::DocumentMutation,
        RiskLevel::HighRisk => FeReaderCAbiRiskLevel::HighRisk,
    }
}

fn c_abi_write_mode(write_mode: WriteMode) -> FeReaderCAbiWriteMode {
    match write_mode {
        WriteMode::NoWrite => FeReaderCAbiWriteMode::NoWrite,
        WriteMode::IncrementalAppend => FeReaderCAbiWriteMode::IncrementalAppend,
        WriteMode::FullRewrite => FeReaderCAbiWriteMode::FullRewrite,
        WriteMode::SanitizingRewrite => FeReaderCAbiWriteMode::SanitizingRewrite,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/corpus/basic/text-search-fixture.pdf")
    }

    #[test]
    fn identity_contains_name() {
        assert!(crate_identity().contains(CRATE_NAME));
    }

    #[test]
    fn contract_json_declares_plan_only_policy() {
        let value: serde_json::Value =
            serde_json::from_str(CONTRACT_JSON).expect("contract JSON must parse");
        assert_eq!(value["surface"], "c_abi");
        assert_eq!(value["mutation_policy"], "read_only_or_plan_only");
        assert!(CONTRACT_JSON.contains("No apply path"));
        assert!(CONTRACT_JSON.contains("fe_reader_c_abi_inspect_json"));
        assert!(CONTRACT_JSON.contains("fe_reader_c_abi_metadata_scrub_plan_json"));
    }

    #[test]
    fn exported_contract_json_pointer_is_present() {
        assert!(!fe_reader_c_abi_contract_json().is_null());
    }

    #[test]
    fn contract_json_is_valid_json() {
        let value: serde_json::Value =
            serde_json::from_str(CONTRACT_JSON).expect("contract JSON must parse");
        assert_eq!(value["abi_version"]["minor"], 2);
    }

    #[test]
    fn abi_versions_match_preview_contract() {
        assert_eq!(fe_reader_c_abi_version_major(), ABI_VERSION_MAJOR);
        assert_eq!(fe_reader_c_abi_version_minor(), ABI_VERSION_MINOR);
        assert_eq!(fe_reader_c_abi_version_patch(), ABI_VERSION_PATCH);
    }

    #[test]
    fn noop_plan_contract_is_read_only_and_not_approved() {
        let contract = fe_reader_c_abi_plan_noop_contract();

        assert_eq!(contract.abi_version_major, ABI_VERSION_MAJOR);
        assert_eq!(contract.risk_level, FeReaderCAbiRiskLevel::ReadOnly as u32);
        assert_eq!(contract.write_mode, FeReaderCAbiWriteMode::NoWrite as u32);
        assert_eq!(contract.approved_for_apply, 0);
        assert_eq!(contract.operation_count, 1);
        assert_eq!(contract.status, FE_READER_C_ABI_STATUS_OK);
        assert_eq!(fe_reader_c_abi_supports_apply(), 0);
        assert_eq!(fe_reader_c_abi_supports_plan_only(), 1);
    }

    #[test]
    fn inspect_json_reports_read_only_plan() {
        let payload = inspect_json(fixture()).expect("inspect fixture");
        assert!(payload.contains("\"summary\""));
        assert!(payload.contains("\"page_count\""));
        assert!(
            payload.contains("\"no_write\"") || payload.contains("\"write_mode\": \"NoWrite\"")
        );
    }

    #[test]
    fn metadata_scrub_plan_is_plan_only() {
        let payload =
            metadata_scrub_plan_json(fixture(), "clean-share").expect("scrub plan fixture");
        assert!(payload.contains("\"plan_only\": true"));
        assert!(payload.contains("\"profile\": \"clean-share\""));
    }

    #[test]
    fn ffi_inspect_roundtrip_returns_owned_string() {
        let path = CString::new(fixture().to_string_lossy().as_bytes()).expect("path");
        let mut out: *mut c_char = std::ptr::null_mut();
        let status = fe_reader_c_abi_inspect_json(path.as_ptr(), &mut out);
        assert_eq!(status, FE_READER_C_ABI_STATUS_OK);
        assert!(!out.is_null());
        let text = unsafe { CStr::from_ptr(out) }
            .to_string_lossy()
            .into_owned();
        assert!(text.contains("\"summary\""));
        unsafe { fe_reader_c_abi_string_free(out) };
    }

    #[test]
    fn ffi_null_path_reports_error_json() {
        let mut out: *mut c_char = std::ptr::null_mut();
        let status = fe_reader_c_abi_metadata_json(std::ptr::null(), &mut out);
        assert_eq!(status, FE_READER_C_ABI_STATUS_UNSUPPORTED);
        assert!(!out.is_null());
        let text = unsafe { CStr::from_ptr(out) }
            .to_string_lossy()
            .into_owned();
        assert!(text.contains("\"error\""));
        unsafe { fe_reader_c_abi_string_free(out) };
    }
}

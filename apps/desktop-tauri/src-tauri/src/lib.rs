//! Thin Tauri v2 shell over `fe_reader_desktop_bridge` (Windows/Linux desktop parity).

use fe_reader_core::WriteMode;
use fe_reader_desktop_bridge::{
    DesktopOpenResponse, DesktopSearchResponse, DesktopShellState, DesktopWorkflowKind,
    SemanticOverlayNode,
};
use fe_reader_core::PatchPlan;
use fe_reader_facade::{FacadeMetadataPlanResponse, FacadeOperationSpec};
use fe_reader_pdf_model::PdfRect;
use fe_reader_render::RenderCancelToken;
use std::sync::Mutex;
use tauri::State;
use tauri::ipc::Response;

struct ManagedShell {
    bridge: Mutex<DesktopShellState>,
    active_cancel: Mutex<RenderCancelToken>,
}

#[tauri::command]
fn desktop_facade_catalog() -> Vec<FacadeOperationSpec> {
    DesktopShellState::catalog().to_vec()
}

#[tauri::command]
fn desktop_open_document(
    state: State<'_, ManagedShell>,
    path: String,
) -> Result<DesktopOpenResponse, String> {
    state
        .bridge
        .lock()
        .map_err(|e| e.to_string())?
        .open_document(path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn desktop_cancel_render(state: State<'_, ManagedShell>) -> Result<(), String> {
    state
        .active_cancel
        .lock()
        .map_err(|e| e.to_string())?
        .cancel();
    Ok(())
}

#[tauri::command]
fn desktop_render_tile_binary(
    state: State<'_, ManagedShell>,
    path: String,
    page_index: u32,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    scale: f32,
    rotation_degrees: i32,
) -> Result<Response, String> {
    let token = RenderCancelToken::new();
    {
        let mut active = state.active_cancel.lock().map_err(|e| e.to_string())?;
        active.cancel();
        *active = token.clone();
    }
    let tile = state
        .bridge
        .lock()
        .map_err(|e| e.to_string())?
        .render_tile_binary(
            path,
            page_index,
            PdfRect::new(x, y, width, height),
            scale,
            rotation_degrees,
            &token,
        )
        .map_err(|e| e.to_string())?;
    Ok(Response::new(tile.rgba_bytes))
}

#[tauri::command]
fn desktop_search_document(
    state: State<'_, ManagedShell>,
    path: String,
    query: String,
    case_sensitive: bool,
) -> Result<DesktopSearchResponse, String> {
    state
        .bridge
        .lock()
        .map_err(|e| e.to_string())?
        .search_document(path, query, case_sensitive)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn desktop_semantic_overlay(
    state: State<'_, ManagedShell>,
    path: String,
) -> Result<Vec<SemanticOverlayNode>, String> {
    state
        .bridge
        .lock()
        .map_err(|e| e.to_string())?
        .semantic_overlay(path)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn desktop_plan_metadata_update(
    state: State<'_, ManagedShell>,
    path: String,
    key: String,
    value: String,
) -> Result<FacadeMetadataPlanResponse, String> {
    state
        .bridge
        .lock()
        .map_err(|e| e.to_string())?
        .plan_metadata_update(path, key, value, WriteMode::IncrementalAppend)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn desktop_plan_workflow_action(
    state: State<'_, ManagedShell>,
    path: String,
    kind: DesktopWorkflowKind,
) -> Result<PatchPlan, String> {
    state
        .bridge
        .lock()
        .map_err(|e| e.to_string())?
        .plan_workflow_action(path, kind)
        .map_err(|e| e.to_string())
}

/// Starts the Tauri v2 desktop shell.
pub fn run() {
    tauri::Builder::default()
        .manage(ManagedShell {
            bridge: Mutex::new(DesktopShellState::default()),
            active_cancel: Mutex::new(RenderCancelToken::new()),
        })
        .invoke_handler(tauri::generate_handler![
            desktop_facade_catalog,
            desktop_open_document,
            desktop_cancel_render,
            desktop_render_tile_binary,
            desktop_search_document,
            desktop_semantic_overlay,
            desktop_plan_metadata_update,
            desktop_plan_workflow_action
        ])
        .run(tauri::generate_context!())
        .expect("error while running Fe Reader desktop shell");
}

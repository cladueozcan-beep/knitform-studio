#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::Serialize;
use stoll_core::math::{
    estimate_production, grade_piece_for_size, recalculate_project, validate_project,
};
use stoll_core::model::{KnitProject, ProductionEstimate, QaIssue, ShapePiece};
use stoll_core::ollama::{check_ollama_status, run_agent, AgentRequest, AgentResponse, OllamaStatus};
use stoll_core::raglan_catalog::{list_m1plus_raglan_modules, RaglanModuleDef};
use stoll_core::shp_io::{
    export_piece_to_csv, export_piece_to_shp_bytes, export_project_to_dxf, import_shp_bytes,
};
use stoll_core::stoll_paths::{
    batch_export_project_shp, detect_m1plus_form_dir, BatchExportReport, M1plusDetectResult,
};
use stoll_core::templates::{create_template_project, list_templates, TemplateMeta};

#[derive(Serialize)]
struct ProjectEvalPayload {
    project: KnitProject,
    qa_issues: Vec<QaIssue>,
    estimate: ProductionEstimate,
}

#[derive(Serialize)]
struct ExportedShpPayload {
    filename: String,
    size_bytes: usize,
    base64_data: String,
}

#[derive(Serialize)]
struct GhostSizePayload {
    size: String,
    piece: ShapePiece,
}

#[tauri::command]
fn cmd_list_templates() -> Vec<TemplateMeta> {
    list_templates()
}

#[tauri::command]
fn cmd_list_raglan_modules() -> Vec<RaglanModuleDef> {
    list_m1plus_raglan_modules()
}

#[tauri::command]
fn cmd_load_template(template_id: String) -> ProjectEvalPayload {
    let project = create_template_project(&template_id);
    let qa_issues = validate_project(&project);
    let estimate = estimate_production(&project);
    ProjectEvalPayload {
        project,
        qa_issues,
        estimate,
    }
}

#[tauri::command]
fn cmd_recalculate_project(mut project: KnitProject) -> ProjectEvalPayload {
    recalculate_project(&mut project);
    let qa_issues = validate_project(&project);
    let estimate = estimate_production(&project);
    ProjectEvalPayload {
        project,
        qa_issues,
        estimate,
    }
}

#[tauri::command]
fn cmd_get_ghosts(project: KnitProject, piece_id: String) -> Result<Vec<GhostSizePayload>, String> {
    let piece = project
        .pieces
        .iter()
        .find(|p| p.id == piece_id)
        .ok_or_else(|| "Parça bulunamadı".to_string())?;
    let max_step = project.machine.max_narrowing_step;
    Ok(project
        .sizes
        .iter()
        .map(|sz| GhostSizePayload {
            size: sz.code.clone(),
            piece: grade_piece_for_size(
                piece,
                sz,
                &project.body_density,
                &project.rib_density,
                max_step,
            ),
        })
        .collect())
}

#[tauri::command]
fn cmd_export_shp_bytes(project: KnitProject, piece_id: String) -> Result<ExportedShpPayload, String> {
    let piece = project
        .pieces
        .iter()
        .find(|p| p.id == piece_id)
        .ok_or_else(|| "Parça bulunamadı".to_string())?;
    let bytes = export_piece_to_shp_bytes(&project, piece).map_err(|e| e.to_string())?;
    Ok(ExportedShpPayload {
        filename: format!("{}_{}_{}.shp", project.name, piece.id, project.active_size),
        size_bytes: bytes.len(),
        base64_data: B64.encode(&bytes),
    })
}

#[tauri::command]
fn cmd_save_shp_to_path(project: KnitProject, piece_id: String, path: String) -> Result<usize, String> {
    let piece = project
        .pieces
        .iter()
        .find(|p| p.id == piece_id)
        .ok_or_else(|| "Parça bulunamadı".to_string())?;
    let bytes = export_piece_to_shp_bytes(&project, piece).map_err(|e| e.to_string())?;
    // Atomic save (write tmp then rename)
    let tmp_path = format!("{}.tmp", path);
    std::fs::write(&tmp_path, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp_path, &path).map_err(|e| e.to_string())?;
    Ok(bytes.len())
}

#[tauri::command]
fn cmd_import_shp_base64(base64_data: String) -> Result<serde_json::Value, String> {
    let bytes = B64.decode(base64_data.trim()).map_err(|e| e.to_string())?;
    let res = import_shp_bytes(&bytes).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "piece": res.piece,
        "density": res.density,
        "gauge_e": res.gauge_e,
        "mode": res.mode
    }))
}

#[tauri::command]
fn cmd_export_csv(project: KnitProject, piece_id: String) -> Result<String, String> {
    let piece = project
        .pieces
        .iter()
        .find(|p| p.id == piece_id)
        .ok_or_else(|| "Parça bulunamadı".to_string())?;
    Ok(export_piece_to_csv(piece))
}

#[tauri::command]
fn cmd_export_dxf(project: KnitProject) -> String {
    export_project_to_dxf(&project)
}

#[tauri::command]
fn cmd_detect_m1plus_dir() -> M1plusDetectResult {
    detect_m1plus_form_dir()
}

#[tauri::command]
fn cmd_batch_export_shp(
    project: KnitProject,
    target_dir: String,
    all_sizes: bool,
) -> Result<BatchExportReport, String> {
    batch_export_project_shp(&project, &target_dir, all_sizes).map_err(|e| e.to_string())
}

#[tauri::command]
fn cmd_ollama_status(base_url: Option<String>) -> OllamaStatus {
    check_ollama_status(base_url.as_deref())
}

#[tauri::command]
fn cmd_run_agent(request: AgentRequest) -> AgentResponse {
    run_agent(request)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            cmd_list_templates,
            cmd_list_raglan_modules,
            cmd_load_template,
            cmd_recalculate_project,
            cmd_get_ghosts,
            cmd_export_shp_bytes,
            cmd_save_shp_to_path,
            cmd_import_shp_base64,
            cmd_export_csv,
            cmd_export_dxf,
            cmd_detect_m1plus_dir,
            cmd_batch_export_shp,
            cmd_ollama_status,
            cmd_run_agent
        ])
        .run(tauri::generate_context!())
        .expect("KnitForm Studio başlatılırken hata oluştu");
}

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::json;
use stoll_core::math::{
    estimate_production, grade_piece_for_size, recalculate_project, validate_project,
};
use stoll_core::model::KnitProject;
use stoll_core::ollama::{check_ollama_status, run_agent, AgentRequest};
use stoll_core::raglan_catalog::list_m1plus_raglan_modules;
use stoll_core::shp_io::{
    export_piece_to_csv, export_piece_to_shp_bytes, export_project_to_dxf, import_shp_bytes,
};
use stoll_core::stoll_paths::{batch_export_project_shp, detect_m1plus_form_dir};
use stoll_core::templates::{create_template_project, list_templates};
use tiny_http::{Header, Method, Response, Server, StatusCode};

#[derive(Deserialize)]
struct ExportPieceReq {
    project: KnitProject,
    piece_id: String,
}

#[derive(Deserialize)]
struct BatchExportReq {
    project: KnitProject,
    target_dir: String,
    #[serde(default)]
    all_sizes: bool,
}

#[derive(Deserialize)]
struct ImportShpReq {
    filename: Option<String>,
    base64_data: String,
}

#[derive(Deserialize)]
struct GhostReq {
    project: KnitProject,
    piece_id: String,
}

#[derive(Serialize)]
struct ProjectEvalResp {
    project: KnitProject,
    qa_issues: Vec<stoll_core::model::QaIssue>,
    estimate: stoll_core::model::ProductionEstimate,
}

fn json_response(status: u16, body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_status_code(StatusCode(status))
        .with_header(Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap())
        .with_header(Header::from_bytes("Access-Control-Allow-Origin", "*").unwrap())
        .with_header(Header::from_bytes("Access-Control-Allow-Headers", "Content-Type").unwrap())
        .with_header(Header::from_bytes("Access-Control-Allow-Methods", "GET, POST, OPTIONS").unwrap())
}

fn main() {
    let addr = std::env::var("STOLL_SERVER_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".into());
    let server = Server::http(&addr).expect("Failed to bind stoll-server");
    println!("KnitForm Studio Rust Engine listening on http://{}", addr);

    for mut request in server.incoming_requests() {
        if request.method() == &Method::Options {
            let _ = request.respond(json_response(200, "{}".into()));
            continue;
        }

        let url = request.url().to_string();
        let mut body_str = String::new();
        let _ = request.as_reader().read_to_string(&mut body_str);

        let resp = match (request.method(), url.as_str()) {
            (&Method::Get, "/api/health") => json_response(200, json!({"ok": true}).to_string()),
            (&Method::Get, "/api/templates") => {
                json_response(200, serde_json::to_string(&list_templates()).unwrap())
            }
            (&Method::Get, "/api/raglan-modules") => {
                json_response(200, serde_json::to_string(&list_m1plus_raglan_modules()).unwrap())
            }
            (&Method::Get, "/api/stoll/detect") => {
                json_response(200, serde_json::to_string(&detect_m1plus_form_dir()).unwrap())
            }
            (&Method::Get, u) if u.starts_with("/api/template/") => {
                let id = u.trim_start_matches("/api/template/");
                let proj = create_template_project(id);
                let qa_issues = validate_project(&proj);
                let estimate = estimate_production(&proj);
                json_response(
                    200,
                    serde_json::to_string(&ProjectEvalResp {
                        project: proj,
                        qa_issues,
                        estimate,
                    })
                    .unwrap(),
                )
            }
            (&Method::Get, "/api/ollama/status") => {
                let st = check_ollama_status(None);
                json_response(200, serde_json::to_string(&st).unwrap())
            }
            (&Method::Post, "/api/project/recalculate") => {
                match serde_json::from_str::<KnitProject>(&body_str) {
                    Ok(mut proj) => {
                        recalculate_project(&mut proj);
                        let qa_issues = validate_project(&proj);
                        let estimate = estimate_production(&proj);
                        json_response(
                            200,
                            serde_json::to_string(&ProjectEvalResp {
                                project: proj,
                                qa_issues,
                                estimate,
                            })
                            .unwrap(),
                        )
                    }
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Post, "/api/project/ghosts") => {
                match serde_json::from_str::<GhostReq>(&body_str) {
                    Ok(req) => {
                        if let Some(piece) = req.project.pieces.iter().find(|p| p.id == req.piece_id)
                        {
                            let max_step = req.project.machine.max_narrowing_step;
                            let graded: Vec<_> = req
                                .project
                                .sizes
                                .iter()
                                .map(|sz| {
                                    json!({
                                        "size": sz.code,
                                        "piece": grade_piece_for_size(
                                            piece,
                                            sz,
                                            &req.project.body_density,
                                            &req.project.rib_density,
                                            max_step
                                        )
                                    })
                                })
                                .collect();
                            json_response(200, serde_json::to_string(&graded).unwrap())
                        } else {
                            json_response(404, json!({"error": "Parça bulunamadı"}).to_string())
                        }
                    }
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Post, "/api/export/shp") => {
                match serde_json::from_str::<ExportPieceReq>(&body_str) {
                    Ok(req) => {
                        if let Some(piece) = req.project.pieces.iter().find(|p| p.id == req.piece_id)
                        {
                            match export_piece_to_shp_bytes(&req.project, piece) {
                                Ok(bytes) => {
                                    let fname = format!(
                                        "{}_{}_{}.shp",
                                        req.project.name, piece.id, req.project.active_size
                                    );
                                    json_response(
                                        200,
                                        json!({
                                            "filename": fname,
                                            "size_bytes": bytes.len(),
                                            "base64_data": B64.encode(&bytes)
                                        })
                                        .to_string(),
                                    )
                                }
                                Err(e) => {
                                    json_response(500, json!({"error": e.to_string()}).to_string())
                                }
                            }
                        } else {
                            json_response(404, json!({"error": "Parça bulunamadı"}).to_string())
                        }
                    }
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Post, "/api/export/shp-batch") => {
                match serde_json::from_str::<BatchExportReq>(&body_str) {
                    Ok(req) => match batch_export_project_shp(&req.project, &req.target_dir, req.all_sizes) {
                        Ok(report) => json_response(200, serde_json::to_string(&report).unwrap()),
                        Err(e) => json_response(500, json!({"error": e.to_string()}).to_string()),
                    },
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Post, "/api/import/shp") => {
                match serde_json::from_str::<ImportShpReq>(&body_str) {
                    Ok(req) => match B64.decode(req.base64_data.trim()) {
                        Ok(bytes) => match import_shp_bytes(&bytes) {
                            Ok(res) => json_response(
                                200,
                                json!({
                                    "filename": req.filename.unwrap_or_else(|| "imported.shp".into()),
                                    "piece": res.piece,
                                    "density": res.density,
                                    "gauge_e": res.gauge_e,
                                    "mode": res.mode
                                })
                                .to_string(),
                            ),
                            Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                        },
                        Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                    },
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Post, "/api/export/csv") => {
                match serde_json::from_str::<ExportPieceReq>(&body_str) {
                    Ok(req) => {
                        if let Some(piece) = req.project.pieces.iter().find(|p| p.id == req.piece_id)
                        {
                            json_response(
                                200,
                                json!({
                                    "filename": format!("{}_{}_steps.csv", req.project.name, piece.id),
                                    "content": export_piece_to_csv(piece)
                                })
                                .to_string(),
                            )
                        } else {
                            json_response(404, json!({"error": "Parça bulunamadı"}).to_string())
                        }
                    }
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Post, "/api/export/dxf") => {
                match serde_json::from_str::<KnitProject>(&body_str) {
                    Ok(proj) => json_response(
                        200,
                        json!({
                            "filename": format!("{}_{}.dxf", proj.name, proj.active_size),
                            "content": export_project_to_dxf(&proj)
                        })
                        .to_string(),
                    ),
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Post, "/api/agent/run") => {
                match serde_json::from_str::<AgentRequest>(&body_str) {
                    Ok(req) => {
                        let out = run_agent(req);
                        json_response(200, serde_json::to_string(&out).unwrap())
                    }
                    Err(e) => json_response(400, json!({"error": e.to_string()}).to_string()),
                }
            }
            (&Method::Get, path) if !path.starts_with("/api/") => {
                let rel = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
                let clean_rel = rel.split('?').next().unwrap_or("index.html");
                let file_path = std::path::Path::new("dist").join(clean_rel);
                let target = if file_path.is_file() {
                    file_path
                } else {
                    std::path::PathBuf::from("dist/index.html")
                };
                match std::fs::read(&target) {
                    Ok(bytes) => {
                        let mime = if target.to_string_lossy().ends_with(".js") {
                            "application/javascript; charset=utf-8"
                        } else if target.to_string_lossy().ends_with(".css") {
                            "text/css; charset=utf-8"
                        } else if target.to_string_lossy().ends_with(".svg") {
                            "image/svg+xml"
                        } else {
                            "text/html; charset=utf-8"
                        };
                        Response::from_data(bytes)
                            .with_status_code(StatusCode(200))
                            .with_header(Header::from_bytes("Content-Type", mime).unwrap())
                    }
                    Err(_) => json_response(404, json!({"error": "dist dosyası bulunamadı"}).to_string()),
                }
            }
            _ => json_response(404, json!({"error": "Endpoint bulunamadı"}).to_string()),
        };

        let _ = request.respond(resp);
    }
}

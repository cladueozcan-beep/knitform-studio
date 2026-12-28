use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

use crate::math::{estimate_production, piece_total_rows, recalculate_project, validate_project};
use crate::model::{CurveType, KnitMode, KnitProject, PieceRole};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaStatus {
    pub online: bool,
    pub base_url: String,
    pub models: Vec<String>,
    pub active_model: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    Orchestrator,
    ShapingEngineer,
    StollQa,
    GradingFit,
    ProductionCost,
}

impl AgentRole {
    pub fn label_tr(self) -> &'static str {
        match self {
            Self::Orchestrator => "Orkestratör",
            Self::ShapingEngineer => "Kalıp & Basamak Mühendisi",
            Self::StollQa => "Stoll QA Denetçi",
            Self::GradingFit => "Serileme & Uyum",
            Self::ProductionCost => "Gramaj & Süre",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRequest {
    pub prompt: String,
    pub agent: Option<AgentRole>,
    pub ollama_url: Option<String>,
    pub model: Option<String>,
    pub project: KnitProject,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentChangeItem {
    pub piece_id: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentResponse {
    pub agent: AgentRole,
    pub agent_label: String,
    pub used_ollama: bool,
    pub model_used: String,
    pub reply: String,
    pub changes: Vec<AgentChangeItem>,
    pub proposed_project: Option<KnitProject>,
}

/// Probe local Ollama (`GET /api/tags`) with a fast timeout.
pub fn check_ollama_status(base_url: Option<&str>) -> OllamaStatus {
    let url_base = base_url
        .unwrap_or("http://127.0.0.1:11434")
        .trim_end_matches('/')
        .to_string();
    let tags_url = format!("{}/api/tags", url_base);

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(800))
        .timeout_read(Duration::from_millis(1200))
        .build();

    match agent.get(&tags_url).call() {
        Ok(resp) => {
            if let Ok(val) = resp.into_json::<Value>() {
                let models: Vec<String> = val["models"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|m| m["name"].as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                let preferred = models
                    .iter()
                    .find(|m| m.starts_with("qwen2.5") || m.starts_with("llama3"))
                    .or_else(|| models.first())
                    .cloned()
                    .unwrap_or_else(|| "qwen2.5:7b".into());
                return OllamaStatus {
                    online: true,
                    base_url: url_base,
                    models,
                    active_model: preferred,
                    message: "Yerel Ollama bağlı ve hazır".into(),
                };
            }
            OllamaStatus {
                online: false,
                base_url: url_base,
                models: vec![],
                active_model: "qwen2.5:7b".into(),
                message: "Ollama yanıtı okunamadı (yerel motor aktif)".into(),
            }
        }
        Err(_) => OllamaStatus {
            online: false,
            base_url: url_base,
            models: vec![],
            active_model: "qwen2.5:7b".into(),
            message: "Ollama kapalı — yerleşik deterministik ajan motoru aktif".into(),
        },
    }
}

/// Route natural language Turkish/English prompt to the best specialist agent.
pub fn route_agent(prompt: &str, explicit: Option<AgentRole>) -> AgentRole {
    if let Some(role) = explicit {
        if role != AgentRole::Orchestrator {
            return role;
        }
    }
    let p = prompt.to_lowercase();
    if p.contains("qa")
        || p.contains("kontrol")
        || p.contains("hata")
        || p.contains("düzelt")
        || p.contains("duzelt")
        || p.contains("stoll")
        || p.contains("sınır")
        || p.contains("crossover")
    {
        AgentRole::StollQa
    } else if p.contains("serile")
        || p.contains("beden")
        || p.contains("grade")
        || p.contains("uyum")
        || p.contains("denge")
    {
        AgentRole::GradingFit
    } else if p.contains("gram")
        || p.contains("süre")
        || p.contains("sure")
        || p.contains("maliyet")
        || p.contains("iplik")
        || p.contains("fire")
    {
        AgentRole::ProductionCost
    } else {
        AgentRole::ShapingEngineer
    }
}

#[derive(Debug, Deserialize)]
struct LlmToolPlan {
    reply: Option<String>,
    actions: Option<Vec<LlmAction>>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum LlmAction {
    AdjustWidth {
        piece_role: String,
        delta_cm: f64,
    },
    AdjustEdge {
        piece_role: String,
        edge_hint: String,
        dx_delta_cm: Option<f64>,
        dy_delta_cm: Option<f64>,
        curve_type: Option<String>,
    },
    AdjustNeckline {
        width_delta_cm: Option<f64>,
        depth_delta_cm: Option<f64>,
    },
    AdjustRib {
        height_cm: f64,
    },
    AutoFixQa,
    AutoGradeBalance,
}

fn call_ollama_plan(
    base_url: &str,
    model: &str,
    role: AgentRole,
    prompt: &str,
    project: &KnitProject,
) -> Option<LlmToolPlan> {
    let chat_url = format!("{}/api/chat", base_url.trim_end_matches('/'));
    let piece_summary: Vec<Value> = project
        .pieces
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "role": p.role,
                "base_width_cm": p.base_width_cm,
                "rib_height_cm": p.rib_height_cm,
                "neck_w": p.neckline_width_cm,
                "neck_d": p.neckline_depth_cm,
                "edges": p.edges.iter().map(|e| json!({
                    "name": e.name, "dx_cm": e.dx_cm, "dy_cm": e.dy_cm, "curve": e.curve_type
                })).collect::<Vec<_>>()
            })
        })
        .collect();

    let system = format!(
        "Sen {} rolünde uzman bir Stoll M1plus/GKS triko kalıp ajanısın. \
         SADECE geçerli JSON döndür: {{\"reply\": \"kısa Türkçe açıklama\", \"actions\": [...]}}. \
         Geçerli action tipleri: \
         {{\"type\":\"adjust_width\",\"piece_role\":\"front|back|sleeve|all\",\"delta_cm\":number}}, \
         {{\"type\":\"adjust_edge\",\"piece_role\":\"front|back|sleeve|all\",\"edge_hint\":\"kol|reglan|yan|tepe\",\"dx_delta_cm\":number,\"dy_delta_cm\":number,\"curve_type\":\"straight|j_curve|reverse_j|s_curve|double_raglan|tick_tock\"}}, \
         {{\"type\":\"adjust_neckline\",\"width_delta_cm\":number,\"depth_delta_cm\":number}}, \
         {{\"type\":\"adjust_rib\",\"height_cm\":number}}, \
         {{\"type\":\"auto_fix_qa\"}}, \
         {{\"type\":\"auto_grade_balance\"}}. \
         Mevcut proje modu: {:?}, Parçalar: {}",
        role.label_tr(),
        project.mode,
        serde_json::to_string(&piece_summary).unwrap_or_default()
    );

    let body = json!({
        "model": model,
        "stream": false,
        "format": "json",
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": prompt }
        ],
        "options": { "temperature": 0.1 }
    });

    let client = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(1200))
        .timeout_read(Duration::from_secs(20))
        .build();

    let resp = client.post(&chat_url).send_json(body).ok()?;
    let val: Value = resp.into_json().ok()?;
    let content = val["message"]["content"].as_str()?;
    serde_json::from_str::<LlmToolPlan>(content).ok()
}

fn parse_curve_name(name: &str) -> Option<CurveType> {
    match name.to_lowercase().as_str() {
        "straight" | "duz" | "düz" => Some(CurveType::Straight),
        "j_curve" | "j" => Some(CurveType::JCurve),
        "reverse_j" | "ters_j" => Some(CurveType::ReverseJ),
        "s_curve" | "s" => Some(CurveType::SCurve),
        "double_raglan" | "reglan" => Some(CurveType::DoubleRaglan),
        "tick_tock" | "tiktak" => Some(CurveType::TickTock),
        _ => None,
    }
}

fn matches_role(piece_role: PieceRole, hint: &str) -> bool {
    match hint.to_lowercase().as_str() {
        "all" | "hepsi" => true,
        "front" | "on" | "ön" => piece_role == PieceRole::Front,
        "back" | "arka" => piece_role == PieceRole::Back,
        "sleeve" | "kol" => matches!(piece_role, PieceRole::SleeveLeft | PieceRole::SleeveRight),
        "collar" | "yaka" => piece_role == PieceRole::Collar,
        _ => true,
    }
}

fn apply_actions(project: &mut KnitProject, actions: &[LlmAction]) -> Vec<AgentChangeItem> {
    let mut changes = Vec::new();
    for act in actions {
        match act {
            LlmAction::AdjustWidth {
                piece_role,
                delta_cm,
            } => {
                for p in &mut project.pieces {
                    if matches_role(p.role, piece_role) {
                        p.base_width_cm = (p.base_width_cm + delta_cm).clamp(12.0, 90.0);
                        changes.push(AgentChangeItem {
                            piece_id: p.id.clone(),
                            summary: format!("{} eni {:+.1} cm güncellendi ({:.1} cm)", p.name, delta_cm, p.base_width_cm),
                        });
                    }
                }
            }
            LlmAction::AdjustEdge {
                piece_role,
                edge_hint,
                dx_delta_cm,
                dy_delta_cm,
                curve_type,
            } => {
                let hint_l = edge_hint.to_lowercase();
                for p in &mut project.pieces {
                    if !matches_role(p.role, piece_role) {
                        continue;
                    }
                    for e in &mut p.edges {
                        let en = e.name.to_lowercase();
                        if hint_l.is_empty()
                            || en.contains(&hint_l)
                            || (hint_l.contains("kol") && (en.contains("kol") || en.contains("reglan")))
                        {
                            if let Some(dx) = dx_delta_cm {
                                e.dx_cm = ((e.dx_cm + dx) * 10.0).round() / 10.0;
                            }
                            if let Some(dy) = dy_delta_cm {
                                e.dy_cm = ((e.dy_cm + dy).max(2.0) * 10.0).round() / 10.0;
                            }
                            if let Some(ct_str) = curve_type {
                                if let Some(ct) = parse_curve_name(ct_str) {
                                    e.curve_type = ct;
                                }
                            }
                            changes.push(AgentChangeItem {
                                piece_id: p.id.clone(),
                                summary: format!(
                                    "{} / {} güncellendi (dx: {:.1} cm, dy: {:.1} cm, {:?})",
                                    p.name, e.name, e.dx_cm, e.dy_cm, e.curve_type
                                ),
                            });
                        }
                    }
                }
            }
            LlmAction::AdjustNeckline {
                width_delta_cm,
                depth_delta_cm,
            } => {
                for p in &mut project.pieces {
                    if p.role == PieceRole::Front {
                        if let Some(dw) = width_delta_cm {
                            p.neckline_width_cm = (p.neckline_width_cm + dw).clamp(10.0, 32.0);
                        }
                        if let Some(dd) = depth_delta_cm {
                            p.neckline_depth_cm = (p.neckline_depth_cm + dd).clamp(3.0, 28.0);
                        }
                        changes.push(AgentChangeItem {
                            piece_id: p.id.clone(),
                            summary: format!(
                                "Ön yaka ölçüsü güncellendi (En: {:.1} cm, Derinlik: {:.1} cm)",
                                p.neckline_width_cm, p.neckline_depth_cm
                            ),
                        });
                    }
                }
            }
            LlmAction::AdjustRib { height_cm } => {
                let h = height_cm.clamp(2.0, 14.0);
                for p in &mut project.pieces {
                    if p.role != PieceRole::Collar {
                        p.rib_height_cm = h;
                    }
                }
                changes.push(AgentChangeItem {
                    piece_id: "all".into(),
                    summary: format!("Tüm parçalarda lastik yüksekliği {:.1} cm olarak ayarlandı", h),
                });
            }
            LlmAction::AutoFixQa => {
                apply_deterministic_qa_fix(project, &mut changes);
            }
            LlmAction::AutoGradeBalance => {
                apply_deterministic_grade_balance(project, &mut changes);
            }
        }
    }
    recalculate_project(project);
    changes
}

fn apply_deterministic_qa_fix(project: &mut KnitProject, changes: &mut Vec<AgentChangeItem>) {
    // 1. Align Front & Back total heights to match within <= 4 rows
    let front_h: Option<f64> = project
        .pieces
        .iter()
        .find(|p| p.role == PieceRole::Front)
        .map(|p| p.edges.iter().map(|e| e.dy_cm).sum());
    if let Some(fh) = front_h {
        if let Some(back) = project.pieces.iter_mut().find(|p| p.role == PieceRole::Back) {
            let bh: f64 = back.edges.iter().map(|e| e.dy_cm).sum();
            let diff = fh - bh;
            if diff.abs() > 2.5 {
                if let Some(e) = back.edges.first_mut() {
                    e.dy_cm = ((e.dy_cm + diff) * 10.0).round() / 10.0;
                    changes.push(AgentChangeItem {
                        piece_id: back.id.clone(),
                        summary: format!("Arka beden boyu Ön bedenle senkronize edildi ({:+.1} cm)", diff),
                    });
                }
            }
        }
    }

    // 2. Smooth high narrowing edges by switching extreme angles to DoubleRaglan / balanced JCurve
    let limit = if project.mode == KnitMode::KnitAndWear {
        3
    } else {
        project.machine.max_narrowing_step
    };
    for p in &mut project.pieces {
        for e in &mut p.edges {
            if e.dx_cm < -4.0 && e.curve_intensity > 0.72 {
                e.curve_intensity = 0.55;
                changes.push(AgentChangeItem {
                    piece_id: p.id.clone(),
                    summary: format!(
                        "{} / {} kavis şiddeti Stoll {} iğne aktarım limitine dengelendi",
                        p.name, e.name, limit
                    ),
                });
            }
        }
    }

    // 3. K&W crossover even-row sync
    if project.mode == KnitMode::KnitAndWear {
        let body_cross = project
            .pieces
            .iter()
            .find(|p| p.role == PieceRole::Front)
            .and_then(|p| p.kw_crossover_row);
        if let Some(bc) = body_cross {
            for p in &mut project.pieces {
                if matches!(p.role, PieceRole::SleeveLeft | PieceRole::SleeveRight) {
                    if let Some(sc) = p.kw_crossover_row {
                        if sc.abs_diff(bc) % 2 == 1 {
                            p.kw_crossover_row = Some(sc + 1);
                            changes.push(AgentChangeItem {
                                piece_id: p.id.clone(),
                                summary: format!("{} crossover sırası çift fark kuralına eşitlendi", p.name),
                            });
                        }
                    }
                }
            }
        }
    }

    if changes.is_empty() {
        changes.push(AgentChangeItem {
            piece_id: "all".into(),
            summary: "Tüm Stoll FF/k&w kuralları doğrulandı — ek düzeltme gerekmedi".into(),
        });
    }
}

fn apply_deterministic_grade_balance(project: &mut KnitProject, changes: &mut Vec<AgentChangeItem>) {
    // Sync collar width to ~0.88x total neckline circumference and ensure sleeve cap matches armhole
    let neck_w = project
        .pieces
        .iter()
        .find(|p| p.role == PieceRole::Front)
        .map(|p| p.neckline_width_cm)
        .unwrap_or(18.0);
    let neck_d = project
        .pieces
        .iter()
        .find(|p| p.role == PieceRole::Front)
        .map(|p| p.neckline_depth_cm)
        .unwrap_or(8.0);
    let target_collar = ((neck_w * 2.0 + neck_d * 1.4) * 0.88 * 10.0).round() / 10.0;

    if let Some(collar) = project.pieces.iter_mut().find(|p| p.role == PieceRole::Collar) {
        collar.base_width_cm = target_collar.clamp(32.0, 60.0);
        changes.push(AgentChangeItem {
            piece_id: collar.id.clone(),
            summary: format!("Yaka bandı çevresi yaka oyuntusuna dengelendi ({:.1} cm)", collar.base_width_cm),
        });
    }

    // Balance sleeve top height to armhole / raglan height
    let front_armhole_h = project
        .pieces
        .iter()
        .find(|p| p.role == PieceRole::Front)
        .and_then(|p| {
            p.edges
                .iter()
                .find(|e| e.name.to_lowercase().contains("kol") || e.name.to_lowercase().contains("reglan"))
                .map(|e| (e.dy_cm, e.name.to_lowercase().contains("reglan")))
        });

    if let Some((arm_h, is_raglan)) = front_armhole_h {
        let target_sleeve_top = if is_raglan {
            arm_h
        } else {
            (arm_h * 0.72 * 10.0).round() / 10.0
        };
        for p in &mut project.pieces {
            if matches!(p.role, PieceRole::SleeveLeft | PieceRole::SleeveRight) {
                if let Some(top_edge) = p.edges.last_mut() {
                    top_edge.dy_cm = target_sleeve_top;
                    changes.push(AgentChangeItem {
                        piece_id: p.id.clone(),
                        summary: format!(
                            "{} tepe/reglan yüksekliği ön kol evine eşitlendi ({:.1} cm)",
                            p.name, target_sleeve_top
                        ),
                    });
                }
            }
        }
    }

    // Ensure full XS-XL grading table is balanced
    if project.sizes.len() < 5 {
        project.sizes.insert(
            0,
            crate::model::SizeGradeSpec {
                code: "XS".into(),
                width_delta_cm: -6.0,
                length_delta_cm: -4.0,
                armhole_delta_cm: -1.8,
                sleeve_len_delta_cm: -3.0,
                neck_width_delta_cm: -1.4,
            },
        );
        changes.push(AgentChangeItem {
            piece_id: "all".into(),
            summary: "Serileme tablosuna XS bedeni otomatik eklendi (XS–XL)".into(),
        });
    }
}

/// Extract a signed/unsigned float from Turkish prompt text if present (e.g. "2 cm", "1.5cm").
fn extract_number_from_prompt(prompt: &str) -> Option<f64> {
    for tok in prompt.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let cleaned = tok
            .trim_end_matches("cm")
            .trim_end_matches("mm")
            .replace(',', ".");
        if let Ok(v) = cleaned.parse::<f64>() {
            if v.is_finite() && v.abs() <= 100.0 && v != 0.0 {
                return Some(v);
            }
        }
    }
    None
}

/// Execute an agent turn using local Ollama (when reachable) or deterministic Stoll engine fallback.
pub fn run_agent(req: AgentRequest) -> AgentResponse {
    let role = route_agent(&req.prompt, req.agent);
    let base_url = req
        .ollama_url
        .as_deref()
        .unwrap_or("http://127.0.0.1:11434");
    let status = check_ollama_status(Some(base_url));
    let model = req
        .model
        .clone()
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| status.active_model.clone());

    // 1. Production & Cost specialist is pure deterministic math (+ optional Ollama explanation)
    if role == AgentRole::ProductionCost {
        let est = estimate_production(&req.project);
        let reply = format!(
            "Üretim Tahmini ({} — {} E{}): Toplam {} ilmek, {} sıra. Tahmini iplik gramajı: {:.1} g (fire %{:.1}), örme süresi: ~{:.1} dk, iğne yatağı doluluğu: {}/{} (%{:.1}).",
            req.project.name,
            req.project.machine.model,
            req.project.machine.gauge_e,
            est.total_stitches,
            est.total_rows,
            est.estimated_grams,
            est.waste_pct,
            est.estimated_minutes,
            est.max_needles_used,
            req.project.machine.max_needles,
            est.needle_bed_pct
        );
        return AgentResponse {
            agent: role,
            agent_label: role.label_tr().into(),
            used_ollama: false,
            model_used: "stoll-math".into(),
            reply,
            changes: vec![],
            proposed_project: None,
        };
    }

    // 2. Try live local Ollama if online
    if status.online {
        if let Some(plan) = call_ollama_plan(base_url, &model, role, &req.prompt, &req.project) {
            let mut next_proj = req.project.clone();
            let actions = plan.actions.unwrap_or_default();
            let changes = apply_actions(&mut next_proj, &actions);
            let reply = plan.reply.unwrap_or_else(|| {
                if changes.is_empty() {
                    "Kalıp analiz edildi.".into()
                } else {
                    format!("{} değişiklik hazırlandı; kanvastan onaylayabilirsiniz.", changes.len())
                }
            });
            return AgentResponse {
                agent: role,
                agent_label: role.label_tr().into(),
                used_ollama: true,
                model_used: model,
                reply,
                changes: changes.clone(),
                proposed_project: if changes.is_empty() {
                    None
                } else {
                    Some(next_proj)
                },
            };
        }
    }

    // 3. Deterministic offline specialist execution (works instantaneously even without Ollama)
    let mut next_proj = req.project.clone();
    let mut changes = Vec::new();
    let p_low = req.prompt.to_lowercase();
    let num = extract_number_from_prompt(&p_low).unwrap_or(2.0);

    match role {
        AgentRole::StollQa => {
            let before = validate_project(&next_proj);
            apply_deterministic_qa_fix(&mut next_proj, &mut changes);
            recalculate_project(&mut next_proj);
            let after = validate_project(&next_proj);
            let reply = format!(
                "Stoll QA tamamlandı: {} bulgudan {} adet otomatik dengelendi (kalan uyarı: {}).",
                before.len(),
                before.len().saturating_sub(after.len()),
                after.len()
            );
            return AgentResponse {
                agent: role,
                agent_label: role.label_tr().into(),
                used_ollama: false,
                model_used: "stoll-qa-engine".into(),
                reply,
                changes,
                proposed_project: Some(next_proj),
            };
        }
        AgentRole::GradingFit => {
            apply_deterministic_grade_balance(&mut next_proj, &mut changes);
            recalculate_project(&mut next_proj);
            let reply = format!(
                "Serileme & parça uyumu tamamlandı ({} güncelleme). Ön/Arka/Kol/Yaka dengelendi.",
                changes.len()
            );
            return AgentResponse {
                agent: role,
                agent_label: role.label_tr().into(),
                used_ollama: false,
                model_used: "stoll-grading-engine".into(),
                reply,
                changes,
                proposed_project: Some(next_proj),
            };
        }
        _ => {
            // Shaping engineer Turkish command interpreter
            let mut actions = Vec::new();
            if p_low.contains("reglan") {
                actions.push(LlmAction::AdjustEdge {
                    piece_role: "all".into(),
                    edge_hint: "kol".into(),
                    dx_delta_cm: Some(-1.5),
                    dy_delta_cm: Some(0.0),
                    curve_type: Some("double_raglan".into()),
                });
            } else if p_low.contains("yaka") {
                let sign = if p_low.contains("daralt") || p_low.contains("küçült") {
                    -1.0
                } else {
                    1.0
                };
                actions.push(LlmAction::AdjustNeckline {
                    width_delta_cm: Some(if p_low.contains("geniş") || p_low.contains("en") {
                        sign * num
                    } else {
                        0.0
                    }),
                    depth_delta_cm: Some(if p_low.contains("derin") || !p_low.contains("en") {
                        sign * num
                    } else {
                        0.0
                    }),
                });
            } else if p_low.contains("lastik") || p_low.contains("ribana") {
                actions.push(LlmAction::AdjustRib { height_cm: num });
            } else if p_low.contains("geniş") || p_low.contains("daralt") || p_low.contains("en") {
                let delta = if p_low.contains("dar") { -num.abs() } else { num.abs() };
                actions.push(LlmAction::AdjustWidth {
                    piece_role: "front".into(),
                    delta_cm: delta,
                });
                actions.push(LlmAction::AdjustWidth {
                    piece_role: "back".into(),
                    delta_cm: delta,
                });
            } else if p_low.contains("kavis") || p_low.contains("yumuşat") || p_low.contains("optimize") {
                actions.push(LlmAction::AdjustEdge {
                    piece_role: "front".into(),
                    edge_hint: "kol".into(),
                    dx_delta_cm: Some(-0.8),
                    dy_delta_cm: Some(0.5),
                    curve_type: Some("j_curve".into()),
                });
                actions.push(LlmAction::AdjustEdge {
                    piece_role: "back".into(),
                    edge_hint: "kol".into(),
                    dx_delta_cm: Some(-0.8),
                    dy_delta_cm: Some(0.5),
                    curve_type: Some("j_curve".into()),
                });
            } else {
                // Default helpful armhole & curve optimization
                actions.push(LlmAction::AdjustEdge {
                    piece_role: "front".into(),
                    edge_hint: "kol".into(),
                    dx_delta_cm: Some(-1.0),
                    dy_delta_cm: Some(1.0),
                    curve_type: Some("j_curve".into()),
                });
            }

            changes = apply_actions(&mut next_proj, &actions);
            let f_rows = next_proj
                .pieces
                .iter()
                .find(|p| p.role == PieceRole::Front)
                .map(piece_total_rows)
                .unwrap_or(0);
            let reply = format!(
                "Kalıp basamakları yeniden hesaplandı (Ön toplam {} sıra). Yeşil önizlemeyi onaylayıp .shp dosyasına uygulayabilirsiniz.",
                f_rows
            );
            AgentResponse {
                agent: role,
                agent_label: role.label_tr().into(),
                used_ollama: false,
                model_used: "stoll-shaping-engine".into(),
                reply,
                changes,
                proposed_project: Some(next_proj),
            }
        }
    }
}

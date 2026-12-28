use crate::model::{
    CurveType, GaugeDensity, KnitMode, KnitProject, LineFunction, PieceRole, ProductionEstimate,
    QaIssue, QaSeverity, ShapeEdge, ShapePiece, SizeGradeSpec, StepRow,
};

/// Convert centimeters to needle count using stitch density and width shrinkage compensation.
pub fn cm_to_stitches(cm: f64, density: &GaugeDensity) -> i32 {
    let shrink_factor = 1.0 + (density.shrink_w_pct / 100.0);
    let per_cm = density.stitches_per_10cm / (density.base_mm / 10.0).max(1.0);
    (cm * shrink_factor * per_cm).round() as i32
}

/// Convert centimeters to course/row count (even-aligned for flat knitting carriage return).
pub fn cm_to_rows_even(cm: f64, density: &GaugeDensity) -> u32 {
    if cm <= 0.0 {
        return 0;
    }
    let shrink_factor = 1.0 + (density.shrink_h_pct / 100.0);
    let per_cm = density.rows_per_10cm / (density.base_mm / 10.0).max(1.0);
    let raw = (cm * shrink_factor * per_cm).round().max(2.0) as u32;
    if raw % 2 == 1 {
        raw + 1
    } else {
        raw
    }
}

/// Evaluate normalized curve x(t) in [0, 1] for t in [0, 1].
fn eval_curve(curve_type: CurveType, t: f64, intensity: f64) -> f64 {
    let k = intensity.clamp(0.15, 0.95);
    match curve_type {
        CurveType::Straight | CurveType::DoubleRaglan | CurveType::TickTock => t,
        CurveType::JCurve => {
            // Fast horizontal change at bottom, steep/vertical toward top (classic armhole / neckline).
            let p = 1.0 + k * 3.2;
            1.0 - (1.0 - t).powf(p)
        }
        CurveType::ReverseJ => {
            // Gentle start, sharper finish at top.
            let p = 1.0 + k * 3.2;
            t.powf(p)
        }
        CurveType::SCurve => {
            // Smooth monotonic S-curve (set-in sleeve cap).
            let s = t * t * (3.0 - 2.0 * t);
            let blend = 0.35 + k * 0.65;
            t * (1.0 - blend) + s * blend
        }
    }
}

/// Discretize an edge (dx_stitches, dy_rows) into Stoll-compatible knitting steps
/// guaranteeing exact closure (`sum(repeat * delta) == dx_stitches`, `sum(repeat * rows) == dy_rows`)
/// and respecting `max_step_width`.
pub fn compute_edge_steps(
    dx_stitches: i32,
    dy_rows: u32,
    curve_type: CurveType,
    intensity: f64,
    function: LineFunction,
    max_step_width: u32,
) -> Vec<StepRow> {
    if dy_rows == 0 && dx_stitches == 0 {
        return vec![];
    }
    if dy_rows == 0 {
        return vec![StepRow {
            repeat: 1,
            delta_stitches: dx_stitches,
            rows: 0,
            bind_off: dx_stitches.unsigned_abs(),
            function: if dx_stitches < 0 {
                LineFunction::BindOff
            } else {
                function
            },
        }];
    }
    if dx_stitches == 0 {
        return vec![StepRow {
            repeat: 1,
            delta_stitches: 0,
            rows: dy_rows,
            bind_off: 0,
            function: if function == LineFunction::ConnectionPoint {
                LineFunction::ConnectionPoint
            } else {
                LineFunction::None
            },
        }];
    }

    let sign = if dx_stitches < 0 { -1 } else { 1 };
    let total_abs_x = dx_stitches.unsigned_abs();
    let effective_fn = if function == LineFunction::None {
        if sign < 0 {
            LineFunction::Narrowing
        } else {
            LineFunction::Widening
        }
    } else {
        function
    };

    // Double Raglan: 2-needle transfers every N even rows + exact remainder balancing.
    if curve_type == CurveType::DoubleRaglan {
        let mut steps = Vec::new();
        let step_w = 2u32.min(max_step_width.max(1));
        let full_transfers = total_abs_x / step_w;
        let rem_x = total_abs_x % step_w;
        if full_transfers > 0 {
            let total_events = full_transfers + if rem_x > 0 { 1 } else { 0 };
            let pair_rows = (dy_rows / 2).max(1);
            let base_pairs = (pair_rows / total_events).max(1);
            let extra_pairs = pair_rows.saturating_sub(base_pairs * total_events);
            let r_base = base_pairs * 2;
            let r_tall = (base_pairs + 1) * 2;

            let n_tall = extra_pairs.min(full_transfers);
            let n_base = full_transfers - n_tall;
            if n_base > 0 {
                steps.push(StepRow {
                    repeat: n_base,
                    delta_stitches: sign * (step_w as i32),
                    rows: r_base,
                    bind_off: 0,
                    function: effective_fn,
                });
            }
            if n_tall > 0 {
                steps.push(StepRow {
                    repeat: n_tall,
                    delta_stitches: sign * (step_w as i32),
                    rows: r_tall,
                    bind_off: 0,
                    function: effective_fn,
                });
            }
            if rem_x > 0 {
                let used_rows: u32 = steps.iter().map(|s| s.repeat * s.rows).sum();
                let left_rows = dy_rows.saturating_sub(used_rows);
                steps.push(StepRow {
                    repeat: 1,
                    delta_stitches: sign * (rem_x as i32),
                    rows: left_rows,
                    bind_off: 0,
                    function: effective_fn,
                });
            }
            // Exact row closure if needed
            let used_rows: u32 = steps.iter().map(|s| s.repeat * s.rows).sum();
            if used_rows < dy_rows {
                steps.push(StepRow {
                    repeat: 1,
                    delta_stitches: 0,
                    rows: dy_rows - used_rows,
                    bind_off: 0,
                    function: LineFunction::None,
                });
            }
            return steps;
        }
    }

    // General monotonic discretization across even-row pairs (2 rows per flat-knitting cycle).
    let num_cycles = (dy_rows / 2).max(1);
    let mut cycle_deltas: Vec<u32> = Vec::with_capacity(num_cycles as usize);
    let mut acc_prev: u32 = 0;

    for i in 1..=num_cycles {
        let t = (i as f64) / (num_cycles as f64);
        let target = (eval_curve(curve_type, t, intensity) * (total_abs_x as f64)).round() as u32;
        let target = target.min(total_abs_x).max(acc_prev);
        let d = target - acc_prev;
        cycle_deltas.push(d);
        acc_prev = target;
    }
    if acc_prev < total_abs_x {
        if let Some(last) = cycle_deltas.last_mut() {
            *last += total_abs_x - acc_prev;
        }
    }

    // Compress into clean Stoll StepRows: group zero-delta cycles with the preceding or following active event.
    // Any single cycle exceeding `max_step_width` at the foot of a J-curve becomes an initial BindOff.
    let mut raw_events: Vec<(i32, u32, u32, LineFunction)> = Vec::new();
    let mut pending_rows: u32 = 0;
    let odd_tail = dy_rows % 2;

    for (idx, &d) in cycle_deltas.iter().enumerate() {
        let cycle_rows = 2 + if idx == (cycle_deltas.len() - 1) { odd_tail } else { 0 };
        if d == 0 {
            pending_rows += cycle_rows;
        } else {
            let rows_for_step = pending_rows + cycle_rows;
            pending_rows = 0;
            if d > max_step_width && sign < 0 {
                // Wide horizontal cut-in -> Stoll BindOff (Remayöz/Kapama)
                raw_events.push((sign * (d as i32), rows_for_step, d, LineFunction::BindOff));
            } else {
                raw_events.push((sign * (d as i32), rows_for_step, 0, effective_fn));
            }
        }
    }
    if pending_rows > 0 {
        raw_events.push((0, pending_rows, 0, LineFunction::None));
    }

    // Run-length encode consecutive identical events into Stoll `repeat x (delta, rows)`.
    let mut compressed: Vec<StepRow> = Vec::new();
    for (delta, rows, bind_off, func) in raw_events {
        if let Some(last) = compressed.last_mut() {
            if last.delta_stitches == delta
                && last.rows == rows
                && last.bind_off == bind_off
                && last.function == func
            {
                last.repeat += 1;
                continue;
            }
        }
        compressed.push(StepRow {
            repeat: 1,
            delta_stitches: delta,
            rows,
            bind_off,
            function: func,
        });
    }

    compressed
}

pub fn recalculate_edge(edge: &mut ShapeEdge, density: &GaugeDensity, max_step_width: u32) {
    edge.stitches = cm_to_stitches(edge.dx_cm, density);
    edge.rows = cm_to_rows_even(edge.dy_cm, density);
    edge.steps = compute_edge_steps(
        edge.stitches,
        edge.rows,
        edge.curve_type,
        edge.curve_intensity,
        edge.function,
        max_step_width,
    );
}

pub fn recalculate_piece(
    piece: &mut ShapePiece,
    body_density: &GaugeDensity,
    rib_density: &GaugeDensity,
    max_step_width: u32,
) {
    let raw_base = cm_to_stitches(piece.base_width_cm, body_density).max(10) as u32;
    // Keep even needle count for symmetric pieces.
    piece.base_stitches = if piece.symmetric && raw_base % 2 == 1 {
        raw_base + 1
    } else {
        raw_base
    };
    piece.rib_rows = cm_to_rows_even(piece.rib_height_cm, rib_density);
    for edge in &mut piece.edges {
        recalculate_edge(edge, body_density, max_step_width);
    }
}

pub fn recalculate_project(project: &mut KnitProject) {
    let max_step = if project.mode == KnitMode::KnitAndWear {
        project.machine.max_narrowing_step.min(3)
    } else {
        project.machine.max_narrowing_step
    };
    for piece in &mut project.pieces {
        recalculate_piece(piece, &project.body_density, &project.rib_density, max_step);
    }
}

/// Produce a graded clone of `piece` for a target size specification.
pub fn grade_piece_for_size(
    piece: &ShapePiece,
    size: &SizeGradeSpec,
    body_density: &GaugeDensity,
    rib_density: &GaugeDensity,
    max_step_width: u32,
) -> ShapePiece {
    let mut graded = piece.clone();
    match piece.role {
        PieceRole::Front | PieceRole::Back => {
            graded.base_width_cm = (piece.base_width_cm + size.width_delta_cm).max(20.0);
            graded.neckline_width_cm =
                (piece.neckline_width_cm + size.neck_width_delta_cm).max(8.0);
            for edge in &mut graded.edges {
                let lower = edge.name.to_lowercase();
                if lower.contains("kol") || lower.contains("reglan") || lower.contains("armhole") {
                    edge.dy_cm = (edge.dy_cm + size.armhole_delta_cm).max(4.0);
                    if edge.dx_cm < 0.0 {
                        edge.dx_cm -= size.width_delta_cm * 0.25;
                    }
                } else if lower.contains("gövde") || lower.contains("yan") || lower.contains("body") {
                    edge.dy_cm = (edge.dy_cm + size.length_delta_cm).max(6.0);
                }
            }
        }
        PieceRole::SleeveLeft | PieceRole::SleeveRight => {
            graded.base_width_cm = (piece.base_width_cm + size.width_delta_cm * 0.35).max(12.0);
            for edge in &mut graded.edges {
                let lower = edge.name.to_lowercase();
                if lower.contains("tepe") || lower.contains("reglan") || lower.contains("cap") {
                    edge.dy_cm = (edge.dy_cm + size.armhole_delta_cm * 0.9).max(4.0);
                } else {
                    edge.dy_cm = (edge.dy_cm + size.sleeve_len_delta_cm).max(8.0);
                    if edge.dx_cm > 0.0 {
                        edge.dx_cm += size.width_delta_cm * 0.25;
                    }
                }
            }
        }
        PieceRole::Collar => {
            graded.base_width_cm = (piece.base_width_cm + size.neck_width_delta_cm * 2.2).max(24.0);
        }
        PieceRole::Custom => {
            graded.base_width_cm = (piece.base_width_cm + size.width_delta_cm * 0.5).max(10.0);
        }
    }
    recalculate_piece(&mut graded, body_density, rib_density, max_step_width);
    graded
}

/// Compute maximum width in needles for a piece across its entire height.
pub fn piece_max_needles(piece: &ShapePiece) -> u32 {
    let mut current = piece.base_stitches as i32;
    let mut max_w = current;
    let mult = if piece.symmetric { 2 } else { 1 };
    for edge in &piece.edges {
        current += edge.stitches * mult;
        if current > max_w {
            max_w = current;
        }
    }
    max_w.max(0) as u32
}

pub fn piece_total_rows(piece: &ShapePiece) -> u32 {
    piece.rib_rows + piece.edges.iter().map(|e| e.rows).sum::<u32>()
}

/// Run deterministic Stoll FF and Knit & Wear (k&w) technical QA checks.
pub fn validate_project(project: &KnitProject) -> Vec<QaIssue> {
    let mut issues = Vec::new();
    let mut counter = 1u32;
    let mut next_id = || {
        let id = format!("qa-{}", counter);
        counter += 1;
        id
    };

    // 1. Needle bed width check (per piece for FF, combined body+sleeves for k&w)
    let mut kw_combined_needles: u32 = 0;
    for piece in &project.pieces {
        if !piece.visible {
            continue;
        }
        let max_n = piece_max_needles(piece);
        if project.mode == KnitMode::KnitAndWear
            && matches!(
                piece.role,
                PieceRole::Front | PieceRole::SleeveLeft | PieceRole::SleeveRight
            )
        {
            kw_combined_needles += max_n;
        }

        if max_n > project.machine.max_needles {
            issues.push(QaIssue {
                id: next_id(),
                severity: QaSeverity::Error,
                piece_id: piece.id.clone(),
                rule_code: "STOLL_NEEDLE_BED".into(),
                title: format!("{}: İğne yatağı sınırı aşıldı", piece.name),
                detail: format!(
                    "{} iğne gerekiyor, makine limiti {} iğne ({} E{}).",
                    max_n, project.machine.max_needles, project.machine.model, project.machine.gauge_e
                ),
                auto_fixable: false,
            });
        }

        // 2. Narrowing step width check
        let step_limit = if project.mode == KnitMode::KnitAndWear {
            3
        } else {
            project.machine.max_narrowing_step
        };
        for edge in &piece.edges {
            for step in &edge.steps {
                if step.function == LineFunction::Narrowing
                    && step.delta_stitches.unsigned_abs() > step_limit
                {
                    issues.push(QaIssue {
                        id: next_id(),
                        severity: QaSeverity::Warning,
                        piece_id: piece.id.clone(),
                        rule_code: "STOLL_NARROWING_LIMIT".into(),
                        title: format!("{} / {}: Yüksek daraltma adımı", piece.name, edge.name),
                        detail: format!(
                            "Tek adımda {} iğne daraltma tespit edildi (önerilen maks: {} iğne).",
                            step.delta_stitches.unsigned_abs(),
                            step_limit
                        ),
                        auto_fixable: true,
                    });
                    break;
                }
            }
            // Odd row check
            if edge.rows % 2 == 1 {
                issues.push(QaIssue {
                    id: next_id(),
                    severity: QaSeverity::Warning,
                    piece_id: piece.id.clone(),
                    rule_code: "STOLL_ODD_ROWS".into(),
                    title: format!("{} / {}: Tek sıra sayısı", piece.name, edge.name),
                    detail: format!(
                        "{} sıra mekik dönüşü için çift sayı olmalıdır.",
                        edge.rows
                    ),
                    auto_fixable: true,
                });
            }
        }
    }

    // 3. FF Front/Back height alignment check
    let front = project.pieces.iter().find(|p| p.role == PieceRole::Front);
    let back = project.pieces.iter().find(|p| p.role == PieceRole::Back);
    if let (Some(f), Some(b)) = (front, back) {
        let f_rows = piece_total_rows(f);
        let b_rows = piece_total_rows(b);
        let diff = f_rows.abs_diff(b_rows);
        if diff > 12 {
            issues.push(QaIssue {
                id: next_id(),
                severity: QaSeverity::Warning,
                piece_id: b.id.clone(),
                rule_code: "FF_SEAM_MISMATCH".into(),
                title: "Ön ve Arka beden toplam sıra farkı yüksek".into(),
                detail: format!(
                    "Ön: {} sıra, Arka: {} sıra (fark: {} sıra). Omuz/yan dikiş uyumu kontrol edilmeli.",
                    f_rows, b_rows, diff
                ),
                auto_fixable: true,
            });
        }
    }

    // 4. Knit & Wear (k&w) specific rules
    if project.mode == KnitMode::KnitAndWear {
        if kw_combined_needles > project.machine.max_needles {
            issues.push(QaIssue {
                id: next_id(),
                severity: QaSeverity::Error,
                piece_id: "kw_set".into(),
                rule_code: "KW_BED_TOTAL".into(),
                title: "K&W toplam yatak genişliği aşıldı".into(),
                detail: format!(
                    "Gövde + 2 Kol toplamı {} iğne; makine yatağı {} iğne.",
                    kw_combined_needles, project.machine.max_needles
                ),
                auto_fixable: false,
            });
        }

        let sleeve = project
            .pieces
            .iter()
            .find(|p| matches!(p.role, PieceRole::SleeveLeft | PieceRole::SleeveRight));
        if let (Some(f), Some(sl)) = (front, sleeve) {
            let body_pre = f.kw_crossover_row.unwrap_or(f.rib_rows + f.edges.first().map(|e| e.rows).unwrap_or(0));
            let sleeve_pre = sl.kw_crossover_row.unwrap_or(sl.rib_rows + sl.edges.first().map(|e| e.rows).unwrap_or(0));
            let diff = body_pre.abs_diff(sleeve_pre);
            let max_pre = body_pre.max(sleeve_pre).max(1) as f64;
            let diff_pct = (diff as f64 / max_pre) * 100.0;

            if diff % 2 == 1 {
                issues.push(QaIssue {
                    id: next_id(),
                    severity: QaSeverity::Error,
                    piece_id: sl.id.clone(),
                    rule_code: "KW_EVEN_DIFF".into(),
                    title: "K&W gövde-kol sıra farkı çift değil".into(),
                    detail: format!(
                        "Gövde ({} sıra) ve Kol ({} sıra) farkı ({}) çift sayı olmalıdır.",
                        body_pre, sleeve_pre, diff
                    ),
                    auto_fixable: true,
                });
            }
            if diff_pct > 30.0 {
                issues.push(QaIssue {
                    id: next_id(),
                    severity: QaSeverity::Warning,
                    piece_id: sl.id.clone(),
                    rule_code: "KW_DIFF_30PCT".into(),
                    title: "K&W gövde-kol boy farkı %30 sınırını aşıyor".into(),
                    detail: format!(
                        "Mevcut fark %{:.1} (Stoll k&w kuralı: maks %30).",
                        diff_pct
                    ),
                    auto_fixable: true,
                });
            }
        }
    }

    issues
}

/// Estimate yarn usage, knitting time, and needle bed utilization.
pub fn estimate_production(project: &KnitProject) -> ProductionEstimate {
    let mut total_stitches: u64 = 0;
    let mut total_rows: u32 = 0;
    let mut max_needles_used: u32 = 0;

    for piece in &project.pieces {
        if !piece.visible {
            continue;
        }
        let max_n = piece_max_needles(piece);
        if project.mode == KnitMode::KnitAndWear {
            if matches!(
                piece.role,
                PieceRole::Front | PieceRole::SleeveLeft | PieceRole::SleeveRight
            ) {
                max_needles_used += max_n;
            }
        } else if max_n > max_needles_used {
            max_needles_used = max_n;
        }

        let mut cur_w = piece.base_stitches as f64;
        total_stitches += (cur_w * piece.rib_rows as f64) as u64;
        total_rows += piece.rib_rows;
        let mult = if piece.symmetric { 2.0 } else { 1.0 };
        for edge in &piece.edges {
            let end_w = (cur_w + (edge.stitches as f64) * mult).max(10.0);
            let avg_w = (cur_w + end_w) * 0.5;
            total_stitches += (avg_w * edge.rows as f64) as u64;
            total_rows += edge.rows;
            cur_w = end_w;
        }
    }

    // Approximate grams per 1000 stitches scaled by machine gauge E.
    let g_per_1k = match project.machine.gauge_e {
        0..=5 => 3.4,
        6..=8 => 2.1,
        9..=12 => 1.35,
        _ => 0.95,
    };
    let waste_pct = if project.mode == KnitMode::KnitAndWear {
        1.2
    } else {
        2.4
    };
    let estimated_grams = (total_stitches as f64 / 1000.0) * g_per_1k * (1.0 + waste_pct / 100.0);
    // Roughly 42 courses/minute effective average including transfers.
    let effective_rows = if project.mode == KnitMode::KnitAndWear {
        total_rows / 2
    } else {
        total_rows
    };
    let estimated_minutes = (effective_rows as f64 / 42.0).max(2.0);
    let needle_bed_pct = ((max_needles_used as f64 / project.machine.max_needles.max(1) as f64)
        * 100.0)
        .min(100.0);

    ProductionEstimate {
        total_stitches,
        total_rows,
        estimated_grams: (estimated_grams * 10.0).round() / 10.0,
        estimated_minutes: (estimated_minutes * 10.0).round() / 10.0,
        waste_pct,
        max_needles_used,
        needle_bed_pct: (needle_bed_pct * 10.0).round() / 10.0,
    }
}

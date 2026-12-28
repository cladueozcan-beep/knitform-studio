use std::io::{Cursor, Read, Write};
use thiserror::Error;
use uuid::Uuid;

use crate::math::{piece_max_needles, piece_total_rows, recalculate_piece};
use crate::model::{
    CurveType, GaugeDensity, KnitMode, KnitProject, LineFunction, PieceRole, RaglanAssignment,
    RibType, ShapeCutType, ShapeEdge, ShapePiece,
};
use crate::raglan_catalog::find_raglan_module;

const CRLF: &str = "\r\n";

#[derive(Debug, Error)]
pub enum ShpError {
    #[error("I/O hatası: {0}")]
    Io(#[from] std::io::Error),
    #[error("OLE2/CFB konteyner hatası: {0}")]
    Ole(String),
    #[error("Stoll .shp ayrıştırma hatası: {0}")]
    Parse(String),
}

fn new_stoll_guid() -> String {
    format!("{{{}}}", Uuid::new_v4().to_string().to_uppercase())
}

fn fmt_f2(v: f64) -> String {
    let clean = if !v.is_finite() || v.abs() < 0.0005 {
        0.0
    } else {
        v
    };
    format!("{:.2}", clean)
}

fn push_kv(out: &mut String, key: &str, val: &str) {
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(val);
    out.push_str(CRLF);
}

#[allow(clippy::too_many_arguments)]
fn write_kante_header(
    out: &mut String,
    index: i32,
    tag_id: i32,
    width_mm: f64,
    height_mm: f64,
    stitches: i32,
    rows: u32,
    comment: &str,
    function: LineFunction,
    step_x: i32,
    step_y: i32,
    step_factor: i32,
    rest_x: i32,
    rest_y: i32,
    kurven_form: i32,
    default_narrowing: bool,
    default_widening: i32,
) {
    out.push_str(&format!("[Kante] = {}", index));
    out.push_str(CRLF);
    push_kv(out, "GuidId", &new_stoll_guid());
    push_kv(out, "ParamGuidId", &new_stoll_guid());
    push_kv(out, "TagID", &tag_id.to_string());
    push_kv(out, "Breite", &fmt_f2(width_mm));
    push_kv(out, "Höhe", &fmt_f2(height_mm));
    push_kv(out, "NadelZahl", &stitches.to_string());
    push_kv(out, "Reihen", &rows.to_string());
    push_kv(out, "Gruppe", "0");
    if !comment.is_empty() {
        push_kv(out, "Kommentar", comment);
    }
    push_kv(out, "Funktion", &function.to_stoll_id().to_string());
    push_kv(
        out,
        "UserSetFunction",
        if function == LineFunction::None { "0" } else { "1" },
    );
    push_kv(out, "StufungX", &step_x.to_string());
    push_kv(out, "StufungY", &step_y.to_string());
    push_kv(out, "StufungFaktor", &step_factor.to_string());
    push_kv(out, "RestX", &rest_x.to_string());
    push_kv(out, "RestY", &rest_y.to_string());
    push_kv(out, "IsHandKnittingSuppressFirstY", "0");
    push_kv(out, "MitAbketteln", "0");
    push_kv(out, "GoreKnitting", "0");
    push_kv(out, "GoreDataNumberOfRowsAdditional", "0");
    push_kv(out, "GoreDataNumberOfRowsInGore", "0");
    push_kv(out, "GoreDataAlignNumberOfRows", "0");
    push_kv(out, "IsImitatedNeckProcessing", "0");
    push_kv(out, "GksLineState", "0");
    push_kv(out, "KurvenForm", &kurven_form.to_string());
    push_kv(out, "ML-NP_Vorne", "0");
    push_kv(out, "ML-NP_Hinten", "0");
    push_kv(out, "ZweiteFestigkeit", "0");
    push_kv(out, "ML-NPZ_Vorne", "0");
    push_kv(out, "ML-NPZ_Hinten", "0");
    push_kv(out, "ML-NP_Vorne_Index", "0");
    push_kv(out, "ML-NP_Hinten_Index", "0");
    push_kv(out, "ML-Breite", "0");
    push_kv(out, "LastLine", "0");
    push_kv(out, "ChangeAttrib", "0");
    push_kv(out, "DefaultUsed", "0");
    push_kv(out, "GroupStart", "nein");
    push_kv(
        out,
        "DefaultMindern",
        if default_narrowing { "ja" } else { "nein" },
    );
    push_kv(out, "DefaultZunehmen", &default_widening.to_string());
    push_kv(out, "DefaultHoehe", "0");
    push_kv(out, "StartbezugElement", "1");
    push_kv(out, "BorderFilling", "0");
    push_kv(out, "FillColor", "255");
    push_kv(out, "BorderOptionInside", "1");
    push_kv(out, "BorderOptionColor", "255");
}

/// Serialize a `ShapePiece` into a 1:1 Stoll M1plus `SHX-Version 0.36` `Form` text stream.
///
/// Key Stoll `VecFormEditor` / `formaccess.dll` invariants enforced here:
/// 1. `[Form] = 0`, `EingabeFormat = Raster`, `EingabeDisplayFormat = mm`, `FormAnfangType = 2`.
/// 2. `[Element] = 1` (`ArtTagId = 1`, `Gespiegelt = 1`, `AbstandYBezugslinie = 1`) emits ONLY `[LinienLinks]`.
/// 3. `[Kante] = 1` is the horizontal BaseLine (`Funktion = 8`, `NadelZahl = -half_base`, `Reihen = 0`).
/// 4. Left-contour sign convention: outward/widening is NEGATIVE `NadelZahl`, inward/narrowing is POSITIVE `NadelZahl`.
/// 5. Final `[Kante]` closes the contour horizontally back to the center axis `x = 0` (`Reihen = 0`, `DefaultZunehmen = 1`).
/// 6. Strictly monotonic `TagID`s across all `[Kante]` & `[KurvenLinie]` with `LastLinienTagId >= max(TagID)`.
pub fn serialize_piece_to_form_text(project: &KnitProject, piece: &ShapePiece) -> String {
    let mut body = String::with_capacity(16 * 1024);
    let mut tag_counter: i32 = 0;
    let mut next_tag = || -> i32 {
        tag_counter += 1;
        tag_counter
    };

    let density_x_per_mm = (project.body_density.stitches_per_10cm / project.body_density.base_mm.max(1.0)).max(0.01);
    let density_y_per_mm = (project.body_density.rows_per_10cm / project.body_density.base_mm.max(1.0)).max(0.01);

    let half_base_st = ((piece.base_stitches as i32) / 2).max(4);
    let half_base_mm = (half_base_st as f64) / density_x_per_mm;

    // Build [Element] = 1 (Ana Kesim / BasicShape)
    body.push_str("[Element] = 1");
    body.push_str(CRLF);
    push_kv(&mut body, "Name", &piece.name);
    push_kv(&mut body, "GuidId", &new_stoll_guid());
    push_kv(&mut body, "ElementTagId", "1");
    push_kv(&mut body, "ArtTagId", "1");
    push_kv(&mut body, "Versteckt", if piece.visible { "0" } else { "1" });
    push_kv(&mut body, "Template", "0");
    push_kv(&mut body, "Gespiegelt", "1");
    push_kv(&mut body, "SpiegelVersatz", "0");
    push_kv(&mut body, "AnfangsBreite", "500.00");
    push_kv(&mut body, "AbstandXmm", "0.00");
    push_kv(&mut body, "AbstandXmmBasis", "0.00");
    push_kv(&mut body, "AbstandYmm", "0.00");
    push_kv(&mut body, "AbstandXMaschen", "0.00");
    push_kv(&mut body, "AbstandXMaschenBasis", "0.00");
    push_kv(&mut body, "AbstandYMaschen", "0.00");
    push_kv(&mut body, "AbstandYBezugslinie", "1");
    push_kv(&mut body, "AbstandHaelften", "0");
    push_kv(&mut body, "AbstandXMarkMm", "0.00");
    push_kv(&mut body, "AbstandXMarkMaschen", "0.00");
    push_kv(&mut body, "AbstandYMarkMm", "0.00");
    push_kv(&mut body, "AbstandYMarkMaschen", "0.00");
    push_kv(&mut body, "Z-Order", "0");

    body.push_str("[LinienLinks]");
    body.push_str(CRLF);

    let mut line_idx = 1i32;
    let mut cur_x_st: i32 = 0;

    // 1. Base horizontal line from center (0) outward to left hem (-half_base_st)
    {
        let tid = next_tag();
        write_kante_header(
            &mut body,
            line_idx,
            tid,
            -half_base_mm,
            0.0,
            -half_base_st,
            0,
            "Baslangic",
            LineFunction::BaseLine,
            -half_base_st,
            0,
            1,
            0,
            0,
            0,
            false,
            0,
        );
        cur_x_st -= half_base_st;
        line_idx += 1;
    }

    // 2. Rib start vertical segment (if rib_rows > 0)
    if piece.rib_rows > 0 {
        let tid = next_tag();
        let rib_mm = (piece.rib_rows as f64) / density_y_per_mm;
        write_kante_header(
            &mut body,
            line_idx,
            tid,
            0.0,
            rib_mm,
            0,
            piece.rib_rows,
            "Lastik",
            LineFunction::None,
            0,
            piece.rib_rows as i32,
            1,
            0,
            0,
            0,
            false,
            0,
        );
        line_idx += 1;
    }

    // 3. Upward shaping edges (Stoll left-side sign: narrowing is +X toward center, widening is -X outward)
    for edge in &piece.edges {
        // Clamp inward movement so left contour never crosses past center axis x = 0
        let raw_stoll_dx = -edge.stitches;
        let stoll_dx = if cur_x_st + raw_stoll_dx > -2 {
            (-2 - cur_x_st).max(0)
        } else {
            raw_stoll_dx
        };
        let stoll_w_mm = (stoll_dx as f64) / density_x_per_mm;
        let stoll_h_mm = (edge.rows as f64) / density_y_per_mm;

        let has_multi_curve = edge.steps.len() > 1 && stoll_dx != 0 && edge.rows > 0;
        let kurven_form = if has_multi_curve { 1 } else { 0 };
        let stoll_curve_fn_id = match edge.curve_type {
            CurveType::Straight => 1,
            CurveType::JCurve | CurveType::ReverseJ => 3,
            CurveType::SCurve => 4,
            CurveType::DoubleRaglan | CurveType::TickTock => 5,
        };

        // Compute clean single-line StufungX/Y/Faktor/RestX/RestY guaranteeing exact closure and non-negative RestY
        let (sx, sy, sf, rx, ry) = if stoll_dx == 0 {
            (0, edge.rows as i32, 1, 0, 0)
        } else if edge.rows == 0 {
            (stoll_dx, 0, 1, 0, 0)
        } else if let Some(first) = edge.steps.first() {
            let sign = if stoll_dx < 0 { -1 } else { 1 };
            let step_x = sign * first.delta_stitches.abs().max(1);
            let step_y = first.rows.max(1) as i32;
            let f_x = stoll_dx.abs() / step_x.abs();
            let f_y = (edge.rows as i32) / step_y;
            let factor = f_x.min(f_y);
            if factor >= 1 {
                let rem_x = stoll_dx - step_x * factor;
                let rem_y = (edge.rows as i32) - step_y * factor;
                (step_x, step_y, factor, rem_x, rem_y)
            } else {
                (stoll_dx, edge.rows as i32, 1, 0, 0)
            }
        } else {
            (stoll_dx, edge.rows as i32, 1, 0, 0)
        };

        let tid = next_tag();
        write_kante_header(
            &mut body,
            line_idx,
            tid,
            stoll_w_mm,
            stoll_h_mm,
            stoll_dx,
            edge.rows,
            &edge.name,
            edge.function,
            sx,
            sy,
            sf,
            rx,
            ry,
            kurven_form,
            false,
            0,
        );

        // Emit [Kurve] + [KurvenLinie] steps when curved/multi-step (exact closure in Stoll left-side coords)
        if has_multi_curve {
            body.push_str("[Kurve]");
            body.push_str(CRLF);
            push_kv(&mut body, "Funktion", &stoll_curve_fn_id.to_string());

            let mut acc_x = 0i32;
            let mut acc_y = 0i32;
            let total_steps = edge.steps.len();
            for (sidx, st) in edge.steps.iter().enumerate() {
                let ctid = next_tag();
                let mut step_w = -st.delta_stitches; // flip to Stoll left-side sign
                let mut step_h = st.rows as i32;
                let mut factor = st.repeat.max(1) as i32;

                // Ensure exact closure on the final curve step after clamping
                if sidx + 1 == total_steps {
                    let rem_x = stoll_dx - acc_x;
                    let rem_y = (edge.rows as i32) - acc_y;
                    if factor > 1 && (rem_x % factor != 0 || rem_y % factor != 0) {
                        factor = 1;
                    }
                    step_w = rem_x / factor;
                    step_h = rem_y / factor;
                }
                acc_x += step_w * factor;
                acc_y += step_h * factor;

                body.push_str(&format!("[KurvenLinie] = {}", sidx + 1));
                body.push_str(CRLF);
                push_kv(&mut body, "TagID", &ctid.to_string());
                push_kv(&mut body, "GruppenFaktor", "1");
                push_kv(&mut body, "GruppenTagId", "0");
                push_kv(&mut body, "StufungBreite", &step_w.to_string());
                push_kv(&mut body, "StufungHoehe", &step_h.to_string());
                push_kv(&mut body, "Faktor", &factor.to_string());
                push_kv(&mut body, "IsHandKnittingSuppressFirstY", "0");
                push_kv(
                    &mut body,
                    "MindernBreite",
                    &edge
                        .raglan_module
                        .as_ref()
                        .map(|r| r.width_needles)
                        .unwrap_or(0)
                        .to_string(),
                );
                push_kv(&mut body, "ZunehmenBreite", "0");
                push_kv(&mut body, "AusblendenBreite", "0");
            }
        }

        // Emit real Stoll M1plus [Mindern] + [ModuleArt] (SHX 0.36 compliant) when a raglan module is assigned
        if let Some(ref rm) = edge.raglan_module {
            body.push_str("[Mindern]");
            body.push_str(CRLF);
            push_kv(&mut body, "FuerAlleStrickarten", "0");
            push_kv(&mut body, "SofortAusfuehren", &rm.execute_mode.to_string());
            push_kv(&mut body, "AnzahlMaschen", &rm.step_stitches.to_string());
            push_kv(
                &mut body,
                "ModulFarbeVerwenden",
                if rm.use_module_color { "ja" } else { "nein" },
            );
            body.push_str(&format!("[ModuleArt] = {}", rm.structure_id));
            body.push_str(CRLF);
            push_kv(&mut body, "ID", &rm.stoll_guid);
            push_kv(&mut body, "Breite", &rm.width_needles.to_string());
            push_kv(&mut body, "AbkettelGrenze", "0");
            push_kv(&mut body, "MinderPosition", &rm.position.to_string());
            push_kv(&mut body, "FairIsleStatus", &rm.fair_isle_status.to_string());
            push_kv(&mut body, "FillGuid", "{00000000-0000-0000-0000-000000000000}");
            push_kv(
                &mut body,
                "BorderOptGuid",
                "{00000000-0000-0000-0000-000000000000}",
            );
            push_kv(&mut body, "BorderWidthLeft", "0");
            push_kv(&mut body, "BorderWidthRight", "0");
            push_kv(&mut body, "BorderWidthUp", "0");
            push_kv(&mut body, "BorderWidthDown", "0");
        }

        cur_x_st += stoll_dx;
        line_idx += 1;
    }

    // 4. Mandatory closing top horizontal line back to center axis x = 0 (cur_x_st + close_dx == 0)
    if cur_x_st != 0 {
        let close_dx = -cur_x_st;
        let close_mm = (close_dx as f64) / density_x_per_mm;
        let tid = next_tag();
        write_kante_header(
            &mut body,
            line_idx,
            tid,
            close_mm,
            0.0,
            close_dx,
            0,
            "Bitis",
            LineFunction::None,
            close_dx,
            0,
            1,
            0,
            0,
            0,
            false,
            1,
        );
    }

    let total_el1_rows = piece_total_rows(piece);

    // Optional [Element] = 2 for Neckline cutout (ArtTagId = 2) aligned flush with top of Element 1
    if piece.neckline_width_cm > 1.0 && piece.neckline_depth_cm > 0.5 && total_el1_rows > 6 {
        let neck_half_st = ((piece.neckline_width_cm / 2.0)
            * (project.body_density.stitches_per_10cm / 10.0))
            .round()
            .max(4.0) as i32;
        let neck_d_rows_raw = (piece.neckline_depth_cm
            * (project.body_density.rows_per_10cm / 10.0))
            .round()
            .max(2.0) as u32;
        let neck_d_rows_even = if neck_d_rows_raw % 2 == 1 {
            neck_d_rows_raw + 1
        } else {
            neck_d_rows_raw
        };
        let neck_d_rows = neck_d_rows_even.min(total_el1_rows.saturating_sub(4)).max(2);
        let y_bottom_rows = total_el1_rows.saturating_sub(neck_d_rows);
        let y_bottom_mm = (y_bottom_rows as f64) / density_y_per_mm;

        let neck_base_st = (neck_half_st / 3).max(2);
        let neck_slope_st = (neck_half_st - neck_base_st).max(1);
        let neck_base_mm = (neck_base_st as f64) / density_x_per_mm;
        let neck_slope_mm = (neck_slope_st as f64) / density_x_per_mm;
        let neck_d_mm = (neck_d_rows as f64) / density_y_per_mm;

        let (nsx, nsy, nsf, nrx, nry) = {
            let max_f = neck_slope_st.min((neck_d_rows as i32) / 2);
            if max_f >= 1 {
                let rx = -neck_slope_st - (-1 * max_f);
                let ry = (neck_d_rows as i32) - (2 * max_f);
                (-1, 2, max_f, rx, ry)
            } else {
                (-neck_slope_st, neck_d_rows as i32, 1, 0, 0)
            }
        };

        body.push_str("[Element] = 2");
        body.push_str(CRLF);
        push_kv(&mut body, "Name", "Yaka Kesimi");
        push_kv(&mut body, "GuidId", &new_stoll_guid());
        push_kv(&mut body, "ElementTagId", "2");
        push_kv(&mut body, "ArtTagId", "2");
        push_kv(&mut body, "Versteckt", "0");
        push_kv(&mut body, "Template", "0");
        push_kv(&mut body, "Gespiegelt", "1");
        push_kv(&mut body, "SpiegelVersatz", "0");
        push_kv(&mut body, "AnfangsBreite", "500.00");
        push_kv(&mut body, "AbstandXmm", "0.00");
        push_kv(&mut body, "AbstandXmmBasis", "0.00");
        push_kv(&mut body, "AbstandYmm", &fmt_f2(y_bottom_mm));
        push_kv(&mut body, "AbstandXMaschen", "0.00");
        push_kv(&mut body, "AbstandXMaschenBasis", "0.00");
        push_kv(&mut body, "AbstandYMaschen", &fmt_f2(y_bottom_rows as f64));
        push_kv(&mut body, "AbstandYBezugslinie", "2");
        push_kv(&mut body, "AbstandHaelften", "0");
        push_kv(&mut body, "AbstandXMarkMm", "0.00");
        push_kv(&mut body, "AbstandXMarkMaschen", "0.00");
        push_kv(&mut body, "AbstandYMarkMm", "0.00");
        push_kv(&mut body, "AbstandYMarkMaschen", "0.00");
        push_kv(&mut body, "Z-Order", "1");

        body.push_str("[LinienLinks]");
        body.push_str(CRLF);

        let nt1 = next_tag();
        write_kante_header(
            &mut body,
            1,
            nt1,
            -neck_base_mm,
            0.0,
            -neck_base_st,
            0,
            "Yaka Taban",
            LineFunction::BindOff,
            -neck_base_st,
            0,
            1,
            0,
            0,
            0,
            false,
            0,
        );
        let nt2 = next_tag();
        write_kante_header(
            &mut body,
            2,
            nt2,
            -neck_slope_mm,
            neck_d_mm,
            -neck_slope_st,
            neck_d_rows,
            &piece.neckline_style,
            LineFunction::Narrowing,
            nsx,
            nsy,
            nsf,
            nrx,
            nry,
            0,
            false,
            0,
        );
        let nt3 = next_tag();
        let neck_close_st = neck_base_st + neck_slope_st;
        write_kante_header(
            &mut body,
            3,
            nt3,
            (neck_close_st as f64) / density_x_per_mm,
            0.0,
            neck_close_st,
            0,
            "Yaka Bitis",
            LineFunction::None,
            neck_close_st,
            0,
            1,
            0,
            0,
            0,
            false,
            1,
        );
    }

    // Build [Form] = 0 header with exact LastLinienTagId
    let mut header = String::with_capacity(1024);

    header.push_str("[Form] = 0");
    header.push_str(CRLF);
    push_kv(&mut header, "Name", &piece.name);
    push_kv(&mut header, "TagId", &new_stoll_guid());
    push_kv(&mut header, "Version", "M1 SHX-Version 0.36");
    push_kv(
        &mut header,
        "SchnittArt",
        &piece.cut_type.to_stoll_id().to_string(),
    );
    push_kv(&mut header, "ErstellDatum", "1735400000");
    push_kv(
        &mut header,
        "Kommentar",
        &format!("KnitForm Studio | {} | {}", project.name, project.active_size),
    );
    push_kv(&mut header, "SchreibSchutz", "0");
    push_kv(&mut header, "Standard", "0");
    push_kv(&mut header, "EingabeFormat", "Raster");
    push_kv(&mut header, "EingabeDisplayFormat", "mm");
    push_kv(&mut header, "HandstrickMethode", "0");
    push_kv(&mut header, "FormAnfangType", "2");
    push_kv(
        &mut header,
        "MaschenDichteAuf",
        &fmt_f2(project.body_density.base_mm),
    );
    push_kv(&mut header, "Breite", "0.00");
    push_kv(&mut header, "Höhe", "0.00");
    push_kv(
        &mut header,
        "MaschenDichteX",
        &fmt_f2(project.body_density.stitches_per_10cm),
    );
    push_kv(
        &mut header,
        "MaschenDichteY",
        &fmt_f2(project.body_density.rows_per_10cm),
    );
    push_kv(
        &mut header,
        "KawAlleNadeln",
        if project.mode == KnitMode::KnitAndWear {
            "1"
        } else {
            "0"
        },
    );
    push_kv(&mut header, "IsFromGks", "0");
    push_kv(&mut header, "GksXmlFileSchema", "0.00");
    push_kv(&mut header, "AnzExterneLokaleModule", "0");
    push_kv(&mut header, "Feinheit", &project.machine.gauge_e.to_string());
    push_kv(&mut header, "LastLinienTagId", &tag_counter.to_string());
    push_kv(&mut header, "LastPunkteTagId", "0");

    header.push_str(&body);
    header
}

/// Encode text as UTF-16LE without BOM (Stoll M1plus default).
pub fn encode_utf16le(text: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(text.len() * 2);
    for u in text.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    bytes
}

/// Decode UTF-16LE bytes (handling optional BOM) into a Rust String.
pub fn decode_utf16le(bytes: &[u8]) -> Result<String, ShpError> {
    if bytes.len() % 2 != 0 {
        return Err(ShpError::Parse("UTF-16LE akış uzunluğu tek bayt".into()));
    }
    let slice = if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE {
        &bytes[2..]
    } else {
        bytes
    };
    let units: Vec<u16> = slice
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    String::from_utf16(&units).map_err(|e| ShpError::Parse(format!("UTF-16LE çözme hatası: {e}")))
}

/// Render Stoll's exact `/MusterBitmap` stream format:
/// `[u32 width][u32 height=202][w * h * 4 bottom-up BGRX]`
/// matching M1plus preview palette (slate blue `#78A0C8` bg, lime green `#11FF7C` contour, white center axis).
fn render_stoll_muster_bitmap(piece: &ShapePiece) -> Vec<u8> {
    let height: u32 = 202;
    let total_r = piece_total_rows(piece).max(1) as f64;
    let max_n = piece_max_needles(piece).max(1) as f64;
    let aspect = (max_n / total_r).clamp(0.45, 1.35);
    let width: u32 = ((height as f64 * aspect).round() as u32).clamp(64, 240);

    let bg: [u8; 4] = [200, 160, 120, 0]; // #78A0C8 BGRX
    let green: [u8; 4] = [124, 255, 17, 0]; // #11FF7C BGRX
    let white: [u8; 4] = [255, 255, 255, 0];

    let mut buf = Vec::with_capacity(8 + (width * height * 4) as usize);
    buf.extend_from_slice(&width.to_le_bytes());
    buf.extend_from_slice(&height.to_le_bytes());

    let mut pixels = vec![0u8; (width * height * 4) as usize];
    for p in pixels.chunks_exact_mut(4) {
        p.copy_from_slice(&bg);
    }

    let mut set_px = |x: i32, y: i32, col: [u8; 4]| {
        if x >= 0 && y >= 0 && (x as u32) < width && (y as u32) < height {
            let off = ((y as u32 * width + x as u32) * 4) as usize;
            pixels[off..off + 4].copy_from_slice(&col);
        }
    };

    let pad = 10i32;
    let avail_h = (height as i32 - 2 * pad).max(10) as f64;
    let avail_w = (width as i32 - 2 * pad).max(10) as f64;
    let cx = (width / 2) as i32;

    // Draw center dashed white axis
    for py in pad..(height as i32 - pad) {
        if (py / 4) % 2 == 0 {
            set_px(cx, py, white);
        }
    }

    // Sample contour width per pixel row (bottom-up: y=pad is hem, y=height-pad is top)
    let mut prev_hw: Option<i32> = None;
    for py in pad..=(height as i32 - pad) {
        let frac = ((py - pad) as f64) / avail_h;
        let cur_r = frac * total_r;

        let mut w_at_r = piece.base_stitches as f64;
        let mut acc_r = piece.rib_rows as f64;
        if cur_r > acc_r {
            let mult = if piece.symmetric { 2.0 } else { 1.0 };
            for edge in &piece.edges {
                let er = edge.rows as f64;
                if cur_r <= acc_r + er && er > 0.0 {
                    let f = (cur_r - acc_r) / er;
                    w_at_r += (edge.stitches as f64) * mult * f;
                    break;
                } else {
                    w_at_r += (edge.stitches as f64) * mult;
                    acc_r += er;
                }
            }
        }
        let hw = ((w_at_r / max_n) * (avail_w * 0.48)).round().max(2.0) as i32;

        if py == pad || py == height as i32 - pad {
            // Horizontal bottom/top closing edge
            for x in (cx - hw)..=(cx + hw) {
                set_px(x, py, green);
            }
        } else {
            // Left and right contour pixels (2px thick for visibility)
            let p_hw = prev_hw.unwrap_or(hw);
            let lo = hw.min(p_hw);
            let hi = hw.max(p_hw);
            for h_step in lo..=hi {
                set_px(cx - h_step, py, green);
                set_px(cx - h_step + 1, py, green);
                set_px(cx + h_step, py, green);
                set_px(cx + h_step - 1, py, green);
            }
        }
        prev_hw = Some(hw);
    }

    buf.extend_from_slice(&pixels);
    buf
}

/// Package a `ShapePiece` into a real Stoll M1plus `.shp` OLE2 CFB v3 binary file.
pub fn export_piece_to_shp_bytes(
    project: &KnitProject,
    piece: &ShapePiece,
) -> Result<Vec<u8>, ShpError> {
    let form_text = serialize_piece_to_form_text(project, piece);
    let form_bytes = encode_utf16le(&form_text);
    let bmp_bytes = render_stoll_muster_bitmap(piece);

    let cursor = Cursor::new(Vec::new());
    let mut comp = cfb::CompoundFile::create_with_version(cfb::Version::V3, cursor)
        .map_err(|e| ShpError::Ole(e.to_string()))?;

    {
        let mut s = comp
            .create_stream("/Form")
            .map_err(|e| ShpError::Ole(e.to_string()))?;
        s.write_all(&form_bytes)?;
    }
    {
        let mut s = comp
            .create_stream("/MusterBitmap")
            .map_err(|e| ShpError::Ole(e.to_string()))?;
        s.write_all(&bmp_bytes)?;
    }
    comp.flush().map_err(|e| ShpError::Ole(e.to_string()))?;
    Ok(comp.into_inner().into_inner())
}

/// Parsed result when opening a Stoll `.shp` or `.shv` OLE2 CFB v3 file.
#[derive(Debug, Clone)]
pub struct ImportedShpResult {
    pub piece: ShapePiece,
    pub density: GaugeDensity,
    pub gauge_e: u32,
    pub mode: KnitMode,
}

/// Parse a Stoll `.shp` / `.shv` OLE2 Compound File from raw bytes (handles real Stoll M1plus files!).
pub fn import_shp_bytes(bytes: &[u8]) -> Result<ImportedShpResult, ShpError> {
    let cursor = Cursor::new(bytes);
    let mut comp =
        cfb::CompoundFile::open(cursor).map_err(|e| ShpError::Ole(e.to_string()))?;

    let mut form_bytes = Vec::new();
    let mut stream = comp
        .open_stream("/Form")
        .or_else(|_| comp.open_stream("Form"))
        .map_err(|e| ShpError::Parse(format!("'/Form' akışı bulunamadı: {e}")))?;
    stream.read_to_end(&mut form_bytes)?;

    let text = decode_utf16le(&form_bytes)?;

    let mut density = GaugeDensity::default();
    let mut gauge_e = 12u32;
    let mut name = "İçe Aktarılan Kalıp".to_string();
    let mut cut_type = ShapeCutType::Standard;
    let mut mode = KnitMode::FullyFashioned;
    let mut symmetric = true;
    let mut base_stitches_from_line1: Option<u32> = None;

    let mut current_section = String::new();
    let mut current_element_art = 1i32;
    let mut in_left_lines = false;

    let mut edges: Vec<ShapeEdge> = Vec::new();
    let mut active_kante: Option<(
        String,
        f64,
        f64,
        i32,
        u32,
        LineFunction,
        i32,
        i32,
        Option<RaglanAssignment>,
    )> = None;
    let mut in_mindern = false;
    let mut in_mindern_mod = false;
    let mut rib_height_cm = 0.0_f64;
    let mut neckline_width_cm = 0.0_f64;
    let mut neckline_depth_cm = 0.0_f64;

    let flush_kante = |kante_opt: &mut Option<(
                           String,
                           f64,
                           f64,
                           i32,
                           u32,
                           LineFunction,
                           i32,
                           i32,
                           Option<RaglanAssignment>,
                       )>,
                       edges: &mut Vec<ShapeEdge>,
                       base_st_opt: &mut Option<u32>,
                       rib_h: &mut f64,
                       elem_art: i32,
                       neck_w: &mut f64,
                       neck_d: &mut f64,
                       dens: &GaugeDensity| {
        if let Some((cname, w_mm, h_mm, st, rows, func, kform, def_wid, mut raglan_mod)) =
            kante_opt.take()
        {
            if elem_art == 2 {
                if rows == 0 && st > 0 {
                    // Closing top line of neckline gives half-width in stitches
                    let half_cm = (st as f64) / (dens.stitches_per_10cm / 10.0).max(0.1);
                    *neck_w = (half_cm * 2.0 * 10.0).round() / 10.0;
                } else if rows > 0 {
                    *neck_d = ((h_mm / 10.0) * 10.0).round() / 10.0;
                }
                return;
            }
            if elem_art != 1 {
                return;
            }
            // Line 1 BaseLine (Reihen == 0, NadelZahl < 0): defines half-base width!
            if rows == 0 && (func == LineFunction::BaseLine || (base_st_opt.is_none() && st < 0)) {
                *base_st_opt = Some((st.unsigned_abs() * 2).max(10));
                return;
            }
            // Top closing horizontal line (Reihen == 0, NadelZahl > 0, DefaultZunehmen == 1 or "Bitis"): skip as contour closure
            if rows == 0 && (def_wid == 1 || cname.eq_ignore_ascii_case("bitis")) {
                return;
            }
            // Vertical rib start line
            if st == 0 && cname.to_lowercase().contains("lastik") && *rib_h == 0.0 {
                *rib_h = if h_mm > 0.0 {
                    h_mm / 10.0
                } else {
                    (rows as f64) / (dens.rows_per_10cm / 10.0).max(0.1)
                };
                return;
            }
            if let Some(ref mut rm) = raglan_mod {
                if let Some(def) = find_raglan_module(&rm.stoll_guid) {
                    rm.module_id = def.id;
                    rm.module_name = def.name_tr;
                } else if rm.module_name.is_empty() {
                    rm.module_name = "Özel M1plus Modülü".into();
                }
            }
            // Convert Stoll left-side sign back to KnitForm model sign (narrowing < 0, widening > 0)
            let model_stitches = -st;
            let dx_cm = if w_mm.abs() > 0.01 {
                -w_mm / 10.0
            } else {
                (model_stitches as f64) / (dens.stitches_per_10cm / 10.0).max(0.1)
            };
            let dy_cm = if h_mm > 0.01 {
                h_mm / 10.0
            } else {
                (rows as f64) / (dens.rows_per_10cm / 10.0).max(0.1)
            };
            let curve_type = match kform {
                1 | 2 => CurveType::JCurve,
                3 => CurveType::SCurve,
                _ => CurveType::Straight,
            };
            let narrowing_width = raglan_mod.as_ref().map(|r| r.width_needles).unwrap_or(6);
            let idx = edges.len() + 1;
            edges.push(ShapeEdge {
                id: format!("edge-{}", idx),
                name: if cname.is_empty() {
                    format!("Çizgi {}", idx)
                } else {
                    cname
                },
                dx_cm: (dx_cm * 100.0).round() / 100.0,
                dy_cm: (dy_cm * 100.0).round() / 100.0,
                stitches: model_stitches,
                rows,
                curve_type,
                curve_intensity: 0.45,
                function: func,
                narrowing_width,
                fade_out_stitches: 2,
                raglan_module: raglan_mod,
                steps: vec![],
            });
        }
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            if line.starts_with("[Mindern]") {
                in_mindern = true;
                in_mindern_mod = false;
                if let Some(ref mut k) = active_kante {
                    if k.8.is_none() {
                        k.8 = Some(RaglanAssignment {
                            module_id: "custom_m1".into(),
                            stoll_guid: "{00000000-0000-0000-0000-000000000000}".into(),
                            module_name: String::new(),
                            structure_id: 0,
                            width_needles: 8,
                            step_stitches: 1,
                            position: 1,
                            fair_isle_status: 0,
                            execute_mode: 0,
                            use_module_color: true,
                        });
                    }
                }
                current_section = line.to_string();
                continue;
            }
            if line.starts_with("[ModuleArt]") && in_mindern {
                in_mindern_mod = true;
                if let Some((_, rhs)) = line.split_once('=') {
                    if let Ok(sid) = rhs.trim().parse::<i32>() {
                        if let Some(ref mut k) = active_kante {
                            if let Some(ref mut rm) = k.8 {
                                rm.structure_id = sid;
                            }
                        }
                    }
                }
                current_section = line.to_string();
                continue;
            }
            if line.starts_with("[Ausblenden]")
                || line.starts_with("[Zunehmen]")
                || line.starts_with("[Abketteln]")
                || line.starts_with("[Kurve]")
                || line.starts_with("[KurvenLinie]")
                || line.starts_with("[ModuleArt]")
            {
                in_mindern = false;
                in_mindern_mod = false;
                current_section = line.to_string();
                continue;
            }

            in_mindern = false;
            in_mindern_mod = false;
            flush_kante(
                &mut active_kante,
                &mut edges,
                &mut base_stitches_from_line1,
                &mut rib_height_cm,
                current_element_art,
                &mut neckline_width_cm,
                &mut neckline_depth_cm,
                &density,
            );
            current_section = line.to_string();
            if line.starts_with("[LinienLinks]") {
                in_left_lines = true;
            } else if line.starts_with("[LinienRechts]")
                || line.starts_with("[Punkte")
                || line.starts_with("[Element]")
            {
                in_left_lines = false;
            } else if line.starts_with("[Kante]") && in_left_lines {
                active_kante = Some((
                    String::new(),
                    0.0,
                    0.0,
                    0,
                    0,
                    LineFunction::None,
                    0,
                    0,
                    None,
                ));
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if current_section.starts_with("[Form]") {
                match key {
                    "Name" => name = val.to_string(),
                    "SchnittArt" => {
                        if let Ok(id) = val.parse::<i32>() {
                            cut_type = ShapeCutType::from_stoll_id(id);
                            if cut_type != ShapeCutType::Standard {
                                mode = KnitMode::KnitAndWear;
                            }
                        }
                    }
                    "MaschenDichteAuf" => {
                        if let Ok(v) = val.parse::<f64>() {
                            density.base_mm = v;
                        }
                    }
                    "MaschenDichteX" => {
                        if let Ok(v) = val.parse::<f64>() {
                            density.stitches_per_10cm = v;
                        }
                    }
                    "MaschenDichteY" => {
                        if let Ok(v) = val.parse::<f64>() {
                            density.rows_per_10cm = v;
                        }
                    }
                    "Feinheit" => {
                        if let Ok(v) = val.parse::<u32>() {
                            gauge_e = v;
                        }
                    }
                    "KawAlleNadeln" => {
                        if val == "1" {
                            mode = KnitMode::KnitAndWear;
                        }
                    }
                    _ => {}
                }
            } else if current_section.starts_with("[Element]") {
                match key {
                    "ArtTagId" => {
                        if let Ok(v) = val.parse::<i32>() {
                            current_element_art = v;
                        }
                    }
                    "Gespiegelt" if current_element_art == 1 => {
                        symmetric = val == "1" || val.eq_ignore_ascii_case("ja");
                    }
                    _ => {}
                }
            } else if in_mindern_mod {
                if let Some(ref mut kante) = active_kante {
                    if let Some(ref mut rm) = kante.8 {
                        match key {
                            "ID" => rm.stoll_guid = val.to_string(),
                            "Breite" => {
                                if let Ok(v) = val.parse::<u32>() {
                                    rm.width_needles = v;
                                }
                            }
                            "MinderPosition" => {
                                if let Ok(v) = val.parse::<i32>() {
                                    rm.position = v;
                                }
                            }
                            "FairIsleStatus" => {
                                if let Ok(v) = val.parse::<i32>() {
                                    rm.fair_isle_status = v;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            } else if in_mindern {
                if let Some(ref mut kante) = active_kante {
                    if let Some(ref mut rm) = kante.8 {
                        match key {
                            "SofortAusfuehren" => {
                                if let Ok(v) = val.parse::<i32>() {
                                    rm.execute_mode = v;
                                }
                            }
                            "AnzahlMaschen" => {
                                if let Ok(v) = val.parse::<u32>() {
                                    rm.step_stitches = v;
                                }
                            }
                            "ModulFarbeVerwenden" => {
                                rm.use_module_color = val == "1" || val.eq_ignore_ascii_case("ja");
                            }
                            _ => {}
                        }
                    }
                }
            } else if let Some(ref mut kante) = active_kante {
                if current_section.starts_with("[Kante]") {
                    match key {
                        "Kommentar" => kante.0 = val.to_string(),
                        "Breite" => {
                            if let Ok(v) = val.parse::<f64>() {
                                kante.1 = v;
                            }
                        }
                        "Höhe" | "Hhe" => {
                            if let Ok(v) = val.parse::<f64>() {
                                kante.2 = v;
                            }
                        }
                        "NadelZahl" => {
                            if let Ok(v) = val.parse::<i32>() {
                                kante.3 = v;
                            }
                        }
                        "Reihen" => {
                            if let Ok(v) = val.parse::<u32>() {
                                kante.4 = v;
                            }
                        }
                        "Funktion" => {
                            if let Ok(id) = val.parse::<i32>() {
                                kante.5 = LineFunction::from_stoll_id(id);
                            }
                        }
                        "KurvenForm" => {
                            if let Ok(v) = val.parse::<i32>() {
                                kante.6 = v;
                            }
                        }
                        "DefaultZunehmen" => {
                            if let Ok(v) = val.parse::<i32>() {
                                kante.7 = v;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    flush_kante(
        &mut active_kante,
        &mut edges,
        &mut base_stitches_from_line1,
        &mut rib_height_cm,
        current_element_art,
        &mut neckline_width_cm,
        &mut neckline_depth_cm,
        &density,
    );

    let base_stitches = base_stitches_from_line1.unwrap_or(200);
    let base_width_cm = (((base_stitches as f64)
        / (density.stitches_per_10cm / 10.0).max(0.1))
        * 100.0)
        .round()
        / 100.0;
    let role = match cut_type {
        ShapeCutType::KwBodyBack => PieceRole::Back,
        ShapeCutType::KwSleeves => PieceRole::SleeveLeft,
        ShapeCutType::KwNeck => PieceRole::Collar,
        _ => PieceRole::Front,
    };

    let mut piece = ShapePiece {
        id: format!("shp-{}", &Uuid::new_v4().to_string()[..8]),
        name,
        role,
        cut_type,
        layer: if mode == KnitMode::KnitAndWear {
            "L0".into()
        } else {
            "FF".into()
        },
        visible: true,
        symmetric,
        base_width_cm: base_width_cm.max(10.0),
        base_stitches,
        rib_type: if rib_height_cm > 0.0 {
            RibType::Rib1x1
        } else {
            RibType::None
        },
        rib_height_cm,
        rib_rows: 0,
        neckline_width_cm,
        neckline_depth_cm,
        neckline_style: "Bisiklet".into(),
        kw_crossover_row: None,
        edges,
        canvas_x: 10.0,
        canvas_y: 10.0,
    };

    recalculate_piece(&mut piece, &density, &density, 3);
    Ok(ImportedShpResult {
        piece,
        density,
        gauge_e,
        mode,
    })
}

/// Export a piece's Stoll step table as UTF-8 CSV (directly importable into Excel or Stoll sheets).
pub fn export_piece_to_csv(piece: &ShapePiece) -> String {
    let mut csv =
        String::from("Cizgi,Bolge,Adim_Tekrar,May_Degisim,Sira,Kapama,Fonksiyon,En_cm,Boy_cm\n");
    if piece.rib_rows > 0 {
        csv.push_str(&format!(
            "0,Lastik,1,0,{},0,Baslangic,0.00,{:.2}\n",
            piece.rib_rows, piece.rib_height_cm
        ));
    }
    for (idx, edge) in piece.edges.iter().enumerate() {
        for step in &edge.steps {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{:.2},{:.2}\n",
                idx + 1,
                edge.name.replace(',', " "),
                step.repeat,
                step.delta_stitches,
                step.rows,
                step.bind_off,
                step.function.label_tr(),
                edge.dx_cm,
                edge.dy_cm
            ));
        }
    }
    csv
}

/// Export all visible project pieces as an AAMA-compatible 2D ASCII DXF file (in mm).
pub fn export_project_to_dxf(project: &KnitProject) -> String {
    let mut dxf = String::from("0\nSECTION\n2\nENTITIES\n");
    let mut offset_x_mm = 0.0_f64;

    for piece in &project.pieces {
        if !piece.visible {
            continue;
        }
        let mut pts: Vec<(f64, f64)> = Vec::new();
        let half_base = (piece.base_width_cm * 10.0) / 2.0;
        let cx = offset_x_mm + half_base + 50.0;
        let mut cur_x = half_base;
        let mut cur_y = 0.0;

        pts.push((cx + cur_x, cur_y));
        cur_y += piece.rib_height_cm * 10.0;
        pts.push((cx + cur_x, cur_y));
        for edge in &piece.edges {
            cur_x += edge.dx_cm * 10.0;
            cur_y += edge.dy_cm * 10.0;
            pts.push((cx + cur_x, cur_y));
        }
        let mut left_pts: Vec<(f64, f64)> = pts.iter().map(|(x, y)| (2.0 * cx - x, *y)).collect();
        left_pts.reverse();
        pts.extend(left_pts);

        for pair in pts.windows(2) {
            let (x1, y1) = pair[0];
            let (x2, y2) = pair[1];
            dxf.push_str(&format!(
                "0\nLINE\n8\n{}\n10\n{:.2}\n20\n{:.2}\n11\n{:.2}\n21\n{:.2}\n",
                piece.id, x1, y1, x2, y2
            ));
        }
        if let (Some(&last), Some(&first)) = (pts.last(), pts.first()) {
            dxf.push_str(&format!(
                "0\nLINE\n8\n{}\n10\n{:.2}\n20\n{:.2}\n11\n{:.2}\n21\n{:.2}\n",
                piece.id, last.0, last.1, first.0, first.1
            ));
        }
        offset_x_mm += piece.base_width_cm * 10.0 + 140.0;
    }

    dxf.push_str("0\nENDSEC\n0\nEOF\n");
    dxf
}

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

/// Serialize a `ShapePiece` into a Stoll M1plus `SHX-Version 0.36` INI-like `Form` text stream.
/// Compatible with Stoll M1plus VecFormEditor / CREATE PLUS `.shp` format (UTF-16LE inside OLE2 CFB v3).
pub fn serialize_piece_to_form_text(project: &KnitProject, piece: &ShapePiece) -> String {
    let mut out = String::with_capacity(16 * 1024);
    let max_width_cm = piece.base_width_cm
        + piece
            .edges
            .iter()
            .map(|e| e.dx_cm * if piece.symmetric { 2.0 } else { 1.0 })
            .fold(0.0_f64, |acc, d| acc.max(acc + d));
    let total_height_cm = piece.rib_height_cm + piece.edges.iter().map(|e| e.dy_cm).sum::<f64>();

    // [Form] = 1 header
    out.push_str("[Form] = 1");
    out.push_str(CRLF);
    push_kv(&mut out, "Name", &piece.name);
    push_kv(&mut out, "TagId", &new_stoll_guid());
    push_kv(&mut out, "Version", "M1 SHX-Version 0.36");
    push_kv(
        &mut out,
        "SchnittArt",
        &piece.cut_type.to_stoll_id().to_string(),
    );
    push_kv(&mut out, "ErstellDatum", "1735400000");
    push_kv(
        &mut out,
        "Kommentar",
        &format!("KnitForm Studio | {} | {}", project.name, project.active_size),
    );
    push_kv(&mut out, "SchreibSchutz", "0");
    push_kv(&mut out, "Standard", "0");
    push_kv(&mut out, "EingabeFormat", "Raster");
    push_kv(&mut out, "EingabeDisplayFormat", "Maschen");
    push_kv(&mut out, "HandstrickMethode", "0");
    push_kv(&mut out, "FormAnfangType", "0");
    push_kv(
        &mut out,
        "MaschenDichteAuf",
        &fmt_f2(project.body_density.base_mm),
    );
    push_kv(&mut out, "Breite", &fmt_f2(max_width_cm * 10.0));
    push_kv(&mut out, "Höhe", &fmt_f2(total_height_cm * 10.0));
    push_kv(
        &mut out,
        "MaschenDichteX",
        &fmt_f2(project.body_density.stitches_per_10cm),
    );
    push_kv(
        &mut out,
        "MaschenDichteY",
        &fmt_f2(project.body_density.rows_per_10cm),
    );
    push_kv(
        &mut out,
        "KawAlleNadeln",
        if project.mode == KnitMode::KnitAndWear {
            "1"
        } else {
            "0"
        },
    );
    push_kv(&mut out, "IsFromGks", "1");
    push_kv(&mut out, "AnzExterneLokaleModule", "0");
    push_kv(&mut out, "Feinheit", &project.machine.gauge_e.to_string());

    let line_count = (if piece.rib_rows > 0 { 1 } else { 0 }) + piece.edges.len();
    push_kv(&mut out, "LastLinienTagId", &(line_count as i32 + 10).to_string());

    // [Element] = 1 (BasicShape / Ana Kesim)
    out.push_str("[Element] = 1");
    out.push_str(CRLF);
    push_kv(&mut out, "Name", &piece.name);
    push_kv(&mut out, "GuidId", &new_stoll_guid());
    push_kv(&mut out, "ElementTagId", "1");
    push_kv(&mut out, "ArtTagId", "1");
    push_kv(&mut out, "Versteckt", if piece.visible { "0" } else { "1" });
    push_kv(&mut out, "Template", "0");
    push_kv(&mut out, "Gespiegelt", if piece.symmetric { "1" } else { "0" });
    push_kv(&mut out, "SpiegelVersatz", "0");
    push_kv(
        &mut out,
        "AnfangsBreite",
        &fmt_f2(piece.base_stitches as f64),
    );
    push_kv(&mut out, "AbstandXmm", "0.00");
    push_kv(&mut out, "AbstandXmmBasis", "0.00");
    push_kv(&mut out, "AbstandYmm", "0.00");
    push_kv(&mut out, "AbstandXMaschen", "0.00");
    push_kv(&mut out, "AbstandXMaschenBasis", "0.00");
    push_kv(&mut out, "AbstandYMaschen", "0.00");
    push_kv(&mut out, "AbstandYBezugslinie", "0");
    push_kv(&mut out, "AbstandHaelften", "0");
    push_kv(&mut out, "Z-Order", "0");

    // Emit left lines ([LinienLinks]) and mirrored right lines ([LinienRechts])
    let write_side = |out: &mut String, side_header: &str, tag_offset: i32| {
        out.push_str(side_header);
        out.push_str(CRLF);
        let mut idx = 1i32;

        if piece.rib_rows > 0 {
            out.push_str(&format!("[Kante] = {}", idx));
            out.push_str(CRLF);
            push_kv(out, "GuidId", &new_stoll_guid());
            push_kv(out, "TagID", &(tag_offset + idx).to_string());
            push_kv(out, "Breite", "0.00");
            push_kv(out, "Höhe", &fmt_f2(piece.rib_height_cm * 10.0));
            push_kv(out, "NadelZahl", "0");
            push_kv(out, "Reihen", &piece.rib_rows.to_string());
            push_kv(out, "Gruppe", "0");
            push_kv(out, "Kommentar", "Lastik");
            push_kv(out, "Funktion", &LineFunction::BaseLine.to_stoll_id().to_string());
            push_kv(out, "UserSetFunction", "1");
            push_kv(out, "StufungX", "0");
            push_kv(out, "StufungY", &piece.rib_rows.to_string());
            push_kv(out, "StufungFaktor", "1");
            push_kv(out, "RestX", "0");
            push_kv(out, "RestY", "0");
            push_kv(out, "KurvenForm", "0");
            idx += 1;
        }

        for edge in &piece.edges {
            out.push_str(&format!("[Kante] = {}", idx));
            out.push_str(CRLF);
            push_kv(out, "GuidId", &new_stoll_guid());
            push_kv(out, "TagID", &(tag_offset + idx).to_string());
            push_kv(out, "Breite", &fmt_f2(edge.dx_cm * 10.0));
            push_kv(out, "Höhe", &fmt_f2(edge.dy_cm * 10.0));
            push_kv(out, "NadelZahl", &edge.stitches.to_string());
            push_kv(out, "Reihen", &edge.rows.to_string());
            push_kv(out, "Gruppe", "0");
            push_kv(out, "Kommentar", &edge.name);
            push_kv(out, "Funktion", &edge.function.to_stoll_id().to_string());
            push_kv(out, "UserSetFunction", "1");

            let (sx, sy, sf) = if let Some(first_step) = edge.steps.first() {
                (
                    first_step.delta_stitches.abs(),
                    first_step.rows as i32,
                    first_step.repeat as i32,
                )
            } else {
                (0, edge.rows as i32, 1)
            };
            push_kv(out, "StufungX", &sx.to_string());
            push_kv(out, "StufungY", &sy.to_string());
            push_kv(out, "StufungFaktor", &sf.to_string());
            push_kv(out, "RestX", "0");
            push_kv(out, "RestY", "0");
            push_kv(
                out,
                "KurvenForm",
                &edge.curve_type.to_stoll_kurven_form().to_string(),
            );

            // Emit real Stoll M1plus [Mindern] + [ModuleArt] (SHX 0.36 compliant) when a raglan module is assigned
            if let Some(ref rm) = edge.raglan_module {
                push_kv(out, "DefaultMindern", "Nein");
                out.push_str("[Mindern]");
                out.push_str(CRLF);
                push_kv(out, "FuerAlleStrickarten", "0");
                push_kv(out, "SofortAusfuehren", &rm.execute_mode.to_string());
                push_kv(out, "AnzahlMaschen", &rm.step_stitches.to_string());
                push_kv(
                    out,
                    "ModulFarbeVerwenden",
                    if rm.use_module_color { "Ja" } else { "Nein" },
                );
                out.push_str(&format!("[ModuleArt] = {}", rm.structure_id));
                out.push_str(CRLF);
                push_kv(out, "ID", &rm.stoll_guid);
                push_kv(out, "Breite", &rm.width_needles.to_string());
                push_kv(out, "AbkettelGrenze", "0");
                push_kv(out, "MinderPosition", &rm.position.to_string());
                push_kv(out, "FairIsleStatus", &rm.fair_isle_status.to_string());
                push_kv(out, "FillGuid", "{00000000-0000-0000-0000-000000000000}");
                push_kv(out, "BorderOptGuid", "{00000000-0000-0000-0000-000000000000}");
                push_kv(out, "BorderWidthLeft", "0");
                push_kv(out, "BorderWidthRight", "0");
                push_kv(out, "BorderWidthUp", "0");
                push_kv(out, "BorderWidthDown", "0");
            }

            idx += 1;
        }
    };

    write_side(&mut out, "[LinienLinks]", 100);
    write_side(&mut out, "[LinienRechts]", 200);

    // Optional [Element] = 2 for Neckline cutout (ArtTagId = 2)
    if piece.neckline_width_cm > 0.5 && piece.neckline_depth_cm > 0.5 {
        let neck_w_st =
            ((piece.neckline_width_cm / 2.0) * (project.body_density.stitches_per_10cm / 10.0))
                .round() as i32;
        let neck_d_rows =
            (piece.neckline_depth_cm * (project.body_density.rows_per_10cm / 10.0)).round() as u32;
        let neck_d_rows = if neck_d_rows % 2 == 1 {
            neck_d_rows + 1
        } else {
            neck_d_rows.max(2)
        };
        let total_r = piece_total_rows(piece);
        let y_offset = total_r.saturating_sub(neck_d_rows);

        out.push_str("[Element] = 2");
        out.push_str(CRLF);
        push_kv(&mut out, "Name", "Yaka Kesimi");
        push_kv(&mut out, "GuidId", &new_stoll_guid());
        push_kv(&mut out, "ElementTagId", "2");
        push_kv(&mut out, "ArtTagId", "2");
        push_kv(&mut out, "Versteckt", "0");
        push_kv(&mut out, "Template", "0");
        push_kv(&mut out, "Gespiegelt", "1");
        push_kv(&mut out, "SpiegelVersatz", "0");
        push_kv(&mut out, "AnfangsBreite", &fmt_f2((neck_w_st * 2) as f64));
        push_kv(&mut out, "AbstandYMaschen", &fmt_f2(y_offset as f64));
        out.push_str("[LinienLinks]");
        out.push_str(CRLF);
        out.push_str("[Kante] = 1");
        out.push_str(CRLF);
        push_kv(&mut out, "GuidId", &new_stoll_guid());
        push_kv(&mut out, "TagID", "301");
        push_kv(&mut out, "Breite", &fmt_f2((piece.neckline_width_cm / 2.0) * 10.0));
        push_kv(&mut out, "Höhe", &fmt_f2(piece.neckline_depth_cm * 10.0));
        push_kv(&mut out, "NadelZahl", &neck_w_st.to_string());
        push_kv(&mut out, "Reihen", &neck_d_rows.to_string());
        push_kv(&mut out, "Kommentar", &piece.neckline_style);
        push_kv(
            &mut out,
            "Funktion",
            &LineFunction::Narrowing.to_stoll_id().to_string(),
        );
        push_kv(&mut out, "KurvenForm", "1");
    }

    out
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

/// Render a minimal valid 64x64 24-bit Windows BMP silhouette thumbnail for Stoll `/MusterBitmap`.
fn render_preview_bmp(piece: &ShapePiece) -> Vec<u8> {
    let w: u32 = 64;
    let h: u32 = 64;
    let row_stride = ((w * 3 + 3) / 4) * 4;
    let pixel_size = row_stride * h;
    let file_size = 54 + pixel_size;

    let mut bmp = Vec::with_capacity(file_size as usize);
    // BITMAPFILEHEADER (14 bytes)
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&file_size.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER (40 bytes)
    bmp.extend_from_slice(&40u32.to_le_bytes());
    bmp.extend_from_slice(&(w as i32).to_le_bytes());
    bmp.extend_from_slice(&(h as i32).to_le_bytes());
    bmp.extend_from_slice(&1u16.to_le_bytes());
    bmp.extend_from_slice(&24u16.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&pixel_size.to_le_bytes());
    bmp.extend_from_slice(&2835i32.to_le_bytes());
    bmp.extend_from_slice(&2835i32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes());

    let total_r = piece_total_rows(piece).max(1) as f64;
    let max_n = piece_max_needles(piece).max(1) as f64;

    // Build simple width profile across y in [0, h)
    for py in 0..h {
        let mut row_bytes = vec![0xFFu8; row_stride as usize];
        let y_ratio = (py as f64) / (h as f64);
        let cur_r = y_ratio * total_r;

        // Interpolate half-width at cur_r
        let mut w_at_r = piece.base_stitches as f64;
        let mut acc_r = piece.rib_rows as f64;
        if cur_r > acc_r {
            let mult = if piece.symmetric { 2.0 } else { 1.0 };
            for edge in &piece.edges {
                let er = edge.rows as f64;
                if cur_r <= acc_r + er && er > 0.0 {
                    let frac = (cur_r - acc_r) / er;
                    w_at_r += (edge.stitches as f64) * mult * frac;
                    break;
                } else {
                    w_at_r += (edge.stitches as f64) * mult;
                    acc_r += er;
                }
            }
        }
        let half_px = ((w_at_r / max_n) * (w as f64 * 0.42)).clamp(2.0, 28.0) as i32;
        let cx = (w / 2) as i32;
        for px in (cx - half_px).max(0)..=(cx + half_px).min(w as i32 - 1) {
            let off = (px as usize) * 3;
            if py < 6 {
                // Rib tint (light coral BGR)
                row_bytes[off] = 0xD0;
                row_bytes[off + 1] = 0xDD;
                row_bytes[off + 2] = 0xFA;
            } else {
                // Cobalt tint (BGR)
                row_bytes[off] = 0xEB;
                row_bytes[off + 1] = 0x63;
                row_bytes[off + 2] = 0x25;
            }
        }
        bmp.extend_from_slice(&row_bytes);
    }
    bmp
}

/// Package a `ShapePiece` into a real Stoll M1plus `.shp` OLE2 CFB v3 binary file.
pub fn export_piece_to_shp_bytes(
    project: &KnitProject,
    piece: &ShapePiece,
) -> Result<Vec<u8>, ShpError> {
    let form_text = serialize_piece_to_form_text(project, piece);
    let form_bytes = encode_utf16le(&form_text);
    let bmp_bytes = render_preview_bmp(piece);

    let cursor = Cursor::new(Vec::new());
    let mut comp =
        cfb::CompoundFile::create_with_version(cfb::Version::V3, cursor).map_err(|e| ShpError::Ole(e.to_string()))?;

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

/// Parse a Stoll `.shp` / `.shv` OLE2 Compound File from raw bytes.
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
    let mut base_stitches = 200.0_f64;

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
                           Option<RaglanAssignment>,
                       )>,
                       edges: &mut Vec<ShapeEdge>,
                       rib_h: &mut f64,
                       elem_art: i32,
                       neck_w: &mut f64,
                       neck_d: &mut f64,
                       dens: &GaugeDensity| {
        if let Some((cname, w_mm, h_mm, st, rows, func, kform, mut raglan_mod)) = kante_opt.take() {
            if elem_art == 2 {
                *neck_w = (w_mm / 10.0) * 2.0;
                *neck_d = h_mm / 10.0;
                return;
            }
            if func == LineFunction::BaseLine || cname.to_lowercase().contains("lastik") {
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
            let dx_cm = if w_mm.abs() > 0.01 {
                w_mm / 10.0
            } else {
                (st as f64) / (dens.stitches_per_10cm / 10.0).max(0.1)
            };
            let dy_cm = if h_mm > 0.01 {
                h_mm / 10.0
            } else {
                (rows as f64) / (dens.rows_per_10cm / 10.0).max(0.1)
            };
            let curve_type = match kform {
                1 => CurveType::JCurve,
                2 => CurveType::ReverseJ,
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
                stitches: st,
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
            // Child sections of [Kante] do NOT flush active_kante
            if line.starts_with("[Mindern]") {
                in_mindern = true;
                in_mindern_mod = false;
                if let Some(ref mut k) = active_kante {
                    if k.7.is_none() {
                        k.7 = Some(RaglanAssignment {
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
                            if let Some(ref mut rm) = k.7 {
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
                active_kante = Some((String::new(), 0.0, 0.0, 0, 0, LineFunction::None, 0, None));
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
                    "AnfangsBreite" if current_element_art == 1 => {
                        if let Ok(v) = val.parse::<f64>() {
                            base_stitches = v;
                        }
                    }
                    _ => {}
                }
            } else if in_mindern_mod {
                if let Some(ref mut kante) = active_kante {
                    if let Some(ref mut rm) = kante.7 {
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
                    if let Some(ref mut rm) = kante.7 {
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
                        _ => {}
                    }
                }
            }
        }
    }

    flush_kante(
        &mut active_kante,
        &mut edges,
        &mut rib_height_cm,
        current_element_art,
        &mut neckline_width_cm,
        &mut neckline_depth_cm,
        &density,
    );

    let base_width_cm =
        ((base_stitches / (density.stitches_per_10cm / 10.0).max(0.1)) * 100.0).round() / 100.0;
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
        base_stitches: base_stitches.round() as u32,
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
    let mut csv = String::from("Cizgi,Bolge,Adim_Tekrar,May_Degisim,Sira,Kapama,Fonksiyon,En_cm,Boy_cm\n");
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

        // Right contour going up
        pts.push((cx + cur_x, cur_y));
        cur_y += piece.rib_height_cm * 10.0;
        pts.push((cx + cur_x, cur_y));
        for edge in &piece.edges {
            cur_x += edge.dx_cm * 10.0;
            cur_y += edge.dy_cm * 10.0;
            pts.push((cx + cur_x, cur_y));
        }
        // Left contour mirrored going down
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

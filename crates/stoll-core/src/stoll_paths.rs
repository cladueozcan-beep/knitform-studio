use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::math::grade_piece_for_size;
use crate::model::KnitProject;
use crate::shp_io::{export_piece_to_shp_bytes, ShpError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct M1plusDetectResult {
    pub found: bool,
    pub version: Option<String>,
    pub m1plus_root: Option<String>,
    pub form_dir: Option<String>,
    pub default_export_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedFileInfo {
    pub filename: String,
    pub full_path: String,
    pub piece_name: String,
    pub size: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchExportReport {
    pub target_dir: String,
    pub files: Vec<ExportedFileInfo>,
    pub total_files: usize,
    pub total_bytes: usize,
}

fn parse_version_tuple(name: &str) -> Vec<u32> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u32>().ok())
        .collect()
}

/// Detect installed Stoll M1plus `Form` directory across common Windows installation roots
/// (picking the newest installed M1plus version, e.g. `9.x` > `8.0.022` > `7.x`).
/// Falls back to a clean local `KnitForm_SHP` export folder when M1plus is not installed.
pub fn detect_m1plus_form_dir() -> M1plusDetectResult {
    let candidate_bases = [
        r"D:\Stoll\M1plus",
        r"C:\Stoll\M1plus",
        r"E:\Stoll\M1plus",
        r"C:\ProgramData\Stoll\M1plus",
        r"C:\Program Files\Stoll\M1plus",
        r"C:\Program Files (x86)\Stoll\M1plus",
        r"D:\Stoll\M1",
        r"C:\Stoll\M1",
    ];

    let mut best: Option<(Vec<u32>, String, PathBuf, PathBuf)> = None;

    for base_str in candidate_bases {
        let base = Path::new(base_str);
        if !base.is_dir() {
            continue;
        }
        // Case 1: direct Form subfolder under base
        let direct_form = base.join("Form");
        if direct_form.is_dir() {
            let ver = vec![0];
            if best.as_ref().map(|b| ver > b.0).unwrap_or(true) {
                best = Some((
                    ver,
                    base.file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "M1plus".into()),
                    base.to_path_buf(),
                    direct_form,
                ));
            }
        }
        // Case 2: versioned subfolders e.g. D:\Stoll\M1plus\8.0.022\Form
        if let Ok(entries) = std::fs::read_dir(base) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let form_sub = p.join("Form");
                if form_sub.is_dir() {
                    let ver_name = entry.file_name().to_string_lossy().to_string();
                    let ver_key = parse_version_tuple(&ver_name);
                    if best.as_ref().map(|b| ver_key >= b.0).unwrap_or(true) {
                        best = Some((ver_key, ver_name, p, form_sub));
                    }
                }
            }
        }
    }

    if let Some((_, ver, root, form_dir)) = best {
        let form_str = form_dir.to_string_lossy().to_string();
        return M1plusDetectResult {
            found: true,
            version: Some(ver),
            m1plus_root: Some(root.to_string_lossy().to_string()),
            form_dir: Some(form_str.clone()),
            default_export_dir: form_str,
        };
    }

    // Fallback default directory (Desktop/KnitForm_SHP on Windows or HOME/KnitForm_SHP)
    let fallback = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .map(|h| {
            let desktop = PathBuf::from(&h).join("Desktop");
            if desktop.is_dir() {
                desktop.join("KnitForm_SHP")
            } else {
                PathBuf::from(h).join("KnitForm_SHP")
            }
        })
        .unwrap_or_else(|_| PathBuf::from("KnitForm_SHP"));

    M1plusDetectResult {
        found: false,
        version: None,
        m1plus_root: None,
        form_dir: None,
        default_export_dir: fallback.to_string_lossy().to_string(),
    }
}

fn sanitize_filename_token(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Atomically save a single `.shp` byte buffer to disk (`.tmp` -> rename).
pub fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> Result<(), ShpError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("shp.tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Batch export all visible pieces of a project into `target_dir` as genuine Stoll OLE2 CFB v3 `.shp` files.
/// If `all_sizes` is true, grades and exports every size in `project.sizes` (e.g. S, M, L, XL) into subfolders or named files.
pub fn batch_export_project_shp(
    project: &KnitProject,
    target_dir: impl AsRef<Path>,
    all_sizes: bool,
) -> Result<BatchExportReport, ShpError> {
    let dir = target_dir.as_ref();
    std::fs::create_dir_all(dir)?;

    let proj_tok = sanitize_filename_token(&project.name);
    let max_step = project.machine.max_narrowing_step;

    let size_list: Vec<_> = if all_sizes && !project.sizes.is_empty() {
        project.sizes.clone()
    } else {
        let active = project
            .sizes
            .iter()
            .find(|s| s.code == project.active_size)
            .cloned()
            .unwrap_or_else(|| crate::model::SizeGradeSpec {
                code: project.active_size.clone(),
                width_delta_cm: 0.0,
                length_delta_cm: 0.0,
                armhole_delta_cm: 0.0,
                sleeve_len_delta_cm: 0.0,
                neck_width_delta_cm: 0.0,
            });
        vec![active]
    };

    let mut files = Vec::new();
    let mut total_bytes = 0usize;

    for sz in &size_list {
        let sz_tok = sanitize_filename_token(&sz.code);
        for piece in &project.pieces {
            if !piece.visible {
                continue;
            }
            let graded = grade_piece_for_size(
                piece,
                sz,
                &project.body_density,
                &project.rib_density,
                max_step,
            );
            let mut sized_project = project.clone();
            sized_project.active_size = sz.code.clone();

            let bytes = export_piece_to_shp_bytes(&sized_project, &graded)?;
            let piece_tok = sanitize_filename_token(&piece.id);
            let filename = format!("{}_{}_{}.shp", proj_tok, piece_tok, sz_tok);
            let full_path = dir.join(&filename);
            write_atomic_bytes(&full_path, &bytes)?;

            total_bytes += bytes.len();
            files.push(ExportedFileInfo {
                filename,
                full_path: full_path.to_string_lossy().to_string(),
                piece_name: piece.name.clone(),
                size: sz.code.clone(),
                size_bytes: bytes.len(),
            });
        }
    }

    Ok(BatchExportReport {
        target_dir: dir.to_string_lossy().to_string(),
        total_files: files.len(),
        total_bytes,
        files,
    })
}

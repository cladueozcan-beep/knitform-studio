pub mod math;
pub mod model;
pub mod ollama;
pub mod raglan_catalog;
pub mod shp_io;
pub mod stoll_paths;
pub mod templates;

#[cfg(test)]
mod tests {
    use super::math::{
        compute_edge_steps, estimate_production, grade_piece_for_size, validate_project,
    };
    use super::model::{CurveType, KnitMode, LineFunction};
    use super::ollama::{run_agent, AgentRequest, AgentRole};
    use super::raglan_catalog::find_raglan_module;
    use super::shp_io::{
        export_piece_to_csv, export_piece_to_shp_bytes, export_project_to_dxf, import_shp_bytes,
    };
    use super::stoll_paths::{batch_export_project_shp, detect_m1plus_form_dir};
    use super::templates::create_template_project;

    #[test]
    fn test_curve_steps_exact_closure() {
        for curve in [
            CurveType::Straight,
            CurveType::JCurve,
            CurveType::ReverseJ,
            CurveType::SCurve,
            CurveType::DoubleRaglan,
        ] {
            let steps = compute_edge_steps(-28, 120, curve, 0.6, LineFunction::Narrowing, 3);
            let sum_x: i32 = steps.iter().map(|s| s.repeat as i32 * s.delta_stitches).sum();
            let sum_y: u32 = steps.iter().map(|s| s.repeat * s.rows).sum();
            assert_eq!(sum_x, -28, "Exact X closure failed for {:?}", curve);
            assert_eq!(sum_y, 120, "Exact Y closure failed for {:?}", curve);
        }
    }

    #[test]
    fn test_shp_ole2_cfb_roundtrip_ff_and_kw() {
        for tpl in ["ff_crewneck", "ff_raglan", "kw_raglan"] {
            let project = create_template_project(tpl);
            let piece = &project.pieces[0];

            let shp_bytes = export_piece_to_shp_bytes(&project, piece)
                .expect("Failed to export OLE2 CFB v3 .shp");
            // OLE2 magic header D0 CF 11 E0 A1 B1 1A E1
            assert_eq!(
                &shp_bytes[0..8],
                &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1],
                "Output must be a genuine OLE2 Compound File Binary"
            );

            let imported = import_shp_bytes(&shp_bytes).expect("Failed to parse .shp back");
            assert_eq!(imported.piece.name, piece.name);
            assert_eq!(imported.piece.edges.len(), piece.edges.len());
            assert_eq!(imported.gauge_e, project.machine.gauge_e);
            if tpl == "kw_raglan" {
                assert_eq!(imported.mode, KnitMode::KnitAndWear);
            }
        }
    }

    #[test]
    fn test_shp_raglan_module_mindern_roundtrip() {
        let mut project = create_template_project("ff_raglan");
        let mut custom_rm = find_raglan_module("m1_dj_standard")
            .expect("double jersey M1plus module exists")
            .to_assignment();
        custom_rm.width_needles = 10;
        custom_rm.step_stitches = 2;
        custom_rm.position = 2;
        project.pieces[0].edges[1].raglan_module = Some(custom_rm.clone());

        let bytes = export_piece_to_shp_bytes(&project, &project.pieces[0]).unwrap();
        let imported = import_shp_bytes(&bytes).unwrap();
        let rm = imported.piece.edges[1]
            .raglan_module
            .as_ref()
            .expect("M1plus [Mindern] raglan module must survive .shp roundtrip");
        assert_eq!(rm.stoll_guid, custom_rm.stoll_guid);
        assert_eq!(rm.module_id, "m1_dj_standard");
        assert_eq!(rm.structure_id, 1);
        assert_eq!(rm.width_needles, 10);
        assert_eq!(rm.step_stitches, 2);
        assert_eq!(rm.position, 2);
    }

    #[test]
    fn test_grading_and_qa_and_exports() {
        let project = create_template_project("ff_crewneck");
        let issues = validate_project(&project);
        assert!(
            issues.iter().all(|i| i.severity != super::model::QaSeverity::Error),
            "Default FF template should have zero fatal QA errors: {:?}",
            issues
        );

        let est = estimate_production(&project);
        assert!(est.estimated_grams > 50.0);
        assert!(est.needle_bed_pct > 0.0 && est.needle_bed_pct <= 100.0);

        let xl = project.sizes.last().unwrap();
        let graded_front = grade_piece_for_size(
            &project.pieces[0],
            xl,
            &project.body_density,
            &project.rib_density,
            3,
        );
        assert!(graded_front.base_width_cm > project.pieces[0].base_width_cm);

        let csv = export_piece_to_csv(&project.pieces[0]);
        assert!(csv.contains("Cizgi,Bolge"));

        let dxf = export_project_to_dxf(&project);
        assert!(dxf.contains("ENTITIES") && dxf.contains("EOF"));
    }

    #[test]
    fn test_multi_agent_shaping_qa_and_grading() {
        let project = create_template_project("ff_crewneck");

        let resp_shape = run_agent(AgentRequest {
            prompt: "Ön yaka derinliğini 2 cm derinleştir".into(),
            agent: Some(AgentRole::ShapingEngineer),
            ollama_url: Some("http://127.0.0.1:19999".into()), // force deterministic path in unit test
            model: None,
            project: project.clone(),
        });
        let proposed = resp_shape.proposed_project.expect("Should propose a diff");
        assert!(proposed.pieces[0].neckline_depth_cm > project.pieces[0].neckline_depth_cm);

        let resp_grade = run_agent(AgentRequest {
            prompt: "Otomatik serile ve yaka bandını dengele".into(),
            agent: Some(AgentRole::GradingFit),
            ollama_url: Some("http://127.0.0.1:19999".into()),
            model: None,
            project: project.clone(),
        });
        assert!(resp_grade.proposed_project.is_some());

        let resp_cost = run_agent(AgentRequest {
            prompt: "Gramaj ve süre hesapla".into(),
            agent: Some(AgentRole::ProductionCost),
            ollama_url: Some("http://127.0.0.1:19999".into()),
            model: None,
            project,
        });
        assert!(resp_cost.reply.contains("gramajı"));
    }

    #[test]
    fn test_batch_export_all_pieces_and_sizes() {
        let det = detect_m1plus_form_dir();
        assert!(!det.default_export_dir.is_empty());

        let project = create_template_project("ff_raglan");
        let tmp_dir = std::env::temp_dir().join("knitform_batch_test_shp");
        let _ = std::fs::remove_dir_all(&tmp_dir);

        // 1. Active size only (4 pieces)
        let rep1 = batch_export_project_shp(&project, &tmp_dir, false).unwrap();
        assert_eq!(rep1.total_files, 4);
        for f in &rep1.files {
            let bytes = std::fs::read(&f.full_path).unwrap();
            assert_eq!(&bytes[0..8], &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
            let parsed = import_shp_bytes(&bytes).unwrap();
            assert_eq!(parsed.piece.name, f.piece_name);
        }

        // 2. All sizes (4 pieces x 4 sizes = 16 .shp files)
        let rep_all = batch_export_project_shp(&project, &tmp_dir, true).unwrap();
        assert_eq!(rep_all.total_files, 16);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_stoll_m1plus_strict_contour_and_bitmap() {
        use std::io::{Cursor, Read};

        for tpl in ["ff_crewneck", "ff_raglan", "ff_vneck", "kw_raglan"] {
            let project = create_template_project(tpl);
            for piece in &project.pieces {
                let shp_bytes = export_piece_to_shp_bytes(&project, piece).unwrap();
                let mut comp = cfb::CompoundFile::open(Cursor::new(&shp_bytes)).unwrap();

                // 1. Verify /Form stream UTF-16LE without BOM & strict Stoll M1plus SHX 0.36 schema
                let mut form_raw = Vec::new();
                comp.open_stream("/Form").unwrap().read_to_end(&mut form_raw).unwrap();
                assert!(
                    !(form_raw.len() >= 2 && form_raw[0] == 0xFF && form_raw[1] == 0xFE),
                    "Stoll M1plus /Form stream must not have UTF-16LE BOM"
                );
                let form_text = super::shp_io::decode_utf16le(&form_raw).unwrap();

                assert!(form_text.starts_with("[Form] = 0\r\n"), "Must start with [Form] = 0");
                assert!(form_text.contains("Version = M1 SHX-Version 0.36\r\n"));
                assert!(form_text.contains("EingabeFormat = Raster\r\n"));
                assert!(form_text.contains("EingabeDisplayFormat = mm\r\n"));
                assert!(form_text.contains("FormAnfangType = 2\r\n"));
                assert!(form_text.contains("Gespiegelt = 1\r\n"));
                assert!(form_text.contains("AbstandYBezugslinie = 1\r\n"));
                assert!(
                    !form_text.contains("[LinienRechts]"),
                    "Mirrored element must not emit [LinienRechts]"
                );
                assert!(form_text.contains("ParamGuidId = {"));
                assert!(form_text.contains("GroupStart = nein\r\n"));

                // Verify Element 1 contour closure (sum NadelZahl == 0, total Reihen > 0) and monotonic TagIDs
                let mut cur_el = 0i32;
                let mut in_kante = false;
                let mut el1_sum_x = 0i32;
                let mut el1_sum_y = 0i32;
                let mut el2_sum_x = 0i32;
                let mut el2_has_lines = false;
                let mut max_tag = 0i32;
                let mut last_linien_tag = 0i32;

                for raw_line in form_text.lines() {
                    let line = raw_line.trim();
                    if let Some(rest) = line.strip_prefix("[Element] = ") {
                        cur_el = rest.parse().unwrap_or(0);
                        in_kante = false;
                    } else if line.starts_with("[Kante] = ") {
                        in_kante = true;
                        if cur_el == 2 {
                            el2_has_lines = true;
                        }
                    } else if line.starts_with('[') {
                        in_kante = false;
                    } else if let Some((k, v)) = line.split_once('=') {
                        let key = k.trim();
                        let val = v.trim();
                        if key == "LastLinienTagId" {
                            last_linien_tag = val.parse().unwrap_or(0);
                        } else if key == "TagID" {
                            let tid: i32 = val.parse().unwrap_or(0);
                            assert!(tid > max_tag, "TagID must be strictly monotonic: {tid} <= {max_tag}");
                            max_tag = tid;
                        } else if in_kante && key == "NadelZahl" {
                            let n: i32 = val.parse().unwrap_or(0);
                            if cur_el == 1 {
                                el1_sum_x += n;
                            } else if cur_el == 2 {
                                el2_sum_x += n;
                            }
                        } else if in_kante && key == "Reihen" && cur_el == 1 {
                            el1_sum_y += val.parse::<i32>().unwrap_or(0);
                        }
                    }
                }

                assert_eq!(
                    el1_sum_x, 0,
                    "Element 1 contour must close back to center axis x=0 for {tpl}/{}",
                    piece.name
                );
                assert!(
                    el1_sum_y > 0,
                    "Element 1 must have positive row height for {tpl}/{}",
                    piece.name
                );
                if el2_has_lines {
                    assert_eq!(
                        el2_sum_x, 0,
                        "Element 2 neckline contour must close back to x=0 for {tpl}/{}",
                        piece.name
                    );
                }
                assert_eq!(
                    last_linien_tag, max_tag,
                    "LastLinienTagId must match max TagID"
                );

                // 2. Verify /MusterBitmap is Stoll raw BGRX [u32 w][u32 h=202][w*h*4] (NOT Windows BM header)
                let mut bmp = Vec::new();
                comp.open_stream("/MusterBitmap")
                    .unwrap()
                    .read_to_end(&mut bmp)
                    .unwrap();
                assert!(bmp.len() > 8);
                assert_ne!(&bmp[0..2], b"BM", "/MusterBitmap must be raw Stoll BGRX, not BMP");
                let bw = u32::from_le_bytes([bmp[0], bmp[1], bmp[2], bmp[3]]);
                let bh = u32::from_le_bytes([bmp[4], bmp[5], bmp[6], bmp[7]]);
                assert_eq!(bh, 202, "Stoll /MusterBitmap height should be 202");
                assert_eq!(
                    bmp.len(),
                    8 + (bw * bh * 4) as usize,
                    "/MusterBitmap byte length must equal 8 + w*h*4"
                );
            }
        }
    }
}

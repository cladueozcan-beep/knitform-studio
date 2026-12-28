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
}

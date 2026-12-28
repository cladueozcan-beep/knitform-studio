use crate::model::RaglanAssignment;
use serde::{Deserialize, Serialize};

/// Authentic Stoll M1plus `[Mindern]` / `[Narrowing multistage]` raglan module catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaglanModuleDef {
    pub id: String,
    pub stoll_guid: String,
    pub name_tr: String,
    pub m1_name: String,
    /// Stoll M1plus `[ModuleArt]` knitting structure slot (`0..=12`).
    pub structure_id: i32,
    pub structure_group: String,
    pub structure_label: String,
    pub is_multistage: bool,
    pub is_kw: bool,
    pub default_width_needles: u32,
    pub default_step_stitches: u32,
    /// `0` = Kenardan (Dışa), `1` = İçten (İçe), `2` = Ortalanmış
    pub default_position: i32,
    /// Schematic SVG diagram key for visual-first UI picker.
    pub diagram_kind: String,
}

impl RaglanModuleDef {
    pub fn to_assignment(&self) -> RaglanAssignment {
        RaglanAssignment {
            module_id: self.id.clone(),
            stoll_guid: self.stoll_guid.clone(),
            module_name: self.name_tr.clone(),
            structure_id: self.structure_id,
            width_needles: self.default_width_needles,
            step_stitches: self.default_step_stitches,
            position: self.default_position,
            fair_isle_status: if self.is_multistage { 1 } else { 0 },
            execute_mode: 0,
            use_module_color: true,
        }
    }
}

/// Complete built-in Stoll M1plus Reglan (`[Mindern]`) module catalog.
/// Uses verified Stoll M1plus database GUIDs for core single/double jersey modules
/// and standard M1plus structure slots (`0..=12`).
pub fn list_m1plus_raglan_modules() -> Vec<RaglanModuleDef> {
    vec![
        RaglanModuleDef {
            id: "m1_sj_lr_separate".into(),
            stoll_guid: "{D52E8466-70AD-11D3-BE0D-00A0C9ECEF97}".into(),
            name_tr: "L-R Ayrı Aktarım".into(),
            m1_name: "L-R separate transfer (Structure single jersey)".into(),
            structure_id: 0,
            structure_group: "tekplaka".into(),
            structure_label: "Strüktür Tekplaka".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 8,
            default_step_stitches: 1,
            default_position: 1,
            diagram_kind: "lr_separate".into(),
        },
        RaglanModuleDef {
            id: "m1_sj_lr_combined".into(),
            stoll_guid: "{70037774-DA09-11D3-BE14-00A0C9D4B941}".into(),
            name_tr: "L-R Birlikte Aktarım".into(),
            m1_name: "L-R combined transfer (Structure single jersey)".into(),
            structure_id: 0,
            structure_group: "tekplaka".into(),
            structure_label: "Strüktür Tekplaka".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 8,
            default_step_stitches: 2,
            default_position: 1,
            diagram_kind: "lr_combined".into(),
        },
        RaglanModuleDef {
            id: "m1_sj_deck_2".into(),
            stoll_guid: "{D52E8468-70AD-11D3-BE0D-00A0C9ECEF97}".into(),
            name_tr: "2'li Moda Kapak".into(),
            m1_name: "Fashioning 2-needle deck (Single jersey)".into(),
            structure_id: 0,
            structure_group: "tekplaka".into(),
            structure_label: "Strüktür Tekplaka".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 6,
            default_step_stitches: 2,
            default_position: 0,
            diagram_kind: "deck_2".into(),
        },
        RaglanModuleDef {
            id: "m1_sj_deck_3".into(),
            stoll_guid: "{D52E8469-70AD-11D3-BE0D-00A0C9ECEF97}".into(),
            name_tr: "3'lü Geniş Reglan".into(),
            m1_name: "Fashioning 3-needle wide (Single jersey)".into(),
            structure_id: 0,
            structure_group: "tekplaka".into(),
            structure_label: "Strüktür Tekplaka".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 10,
            default_step_stitches: 3,
            default_position: 0,
            diagram_kind: "deck_3".into(),
        },
        RaglanModuleDef {
            id: "m1_dj_standard".into(),
            stoll_guid: "{D52E8467-70AD-11D3-BE0D-00A0C9ECEF97}".into(),
            name_tr: "Çift Plaka Standart".into(),
            m1_name: "Standard (Structure double jersey)".into(),
            structure_id: 1,
            structure_group: "ciftplaka".into(),
            structure_label: "Strüktür Dolu İğne".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 8,
            default_step_stitches: 1,
            default_position: 1,
            diagram_kind: "double_jersey".into(),
        },
        RaglanModuleDef {
            id: "m1_dj_rib_1x1".into(),
            stoll_guid: "{D52E8471-70AD-11D3-BE0D-00A0C9ECEF97}".into(),
            name_tr: "1×1 Rib / Selanik".into(),
            m1_name: "1x1 Rib / Full Cardigan Narrowing".into(),
            structure_id: 1,
            structure_group: "ciftplaka".into(),
            structure_label: "Strüktür Dolu İğne".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 8,
            default_step_stitches: 2,
            default_position: 1,
            diagram_kind: "rib_narrow".into(),
        },
        RaglanModuleDef {
            id: "m1_jac_full".into(),
            stoll_guid: "{8B1F3021-41D2-11D4-BE55-00A0C9ECEF97}".into(),
            name_tr: "Jakar Dolu Reglan".into(),
            m1_name: "Jacquard Full Narrowing (Jac-Dolu)".into(),
            structure_id: 2,
            structure_group: "jakar".into(),
            structure_label: "Jac-Dolu".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 6,
            default_step_stitches: 1,
            default_position: 1,
            diagram_kind: "jacquard".into(),
        },
        RaglanModuleDef {
            id: "m1_jac_pique".into(),
            stoll_guid: "{8B1F3022-41D2-11D4-BE55-00A0C9ECEF97}".into(),
            name_tr: "Jakar Pike Reglan".into(),
            m1_name: "Jacquard Pique Narrowing (Jac-Pike)".into(),
            structure_id: 3,
            structure_group: "jakar".into(),
            structure_label: "Jac-Pike".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 6,
            default_step_stitches: 1,
            default_position: 1,
            diagram_kind: "jacquard".into(),
        },
        RaglanModuleDef {
            id: "m1_mg_1x1".into(),
            stoll_guid: "{31BB46D0-D6F2-11D2-AE4D-0000F8081442}".into(),
            name_tr: "1×1 MG Multi-Gauge".into(),
            m1_name: "1x1-MG Narrowing Single Jersey".into(),
            structure_id: 6,
            structure_group: "mg".into(),
            structure_label: "1×1-MG Tekplaka".into(),
            is_multistage: false,
            is_kw: false,
            default_width_needles: 8,
            default_step_stitches: 2,
            default_position: 1,
            diagram_kind: "mg_1x1".into(),
        },
        RaglanModuleDef {
            id: "m1_multistage_fairisle".into(),
            stoll_guid: "{34FFFFF6-8C21-11D4-BE71-00A0C9ECEF97}".into(),
            name_tr: "Çok Kademeli (Reglan M)".into(),
            m1_name: "Narrowing Multistage / Fair Isle".into(),
            structure_id: 0,
            structure_group: "tekplaka".into(),
            structure_label: "Çok Kademeli Reglan M".into(),
            is_multistage: true,
            is_kw: false,
            default_width_needles: 10,
            default_step_stitches: 2,
            default_position: 2,
            diagram_kind: "multistage".into(),
        },
        RaglanModuleDef {
            id: "m1_kw_raglan_body".into(),
            stoll_guid: "{E4A11C10-9F02-11D5-BF11-00A0C9ECEF97}".into(),
            name_tr: "K&W Gövde Reglan".into(),
            m1_name: "k&w Body Raglan Transfer (L0/L1)".into(),
            structure_id: 0,
            structure_group: "kw".into(),
            structure_label: "Knit & Wear Gövde".into(),
            is_multistage: false,
            is_kw: true,
            default_width_needles: 6,
            default_step_stitches: 2,
            default_position: 1,
            diagram_kind: "kw_tubular".into(),
        },
        RaglanModuleDef {
            id: "m1_kw_raglan_sleeve".into(),
            stoll_guid: "{E4A11C11-9F02-11D5-BF11-00A0C9ECEF97}".into(),
            name_tr: "K&W Kol Reglan".into(),
            m1_name: "k&w Sleeve Raglan Sync Transfer".into(),
            structure_id: 0,
            structure_group: "kw".into(),
            structure_label: "Knit & Wear Kol".into(),
            is_multistage: false,
            is_kw: true,
            default_width_needles: 6,
            default_step_stitches: 2,
            default_position: 1,
            diagram_kind: "kw_tubular".into(),
        },
    ]
}

pub fn find_raglan_module(id_or_guid: &str) -> Option<RaglanModuleDef> {
    let needle = id_or_guid.trim().to_ascii_uppercase();
    list_m1plus_raglan_modules()
        .into_iter()
        .find(|m| m.id.to_ascii_uppercase() == needle || m.stoll_guid.to_ascii_uppercase() == needle)
}

pub fn default_ff_raglan_assignment() -> RaglanAssignment {
    list_m1plus_raglan_modules()
        .into_iter()
        .find(|m| m.id == "m1_sj_lr_combined")
        .unwrap()
        .to_assignment()
}

pub fn default_kw_raglan_assignment(is_sleeve: bool) -> RaglanAssignment {
    let id = if is_sleeve {
        "m1_kw_raglan_sleeve"
    } else {
        "m1_kw_raglan_body"
    };
    list_m1plus_raglan_modules()
        .into_iter()
        .find(|m| m.id == id)
        .unwrap()
        .to_assignment()
}

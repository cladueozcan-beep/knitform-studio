use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnitMode {
    FullyFashioned,
    KnitAndWear,
}

/// Stoll `.shp` `SchnittArt` enum values (1:1 with M1plus VecFormEditor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeCutType {
    Standard,
    KwBodyFront,
    KwBodyBack,
    KwSleeves,
    KwNeck,
}

impl ShapeCutType {
    pub fn to_stoll_id(self) -> i32 {
        match self {
            Self::Standard => -1,
            Self::KwBodyFront => 0,
            Self::KwBodyBack => 1,
            Self::KwSleeves => 2,
            Self::KwNeck => 4,
        }
    }

    pub fn from_stoll_id(id: i32) -> Self {
        match id {
            0 => Self::KwBodyFront,
            1 => Self::KwBodyBack,
            2 => Self::KwSleeves,
            4 => Self::KwNeck,
            _ => Self::Standard,
        }
    }
}

/// Stoll `.shp` `[Kante]` `Funktion` IDs (1:1 with M1plus VecFormEditor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineFunction {
    None,
    Narrowing,
    Widening,
    BindOff,
    FadeOut,
    Gore,
    BaseLine,
    ConnectionPoint,
}

impl LineFunction {
    pub fn to_stoll_id(self) -> i32 {
        match self {
            Self::None => 0,
            Self::Narrowing => 1,
            Self::Widening => 2,
            Self::BindOff => 3,
            Self::FadeOut => 4,
            Self::Gore => 5,
            Self::BaseLine => 8,
            Self::ConnectionPoint => 9,
        }
    }

    pub fn from_stoll_id(id: i32) -> Self {
        match id {
            1 => Self::Narrowing,
            2 => Self::Widening,
            3 => Self::BindOff,
            4 => Self::FadeOut,
            5 => Self::Gore,
            8 => Self::BaseLine,
            9 => Self::ConnectionPoint,
            _ => Self::None,
        }
    }

    pub fn label_tr(self) -> &'static str {
        match self {
            Self::None => "Düz",
            Self::Narrowing => "Daraltma / Reglan",
            Self::Widening => "Artırma",
            Self::BindOff => "Kapama / Remayöz",
            Self::FadeOut => "Kenar Düzeltme",
            Self::Gore => "Tik-Tak",
            Self::BaseLine => "Başlangıç",
            Self::ConnectionPoint => "K&W Bağlantı",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveType {
    Straight,
    JCurve,
    ReverseJ,
    SCurve,
    DoubleRaglan,
    TickTock,
}

impl CurveType {
    pub fn to_stoll_kurven_form(self) -> i32 {
        match self {
            Self::Straight => 0,
            Self::JCurve => 1,
            Self::ReverseJ => 2,
            Self::SCurve => 3,
            Self::DoubleRaglan => 1,
            Self::TickTock => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RibType {
    None,
    Rib1x1,
    Rib2x2,
    Tubular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceRole {
    Front,
    Back,
    SleeveLeft,
    SleeveRight,
    Collar,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GaugeDensity {
    pub base_mm: f64,
    pub stitches_per_10cm: f64,
    pub rows_per_10cm: f64,
    pub shrink_w_pct: f64,
    pub shrink_h_pct: f64,
}

impl Default for GaugeDensity {
    fn default() -> Self {
        Self {
            base_mm: 100.0,
            stitches_per_10cm: 42.0,
            rows_per_10cm: 58.0,
            shrink_w_pct: 2.5,
            shrink_h_pct: 3.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineProfile {
    pub brand: String,
    pub model: String,
    pub gauge_e: u32,
    pub max_needles: u32,
    pub max_narrowing_step: u32,
}

impl Default for MachineProfile {
    fn default() -> Self {
        Self {
            brand: "STOLL".into(),
            model: "CMS 530 HP".into(),
            gauge_e: 12,
            max_needles: 600,
            max_narrowing_step: 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepRow {
    pub repeat: u32,
    pub delta_stitches: i32,
    pub rows: u32,
    pub bind_off: u32,
    pub function: LineFunction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaglanAssignment {
    pub module_id: String,
    pub stoll_guid: String,
    pub module_name: String,
    /// Stoll `[ModuleArt]` structure slot (`0..=12`).
    pub structure_id: i32,
    /// Stoll `Breite` (daraltma genişliği, iğne).
    pub width_needles: u32,
    /// Stoll `AnzahlMaschen` (tek adımda aktarım iğnesi: 1, 2, 3).
    pub step_stitches: u32,
    /// Stoll `MinderPosition` (0=Kenar, 1=İç, 2=Orta).
    pub position: i32,
    /// Stoll `FairIsleStatus` (0=Normal Reglan, 1=Çok kademeli Reglan M).
    pub fair_isle_status: i32,
    /// Stoll `SofortAusfuehren` (0=Normal, 1=Hemen, 2=Gecikmeli).
    pub execute_mode: i32,
    /// Stoll `ModulFarbeVerwenden`.
    pub use_module_color: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapeEdge {
    pub id: String,
    pub name: String,
    /// Horizontal half-width change in cm (negative = inward/narrowing, positive = outward/widening).
    pub dx_cm: f64,
    /// Vertical height in cm (always >= 0).
    pub dy_cm: f64,
    /// Computed half-width stitch delta.
    pub stitches: i32,
    /// Computed course/row count.
    pub rows: u32,
    pub curve_type: CurveType,
    /// Curve depth intensity in [0.15, 0.95].
    pub curve_intensity: f64,
    pub function: LineFunction,
    /// Narrowing / transfer width in needles (e.g. 8).
    pub narrowing_width: u32,
    /// Edge fade-out / selvedge stitch count.
    pub fade_out_stitches: u32,
    /// Assigned Stoll M1plus `[Mindern]` raglan module (if this edge is a raglan/narrowing zone).
    #[serde(default)]
    pub raglan_module: Option<RaglanAssignment>,
    pub steps: Vec<StepRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapePiece {
    pub id: String,
    pub name: String,
    pub role: PieceRole,
    pub cut_type: ShapeCutType,
    /// Visual layer label: "FF", "L0", "L1", "Kol", "Yaka".
    pub layer: String,
    pub visible: bool,
    pub symmetric: bool,
    /// Full base width at bottom hem in cm.
    pub base_width_cm: f64,
    /// Base width in total needles (computed from density).
    pub base_stitches: u32,
    pub rib_type: RibType,
    pub rib_height_cm: f64,
    pub rib_rows: u32,
    /// Neckline cutout (optional, for Front/Back).
    pub neckline_width_cm: f64,
    pub neckline_depth_cm: f64,
    pub neckline_style: String,
    /// Optional K&W crossover row (from bottom of piece).
    pub kw_crossover_row: Option<u32>,
    /// Ordered edges from bottom (above rib) to top shoulder/neck.
    pub edges: Vec<ShapeEdge>,
    /// Artboard placement in cm coordinates (GKS multi-piece layout).
    pub canvas_x: f64,
    pub canvas_y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SizeGradeSpec {
    pub code: String,
    pub width_delta_cm: f64,
    pub length_delta_cm: f64,
    pub armhole_delta_cm: f64,
    pub sleeve_len_delta_cm: f64,
    pub neck_width_delta_cm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnitProject {
    pub id: String,
    pub name: String,
    pub mode: KnitMode,
    pub machine: MachineProfile,
    pub body_density: GaugeDensity,
    pub rib_density: GaugeDensity,
    pub base_size: String,
    pub active_size: String,
    pub sizes: Vec<SizeGradeSpec>,
    pub pieces: Vec<ShapePiece>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QaSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QaIssue {
    pub id: String,
    pub severity: QaSeverity,
    pub piece_id: String,
    pub rule_code: String,
    pub title: String,
    pub detail: String,
    pub auto_fixable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionEstimate {
    pub total_stitches: u64,
    pub total_rows: u32,
    pub estimated_grams: f64,
    pub estimated_minutes: f64,
    pub waste_pct: f64,
    pub max_needles_used: u32,
    pub needle_bed_pct: f64,
}

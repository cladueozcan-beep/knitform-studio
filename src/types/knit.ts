export type KnitMode = "fully_fashioned" | "knit_and_wear";
export type ShapeCutType = "standard" | "kw_body_front" | "kw_body_back" | "kw_sleeves" | "kw_neck";
export type LineFunction =
  | "none"
  | "narrowing"
  | "widening"
  | "bind_off"
  | "fade_out"
  | "gore"
  | "base_line"
  | "connection_point";

export type CurveType =
  | "straight"
  | "j_curve"
  | "reverse_j"
  | "s_curve"
  | "double_raglan"
  | "tick_tock";

export type RibType = "none" | "rib1x1" | "rib2x2" | "tubular";
export type PieceRole = "front" | "back" | "sleeve_left" | "sleeve_right" | "collar" | "custom";
export type AgentRole =
  | "orchestrator"
  | "shaping_engineer"
  | "stoll_qa"
  | "grading_fit"
  | "production_cost";

export interface GaugeDensity {
  base_mm: number;
  stitches_per_10cm: number;
  rows_per_10cm: number;
  shrink_w_pct: number;
  shrink_h_pct: number;
}

export interface MachineProfile {
  brand: string;
  model: string;
  gauge_e: number;
  max_needles: number;
  max_narrowing_step: number;
}

export interface StepRow {
  repeat: number;
  delta_stitches: number;
  rows: number;
  bind_off: number;
  function: LineFunction;
}

export interface RaglanAssignment {
  module_id: string;
  stoll_guid: string;
  module_name: string;
  structure_id: number;
  width_needles: number;
  step_stitches: number;
  position: number;
  fair_isle_status: number;
  execute_mode: number;
  use_module_color: boolean;
}

export interface RaglanModuleDef {
  id: string;
  stoll_guid: string;
  name_tr: string;
  m1_name: string;
  structure_id: number;
  structure_group: string;
  structure_label: string;
  is_multistage: boolean;
  is_kw: boolean;
  default_width_needles: number;
  default_step_stitches: number;
  default_position: number;
  diagram_kind: string;
}

export interface ShapeEdge {
  id: string;
  name: string;
  dx_cm: number;
  dy_cm: number;
  stitches: number;
  rows: number;
  curve_type: CurveType;
  curve_intensity: number;
  function: LineFunction;
  narrowing_width: number;
  fade_out_stitches: number;
  raglan_module: RaglanAssignment | null;
  steps: StepRow[];
}

export interface ShapePiece {
  id: string;
  name: string;
  role: PieceRole;
  cut_type: ShapeCutType;
  layer: string;
  visible: boolean;
  symmetric: boolean;
  base_width_cm: number;
  base_stitches: number;
  rib_type: RibType;
  rib_height_cm: number;
  rib_rows: number;
  neckline_width_cm: number;
  neckline_depth_cm: number;
  neckline_style: string;
  kw_crossover_row: number | null;
  edges: ShapeEdge[];
  canvas_x: number;
  canvas_y: number;
}

export interface SizeGradeSpec {
  code: string;
  width_delta_cm: number;
  length_delta_cm: number;
  armhole_delta_cm: number;
  sleeve_len_delta_cm: number;
  neck_width_delta_cm: number;
}

export interface KnitProject {
  id: string;
  name: string;
  mode: KnitMode;
  machine: MachineProfile;
  body_density: GaugeDensity;
  rib_density: GaugeDensity;
  base_size: string;
  active_size: string;
  sizes: SizeGradeSpec[];
  pieces: ShapePiece[];
}

export interface QaIssue {
  id: string;
  severity: "error" | "warning" | "info";
  piece_id: string;
  rule_code: string;
  title: string;
  detail: string;
  auto_fixable: boolean;
}

export interface ProductionEstimate {
  total_stitches: number;
  total_rows: number;
  estimated_grams: number;
  estimated_minutes: number;
  waste_pct: number;
  max_needles_used: number;
  needle_bed_pct: number;
}

export interface TemplateMeta {
  id: string;
  name: string;
  mode: KnitMode;
  icon_key: string;
  description: string;
}

export interface ProjectEvalResponse {
  project: KnitProject;
  qa_issues: QaIssue[];
  estimate: ProductionEstimate;
}

export interface GhostSizeEntry {
  size: string;
  piece: ShapePiece;
}

export interface OllamaStatus {
  online: boolean;
  base_url: string;
  models: string[];
  active_model: string;
  message: string;
}

export interface AgentChangeItem {
  piece_id: string;
  summary: string;
}

export interface AgentResponse {
  agent: AgentRole;
  agent_label: string;
  used_ollama: boolean;
  model_used: string;
  reply: string;
  changes: AgentChangeItem[];
  proposed_project: KnitProject | null;
}

export type ActiveTool =
  | "select"
  | "node"
  | "curve"
  | "j_curve"
  | "s_curve"
  | "mirror"
  | "measure"
  | "raglan"
  | "bind_off"
  | "zoom"
  | "pan";

export interface M1plusDetectResult {
  found: boolean;
  version: string | null;
  m1plus_root: string | null;
  form_dir: string | null;
  default_export_dir: string;
}

export interface ExportedFileInfo {
  filename: string;
  full_path: string;
  piece_name: string;
  size: string;
  size_bytes: number;
}

export interface BatchExportReport {
  target_dir: string;
  files: ExportedFileInfo[];
  total_files: number;
  total_bytes: number;
}


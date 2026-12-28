import React, { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  CopyCheck,
  Eye,
  EyeOff,
  Loader2,
  Send,
  Sparkles,
  Wrench,
} from "lucide-react";
import {
  AgentResponse,
  AgentRole,
  CurveType,
  KnitProject,
  LineFunction,
  OllamaStatus,
  ProductionEstimate,
  QaIssue,
  RaglanAssignment,
  RaglanModuleDef,
  RibType,
  ShapeEdge,
  ShapePiece,
} from "../types/knit";
import {
  CurvePresetIcon,
  KnittingModuleIcon,
  M1RaglanDiagramIcon,
  PieceThumbIcon,
} from "./KnitIcons";

export type InspectorTab = "curve" | "raglan" | "modules" | "steps";

interface RightInspectorProps {
  project: KnitProject;
  selectedPiece: ShapePiece | null;
  selectedEdge: ShapeEdge | null;
  raglanModules: RaglanModuleDef[];
  activeTab: InspectorTab;
  onTabChange: (t: InspectorTab) => void;
  qaIssues: QaIssue[];
  estimate: ProductionEstimate | null;
  ollamaStatus: OllamaStatus | null;
  selectedModel: string;
  onSelectModel: (m: string) => void;
  agentBusy: boolean;
  lastAgentReply: AgentResponse | null;
  onSelectPiece: (pieceId: string) => void;
  onTogglePieceVisible: (pieceId: string) => void;
  onSelectEdge: (pieceId: string, edgeId: string) => void;
  onUpdateEdge: (pieceId: string, edgeId: string, patch: Partial<ShapeEdge>) => void;
  onAssignRaglanModule: (pieceId: string, edgeId: string, mod: RaglanModuleDef) => void;
  onUpdateRaglanParams: (pieceId: string, edgeId: string, patch: Partial<RaglanAssignment>) => void;
  onApplyRaglanToAll: (assignment: RaglanAssignment) => void;
  onUpdatePieceRib: (pieceId: string, ribType: RibType) => void;
  onRunAgentPrompt: (prompt: string, role?: AgentRole) => void;
}

const CURVE_LIST: { type: CurveType; label: string }[] = [
  { type: "straight", label: "Doğru" },
  { type: "j_curve", label: "J-Kavis" },
  { type: "reverse_j", label: "Ters J" },
  { type: "s_curve", label: "S-Kavis" },
  { type: "double_raglan", label: "Çift Reglan" },
  { type: "tick_tock", label: "Tik-Tak" },
];

const STRUCTURE_FILTERS = [
  { id: "all", label: "Tümü" },
  { id: "tekplaka", label: "Tek" },
  { id: "ciftplaka", label: "Çift" },
  { id: "jakar", label: "Jakar" },
  { id: "mg", label: "MG" },
  { id: "kw", label: "k&w" },
];

export const RightInspector: React.FC<RightInspectorProps> = ({
  project,
  selectedPiece,
  selectedEdge,
  raglanModules,
  activeTab,
  onTabChange,
  qaIssues,
  estimate,
  ollamaStatus,
  selectedModel,
  onSelectModel,
  agentBusy,
  lastAgentReply,
  onSelectPiece,
  onTogglePieceVisible,
  onSelectEdge,
  onUpdateEdge,
  onAssignRaglanModule,
  onUpdateRaglanParams,
  onApplyRaglanToAll,
  onUpdatePieceRib,
  onRunAgentPrompt,
}) => {
  const [structFilter, setStructFilter] = useState<string>("all");
  const [promptText, setPromptText] = useState("");

  const submitPrompt = (e: React.FormEvent) => {
    e.preventDefault();
    if (!promptText.trim() || agentBusy) return;
    onRunAgentPrompt(promptText.trim(), "orchestrator");
    setPromptText("");
  };

  // Build mini staircase SVG for selected edge
  const miniStepPath = (() => {
    if (!selectedEdge || selectedEdge.steps.length === 0) {
      return "M 12 76 L 96 12";
    }
    const totalX = Math.abs(selectedEdge.stitches) || 1;
    const totalY = selectedEdge.rows || 1;
    let accX = 0;
    let accY = 0;
    const pts: [number, number][] = [[12, 76]];
    for (const s of selectedEdge.steps) {
      for (let i = 0; i < s.repeat; i++) {
        const px = 12 + (accX / totalX) * 84;
        accY += s.rows;
        const py = 76 - (accY / totalY) * 64;
        pts.push([px, py]);
        accX += Math.abs(s.delta_stitches);
        const nx = 12 + Math.min(1, accX / totalX) * 84;
        pts.push([nx, py]);
      }
    }
    return pts.map(([x, y], idx) => `${idx === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`).join(" ");
  })();

  const filteredRaglanModules = raglanModules.filter((m) =>
    structFilter === "all" ? true : m.structure_group === structFilter
  );

  const errorCount = qaIssues.filter((q) => q.severity === "error").length;
  const warnCount = qaIssues.filter((q) => q.severity === "warning").length;

  return (
    <aside className="w-[288px] flex-none h-full bg-[#F7F8FA] border-l border-[#D5D9E0] flex flex-col overflow-hidden">
      {/* 1. PARÇALAR (Visual Silhouette Thumbnails) */}
      <div className="p-2.5 border-b border-[#D5D9E0]">
        <div className="flex items-center justify-between mb-1.5">
          <span className="text-[11px] font-bold uppercase tracking-wider text-slate-600">
            Parçalar
          </span>
          <span className="text-[10px] font-semibold text-blue-700 bg-blue-50 px-1.5 py-0.5 rounded">
            {project.active_size}
          </span>
        </div>
        <div className="grid grid-cols-2 gap-1.5 max-h-[144px] overflow-y-auto pr-0.5">
          {project.pieces.map((p) => {
            const active = selectedPiece?.id === p.id;
            return (
              <div
                key={p.id}
                onClick={() => onSelectPiece(p.id)}
                className={`relative flex flex-col items-center justify-center rounded-md border p-1.5 cursor-pointer transition ${
                  active
                    ? "bg-white border-blue-500 ring-1 ring-blue-200 shadow-2xs"
                    : "bg-white/70 border-[#DCE1E8] hover:border-slate-400"
                }`}
              >
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    onTogglePieceVisible(p.id);
                  }}
                  title={p.visible ? "Gizle" : "Göster"}
                  className="absolute top-1 right-1 p-0.5 text-slate-400 hover:text-slate-700 cursor-pointer"
                >
                  {p.visible ? <Eye className="w-3 h-3" /> : <EyeOff className="w-3 h-3" />}
                </button>
                <PieceThumbIcon role={p.role} selected={active} />
                <span className="text-[10.5px] font-medium text-slate-700 truncate max-w-full mt-0.5">
                  {p.name}
                </span>
              </div>
            );
          })}
        </div>
      </div>

      {/* 2. ÇİZGİ / M1+ REGLAN / MODÜLLER / BASAMAK */}
      <div className="p-2.5 border-b border-[#D5D9E0] flex-1 flex flex-col min-h-0 overflow-hidden">
        <div className="flex items-center gap-0.5 bg-[#EAECEF] p-0.5 rounded-md mb-2">
          {(
            [
              { id: "curve", label: "Çizgi" },
              { id: "raglan", label: "M1+ Reglan" },
              { id: "modules", label: "Modül" },
              { id: "steps", label: "Adım" },
            ] as const
          ).map((t) => (
            <button
              key={t.id}
              onClick={() => onTabChange(t.id)}
              className={`flex-1 py-1 text-[10px] font-bold rounded cursor-pointer transition ${
                activeTab === t.id
                  ? t.id === "raglan"
                    ? "bg-orange-500 text-white shadow-2xs"
                    : "bg-white text-blue-700 shadow-2xs"
                  : "text-slate-600 hover:text-slate-900"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>

        {/* Edge Selector Pills */}
        {selectedPiece && selectedPiece.edges.length > 0 && (
          <div className="flex items-center gap-1 flex-wrap mb-2">
            {selectedPiece.edges.map((ed) => {
              const act = selectedEdge?.id === ed.id;
              const hasRaglan = ed.raglan_module !== null;
              return (
                <button
                  key={ed.id}
                  onClick={() => onSelectEdge(selectedPiece.id, ed.id)}
                  className={`px-2 py-0.5 rounded text-[10px] font-medium border cursor-pointer transition flex items-center gap-1 ${
                    act
                      ? "bg-orange-50 border-orange-400 text-orange-800"
                      : "bg-white border-slate-200 text-slate-600 hover:border-slate-400"
                  }`}
                >
                  {hasRaglan && <span className="w-1.5 h-1.5 rounded-full bg-orange-500" />}
                  {ed.name}
                </button>
              );
            })}
          </div>
        )}

        {/* TAB 1: ÇİZGİ / KAVİS */}
        {activeTab === "curve" && selectedPiece && selectedEdge && (
          <div className="flex flex-col gap-2 overflow-y-auto">
            <div className="flex gap-2">
              <div className="w-[112px] h-[90px] flex-none bg-white border border-[#D5D9E0] rounded-md relative overflow-hidden">
                <svg viewBox="0 0 112 90" className="w-full h-full">
                  <path
                    d="M0 18 H112 M0 36 H112 M0 54 H112 M0 72 H112 M22 0 V90 M44 0 V90 M66 0 V90 M88 0 V90"
                    stroke="#F1F5F9"
                    strokeWidth="0.9"
                  />
                  <path d={miniStepPath} fill="none" stroke="#2563EB" strokeWidth="2" />
                  <circle cx="12" cy="76" r="2.8" fill="#FFFFFF" stroke="#EA580C" strokeWidth="1.5" />
                  <circle cx="96" cy="12" r="2.8" fill="#FFFFFF" stroke="#EA580C" strokeWidth="1.5" />
                </svg>
                <span className="absolute bottom-1 right-1.5 text-[9px] font-mono text-slate-500">
                  {selectedEdge.stitches}M / {selectedEdge.rows}S
                </span>
              </div>

              <div className="grid grid-cols-2 gap-1 flex-1">
                {CURVE_LIST.map((c) => {
                  const act = selectedEdge.curve_type === c.type;
                  return (
                    <button
                      key={c.type}
                      title={c.label}
                      onClick={() =>
                        onUpdateEdge(selectedPiece.id, selectedEdge.id, { curve_type: c.type })
                      }
                      className={`flex items-center justify-center rounded border h-7 cursor-pointer transition ${
                        act
                          ? "bg-blue-600 border-blue-700 text-white shadow-2xs"
                          : "bg-white border-slate-200 hover:border-blue-400"
                      }`}
                    >
                      <CurvePresetIcon curve={c.type} active={act} />
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="bg-white border border-[#DCE1E8] rounded-md p-2 space-y-1.5">
              <div className="flex items-center justify-between text-[10px]">
                <span className="text-slate-500 font-medium">Kavis Şiddeti</span>
                <span className="font-mono font-semibold text-blue-700">
                  %{Math.round(selectedEdge.curve_intensity * 100)}
                </span>
              </div>
              <input
                type="range"
                min={0.15}
                max={0.95}
                step={0.05}
                value={selectedEdge.curve_intensity}
                onChange={(e) =>
                  onUpdateEdge(selectedPiece.id, selectedEdge.id, {
                    curve_intensity: parseFloat(e.target.value),
                  })
                }
                className="w-full accent-blue-600 h-1.5 cursor-pointer"
              />
              <div className="grid grid-cols-2 gap-1.5 pt-1">
                <label className="flex items-center justify-between bg-[#F7F8FA] border border-slate-200 rounded px-1.5 py-0.5 text-[10px]">
                  <span className="text-slate-500">ΔX</span>
                  <input
                    type="number"
                    step="0.5"
                    value={selectedEdge.dx_cm}
                    onChange={(e) =>
                      onUpdateEdge(selectedPiece.id, selectedEdge.id, {
                        dx_cm: parseFloat(e.target.value) || 0,
                      })
                    }
                    className="w-12 text-right font-mono font-semibold bg-transparent focus:outline-none"
                  />
                </label>
                <label className="flex items-center justify-between bg-[#F7F8FA] border border-slate-200 rounded px-1.5 py-0.5 text-[10px]">
                  <span className="text-slate-500">ΔY</span>
                  <input
                    type="number"
                    step="0.5"
                    min="1"
                    value={selectedEdge.dy_cm}
                    onChange={(e) =>
                      onUpdateEdge(selectedPiece.id, selectedEdge.id, {
                        dy_cm: Math.max(1, parseFloat(e.target.value) || 1),
                      })
                    }
                    className="w-12 text-right font-mono font-semibold bg-transparent focus:outline-none"
                  />
                </label>
              </div>
            </div>
          </div>
        )}

        {/* TAB 2: M1plus REGLAN MODÜL SEÇİCİ ([Mindern] + [ModuleArt]) */}
        {activeTab === "raglan" && selectedPiece && selectedEdge && (
          <div className="flex flex-col gap-1.5 flex-1 min-h-0 overflow-hidden">
            {/* Knitting Structure Filter Pills */}
            <div className="flex items-center gap-0.5 flex-wrap">
              {STRUCTURE_FILTERS.map((f) => (
                <button
                  key={f.id}
                  onClick={() => setStructFilter(f.id)}
                  className={`px-1.5 py-0.5 rounded text-[9.5px] font-bold cursor-pointer transition ${
                    structFilter === f.id
                      ? "bg-slate-800 text-white"
                      : "bg-white border border-slate-200 text-slate-600 hover:border-slate-400"
                  }`}
                >
                  {f.label}
                </button>
              ))}
            </div>

            {/* Visual 2-Column M1plus Raglan Transfer Diagram Grid */}
            <div className="grid grid-cols-2 gap-1.5 overflow-y-auto flex-1 pr-0.5">
              {filteredRaglanModules.map((mod) => {
                const isAssigned = selectedEdge.raglan_module?.module_id === mod.id;
                return (
                  <button
                    key={mod.id}
                    onClick={() => onAssignRaglanModule(selectedPiece.id, selectedEdge.id, mod)}
                    title={`${mod.m1_name}\nGUID: ${mod.stoll_guid}\nSlot: [ModuleArt] = ${mod.structure_id}`}
                    className={`flex flex-col items-center p-1.5 rounded-md border cursor-pointer transition text-center ${
                      isAssigned
                        ? "bg-orange-50 border-orange-500 ring-1 ring-orange-200"
                        : "bg-white border-[#DCE1E8] hover:border-blue-400"
                    }`}
                  >
                    <M1RaglanDiagramIcon kind={mod.diagram_kind} active={isAssigned} className="w-12 h-8" />
                    <span className="text-[9.5px] font-bold text-slate-800 leading-tight mt-0.5 line-clamp-1">
                      {mod.name_tr}
                    </span>
                    <span className="text-[8.5px] font-mono text-slate-500">
                      {mod.is_kw ? "k&w" : mod.is_multistage ? "M-Kademe" : `Slot ${mod.structure_id}`} · {mod.default_width_needles}M
                    </span>
                  </button>
                );
              })}
            </div>

            {/* Active Raglan [Mindern] Parameter Bar */}
            {selectedEdge.raglan_module && (
              <div className="bg-white border border-orange-200 rounded-md p-1.5 space-y-1.5 flex-none">
                {/* Breite (Width in needles) */}
                <div className="flex items-center justify-between gap-1">
                  <span className="text-[9.5px] font-bold text-slate-500">Genişlik</span>
                  <div className="flex items-center gap-0.5">
                    {[4, 6, 8, 10, 12].map((w) => (
                      <button
                        key={w}
                        onClick={() =>
                          onUpdateRaglanParams(selectedPiece.id, selectedEdge.id, {
                            width_needles: w,
                          })
                        }
                        className={`px-1.5 py-0.5 rounded text-[9.5px] font-mono font-bold cursor-pointer ${
                          selectedEdge.raglan_module?.width_needles === w
                            ? "bg-orange-500 text-white"
                            : "bg-slate-100 text-slate-700 hover:bg-slate-200"
                        }`}
                      >
                        {w}
                      </button>
                    ))}
                  </div>
                </div>

                {/* AnzahlMaschen + MinderPosition */}
                <div className="flex items-center justify-between gap-1">
                  <div className="flex items-center gap-0.5">
                    <span className="text-[9.5px] font-bold text-slate-500 mr-0.5">Adım</span>
                    {[1, 2, 3].map((st) => (
                      <button
                        key={st}
                        onClick={() =>
                          onUpdateRaglanParams(selectedPiece.id, selectedEdge.id, {
                            step_stitches: st,
                          })
                        }
                        className={`px-1.5 py-0.5 rounded text-[9.5px] font-mono font-bold cursor-pointer ${
                          selectedEdge.raglan_module?.step_stitches === st
                            ? "bg-blue-600 text-white"
                            : "bg-slate-100 text-slate-700 hover:bg-slate-200"
                        }`}
                      >
                        {st}
                      </button>
                    ))}
                  </div>

                  <div className="flex items-center gap-0.5">
                    {[
                      { id: 0, l: "Dış" },
                      { id: 1, l: "İç" },
                      { id: 2, l: "Orta" },
                    ].map((pos) => (
                      <button
                        key={pos.id}
                        onClick={() =>
                          onUpdateRaglanParams(selectedPiece.id, selectedEdge.id, {
                            position: pos.id,
                          })
                        }
                        className={`px-1.5 py-0.5 rounded text-[9px] font-semibold cursor-pointer ${
                          selectedEdge.raglan_module?.position === pos.id
                            ? "bg-slate-800 text-white"
                            : "bg-slate-100 text-slate-600 hover:bg-slate-200"
                        }`}
                      >
                        {pos.l}
                      </button>
                    ))}
                  </div>
                </div>

                {/* 1-Click Sync Across Front + Back + Sleeve Raglan Edges */}
                <button
                  onClick={() =>
                    selectedEdge.raglan_module && onApplyRaglanToAll(selectedEdge.raglan_module)
                  }
                  className="w-full py-1 rounded bg-orange-50 hover:bg-orange-100 border border-orange-300 text-orange-800 text-[10px] font-bold flex items-center justify-center gap-1 cursor-pointer transition"
                >
                  <CopyCheck className="w-3.5 h-3.5" /> Tüm Reglan Alanlarına Uygula
                </button>
              </div>
            )}
          </div>
        )}

        {/* TAB 3: ÖRGÜ MODÜLLERİ */}
        {activeTab === "modules" && selectedPiece && (
          <div className="grid grid-cols-2 gap-1.5 overflow-y-auto pr-0.5">
            {(
              [
                {
                  kind: "rib1x1",
                  label: "1×1 Ribana",
                  active: selectedPiece.rib_type === "rib1x1",
                  onClick: () => onUpdatePieceRib(selectedPiece.id, "rib1x1"),
                },
                {
                  kind: "rib2x2",
                  label: "2×2 Ribana",
                  active: selectedPiece.rib_type === "rib2x2",
                  onClick: () => onUpdatePieceRib(selectedPiece.id, "rib2x2"),
                },
                {
                  kind: "narrow1",
                  label: "1'li Daraltma",
                  active:
                    selectedEdge?.function === "narrowing" &&
                    selectedEdge.curve_type !== "double_raglan",
                  onClick: () =>
                    selectedEdge &&
                    onUpdateEdge(selectedPiece.id, selectedEdge.id, {
                      function: "narrowing" as LineFunction,
                      curve_type: "j_curve",
                    }),
                },
                {
                  kind: "narrow2",
                  label: "2'li Reglan",
                  active: selectedEdge?.curve_type === "double_raglan",
                  onClick: () =>
                    selectedEdge &&
                    onUpdateEdge(selectedPiece.id, selectedEdge.id, {
                      function: "narrowing" as LineFunction,
                      curve_type: "double_raglan",
                    }),
                },
                {
                  kind: "bind_off",
                  label: "Kapama",
                  active: selectedEdge?.function === "bind_off",
                  onClick: () =>
                    selectedEdge &&
                    onUpdateEdge(selectedPiece.id, selectedEdge.id, {
                      function: "bind_off" as LineFunction,
                    }),
                },
                {
                  kind: "fade_out",
                  label: "Fade-Out",
                  active: selectedEdge?.function === "fade_out",
                  onClick: () =>
                    selectedEdge &&
                    onUpdateEdge(selectedPiece.id, selectedEdge.id, {
                      function: "fade_out" as LineFunction,
                    }),
                },
              ] as const
            ).map((mod) => (
              <button
                key={mod.kind}
                onClick={mod.onClick}
                className={`flex flex-col items-center justify-center p-1.5 rounded-md border cursor-pointer transition ${
                  mod.active
                    ? "bg-blue-50 border-blue-500 text-blue-800"
                    : "bg-white border-[#DCE1E8] text-slate-700 hover:border-blue-400"
                }`}
              >
                <KnittingModuleIcon kind={mod.kind} className="w-8 h-8" />
                <span className="text-[10px] font-semibold mt-0.5">{mod.label}</span>
              </button>
            ))}
          </div>
        )}

        {/* TAB 4: BASAMAK TABLOSU */}
        {activeTab === "steps" && selectedEdge && (
          <div className="bg-white border border-[#DCE1E8] rounded-md overflow-auto flex-1">
            <table className="w-full text-[10px] font-mono">
              <thead className="bg-[#F1F5F9] text-slate-500 sticky top-0">
                <tr>
                  <th className="py-1 px-1.5 text-left">Adım</th>
                  <th className="py-1 px-1.5 text-right">May</th>
                  <th className="py-1 px-1.5 text-right">Sıra</th>
                  <th className="py-1 px-1.5 text-right">Tip</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {selectedEdge.steps.map((s, idx) => (
                  <tr key={idx} className="hover:bg-blue-50/50">
                    <td className="py-1 px-1.5 font-semibold text-slate-700">{s.repeat}×</td>
                    <td
                      className={`py-1 px-1.5 text-right font-semibold ${
                        s.delta_stitches < 0
                          ? "text-orange-600"
                          : s.delta_stitches > 0
                          ? "text-blue-600"
                          : "text-slate-400"
                      }`}
                    >
                      {s.delta_stitches > 0 ? `+${s.delta_stitches}` : s.delta_stitches}
                    </td>
                    <td className="py-1 px-1.5 text-right text-slate-700">{s.rows}</td>
                    <td className="py-1 px-1.5 text-right text-slate-500">
                      {s.bind_off > 0
                        ? "Kapama"
                        : s.function === "narrowing"
                        ? "Reglan"
                        : s.function === "widening"
                        ? "Artır"
                        : "Düz"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* 3. İĞNE YATAĞI & STOLL QA BAR */}
      <div className="px-2.5 py-2 border-b border-[#D5D9E0] bg-white/80">
        <div className="flex items-center justify-between text-[10px] mb-1">
          <span className="font-bold text-slate-600 uppercase">İğne Yatağı</span>
          <span className="font-mono font-semibold text-slate-700">
            {estimate?.max_needles_used ?? 0} / {project.machine.max_needles}
          </span>
        </div>
        <div className="w-full h-2 bg-slate-200 rounded-full overflow-hidden mb-1.5">
          <div
            className={`h-full rounded-full transition-all ${
              (estimate?.needle_bed_pct ?? 0) > 95
                ? "bg-red-500"
                : (estimate?.needle_bed_pct ?? 0) > 80
                ? "bg-amber-500"
                : "bg-blue-600"
            }`}
            style={{ width: `${Math.min(100, estimate?.needle_bed_pct ?? 0)}%` }}
          />
        </div>
        <div className="flex items-center justify-between text-[10px]">
          {errorCount === 0 && warnCount === 0 ? (
            <span className="flex items-center gap-1 text-emerald-700 font-semibold">
              <CheckCircle2 className="w-3.5 h-3.5" /> Stoll .shp Uyumlu
            </span>
          ) : (
            <button
              onClick={() => onRunAgentPrompt("Stoll QA hatalarını otomatik düzelt", "stoll_qa")}
              className="flex items-center gap-1 text-amber-700 hover:text-amber-900 font-semibold cursor-pointer"
              title={qaIssues.map((q) => q.title).join("\n")}
            >
              <AlertTriangle className="w-3.5 h-3.5" />
              {errorCount > 0 ? `${errorCount} Hata` : `${warnCount} Uyarı`} (Düzelt)
            </button>
          )}
          {estimate && (
            <span className="font-mono text-slate-500">
              {estimate.estimated_grams}g · {estimate.estimated_minutes}dk
            </span>
          )}
        </div>
      </div>

      {/* 4. KOMPAKT OLLAMA AJAN ŞERİDİ */}
      <div className="p-2.5 bg-[#F7F8FA]">
        <div className="flex items-center justify-between mb-1.5">
          <div className="flex items-center gap-1.5">
            <Sparkles className="w-3.5 h-3.5 text-emerald-600" />
            <span className="text-[11px] font-bold text-slate-700">Ollama Ajanlar</span>
          </div>
          {ollamaStatus && ollamaStatus.models.length > 0 ? (
            <select
              value={selectedModel}
              onChange={(e) => onSelectModel(e.target.value)}
              className="text-[10px] bg-white border border-slate-300 rounded px-1 py-0.5 text-slate-700 max-w-[110px]"
            >
              {ollamaStatus.models.map((m) => (
                <option key={m} value={m}>
                  {m}
                </option>
              ))}
            </select>
          ) : (
            <span
              className="text-[9.5px] font-medium px-1.5 py-0.5 rounded bg-emerald-50 text-emerald-700 border border-emerald-200"
              title={ollamaStatus?.message}
            >
              {ollamaStatus?.online ? ollamaStatus.active_model : "Yerel Motor"}
            </span>
          )}
        </div>

        <div className="grid grid-cols-2 gap-1 mb-2">
          <button
            disabled={agentBusy}
            onClick={() => onRunAgentPrompt("Bedenleri serile ve yaka-kol dengesini kur", "grading_fit")}
            className="flex items-center justify-center gap-1 py-1 px-1.5 rounded bg-white border border-slate-200 hover:border-blue-400 text-[10px] font-semibold text-slate-700 cursor-pointer transition disabled:opacity-50"
          >
            Oto-Serile
          </button>
          <button
            disabled={agentBusy}
            onClick={() => onRunAgentPrompt("Kol evi kavisini yumuşat ve optimize et", "shaping_engineer")}
            className="flex items-center justify-center gap-1 py-1 px-1.5 rounded bg-white border border-slate-200 hover:border-blue-400 text-[10px] font-semibold text-slate-700 cursor-pointer transition disabled:opacity-50"
          >
            Kavis Düzelt
          </button>
          <button
            disabled={agentBusy}
            onClick={() => onRunAgentPrompt("Stoll FF/k&w QA kurallarını denetle ve düzelt", "stoll_qa")}
            className="flex items-center justify-center gap-1 py-1 px-1.5 rounded bg-white border border-slate-200 hover:border-emerald-400 text-[10px] font-semibold text-slate-700 cursor-pointer transition disabled:opacity-50"
          >
            <Wrench className="w-3 h-3 text-emerald-600" /> Stoll QA
          </button>
          <button
            disabled={agentBusy}
            onClick={() => onRunAgentPrompt("İplik gramajı ve örme süresini hesapla", "production_cost")}
            className="flex items-center justify-center gap-1 py-1 px-1.5 rounded bg-white border border-slate-200 hover:border-orange-400 text-[10px] font-semibold text-slate-700 cursor-pointer transition disabled:opacity-50"
          >
            Gramaj/Süre
          </button>
        </div>

        {lastAgentReply && (
          <div className="mb-1.5 px-2 py-1.5 rounded bg-white border border-emerald-200 text-[10px] text-slate-700 leading-snug max-h-16 overflow-y-auto">
            <span className="font-bold text-emerald-700">{lastAgentReply.agent_label}: </span>
            {lastAgentReply.reply}
          </div>
        )}

        <form onSubmit={submitPrompt} className="flex items-center gap-1">
          <input
            type="text"
            value={promptText}
            onChange={(e) => setPromptText(e.target.value)}
            placeholder="Örn: Ön yakayı 2 cm derinleştir..."
            className="flex-1 bg-white border border-[#CBD5E1] rounded px-2 py-1 text-[11px] focus:outline-none focus:border-blue-500"
          />
          <button
            type="submit"
            disabled={agentBusy || !promptText.trim()}
            className="p-1.5 rounded bg-blue-600 hover:bg-blue-700 text-white cursor-pointer disabled:opacity-40 transition"
            title="Ajanı Çalıştır"
          >
            {agentBusy ? <Loader2 className="w-3.5 h-3.5 animate-spin" /> : <Send className="w-3.5 h-3.5" />}
          </button>
        </form>
      </div>
    </aside>
  );
};

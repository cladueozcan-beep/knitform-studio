import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ChevronDown,
  Download,
  FileCode2,
  FlipHorizontal2,
  FolderCheck,
  FolderOpen,
  Grid2x2,
  Hand,
  Layers,
  LayoutGrid,
  MousePointer2,
  PenTool,
  Redo2,
  Ruler,
  Scissors,
  SlidersHorizontal,
  Spline,
  Table2,
  Undo2,
  ZoomIn,
} from "lucide-react";
import {
  ActiveTool,
  AgentResponse,
  AgentRole,
  BatchExportReport,
  GhostSizeEntry,
  KnitMode,
  KnitProject,
  M1plusDetectResult,
  OllamaStatus,
  ProductionEstimate,
  QaIssue,
  RaglanAssignment,
  RaglanModuleDef,
  RibType,
  ShapeEdge,
  TemplateMeta,
} from "./types/knit";
import {
  batchExportShp,
  checkOllamaStatus,
  detectM1plusDir,
  exportCsvFile,
  exportDxfFile,
  exportShpFile,
  fetchGhosts,
  importShpBase64,
  listRaglanModules,
  listTemplates,
  loadTemplate,
  pickExportFolder,
  recalculateProject,
  runAgent,
} from "./lib/api";
import { GksArtboard } from "./components/GksArtboard";
import { InspectorTab, RightInspector } from "./components/RightInspector";
import { TemplateSilhouetteIcon } from "./components/KnitIcons";

const PHOTOSHOP_TOOLS: { id: ActiveTool; label: string; icon: React.ReactNode }[] = [
  { id: "select", label: "Seçim (V)", icon: <MousePointer2 className="w-4 h-4" /> },
  { id: "node", label: "Nokta Düzenle (A)", icon: <SlidersHorizontal className="w-4 h-4" /> },
  { id: "curve", label: "Kavis Kalemi (P)", icon: <PenTool className="w-4 h-4" /> },
  { id: "j_curve", label: "J-Eğrisi (J)", icon: <Spline className="w-4 h-4" /> },
  { id: "mirror", label: "Simetri Aynala (M)", icon: <FlipHorizontal2 className="w-4 h-4" /> },
  { id: "measure", label: "Ölçü Cetveli (R)", icon: <Ruler className="w-4 h-4" /> },
  { id: "raglan", label: "Reglan Kesim (G)", icon: <Scissors className="w-4 h-4" /> },
  { id: "zoom", label: "Yakınlaştır (Z)", icon: <ZoomIn className="w-4 h-4" /> },
  { id: "pan", label: "Taşı / El (Space)", icon: <Hand className="w-4 h-4" /> },
];

export default function App() {
  const [templates, setTemplates] = useState<TemplateMeta[]>([]);
  const [raglanModules, setRaglanModules] = useState<RaglanModuleDef[]>([]);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("raglan");
  const [showTemplates, setShowTemplates] = useState(true);
  const [project, setProject] = useState<KnitProject | null>(null);
  const [history, setHistory] = useState<KnitProject[]>([]);
  const [future, setFuture] = useState<KnitProject[]>([]);
  const [proposedProject, setProposedProject] = useState<KnitProject | null>(null);

  const [qaIssues, setQaIssues] = useState<QaIssue[]>([]);
  const [estimate, setEstimate] = useState<ProductionEstimate | null>(null);
  const [selectedPieceId, setSelectedPieceId] = useState<string>("");
  const [selectedEdgeId, setSelectedEdgeId] = useState<string | null>(null);

  const [activeTool, setActiveTool] = useState<ActiveTool>("select");
  const [unitMode, setUnitMode] = useState<"cm" | "stitches">("cm");
  const [showGhosts, setShowGhosts] = useState(true);
  const [ghosts, setGhosts] = useState<GhostSizeEntry[]>([]);
  const [zoom, setZoom] = useState(0.5);

  const [ollamaStatus, setOllamaStatus] = useState<OllamaStatus | null>(null);
  const [selectedModel, setSelectedModel] = useState("qwen2.5:7b");
  const [agentBusy, setAgentBusy] = useState(false);
  const [lastAgentReply, setLastAgentReply] = useState<AgentResponse | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const [m1plusDetect, setM1plusDetect] = useState<M1plusDetectResult | null>(null);
  const [exportDir, setExportDir] = useState<string>("");
  const [showExportMenu, setShowExportMenu] = useState(false);
  const [lastBatchReport, setLastBatchReport] = useState<BatchExportReport | null>(null);

  const fileInputRef = useRef<HTMLInputElement>(null);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3400);
  }, []);

  // Initial load: templates, M1plus raglan modules, M1plus Form folder detection, default FF project, and Ollama probe
  useEffect(() => {
    listTemplates()
      .then(setTemplates)
      .catch(() => {});
    listRaglanModules()
      .then(setRaglanModules)
      .catch(() => {});
    detectM1plusDir()
      .then((det) => {
        setM1plusDetect(det);
        setExportDir(det.default_export_dir);
      })
      .catch(() => {});
    loadTemplate("ff_raglan")
      .then((res) => {
        setProject(res.project);
        setQaIssues(res.qa_issues);
        setEstimate(res.estimate);
        const first = res.project.pieces[0];
        if (first) {
          setSelectedPieceId(first.id);
          setSelectedEdgeId(first.edges[1]?.id ?? first.edges[0]?.id ?? null);
        }
      })
      .catch((err) => showToast(`Motor bağlantı hatası: ${err.message}`));

    checkOllamaStatus()
      .then((st) => {
        setOllamaStatus(st);
        setSelectedModel(st.active_model);
      })
      .catch(() => {});
  }, [showToast]);

  // Refresh multi-size ghost outlines whenever active piece or project changes
  useEffect(() => {
    if (!project || !selectedPieceId || !showGhosts) {
      setGhosts([]);
      return;
    }
    fetchGhosts(project, selectedPieceId)
      .then(setGhosts)
      .catch(() => {});
  }, [project, selectedPieceId, showGhosts]);

  const commitProject = useCallback(
    async (next: KnitProject, pushHistory = true) => {
      if (pushHistory && project) {
        setHistory((h) => [...h.slice(-24), project]);
        setFuture([]);
      }
      try {
        const res = await recalculateProject(next);
        setProject(res.project);
        setQaIssues(res.qa_issues);
        setEstimate(res.estimate);
      } catch (e: unknown) {
        showToast(`Hesaplama hatası: ${e instanceof Error ? e.message : String(e)}`);
      }
    },
    [project, showToast]
  );

  const handleLoadTemplate = async (tplId: string) => {
    try {
      const res = await loadTemplate(tplId);
      if (project) setHistory((h) => [...h.slice(-24), project]);
      setFuture([]);
      setProposedProject(null);
      setProject(res.project);
      setQaIssues(res.qa_issues);
      setEstimate(res.estimate);
      const first = res.project.pieces[0];
      if (first) {
        setSelectedPieceId(first.id);
        setSelectedEdgeId(first.edges[1]?.id ?? first.edges[0]?.id ?? null);
      }
      showToast(`Şablon yüklendi: ${res.project.name}`);
    } catch (e: unknown) {
      showToast(`Şablon yüklenemedi: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const handleModeSwitch = (mode: KnitMode) => {
    if (!project || project.mode === mode) return;
    handleLoadTemplate(mode === "knit_and_wear" ? "kw_raglan" : "ff_crewneck");
  };

  const handleUndo = () => {
    if (history.length === 0 || !project) return;
    const prev = history[history.length - 1];
    setHistory((h) => h.slice(0, -1));
    setFuture((f) => [project, ...f]);
    commitProject(prev, false);
  };

  const handleRedo = () => {
    if (future.length === 0 || !project) return;
    const next = future[0];
    setFuture((f) => f.slice(1));
    setHistory((h) => [...h, project]);
    commitProject(next, false);
  };

  const handleUpdateEdge = (pieceId: string, edgeId: string, patch: Partial<ShapeEdge>) => {
    if (!project) return;
    const next: KnitProject = {
      ...project,
      pieces: project.pieces.map((p) =>
        p.id === pieceId
          ? {
              ...p,
              edges: p.edges.map((ed) => (ed.id === edgeId ? { ...ed, ...patch } : ed)),
            }
          : p
      ),
    };
    commitProject(next);
  };

  const handleQuickEditDimension = (
    pieceId: string,
    target: "base_width" | "rib_height" | "edge_dy" | "edge_dx" | "neck_width",
    value: number,
    edgeId?: string
  ) => {
    if (!project) return;
    const next: KnitProject = {
      ...project,
      pieces: project.pieces.map((p) => {
        if (p.id !== pieceId) return p;
        if (target === "base_width") return { ...p, base_width_cm: value };
        if (target === "rib_height") return { ...p, rib_height_cm: value };
        if (target === "neck_width") return { ...p, neckline_width_cm: value };
        if (target === "edge_dy" && edgeId) {
          return {
            ...p,
            edges: p.edges.map((ed) => (ed.id === edgeId ? { ...ed, dy_cm: value } : ed)),
          };
        }
        if (target === "edge_dx" && edgeId) {
          return {
            ...p,
            edges: p.edges.map((ed) => (ed.id === edgeId ? { ...ed, dx_cm: value } : ed)),
          };
        }
        return p;
      }),
    };
    commitProject(next);
  };

  const handleTogglePieceVisible = (pieceId: string) => {
    if (!project) return;
    commitProject(
      {
        ...project,
        pieces: project.pieces.map((p) => (p.id === pieceId ? { ...p, visible: !p.visible } : p)),
      },
      false
    );
  };

  const handleUpdatePieceRib = (pieceId: string, ribType: RibType) => {
    if (!project) return;
    commitProject({
      ...project,
      pieces: project.pieces.map((p) => (p.id === pieceId ? { ...p, rib_type: ribType } : p)),
    });
  };

  const handleAssignRaglanModule = (pieceId: string, edgeId: string, mod: RaglanModuleDef) => {
    if (!project) return;
    const assignment: RaglanAssignment = {
      module_id: mod.id,
      stoll_guid: mod.stoll_guid,
      module_name: mod.name_tr,
      structure_id: mod.structure_id,
      width_needles: mod.default_width_needles,
      step_stitches: mod.default_step_stitches,
      position: mod.default_position,
      fair_isle_status: mod.is_multistage ? 1 : 0,
      execute_mode: 0,
      use_module_color: true,
    };
    const next: KnitProject = {
      ...project,
      pieces: project.pieces.map((p) =>
        p.id === pieceId
          ? {
              ...p,
              edges: p.edges.map((ed) =>
                ed.id === edgeId
                  ? {
                      ...ed,
                      function: "narrowing",
                      narrowing_width: assignment.width_needles,
                      raglan_module: assignment,
                    }
                  : ed
              ),
            }
          : p
      ),
    };
    commitProject(next);
    showToast(`M1plus Reglan atandı: ${mod.name_tr} (${mod.default_width_needles}M)`);
  };

  const handleUpdateRaglanParams = (
    pieceId: string,
    edgeId: string,
    patch: Partial<RaglanAssignment>
  ) => {
    if (!project) return;
    const next: KnitProject = {
      ...project,
      pieces: project.pieces.map((p) =>
        p.id === pieceId
          ? {
              ...p,
              edges: p.edges.map((ed) =>
                ed.id === edgeId && ed.raglan_module
                  ? {
                      ...ed,
                      narrowing_width: patch.width_needles ?? ed.raglan_module.width_needles,
                      raglan_module: { ...ed.raglan_module, ...patch },
                    }
                  : ed
              ),
            }
          : p
      ),
    };
    commitProject(next);
  };

  const handleApplyRaglanToAll = (assignment: RaglanAssignment) => {
    if (!project) return;
    let count = 0;
    const next: KnitProject = {
      ...project,
      pieces: project.pieces.map((p) => ({
        ...p,
        edges: p.edges.map((ed) => {
          if (ed.function === "narrowing" || ed.raglan_module !== null) {
            count += 1;
            return {
              ...ed,
              narrowing_width: assignment.width_needles,
              raglan_module: { ...assignment },
            };
          }
          return ed;
        }),
      })),
    };
    commitProject(next);
    showToast(`${assignment.module_name} (${assignment.width_needles}M) ${count} reglan alanına eşitlendi`);
  };

  const handleRunAgentPrompt = async (prompt: string, role?: AgentRole) => {
    if (!project) return;
    setAgentBusy(true);
    try {
      const resp = await runAgent({
        prompt,
        agent: role ?? "orchestrator",
        model: selectedModel,
        project,
      });
      setLastAgentReply(resp);
      if (resp.proposed_project) {
        setProposedProject(resp.proposed_project);
      }
      showToast(`${resp.agent_label} yanıtladı (${resp.used_ollama ? resp.model_used : "Yerel Motor"})`);
    } catch (e: unknown) {
      showToast(`Ajan hatası: ${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setAgentBusy(false);
    }
  };

  const handleExportShp = async () => {
    if (!project || !selectedPieceId) return;
    try {
      const msg = await exportShpFile(project, selectedPieceId, exportDir || undefined);
      showToast(msg);
    } catch (e: unknown) {
      showToast(`.shp aktarım hatası: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const handlePickFolder = async () => {
    const picked = await pickExportFolder(exportDir || m1plusDetect?.default_export_dir);
    if (picked) {
      setExportDir(picked);
      showToast(`Kayıt klasörü ayarlandı: ${picked}`);
    }
  };

  const handleBatchExportShp = async (allSizes: boolean) => {
    if (!project) return;
    const target = exportDir || m1plusDetect?.default_export_dir || "KnitForm_SHP";
    try {
      const report = await batchExportShp(project, target, allSizes);
      setLastBatchReport(report);
      showToast(
        `${report.total_files} adet .shp kaydedildi → ${report.target_dir}`
      );
    } catch (e: unknown) {
      showToast(`Toplu .shp hatası: ${e instanceof Error ? e.message : String(e)}`);
    }
  };

  const handleImportShpFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file || !project) return;
    const reader = new FileReader();
    reader.onload = async () => {
      try {
        const arr = new Uint8Array(reader.result as ArrayBuffer);
        let bin = "";
        for (let i = 0; i < arr.length; i++) bin += String.fromCharCode(arr[i]);
        const b64 = btoa(bin);
        const imported = await importShpBase64(file.name, b64);
        const next: KnitProject = {
          ...project,
          mode: imported.mode,
          machine: { ...project.machine, gauge_e: imported.gauge_e },
          body_density: imported.density,
          pieces: [...project.pieces, imported.piece],
        };
        await commitProject(next);
        setSelectedPieceId(imported.piece.id);
        showToast(`Stoll .shp açıldı: ${file.name}`);
      } catch (err: unknown) {
        showToast(`.shp okuma hatası: ${err instanceof Error ? err.message : String(err)}`);
      }
    };
    reader.readAsArrayBuffer(file);
    e.target.value = "";
  };

  const selectedPiece = useMemo(
    () => project?.pieces.find((p) => p.id === selectedPieceId) ?? project?.pieces[0] ?? null,
    [project, selectedPieceId]
  );

  const selectedEdge = useMemo(
    () =>
      selectedPiece?.edges.find((e) => e.id === selectedEdgeId) ?? selectedPiece?.edges[0] ?? null,
    [selectedPiece, selectedEdgeId]
  );

  if (!project) {
    return (
      <div className="h-screen w-screen flex items-center justify-center bg-[#EAECEF] text-slate-600 text-sm">
        KnitForm Studio yükleniyor...
      </div>
    );
  }

  return (
    <div className="h-screen w-screen flex flex-col bg-[#EAECEF] text-[#1E2430] overflow-hidden">
      {/* Hidden .shp File Input */}
      <input
        ref={fileInputRef}
        type="file"
        accept=".shp,.shv"
        onChange={handleImportShpFile}
        className="hidden"
      />

      {/* TOP PHOTOSHOP-STYLE SLIM OPTIONS BAR (Icons & Compact Numbers) */}
      <header className="h-10 flex-none bg-[#F4F6F9] border-b border-[#D5D9E0] px-2.5 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          {/* App Logo Badge */}
          <div className="flex items-center gap-1.5 pr-2 border-r border-[#D5D9E0]">
            <div className="w-6 h-6 rounded bg-blue-600 flex items-center justify-center text-white font-bold text-xs shadow-2xs">
              KF
            </div>
            <span className="font-bold text-xs tracking-tight text-slate-800">KnitForm</span>
          </div>

          {/* FF | k&w Mode Switch */}
          <div className="flex items-center bg-[#E2E6EC] p-0.5 rounded-md">
            <button
              onClick={() => handleModeSwitch("fully_fashioned")}
              className={`px-2 py-0.5 rounded text-[11px] font-bold cursor-pointer transition ${
                project.mode === "fully_fashioned"
                  ? "bg-white text-blue-700 shadow-2xs"
                  : "text-slate-600 hover:text-slate-900"
              }`}
            >
              FF
            </button>
            <button
              onClick={() => handleModeSwitch("knit_and_wear")}
              className={`px-2 py-0.5 rounded text-[11px] font-bold cursor-pointer transition ${
                project.mode === "knit_and_wear"
                  ? "bg-white text-orange-700 shadow-2xs"
                  : "text-slate-600 hover:text-slate-900"
              }`}
            >
              k&w
            </button>
          </div>

          {/* Gauge (Feinheit) & Stitch Density Inline Chips */}
          <div className="flex items-center gap-1 bg-white border border-[#D5D9E0] rounded px-1.5 py-0.5 text-[11px]">
            <span className="text-slate-400 font-bold">E</span>
            <select
              value={project.machine.gauge_e}
              onChange={(e) =>
                commitProject({
                  ...project,
                  machine: { ...project.machine, gauge_e: parseInt(e.target.value, 10) },
                })
              }
              className="font-mono font-bold text-slate-800 bg-transparent focus:outline-none cursor-pointer"
            >
              {[3, 5, 7, 10, 12, 14, 16].map((g) => (
                <option key={g} value={g}>
                  {g}
                </option>
              ))}
            </select>
          </div>

          <div
            className="flex items-center gap-1 bg-white border border-[#D5D9E0] rounded px-1.5 py-0.5 text-[11px] font-mono"
            title="10 cm İlmek × Sıra Sıklığı"
          >
            <Grid2x2 className="w-3.5 h-3.5 text-slate-400" />
            <input
              type="number"
              className="w-8 text-center font-semibold focus:outline-none"
              value={project.body_density.stitches_per_10cm}
              onChange={(e) =>
                commitProject({
                  ...project,
                  body_density: {
                    ...project.body_density,
                    stitches_per_10cm: Math.max(5, parseFloat(e.target.value) || 40),
                  },
                })
              }
            />
            <span className="text-slate-400">×</span>
            <input
              type="number"
              className="w-8 text-center font-semibold focus:outline-none"
              value={project.body_density.rows_per_10cm}
              onChange={(e) =>
                commitProject({
                  ...project,
                  body_density: {
                    ...project.body_density,
                    rows_per_10cm: Math.max(5, parseFloat(e.target.value) || 55),
                  },
                })
              }
            />
          </div>

          {/* Size Chips (S M L XL) + Ghost Toggle */}
          <div className="flex items-center gap-0.5 bg-white border border-[#D5D9E0] rounded p-0.5">
            {project.sizes.map((sz) => (
              <button
                key={sz.code}
                onClick={() => setProject({ ...project, active_size: sz.code })}
                className={`px-1.5 py-0.5 rounded text-[10.5px] font-bold cursor-pointer transition ${
                  project.active_size === sz.code
                    ? "bg-blue-600 text-white"
                    : "text-slate-600 hover:bg-slate-100"
                }`}
              >
                {sz.code}
              </button>
            ))}
          </div>

          <button
            onClick={() => setShowGhosts((v) => !v)}
            title="Hayalet Beden Karşılaştırma (S–XL)"
            className={`flex items-center gap-1 px-2 py-1 rounded border text-[10.5px] font-semibold cursor-pointer transition ${
              showGhosts
                ? "bg-blue-50 border-blue-400 text-blue-700"
                : "bg-white border-[#D5D9E0] text-slate-600 hover:bg-slate-50"
            }`}
          >
            <Layers className="w-3.5 h-3.5" /> Hayalet
          </button>

          {/* cm / İlmek View Switch */}
          <div className="flex items-center bg-[#E2E6EC] p-0.5 rounded-md">
            <button
              onClick={() => setUnitMode("cm")}
              className={`px-2 py-0.5 rounded text-[10.5px] font-bold cursor-pointer ${
                unitMode === "cm" ? "bg-white text-slate-800 shadow-2xs" : "text-slate-500"
              }`}
            >
              cm
            </button>
            <button
              onClick={() => setUnitMode("stitches")}
              className={`px-2 py-0.5 rounded text-[10.5px] font-bold cursor-pointer ${
                unitMode === "stitches" ? "bg-white text-blue-700 shadow-2xs" : "text-slate-500"
              }`}
            >
              May
            </button>
          </div>
        </div>

        {/* Right Actions: Undo/Redo + .shp Open / Save + DXF/CSV + Ollama Indicator */}
        <div className="flex items-center gap-1.5">
          <button
            onClick={handleUndo}
            disabled={history.length === 0}
            title="Geri Al"
            className="p-1.5 rounded bg-white border border-[#D5D9E0] hover:bg-slate-50 disabled:opacity-35 cursor-pointer"
          >
            <Undo2 className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={handleRedo}
            disabled={future.length === 0}
            title="Yinele"
            className="p-1.5 rounded bg-white border border-[#D5D9E0] hover:bg-slate-50 disabled:opacity-35 cursor-pointer"
          >
            <Redo2 className="w-3.5 h-3.5" />
          </button>

          <div className="h-5 w-px bg-[#D5D9E0] mx-0.5" />

          <button
            onClick={() => fileInputRef.current?.click()}
            title="Stoll .shp / .shv Aç"
            className="flex items-center gap-1 px-2 py-1 rounded bg-white border border-[#D5D9E0] hover:border-blue-400 text-[11px] font-semibold text-slate-700 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5 text-slate-500" /> Aç
          </button>

          <div className="relative flex items-center">
            <button
              onClick={handleExportShp}
              title="Aktif Parçayı Stoll M1plus .shp (OLE2 CFB v3) Olarak Kaydet"
              className="flex items-center gap-1 px-2.5 py-1 rounded-l bg-blue-600 hover:bg-blue-700 text-white text-[11px] font-bold shadow-2xs cursor-pointer transition"
            >
              <Download className="w-3.5 h-3.5" /> .shp
            </button>
            <button
              onClick={() => setShowExportMenu((v) => !v)}
              title="M1plus Klasörü & Toplu .shp Kaydet"
              className="px-1.5 py-1 rounded-r bg-blue-700 hover:bg-blue-800 text-white border-l border-blue-500 cursor-pointer transition"
            >
              <ChevronDown className="w-3.5 h-3.5" />
            </button>

            {showExportMenu && (
              <div className="absolute right-0 top-9 z-50 w-72 bg-white border border-[#CBD5E1] rounded-lg shadow-xl p-2.5 space-y-2 text-[11px]">
                <div className="flex items-center justify-between">
                  <span className="font-bold text-slate-700 flex items-center gap-1">
                    <FolderCheck className="w-3.5 h-3.5 text-blue-600" />
                    Stoll .shp Kayıt Klasörü
                  </span>
                  {m1plusDetect?.found ? (
                    <span className="px-1.5 py-0.5 rounded bg-emerald-50 text-emerald-700 border border-emerald-200 text-[9.5px] font-bold">
                      M1plus {m1plusDetect.version}
                    </span>
                  ) : (
                    <span className="px-1.5 py-0.5 rounded bg-slate-100 text-slate-600 text-[9.5px] font-semibold">
                      Özel Klasör
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-1 bg-[#F7F8FA] border border-slate-200 rounded px-2 py-1">
                  <span
                    className="flex-1 font-mono text-[10px] text-slate-700 truncate"
                    title={exportDir}
                  >
                    {exportDir || "KnitForm_SHP"}
                  </span>
                  <button
                    onClick={handlePickFolder}
                    className="px-1.5 py-0.5 rounded bg-white border border-slate-300 hover:border-blue-500 text-[10px] font-semibold text-slate-700 cursor-pointer flex-none"
                  >
                    Değiştir
                  </button>
                </div>

                <div className="space-y-1 pt-0.5">
                  <button
                    onClick={() => {
                      setShowExportMenu(false);
                      handleExportShp();
                    }}
                    className="w-full py-1.5 px-2 rounded bg-slate-50 hover:bg-blue-50 border border-slate-200 hover:border-blue-400 text-left font-semibold text-slate-800 cursor-pointer flex items-center justify-between"
                  >
                    <span>Aktif Parçayı Kaydet (.shp)</span>
                    <span className="font-mono text-[10px] text-blue-700">
                      {selectedPiece?.name}
                    </span>
                  </button>

                  <button
                    onClick={() => {
                      handleBatchExportShp(false);
                    }}
                    className="w-full py-1.5 px-2 rounded bg-blue-600 hover:bg-blue-700 text-white text-left font-bold cursor-pointer flex items-center justify-between shadow-2xs"
                  >
                    <span>Tüm Parçaları Toplu Kaydet</span>
                    <span className="font-mono text-[10px] bg-blue-500 px-1.5 py-0.5 rounded">
                      {project.pieces.filter((p) => p.visible).length} .shp ({project.active_size})
                    </span>
                  </button>

                  <button
                    onClick={() => {
                      handleBatchExportShp(true);
                    }}
                    className="w-full py-1.5 px-2 rounded bg-orange-50 hover:bg-orange-100 border border-orange-300 text-orange-900 text-left font-bold cursor-pointer flex items-center justify-between"
                  >
                    <span>Tüm Bedenler Toplu Kaydet</span>
                    <span className="font-mono text-[10px] text-orange-700">
                      {project.pieces.filter((p) => p.visible).length * project.sizes.length} .shp
                    </span>
                  </button>
                </div>

                {lastBatchReport && (
                  <div className="pt-1.5 border-t border-slate-200 text-[10px] text-emerald-800 bg-emerald-50/70 rounded p-1.5">
                    <div className="font-bold">
                      ✓ {lastBatchReport.total_files} dosya kaydedildi (
                      {(lastBatchReport.total_bytes / 1024).toFixed(1)} KB)
                    </div>
                    <div className="font-mono text-[9.5px] text-emerald-700 truncate">
                      {lastBatchReport.target_dir}
                    </div>
                  </div>
                )}
              </div>
            )}
          </div>

          <button
            onClick={() =>
              exportDxfFile(project)
                .then(showToast)
                .catch((e) => showToast(String(e)))
            }
            title="DXF Dışa Aktar"
            className="p-1.5 rounded bg-white border border-[#D5D9E0] hover:border-blue-400 text-slate-600 cursor-pointer"
          >
            <FileCode2 className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() =>
              selectedPiece &&
              exportCsvFile(project, selectedPiece.id)
                .then(showToast)
                .catch((e) => showToast(String(e)))
            }
            title="Basamak Tablosu CSV"
            className="p-1.5 rounded bg-white border border-[#D5D9E0] hover:border-blue-400 text-slate-600 cursor-pointer"
          >
            <Table2 className="w-3.5 h-3.5" />
          </button>

          {/* Ollama Status Pill */}
          <div
            className="flex items-center gap-1.5 px-2 py-1 rounded-full bg-white border border-[#D5D9E0] text-[10.5px] font-semibold"
            title={ollamaStatus?.message ?? "Ollama durumu kontrol ediliyor"}
          >
            <span
              className={`w-2 h-2 rounded-full ${
                ollamaStatus?.online ? "bg-emerald-500" : "bg-amber-400"
              }`}
            />
            <span className="text-slate-700">Ollama</span>
          </div>
        </div>
      </header>

      {/* MAIN WORKSPACE: Photoshop Tool Strip + Visual Template Drawer + Massive White GKS Artboard + Right Visual Dock */}
      <div className="flex-1 flex min-h-0 overflow-hidden">
        {/* 1. LEFT PHOTOSHOP VERTICAL ICON TOOLBAR */}
        <nav className="w-11 flex-none bg-[#EAECEF] border-r border-[#D5D9E0] py-2 flex flex-col items-center gap-1">
          <button
            onClick={() => setShowTemplates((v) => !v)}
            title="Şablon Galerisi"
            className={`w-8 h-8 rounded flex items-center justify-center cursor-pointer transition mb-1 ${
              showTemplates
                ? "bg-blue-600 text-white shadow-2xs"
                : "text-slate-600 hover:bg-white hover:text-slate-900"
            }`}
          >
            <LayoutGrid className="w-4 h-4" />
          </button>
          <div className="w-6 h-px bg-[#CBD5E1] mb-1" />
          {PHOTOSHOP_TOOLS.map((tool) => (
            <button
              key={tool.id}
              onClick={() => {
                setActiveTool(tool.id);
                if (tool.id === "zoom") setZoom((z) => Math.min(2, +(z + 0.15).toFixed(2)));
                if (tool.id === "raglan") {
                  handleRunAgentPrompt("Kol evini çift kesim reglana çevir", "shaping_engineer");
                }
              }}
              title={tool.label}
              className={`w-8 h-8 rounded flex items-center justify-center cursor-pointer transition ${
                activeTool === tool.id
                  ? "bg-white text-blue-700 border border-blue-400 shadow-2xs"
                  : "text-slate-600 hover:bg-white/70 hover:text-slate-900"
              }`}
            >
              {tool.icon}
            </button>
          ))}
        </nav>

        {/* 2. COLLAPSIBLE VISUAL GARMENT TEMPLATE GALLERY ("ŞABLONLAR") */}
        {showTemplates && (
          <aside className="w-[156px] flex-none bg-[#F7F8FA] border-r border-[#D5D9E0] flex flex-col overflow-hidden">
            <div className="px-2.5 py-2 border-b border-[#E2E8F0] flex items-center justify-between">
              <span className="text-[10.5px] font-bold uppercase tracking-wider text-slate-600">
                Şablonlar
              </span>
              <span className="text-[9.5px] font-mono text-slate-400">FF / k&w</span>
            </div>
            <div className="p-2 grid grid-cols-2 gap-1.5 overflow-y-auto">
              {templates.map((tpl) => {
                const isKw = tpl.mode === "knit_and_wear";
                return (
                  <button
                    key={tpl.id}
                    onClick={() => handleLoadTemplate(tpl.id)}
                    title={tpl.description}
                    className="flex flex-col items-center justify-center bg-white border border-[#DCE1E8] hover:border-blue-500 hover:bg-blue-50/40 rounded-md p-1.5 cursor-pointer transition group"
                  >
                    <TemplateSilhouetteIcon iconKey={tpl.icon_key} className="w-11 h-11" />
                    <span className="text-[9.5px] font-semibold text-slate-700 group-hover:text-blue-700 text-center leading-tight mt-0.5">
                      {tpl.name}
                    </span>
                    {isKw && (
                      <span className="mt-0.5 text-[8px] font-bold px-1 rounded bg-orange-100 text-orange-700">
                        k&w
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </aside>
        )}

        {/* 3. MASSIVE WHITE GKS MULTI-PIECE ARTBOARD */}
        <GksArtboard
          project={project}
          proposedProject={proposedProject}
          selectedPieceId={selectedPiece?.id ?? ""}
          selectedEdgeId={selectedEdge?.id ?? null}
          activeTool={activeTool}
          unitMode={unitMode}
          showGhosts={showGhosts}
          ghosts={ghosts}
          zoom={zoom}
          onZoomChange={setZoom}
          onSelectPiece={(pid) => {
            setSelectedPieceId(pid);
            const found = project.pieces.find((p) => p.id === pid);
            setSelectedEdgeId(found?.edges[1]?.id ?? found?.edges[0]?.id ?? null);
          }}
          onSelectEdge={(pid, eid) => {
            setSelectedPieceId(pid);
            setSelectedEdgeId(eid);
          }}
          onOpenRaglanPicker={(pid, eid) => {
            setSelectedPieceId(pid);
            setSelectedEdgeId(eid);
            setInspectorTab("raglan");
          }}
          onQuickEditDimension={handleQuickEditDimension}
          onApplyDiff={() => {
            if (proposedProject) {
              commitProject(proposedProject);
              setProposedProject(null);
              showToast("Ajan değişikliği kalıba uygulandı");
            }
          }}
          onRejectDiff={() => {
            setProposedProject(null);
            showToast("Önizleme iptal edildi");
          }}
        />

        {/* 4. COMPACT PHOTOSHOP-STYLE RIGHT VISUAL DOCK */}
        <RightInspector
          project={project}
          selectedPiece={selectedPiece}
          selectedEdge={selectedEdge}
          raglanModules={raglanModules}
          activeTab={inspectorTab}
          onTabChange={setInspectorTab}
          qaIssues={qaIssues}
          estimate={estimate}
          ollamaStatus={ollamaStatus}
          selectedModel={selectedModel}
          onSelectModel={setSelectedModel}
          agentBusy={agentBusy}
          lastAgentReply={lastAgentReply}
          onSelectPiece={(pid) => {
            setSelectedPieceId(pid);
            const found = project.pieces.find((p) => p.id === pid);
            setSelectedEdgeId(found?.edges[1]?.id ?? found?.edges[0]?.id ?? null);
          }}
          onTogglePieceVisible={handleTogglePieceVisible}
          onSelectEdge={(pid, eid) => {
            setSelectedPieceId(pid);
            setSelectedEdgeId(eid);
          }}
          onUpdateEdge={handleUpdateEdge}
          onAssignRaglanModule={handleAssignRaglanModule}
          onUpdateRaglanParams={handleUpdateRaglanParams}
          onApplyRaglanToAll={handleApplyRaglanToAll}
          onUpdatePieceRib={handleUpdatePieceRib}
          onRunAgentPrompt={handleRunAgentPrompt}
        />
      </div>

      {/* BOTTOM SLIM CAD STATUS BAR */}
      <footer className="h-6 flex-none bg-[#EAECEF] border-t border-[#D5D9E0] px-3 flex items-center justify-between gap-3 text-[10px] text-slate-600 font-mono whitespace-nowrap overflow-hidden">
        <div className="flex items-center gap-3 min-w-0 truncate">
          <span>
            Dosya: <strong className="text-slate-800">{project.name}.shp</strong>
          </span>
          <span>
            Makine: {project.machine.brand} {project.machine.model} (E{project.machine.gauge_e})
          </span>
          <span>
            Sıklık: {project.body_density.stitches_per_10cm}M × {project.body_density.rows_per_10cm}S
          </span>
        </div>
        <div className="flex items-center gap-3 flex-none">
          {toast && (
            <span className="text-blue-700 font-sans font-semibold truncate max-w-[340px]" title={toast}>
              {toast}
            </span>
          )}
          <span>Stoll OLE2 CFB v3 (.shp) Hazır</span>
        </div>
      </footer>
    </div>
  );
}

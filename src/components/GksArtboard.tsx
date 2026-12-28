import React, { useMemo, useRef, useState } from "react";
import { Check, X } from "lucide-react";
import {
  ActiveTool,
  CurveType,
  GhostSizeEntry,
  KnitProject,
  ShapeEdge,
  ShapePiece,
} from "../types/knit";

interface GksArtboardProps {
  project: KnitProject;
  proposedProject: KnitProject | null;
  selectedPieceId: string;
  selectedEdgeId: string | null;
  activeTool: ActiveTool;
  unitMode: "cm" | "stitches";
  showGhosts: boolean;
  ghosts: GhostSizeEntry[];
  zoom: number;
  onZoomChange: (z: number) => void;
  onSelectPiece: (pieceId: string) => void;
  onSelectEdge: (pieceId: string, edgeId: string) => void;
  onOpenRaglanPicker: (pieceId: string, edgeId: string) => void;
  onQuickEditDimension: (
    pieceId: string,
    target: "base_width" | "rib_height" | "edge_dy" | "edge_dx" | "neck_width",
    value: number,
    edgeId?: string
  ) => void;
  onApplyDiff: () => void;
  onRejectDiff: () => void;
}

const PX_PER_CM = 7.2;

function evalCurve(curveType: CurveType, t: number, intensity: number): number {
  const k = Math.min(0.95, Math.max(0.15, intensity));
  if (curveType === "j_curve") {
    return 1 - Math.pow(1 - t, 1 + k * 3.2);
  }
  if (curveType === "reverse_j") {
    return Math.pow(t, 1 + k * 3.2);
  }
  if (curveType === "s_curve") {
    const s = t * t * (3 - 2 * t);
    const blend = 0.35 + k * 0.65;
    return t * (1 - blend) + s * blend;
  }
  return t;
}

interface PieceGeometry {
  outlinePath: string;
  ribPath: string;
  neckPath: string;
  centerX: number;
  baseY: number;
  topY: number;
  totalHeightCm: number;
  halfBasePx: number;
  topHalfPx: number;
  edgeSegments: {
    edge: ShapeEdge;
    rightPath: string;
    leftPath: string;
    midX: number;
    midY: number;
    startY: number;
    endY: number;
  }[];
  nodes: { x: number; y: number; edgeId?: string }[];
}

function buildPieceGeometry(
  piece: ShapePiece,
  originX: number,
  baseY: number,
  staircaseMode: boolean
): PieceGeometry {
  const halfBasePx = (piece.base_width_cm / 2) * PX_PER_CM;
  const ribPx = piece.rib_height_cm * PX_PER_CM;
  const cx = originX;

  const rightPoints: [number, number][] = [
    [cx + halfBasePx, baseY],
    [cx + halfBasePx, baseY - ribPx],
  ];

  let curHalfCm = piece.base_width_cm / 2;
  let curYCm = piece.rib_height_cm;
  const edgeSegments: PieceGeometry["edgeSegments"] = [];
  const nodes: { x: number; y: number; edgeId?: string }[] = [
    { x: cx + halfBasePx, y: baseY },
    { x: cx - halfBasePx, y: baseY },
    { x: cx + halfBasePx, y: baseY - ribPx },
    { x: cx - halfBasePx, y: baseY - ribPx },
  ];

  for (const edge of piece.edges) {
    const startX = curHalfCm;
    const startY = curYCm;
    const segRight: [number, number][] = [[cx + startX * PX_PER_CM, baseY - startY * PX_PER_CM]];

    if (staircaseMode && edge.steps.length > 0 && edge.rows > 0) {
      let accSt = 0;
      let accRows = 0;
      const totalSt = Math.abs(edge.stitches) || 1;
      for (const st of edge.steps) {
        for (let r = 0; r < st.repeat; r++) {
          const prevX = startX + (edge.dx_cm * (accSt / totalSt));
          accRows += st.rows;
          const nextY = startY + edge.dy_cm * (accRows / edge.rows);
          segRight.push([cx + prevX * PX_PER_CM, baseY - nextY * PX_PER_CM]);
          accSt += Math.abs(st.delta_stitches);
          const nextX = startX + (edge.dx_cm * Math.min(1, accSt / totalSt));
          segRight.push([cx + nextX * PX_PER_CM, baseY - nextY * PX_PER_CM]);
        }
      }
      segRight.push([
        cx + (startX + edge.dx_cm) * PX_PER_CM,
        baseY - (startY + edge.dy_cm) * PX_PER_CM,
      ]);
    } else {
      const samples = edge.curve_type === "straight" ? 1 : 14;
      for (let i = 1; i <= samples; i++) {
        const t = i / samples;
        const f = evalCurve(edge.curve_type, t, edge.curve_intensity);
        const px = cx + (startX + edge.dx_cm * f) * PX_PER_CM;
        const py = baseY - (startY + edge.dy_cm * t) * PX_PER_CM;
        segRight.push([px, py]);
      }
    }

    for (let i = 1; i < segRight.length; i++) {
      rightPoints.push(segRight[i]);
    }

    const segLeft = segRight.map(([x, y]) => [2 * cx - x, y] as [number, number]);
    const rightPath = segRight
      .map(([x, y], i) => `${i === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`)
      .join(" ");
    const leftPath = segLeft
      .map(([x, y], i) => `${i === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`)
      .join(" ");

    const midPt = segRight[Math.floor(segRight.length / 2)];
    edgeSegments.push({
      edge,
      rightPath,
      leftPath,
      midX: midPt[0],
      midY: midPt[1],
      startY: baseY - startY * PX_PER_CM,
      endY: baseY - (startY + edge.dy_cm) * PX_PER_CM,
    });

    curHalfCm += edge.dx_cm;
    curYCm += edge.dy_cm;
    nodes.push({ x: cx + curHalfCm * PX_PER_CM, y: baseY - curYCm * PX_PER_CM, edgeId: edge.id });
    nodes.push({ x: cx - curHalfCm * PX_PER_CM, y: baseY - curYCm * PX_PER_CM, edgeId: edge.id });
  }

  const topY = baseY - curYCm * PX_PER_CM;
  const topHalfPx = Math.max(8, curHalfCm * PX_PER_CM);
  const leftPoints = [...rightPoints]
    .reverse()
    .map(([x, y]) => [2 * cx - x, y] as [number, number]);

  // Construct neckline curve across the top if defined
  let neckPath = "";
  let topConnector = "";
  const neckHalfPx = Math.min(topHalfPx - 4, (piece.neckline_width_cm / 2) * PX_PER_CM);
  const neckDepthPx = piece.neckline_depth_cm * PX_PER_CM;

  if (piece.neckline_width_cm > 1 && piece.neckline_depth_cm > 0.5 && neckHalfPx > 8) {
    const isV = piece.neckline_style.toLowerCase().includes("v");
    if (isV) {
      topConnector = `L ${(cx + neckHalfPx).toFixed(1)} ${topY.toFixed(1)} L ${cx.toFixed(1)} ${(
        topY + neckDepthPx
      ).toFixed(1)} L ${(cx - neckHalfPx).toFixed(1)} ${topY.toFixed(1)}`;
      neckPath = `M ${(cx - neckHalfPx).toFixed(1)} ${topY.toFixed(1)} L ${cx.toFixed(1)} ${(
        topY + neckDepthPx
      ).toFixed(1)} L ${(cx + neckHalfPx).toFixed(1)} ${topY.toFixed(1)}`;
    } else {
      topConnector = `L ${(cx + neckHalfPx).toFixed(1)} ${topY.toFixed(1)} Q ${cx.toFixed(1)} ${(
        topY + neckDepthPx * 1.45
      ).toFixed(1)} ${(cx - neckHalfPx).toFixed(1)} ${topY.toFixed(1)}`;
      neckPath = `M ${(cx - neckHalfPx).toFixed(1)} ${topY.toFixed(1)} Q ${cx.toFixed(1)} ${(
        topY + neckDepthPx * 1.45
      ).toFixed(1)} ${(cx + neckHalfPx).toFixed(1)} ${topY.toFixed(1)}`;
    }
  }

  const rightD = rightPoints
    .map(([x, y], i) => `${i === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`)
    .join(" ");
  const leftD = leftPoints
    .map(([x, y]) => `L ${x.toFixed(1)} ${y.toFixed(1)}`)
    .join(" ");
  const outlinePath = `${rightD} ${topConnector} ${leftD} Z`;

  const ribPath =
    ribPx > 0
      ? `M ${(cx - halfBasePx).toFixed(1)} ${baseY.toFixed(1)} L ${(cx + halfBasePx).toFixed(
          1
        )} ${baseY.toFixed(1)} L ${(cx + halfBasePx).toFixed(1)} ${(baseY - ribPx).toFixed(1)} L ${(
          cx - halfBasePx
        ).toFixed(1)} ${(baseY - ribPx).toFixed(1)} Z`
      : "";

  return {
    outlinePath,
    ribPath,
    neckPath,
    centerX: cx,
    baseY,
    topY,
    totalHeightCm: curYCm,
    halfBasePx,
    topHalfPx,
    edgeSegments,
    nodes,
  };
}

const GHOST_COLORS: Record<string, string> = {
  XS: "#06B6D4",
  S: "#0EA5E9",
  M: "#10B981",
  L: "#F59E0B",
  XL: "#8B5CF6",
  XXL: "#EC4899",
};

export const GksArtboard: React.FC<GksArtboardProps> = ({
  project,
  proposedProject,
  selectedPieceId,
  selectedEdgeId,
  activeTool,
  unitMode,
  showGhosts,
  ghosts,
  zoom,
  onZoomChange,
  onSelectPiece,
  onSelectEdge,
  onOpenRaglanPicker,
  onQuickEditDimension,
  onApplyDiff,
  onRejectDiff,
}) => {
  const containerRef = useRef<HTMLDivElement>(null);
  const [pan, setPan] = useState({ x: 34, y: 42 });
  const [dragging, setDragging] = useState(false);
  const dragStart = useRef({ x: 0, y: 0, panX: 0, panY: 0 });
  const [cursorCoords, setCursorCoords] = useState({ x: 0, y: 0 });
  const [editingDim, setEditingDim] = useState<{
    pieceId: string;
    target: "base_width" | "rib_height" | "edge_dy" | "edge_dx" | "neck_width";
    edgeId?: string;
    label: string;
    value: string;
    screenX: number;
    screenY: number;
  } | null>(null);

  const visiblePieces = useMemo(
    () => project.pieces.filter((p) => p.visible),
    [project.pieces]
  );

  // Compute crisp GKS horizontal artboard positions (handles FF side-by-side & k&w centered layout)
  const layoutEntries = useMemo(() => {
    const baseY = 560;
    if (project.mode === "knit_and_wear") {
      return visiblePieces.map((p) => {
        let cx = 620;
        if (p.role === "sleeve_left") cx = 250;
        else if (p.role === "sleeve_right") cx = 990;
        else if (p.role === "back") cx = 626;
        else if (p.role === "collar") cx = 620;
        return {
          piece: p,
          cx,
          baseY: p.role === "collar" ? 130 : baseY,
        };
      });
    }
    let cursorX = 88;
    return visiblePieces.map((p) => {
      const halfW = (p.base_width_cm / 2) * PX_PER_CM;
      const cx = cursorX + halfW;
      cursorX += halfW * 2 + 88;
      return {
        piece: p,
        cx,
        baseY: p.role === "collar" ? 245 : baseY,
      };
    });
  }, [visiblePieces, project.mode]);

  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    const factor = e.deltaY < 0 ? 1.08 : 0.92;
    onZoomChange(Math.min(2.4, Math.max(0.38, +(zoom * factor).toFixed(2))));
  };

  const handleMouseDown = (e: React.MouseEvent) => {
    if (activeTool === "pan" || e.button === 1 || e.altKey) {
      setDragging(true);
      dragStart.current = { x: e.clientX, y: e.clientY, panX: pan.x, panY: pan.y };
    }
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    const rect = containerRef.current?.getBoundingClientRect();
    if (rect) {
      const wx = ((e.clientX - rect.left - pan.x) / zoom / PX_PER_CM).toFixed(1);
      const wy = ((560 - (e.clientY - rect.top - pan.y) / zoom) / PX_PER_CM).toFixed(1);
      setCursorCoords({ x: Number(wx), y: Number(wy) });
    }
    if (dragging) {
      setPan({
        x: dragStart.current.panX + (e.clientX - dragStart.current.x),
        y: dragStart.current.panY + (e.clientY - dragStart.current.y),
      });
    }
  };

  const handleMouseUp = () => setDragging(false);

  const openDimEditor = (
    e: React.MouseEvent,
    pieceId: string,
    target: "base_width" | "rib_height" | "edge_dy" | "edge_dx" | "neck_width",
    label: string,
    currentVal: number,
    edgeId?: string
  ) => {
    e.stopPropagation();
    const rect = containerRef.current?.getBoundingClientRect();
    setEditingDim({
      pieceId,
      target,
      edgeId,
      label,
      value: currentVal.toFixed(1),
      screenX: e.clientX - (rect?.left ?? 0),
      screenY: e.clientY - (rect?.top ?? 0),
    });
  };

  const commitDimEditor = () => {
    if (!editingDim) return;
    const parsed = parseFloat(editingDim.value.replace(",", "."));
    if (!Number.isNaN(parsed) && parsed > 0) {
      onQuickEditDimension(editingDim.pieceId, editingDim.target, parsed, editingDim.edgeId);
    }
    setEditingDim(null);
  };

  const staircaseMode = unitMode === "stitches";

  return (
    <div
      ref={containerRef}
      onWheel={handleWheel}
      onMouseDown={handleMouseDown}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
      onMouseLeave={handleMouseUp}
      className={`relative flex-1 h-full bg-white overflow-hidden select-none ${
        activeTool === "pan" || dragging ? "cursor-grab active:cursor-grabbing" : "cursor-default"
      }`}
    >
      {/* Top & Left Millimeter CAD Rulers */}
      <div className="absolute top-0 left-5 right-0 h-5 bg-[#F4F6F9] border-b border-[#D5D9E0] z-10 flex items-center text-[9px] text-[#64748B] font-mono overflow-hidden pointer-events-none">
        {Array.from({ length: 24 }).map((_, i) => (
          <div
            key={i}
            className="flex-none border-l border-[#CBD5E1] pl-1 h-full flex items-end pb-0.5"
            style={{ width: `${Math.max(40, 10 * PX_PER_CM * zoom)}px` }}
          >
            {i * 10}
          </div>
        ))}
      </div>
      <div className="absolute top-5 left-0 bottom-0 w-5 bg-[#F4F6F9] border-r border-[#D5D9E0] z-10 flex flex-col text-[9px] text-[#64748B] font-mono overflow-hidden pointer-events-none">
        {Array.from({ length: 14 }).map((_, i) => (
          <div
            key={i}
            className="flex-none border-t border-[#CBD5E1] pt-0.5 w-full text-center"
            style={{ height: `${Math.max(36, 10 * PX_PER_CM * zoom)}px` }}
          >
            {i * 10}
          </div>
        ))}
      </div>
      <div className="absolute top-0 left-0 w-5 h-5 bg-[#EAECEF] border-r border-b border-[#D5D9E0] z-20 flex items-center justify-center text-[8px] font-bold text-[#64748B]">
        {unitMode === "cm" ? "cm" : "M"}
      </div>

      {/* Floating AI Diff Approval Bar when Ollama proposes a change */}
      {proposedProject && (
        <div className="absolute top-8 left-1/2 -translate-x-1/2 z-30 flex items-center gap-2 bg-white/95 backdrop-blur border border-emerald-400 shadow-lg rounded-full px-3.5 py-1.5">
          <span className="w-2.5 h-2.5 rounded-full bg-emerald-500 animate-pulse" />
          <span className="text-[11px] font-semibold text-emerald-900">
            Ollama Önizleme (Yeşil Çizgi)
          </span>
          <button
            onClick={onApplyDiff}
            className="flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-emerald-600 hover:bg-emerald-700 text-white text-[11px] font-medium cursor-pointer transition"
          >
            <Check className="w-3.5 h-3.5" /> Uygula
          </button>
          <button
            onClick={onRejectDiff}
            className="flex items-center gap-1 px-2.5 py-0.5 rounded-full bg-slate-100 hover:bg-slate-200 text-slate-700 text-[11px] font-medium cursor-pointer transition"
          >
            <X className="w-3.5 h-3.5" /> İptal
          </button>
        </div>
      )}

      {/* Main SVG Drafting Artboard */}
      <svg className="w-full h-full">
        <defs>
          <pattern
            id="minorGrid"
            width={PX_PER_CM * 2}
            height={PX_PER_CM * 2}
            patternUnits="userSpaceOnUse"
          >
            <path
              d={`M ${PX_PER_CM * 2} 0 L 0 0 0 ${PX_PER_CM * 2}`}
              fill="none"
              stroke="#F1F5F9"
              strokeWidth="0.8"
            />
          </pattern>
          <pattern
            id="majorGrid"
            width={PX_PER_CM * 10}
            height={PX_PER_CM * 10}
            patternUnits="userSpaceOnUse"
          >
            <rect width={PX_PER_CM * 10} height={PX_PER_CM * 10} fill="url(#minorGrid)" />
            <path
              d={`M ${PX_PER_CM * 10} 0 L 0 0 0 ${PX_PER_CM * 10}`}
              fill="none"
              stroke="#E2E8F0"
              strokeWidth="1"
            />
          </pattern>
          <pattern id="ribHatch" width="5" height="8" patternUnits="userSpaceOnUse">
            <rect width="5" height="8" fill="#FFEDD5" fillOpacity="0.82" />
            <line x1="2.5" y1="0" x2="2.5" y2="8" stroke="#EA580C" strokeWidth="0.8" strokeOpacity="0.45" />
          </pattern>
          <marker
            id="dimArrow"
            viewBox="0 0 10 10"
            refX="5"
            refY="5"
            markerWidth="5"
            markerHeight="5"
            orient="auto-start-reverse"
          >
            <path d="M 0 1 L 10 5 L 0 9 z" fill="#2563EB" />
          </marker>
        </defs>

        <g transform={`translate(${pan.x}, ${pan.y}) scale(${zoom})`}>
          {/* Crisp Infinite Light Grid */}
          <rect x="-1500" y="-1000" width="5000" height="3500" fill="url(#majorGrid)" />

          {/* Knit & Wear Orange Crossover Docking Brackets between Sleeves & Body */}
          {project.mode === "knit_and_wear" && (
            <g>
              {/* Left Sleeve <-> Body Crossover Bracket */}
              <path
                d="M 380 230 L 398 230 L 398 318 L 380 318"
                fill="none"
                stroke="#EA580C"
                strokeWidth="2.4"
                strokeLinecap="round"
              />
              <line
                x1="348"
                y1="274"
                x2="398"
                y2="274"
                stroke="#EA580C"
                strokeWidth="2"
                strokeDasharray="4 3"
              />
              <circle cx="398" cy="274" r="5" fill="#EA580C" />
              {/* Right Sleeve <-> Body Crossover Bracket */}
              <path
                d="M 860 230 L 842 230 L 842 318 L 860 318"
                fill="none"
                stroke="#EA580C"
                strokeWidth="2.4"
                strokeLinecap="round"
              />
              <line
                x1="842"
                y1="274"
                x2="892"
                y2="274"
                stroke="#EA580C"
                strokeWidth="2"
                strokeDasharray="4 3"
              />
              <circle cx="842" cy="274" r="5" fill="#EA580C" />
              {/* Crossover Valid Badge */}
              <g transform="translate(620, 118)">
                <rect x="-72" y="-12" width="144" height="22" rx="11" fill="#ECFDF5" stroke="#10B981" strokeWidth="1.2" />
                <text x="0" y="3" textAnchor="middle" fill="#047857" fontSize="10.5" fontWeight="700">
                  ✓ K&W Crossover Senkron
                </text>
              </g>
            </g>
          )}

          {/* Render Each Garment Piece */}
          {layoutEntries.map(({ piece, cx, baseY }) => {
            const isSelected = piece.id === selectedPieceId;
            const isBackLayerKw = project.mode === "knit_and_wear" && piece.role === "back";
            const geo = buildPieceGeometry(piece, cx, baseY, staircaseMode);
            const proposedPiece = proposedProject?.pieces.find((pp) => pp.id === piece.id);
            const proposedGeo = proposedPiece
              ? buildPieceGeometry(proposedPiece, cx, baseY, staircaseMode)
              : null;

            return (
              <g
                key={piece.id}
                onClick={() => onSelectPiece(piece.id)}
                className="cursor-pointer"
                opacity={isBackLayerKw && !isSelected ? 0.42 : 1}
              >
                {/* Ghost Multi-Size Grading Overlay (S, M, L, XL) */}
                {showGhosts && isSelected && ghosts.length > 0 && (
                  <g pointerEvents="none">
                    {ghosts.map((g) => {
                      const gGeo = buildPieceGeometry(g.piece, cx, baseY, false);
                      const col = GHOST_COLORS[g.size] ?? "#94A3B8";
                      return (
                        <path
                          key={g.size}
                          d={gGeo.outlinePath}
                          fill="none"
                          stroke={col}
                          strokeWidth="1.2"
                          strokeDasharray={g.size === project.active_size ? undefined : "4 2.5"}
                          opacity="0.68"
                        />
                      );
                    })}
                  </g>
                )}

                {/* Piece Title Above Shape */}
                <text
                  x={cx}
                  y={geo.topY - 24}
                  textAnchor="middle"
                  fill={isSelected ? "#1D4ED8" : "#334155"}
                  fontSize="13"
                  fontWeight={isSelected ? "700" : "600"}
                >
                  {piece.name}
                  {project.mode === "knit_and_wear" ? ` (${piece.layer})` : ""}
                </text>

                {/* Main Filled Silhouette */}
                <path
                  d={geo.outlinePath}
                  fill={isSelected ? "#F8FAFF" : "#FFFFFF"}
                  stroke={isSelected ? "#2563EB" : "#475569"}
                  strokeWidth={isSelected ? "2.1" : "1.5"}
                  strokeLinejoin="round"
                />

                {/* Rib Start Band (Orange Vertical Hatch) */}
                {geo.ribPath && (
                  <path
                    d={geo.ribPath}
                    fill="url(#ribHatch)"
                    stroke="#EA580C"
                    strokeWidth="1.2"
                  />
                )}

                {/* Neckline Accent */}
                {geo.neckPath && (
                  <path
                    d={geo.neckPath}
                    fill="none"
                    stroke="#EA580C"
                    strokeWidth="2"
                    strokeLinecap="round"
                  />
                )}

                {/* Symmetry Center Axis (Red Dashed) */}
                {piece.symmetric && (
                  <line
                    x1={cx}
                    y1={geo.topY - 8}
                    x2={cx}
                    y2={baseY + 8}
                    stroke="#EF4444"
                    strokeWidth="1.1"
                    strokeDasharray="4 4"
                    opacity="0.7"
                    pointerEvents="none"
                  />
                )}

                {/* Interactive Edge Hit Targets, Raglan Badges & Selected Edge Highlight */}
                {geo.edgeSegments.map((seg) => {
                  const isEdgeSel = isSelected && seg.edge.id === selectedEdgeId;
                  const isRaglanZone =
                    seg.edge.function === "narrowing" || seg.edge.raglan_module !== null;
                  const rm = seg.edge.raglan_module;
                  const badgeLabel = rm
                    ? `⟋ ${rm.module_name.slice(0, 14)} · ${rm.width_needles}M`
                    : "+ M1+ Reglan";
                  return (
                    <g key={seg.edge.id}>
                      <path
                        d={seg.rightPath}
                        fill="none"
                        stroke={isEdgeSel ? "#EA580C" : isRaglanZone ? "#F97316" : "transparent"}
                        strokeWidth={isEdgeSel ? "3.4" : isRaglanZone ? "2.4" : "10"}
                        strokeDasharray={!isEdgeSel && isRaglanZone ? "5 3" : undefined}
                        strokeLinecap="round"
                        onClick={(e) => {
                          e.stopPropagation();
                          onSelectEdge(piece.id, seg.edge.id);
                        }}
                      />
                      <path
                        d={seg.leftPath}
                        fill="none"
                        stroke={isEdgeSel ? "#EA580C" : isRaglanZone ? "#F97316" : "transparent"}
                        strokeWidth={isEdgeSel ? "3.4" : isRaglanZone ? "2.4" : "10"}
                        strokeDasharray={!isEdgeSel && isRaglanZone ? "5 3" : undefined}
                        strokeLinecap="round"
                        onClick={(e) => {
                          e.stopPropagation();
                          onSelectEdge(piece.id, seg.edge.id);
                        }}
                      />
                      {/* Clickable On-Canvas M1plus Raglan Module Pill */}
                      {isRaglanZone && (
                        <g
                          transform={`translate(${(seg.midX - 4).toFixed(1)}, ${(seg.midY - 2).toFixed(1)})`}
                          onClick={(e) => {
                            e.stopPropagation();
                            onOpenRaglanPicker(piece.id, seg.edge.id);
                          }}
                          className="cursor-pointer"
                        >
                          <rect
                            x="-56"
                            y="-10"
                            width="112"
                            height="19"
                            rx="9.5"
                            fill={isEdgeSel ? "#FFF7ED" : "#FFFFFF"}
                            stroke={isEdgeSel ? "#EA580C" : "#FDBA74"}
                            strokeWidth={isEdgeSel ? "1.4" : "1"}
                          />
                          <text
                            x="0"
                            y="3"
                            textAnchor="middle"
                            fill="#9A3412"
                            fontSize="9.5"
                            fontWeight="700"
                          >
                            {badgeLabel}
                          </text>
                        </g>
                      )}
                    </g>
                  );
                })}

                {/* Control Nodes (Photoshop Pen/Node Style) */}
                {isSelected &&
                  geo.nodes.map((n, i) => (
                    <circle
                      key={i}
                      cx={n.x}
                      cy={n.y}
                      r={activeTool === "node" ? 4.2 : 3}
                      fill="#FFFFFF"
                      stroke="#2563EB"
                      strokeWidth="1.6"
                    />
                  ))}

                {/* GKS Dimension Arrows Directly on Shape (Clickable to Edit!) */}
                {/* 1. Bottom Width Dimension */}
                <g
                  onClick={(e) =>
                    openDimEditor(e, piece.id, "base_width", `${piece.name} En (cm)`, piece.base_width_cm)
                  }
                  className="cursor-pointer group"
                >
                  <line
                    x1={cx - geo.halfBasePx}
                    y1={baseY + 4}
                    x2={cx - geo.halfBasePx}
                    y2={baseY + 26}
                    stroke="#94A3B8"
                    strokeWidth="0.9"
                  />
                  <line
                    x1={cx + geo.halfBasePx}
                    y1={baseY + 4}
                    x2={cx + geo.halfBasePx}
                    y2={baseY + 26}
                    stroke="#94A3B8"
                    strokeWidth="0.9"
                  />
                  <line
                    x1={cx - geo.halfBasePx + 3}
                    y1={baseY + 20}
                    x2={cx + geo.halfBasePx - 3}
                    y2={baseY + 20}
                    stroke="#2563EB"
                    strokeWidth="1.1"
                    markerStart="url(#dimArrow)"
                    markerEnd="url(#dimArrow)"
                  />
                  <rect
                    x={cx - 32}
                    y={baseY + 11}
                    width="64"
                    height="17"
                    rx="4"
                    fill="#FFFFFF"
                    stroke={isSelected ? "#93C5FD" : "#E2E8F0"}
                    strokeWidth="1"
                  />
                  <text
                    x={cx}
                    y={baseY + 23}
                    textAnchor="middle"
                    fill="#1E3A8A"
                    fontSize="10.5"
                    fontWeight="600"
                    className="group-hover:fill-orange-600"
                  >
                    {unitMode === "cm"
                      ? `${piece.base_width_cm.toFixed(1)}`
                      : `${piece.base_stitches}M`}
                  </text>
                </g>

                {/* 2. Left Total Height Dimension */}
                <g
                  onClick={(e) => {
                    const firstEdge = piece.edges[0];
                    if (firstEdge) {
                      openDimEditor(
                        e,
                        piece.id,
                        "edge_dy",
                        `${piece.name} / ${firstEdge.name} Boy (cm)`,
                        firstEdge.dy_cm,
                        firstEdge.id
                      );
                    }
                  }}
                  className="cursor-pointer group"
                >
                  <line
                    x1={cx - geo.halfBasePx - 24}
                    y1={geo.topY + 3}
                    x2={cx - geo.halfBasePx - 24}
                    y2={baseY - 3}
                    stroke="#2563EB"
                    strokeWidth="1.1"
                    markerStart="url(#dimArrow)"
                    markerEnd="url(#dimArrow)"
                  />
                  <line
                    x1={cx - geo.halfBasePx - 30}
                    y1={geo.topY}
                    x2={cx - geo.topHalfPx - 4}
                    y2={geo.topY}
                    stroke="#94A3B8"
                    strokeWidth="0.8"
                    strokeDasharray="2 2"
                  />
                  <line
                    x1={cx - geo.halfBasePx - 30}
                    y1={baseY}
                    x2={cx - geo.halfBasePx - 4}
                    y2={baseY}
                    stroke="#94A3B8"
                    strokeWidth="0.8"
                    strokeDasharray="2 2"
                  />
                  <rect
                    x={cx - geo.halfBasePx - 48}
                    y={(geo.topY + baseY) / 2 - 9}
                    width="48"
                    height="17"
                    rx="4"
                    fill="#FFFFFF"
                    stroke={isSelected ? "#93C5FD" : "#E2E8F0"}
                    strokeWidth="1"
                  />
                  <text
                    x={cx - geo.halfBasePx - 24}
                    y={(geo.topY + baseY) / 2 + 3}
                    textAnchor="middle"
                    fill="#1E3A8A"
                    fontSize="10.5"
                    fontWeight="600"
                  >
                    {unitMode === "cm"
                      ? `${geo.totalHeightCm.toFixed(1)}`
                      : `${piece.rib_rows + piece.edges.reduce((a, b) => a + b.rows, 0)}S`}
                  </text>
                </g>

                {/* 3. Right Per-Edge Height Callouts for Selected Piece */}
                {isSelected &&
                  geo.edgeSegments.map((seg) => (
                    <g
                      key={`dim-${seg.edge.id}`}
                      onClick={(e) =>
                        openDimEditor(
                          e,
                          piece.id,
                          "edge_dy",
                          `${seg.edge.name} Boy (cm)`,
                          seg.edge.dy_cm,
                          seg.edge.id
                        )
                      }
                      className="cursor-pointer"
                    >
                      <rect
                        x={cx + geo.halfBasePx + 10}
                        y={(seg.startY + seg.endY) / 2 - 9}
                        width="52"
                        height="17"
                        rx="4"
                        fill={seg.edge.id === selectedEdgeId ? "#FFF7ED" : "#FFFFFF"}
                        stroke={seg.edge.id === selectedEdgeId ? "#EA580C" : "#CBD5E1"}
                        strokeWidth="1"
                      />
                      <text
                        x={cx + geo.halfBasePx + 36}
                        y={(seg.startY + seg.endY) / 2 + 3}
                        textAnchor="middle"
                        fill={seg.edge.id === selectedEdgeId ? "#C2410C" : "#334155"}
                        fontSize="10"
                        fontWeight="600"
                      >
                        {unitMode === "cm"
                          ? `${seg.edge.dy_cm.toFixed(1)}`
                          : `${seg.edge.rows}S`}
                      </text>
                    </g>
                  ))}

                {/* 4. Neckline Width Callout */}
                {isSelected && piece.neckline_width_cm > 1 && (
                  <g
                    onClick={(e) =>
                      openDimEditor(
                        e,
                        piece.id,
                        "neck_width",
                        "Yaka Açıklığı (cm)",
                        piece.neckline_width_cm
                      )
                    }
                    className="cursor-pointer"
                  >
                    <rect
                      x={cx - 24}
                      y={geo.topY + 4}
                      width="48"
                      height="15"
                      rx="3"
                      fill="#FFF7ED"
                      stroke="#FDBA74"
                      strokeWidth="1"
                    />
                    <text
                      x={cx}
                      y={geo.topY + 14.5}
                      textAnchor="middle"
                      fill="#C2410C"
                      fontSize="9.5"
                      fontWeight="600"
                    >
                      {unitMode === "cm"
                        ? piece.neckline_width_cm.toFixed(1)
                        : `${Math.round(
                            piece.neckline_width_cm *
                              (project.body_density.stitches_per_10cm / 10)
                          )}M`}
                    </text>
                  </g>
                )}

                {/* Emerald Green AI Diff Proposed Overlay */}
                {proposedGeo && (
                  <g pointerEvents="none">
                    <path
                      d={proposedGeo.outlinePath}
                      fill="#10B981"
                      fillOpacity="0.11"
                      stroke="#10B981"
                      strokeWidth="2.6"
                      strokeDasharray="6 3"
                    />
                  </g>
                )}
              </g>
            );
          })}
        </g>
      </svg>

      {/* Inline GKS Dimension Editor Popover */}
      {editingDim && (
        <div
          className="absolute z-40 bg-white border border-blue-400 shadow-lg rounded-md p-2 w-44"
          style={{
            left: Math.min(editingDim.screenX + 8, (containerRef.current?.clientWidth ?? 600) - 190),
            top: Math.max(28, editingDim.screenY - 24),
          }}
        >
          <div className="text-[10px] font-semibold text-slate-600 mb-1">{editingDim.label}</div>
          <div className="flex items-center gap-1">
            <input
              autoFocus
              type="number"
              step="0.5"
              value={editingDim.value}
              onChange={(e) => setEditingDim({ ...editingDim, value: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter") commitDimEditor();
                if (e.key === "Escape") setEditingDim(null);
              }}
              className="w-full px-1.5 py-0.5 text-xs border border-slate-300 rounded focus:outline-none focus:border-blue-500"
            />
            <button
              onClick={commitDimEditor}
              className="p-1 rounded bg-blue-600 text-white hover:bg-blue-700 cursor-pointer"
              title="Uygula"
            >
              <Check className="w-3.5 h-3.5" />
            </button>
            <button
              onClick={() => setEditingDim(null)}
              className="p-1 rounded bg-slate-100 text-slate-600 hover:bg-slate-200 cursor-pointer"
              title="İptal"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Ghost Legend Pill (Bottom Left) */}
      {showGhosts && (
        <div className="absolute bottom-3 left-8 z-20 flex items-center gap-2 bg-white/90 border border-[#D5D9E0] rounded px-2 py-1 shadow-xs text-[10px]">
          <span className="font-semibold text-slate-500">Hayalet:</span>
          {project.sizes.map((sz) => (
            <span key={sz.code} className="flex items-center gap-1 font-semibold">
              <span
                className="w-2 h-2 rounded-full"
                style={{ backgroundColor: GHOST_COLORS[sz.code] ?? "#64748B" }}
              />
              {sz.code}
            </span>
          ))}
        </div>
      )}

      {/* Live Cursor Coordinates Badge (Bottom Right of Canvas) */}
      <div className="absolute bottom-3 right-3 z-20 bg-white/90 border border-[#D5D9E0] rounded px-2 py-0.5 text-[10px] font-mono text-slate-600 pointer-events-none">
        X: {cursorCoords.x.toFixed(1)} cm · Y: {cursorCoords.y.toFixed(1)} cm · %
        {Math.round(zoom * 100)}
      </div>
    </div>
  );
};

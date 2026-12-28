import React from "react";
import { CurveType, PieceRole } from "../types/knit";

/** Crisp visual garment template silhouettes (GKS Template Gallery style) */
export const TemplateSilhouetteIcon: React.FC<{ iconKey: string; className?: string }> = ({
  iconKey,
  className = "w-11 h-11",
}) => {
  const stroke = "#2563EB";
  const fill = "#EFF6FF";
  const accent = "#EA580C";

  switch (iconKey) {
    case "vneck":
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M16 14 L24 11 L32 24 L40 11 L48 14 L56 32 L49 36 L45 24 L45 53 L19 53 L19 24 L15 36 L8 32 Z"
            fill={fill}
            stroke={stroke}
            strokeWidth="1.8"
            strokeLinejoin="round"
          />
          <rect x="19" y="48" width="26" height="5" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
          <path d="M24 11 L32 24 L40 11" stroke={accent} strokeWidth="1.8" />
        </svg>
      );
    case "raglan":
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M22 12 Q32 17 42 12 L56 30 L49 35 L45 25 L45 53 L19 53 L19 25 L15 35 L8 30 Z"
            fill={fill}
            stroke={stroke}
            strokeWidth="1.8"
            strokeLinejoin="round"
          />
          <line x1="25" y1="13" x2="19" y2="27" stroke={accent} strokeWidth="1.6" strokeDasharray="2 1.5" />
          <line x1="39" y1="13" x2="45" y2="27" stroke={accent} strokeWidth="1.6" strokeDasharray="2 1.5" />
          <rect x="19" y="48" width="26" height="5" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
        </svg>
      );
    case "cardigan":
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M16 14 L25 11 L32 24 L39 11 L48 14 L56 32 L49 36 L45 24 L45 53 L19 53 L19 24 L15 36 L8 32 Z"
            fill={fill}
            stroke={stroke}
            strokeWidth="1.8"
            strokeLinejoin="round"
          />
          <line x1="32" y1="24" x2="32" y2="53" stroke={stroke} strokeWidth="1.8" />
          <circle cx="30" cy="31" r="1.1" fill={accent} />
          <circle cx="30" cy="38" r="1.1" fill={accent} />
          <circle cx="30" cy="45" r="1.1" fill={accent} />
          <rect x="19" y="48" width="26" height="5" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
        </svg>
      );
    case "sleeve":
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M23 54 L18 24 Q24 10 32 10 Q40 10 46 24 L41 54 Z"
            fill={fill}
            stroke={stroke}
            strokeWidth="1.8"
            strokeLinejoin="round"
          />
          <rect x="23" y="48" width="18" height="6" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
          <line x1="32" y1="10" x2="32" y2="54" stroke="#EF4444" strokeWidth="1" strokeDasharray="2 2" />
        </svg>
      );
    case "polo":
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M16 15 L25 11 Q32 15 39 11 L48 15 L56 32 L49 36 L45 25 L45 53 L19 53 L19 25 L15 36 L8 32 Z"
            fill={fill}
            stroke={stroke}
            strokeWidth="1.8"
          />
          <path d="M24 11 L29 19 L32 15 L35 19 L40 11" fill="#DBEAFE" stroke={stroke} strokeWidth="1.4" />
          <rect x="30.5" y="15" width="3" height="12" fill="#FFFFFF" stroke={accent} strokeWidth="1.1" />
          <rect x="19" y="48" width="26" height="5" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
        </svg>
      );
    case "kw_raglan":
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M22 13 Q32 18 42 13 L57 34 L50 38 L44 26 L44 53 L20 53 L20 26 L14 38 L7 34 Z"
            fill="#E0F2FE"
            stroke={stroke}
            strokeWidth="1.8"
          />
          <circle cx="20" cy="26" r="2.6" fill={accent} />
          <circle cx="44" cy="26" r="2.6" fill={accent} />
          <line x1="25" y1="14" x2="20" y2="26" stroke={accent} strokeWidth="1.5" />
          <line x1="39" y1="14" x2="44" y2="26" stroke={accent} strokeWidth="1.5" />
          <rect x="20" y="48" width="24" height="5" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
        </svg>
      );
    case "kw_saddle":
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M22 13 Q32 17 42 13 L56 32 L49 36 L44 24 L44 53 L20 53 L20 24 L15 36 L8 32 Z"
            fill="#E0F2FE"
            stroke={stroke}
            strokeWidth="1.8"
          />
          <path d="M16 17 L25 14 L25 19 L17 22 Z" fill="#FED7AA" stroke={accent} strokeWidth="1.2" />
          <path d="M48 17 L39 14 L39 19 L47 22 Z" fill="#FED7AA" stroke={accent} strokeWidth="1.2" />
          <rect x="20" y="48" width="24" height="5" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
        </svg>
      );
    default:
      // crewneck
      return (
        <svg viewBox="0 0 64 64" className={className} fill="none">
          <path
            d="M17 14 L24 11 Q32 19 40 11 L47 14 L55 32 L48 36 L44 24 L44 53 L20 53 L20 24 L16 36 L9 32 Z"
            fill={fill}
            stroke={stroke}
            strokeWidth="1.8"
            strokeLinejoin="round"
          />
          <path d="M24 11 Q32 21 40 11" stroke={accent} strokeWidth="1.6" />
          <rect x="20" y="48" width="24" height="5" fill="#FFEDD5" stroke={accent} strokeWidth="1.2" />
        </svg>
      );
  }
};

/** Schematic knitting module diagrams (Stoll style) */
export const KnittingModuleIcon: React.FC<{
  kind: "rib1x1" | "rib2x2" | "narrow1" | "narrow2" | "bind_off" | "fade_out";
  className?: string;
}> = ({ kind, className = "w-9 h-9" }) => {
  const s = "#334155";
  const hi = "#2563EB";
  const or = "#EA580C";

  switch (kind) {
    case "rib1x1":
      return (
        <svg viewBox="0 0 48 48" className={className} fill="none">
          {[8, 20, 32].map((x) => (
            <path key={x} d={`M${x} 38 V14 C${x} 8 ${x + 6} 8 ${x + 6} 14 V38`} stroke={hi} strokeWidth="2" />
          ))}
          {[14, 26, 38].map((x) => (
            <path key={x} d={`M${x} 40 V20 C${x} 16 ${x + 4} 16 ${x + 4} 20 V40`} stroke={s} strokeWidth="1.5" strokeDasharray="2 1.5" />
          ))}
        </svg>
      );
    case "rib2x2":
      return (
        <svg viewBox="0 0 48 48" className={className} fill="none">
          {[7, 13, 29, 35].map((x) => (
            <path key={x} d={`M${x} 38 V13 C${x} 8 ${x + 4} 8 ${x + 4} 13 V38`} stroke={hi} strokeWidth="1.9" />
          ))}
          {[20, 24].map((x) => (
            <line key={x} x1={x} y1="16" x2={x} y2="38" stroke={s} strokeWidth="1.5" strokeDasharray="2 2" />
          ))}
        </svg>
      );
    case "narrow1":
      return (
        <svg viewBox="0 0 48 48" className={className} fill="none">
          <path d="M12 40 L20 12" stroke={s} strokeWidth="2" />
          <path d="M36 40 L28 12" stroke={s} strokeWidth="2" />
          <path d="M16 28 L29 19" stroke={hi} strokeWidth="2.2" />
          <path d="M25 18 L30 19 L28 24" stroke={hi} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );
    case "narrow2":
      return (
        <svg viewBox="0 0 48 48" className={className} fill="none">
          <path d="M10 40 L18 12" stroke={s} strokeWidth="1.8" />
          <path d="M38 40 L30 12" stroke={s} strokeWidth="1.8" />
          <path d="M14 30 L32 18" stroke={hi} strokeWidth="2.1" />
          <path d="M34 30 L16 18" stroke={or} strokeWidth="2.1" />
          <path d="M28 17 L33 18 L31 23" stroke={hi} strokeWidth="1.8" />
          <path d="M20 17 L15 18 L17 23" stroke={or} strokeWidth="1.8" />
        </svg>
      );
    case "bind_off":
      return (
        <svg viewBox="0 0 48 48" className={className} fill="none">
          <path d="M8 22 Q16 14 24 22 Q32 30 40 22" stroke={or} strokeWidth="2.4" />
          {[12, 20, 28, 36].map((x) => (
            <path key={x} d={`M${x} 40 V24 C${x} 20 ${x + 4} 20 ${x + 4} 24 V40`} stroke={s} strokeWidth="1.6" />
          ))}
        </svg>
      );
    default:
      return (
        <svg viewBox="0 0 48 48" className={className} fill="none">
          <path d="M14 40 L21 10" stroke={hi} strokeWidth="2" strokeDasharray="3 2" />
          <path d="M34 40 L27 10" stroke={hi} strokeWidth="2" strokeDasharray="3 2" />
          <line x1="24" y1="8" x2="24" y2="40" stroke="#94A3B8" strokeWidth="1.2" />
        </svg>
      );
  }
};

/** Mini curve icons for Photoshop-style Curve Inspector */
export const CurvePresetIcon: React.FC<{ curve: CurveType; active?: boolean }> = ({
  curve,
  active,
}) => {
  const c = active ? "#FFFFFF" : "#334155";
  switch (curve) {
    case "straight":
      return (
        <svg viewBox="0 0 24 24" className="w-4 h-4" fill="none">
          <line x1="4" y1="20" x2="20" y2="4" stroke={c} strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case "j_curve":
      return (
        <svg viewBox="0 0 24 24" className="w-4 h-4" fill="none">
          <path d="M4 19 Q18 19 19 5" stroke={c} strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case "reverse_j":
      return (
        <svg viewBox="0 0 24 24" className="w-4 h-4" fill="none">
          <path d="M5 19 Q6 5 20 5" stroke={c} strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case "s_curve":
      return (
        <svg viewBox="0 0 24 24" className="w-4 h-4" fill="none">
          <path d="M4 19 C13 19 11 5 20 5" stroke={c} strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case "double_raglan":
      return (
        <svg viewBox="0 0 24 24" className="w-4 h-4" fill="none">
          <path d="M4 20 H8 V16 H12 V12 H16 V8 H20 V4" stroke={c} strokeWidth="1.9" />
        </svg>
      );
    default:
      return (
        <svg viewBox="0 0 24 24" className="w-4 h-4" fill="none">
          <path d="M4 18 L12 6 L20 18" stroke={c} strokeWidth="2" strokeLinejoin="round" />
        </svg>
      );
  }
};

/** Piece thumbnail mini-icon for Right "Parçalar" dock */
export const PieceThumbIcon: React.FC<{ role: PieceRole; selected?: boolean }> = ({
  role,
  selected,
}) => {
  const stroke = selected ? "#2563EB" : "#475569";
  const fill = selected ? "#DBEAFE" : "#F1F5F9";
  if (role === "sleeve_left" || role === "sleeve_right") {
    return (
      <svg viewBox="0 0 48 48" className="w-10 h-10" fill="none">
        <path d="M16 42 L13 18 Q19 6 24 6 Q29 6 35 18 L32 42 Z" fill={fill} stroke={stroke} strokeWidth="1.7" />
        <rect x="16" y="37" width="16" height="5" fill="#FFEDD5" stroke="#EA580C" strokeWidth="1" />
      </svg>
    );
  }
  if (role === "collar") {
    return (
      <svg viewBox="0 0 48 48" className="w-10 h-10" fill="none">
        <rect x="6" y="17" width="36" height="14" rx="2" fill="#FFEDD5" stroke={stroke} strokeWidth="1.7" />
        {[12, 18, 24, 30, 36].map((x) => (
          <line key={x} x1={x} y1="17" x2={x} y2="31" stroke="#EA580C" strokeWidth="1" opacity="0.7" />
        ))}
      </svg>
    );
  }
  const neckDepth = role === "front" ? 15 : 10;
  return (
    <svg viewBox="0 0 48 48" className="w-10 h-10" fill="none">
      <path
        d={`M12 42 L11 22 Q14 17 14 10 L19 8 Q24 ${neckDepth} 29 8 L34 10 Q34 17 37 22 L36 42 Z`}
        fill={fill}
        stroke={stroke}
        strokeWidth="1.7"
        strokeLinejoin="round"
      />
      <rect x="12" y="37" width="24" height="5" fill="#FFEDD5" stroke="#EA580C" strokeWidth="1" />
    </svg>
  );
};

/** Schematic Stoll M1plus Raglan ([Mindern]) needle-transfer diagrams */
export const M1RaglanDiagramIcon: React.FC<{
  kind: string;
  active?: boolean;
  className?: string;
}> = ({ kind, active, className = "w-9 h-8" }) => {
  const bg = active ? "#EFF6FF" : "#F8FAFC";
  const base = "#475569";
  const blue = "#2563EB";
  const orange = "#EA580C";
  const green = "#059669";

  return (
    <svg viewBox="0 0 56 40" className={className} fill="none">
      <rect x="1" y="1" width="54" height="38" rx="4" fill={bg} stroke={active ? "#93C5FD" : "#E2E8F0"} />
      {/* Base needle dots */}
      {[10, 19, 28, 37, 46].map((x) => (
        <circle key={x} cx={x} cy="32" r="1.7" fill={base} />
      ))}
      {kind === "lr_separate" && (
        <>
          <path d="M10 30 L19 16" stroke={blue} strokeWidth="2" />
          <path d="M15 16 L19 16 L18 20" stroke={blue} strokeWidth="1.6" strokeLinecap="round" />
          <path d="M46 30 L37 10" stroke={orange} strokeWidth="2" />
          <path d="M38 14 L37 10 L41 10" stroke={orange} strokeWidth="1.6" strokeLinecap="round" />
          <line x1="28" y1="7" x2="28" y2="35" stroke="#CBD5E1" strokeDasharray="2 2" />
        </>
      )}
      {kind === "lr_combined" && (
        <>
          <path d="M10 30 L26 12" stroke={blue} strokeWidth="2.1" />
          <path d="M19 30 L33 12" stroke={blue} strokeWidth="2.1" />
          <path d="M46 30 L30 12" stroke={orange} strokeWidth="2.1" />
          <circle cx="28" cy="11" r="2.2" fill={blue} />
        </>
      )}
      {kind === "deck_2" && (
        <>
          <rect x="9" y="10" width="14" height="5" rx="1.5" fill="#DBEAFE" stroke={blue} strokeWidth="1.4" />
          <path d="M10 30 L19 16 M19 30 L28 16" stroke={blue} strokeWidth="2.2" />
          <path d="M24 16 L28 16 L27 20" stroke={blue} strokeWidth="1.7" />
          <path d="M37 30 V12 M46 30 V12" stroke={base} strokeWidth="1.4" opacity="0.45" />
        </>
      )}
      {kind === "deck_3" && (
        <>
          <rect x="8" y="8" width="24" height="5" rx="1.5" fill="#FFEDD5" stroke={orange} strokeWidth="1.4" />
          <path d="M10 30 L19 15 M19 30 L28 15 M28 30 L37 15" stroke={orange} strokeWidth="2.1" />
          <path d="M33 15 L37 15 L36 19" stroke={orange} strokeWidth="1.7" />
        </>
      )}
      {kind === "double_jersey" && (
        <>
          {[10, 19, 28, 37, 46].map((x) => (
            <circle key={`t-${x}`} cx={x} cy="9" r="1.7" fill={blue} />
          ))}
          <path d="M10 30 L19 10 M19 30 L28 10" stroke={blue} strokeWidth="2" />
          <path d="M28 9 L37 29" stroke={orange} strokeWidth="1.8" strokeDasharray="2 1.5" />
        </>
      )}
      {kind === "rib_narrow" && (
        <>
          {[10, 28, 46].map((x) => (
            <circle key={`rt-${x}`} cx={x} cy="9" r="1.8" fill={orange} />
          ))}
          <path d="M10 30 L28 11 M19 30 L37 17" stroke={blue} strokeWidth="2" />
          <path d="M28 11 L37 29" stroke={orange} strokeWidth="1.8" />
        </>
      )}
      {kind === "jacquard" && (
        <>
          <rect x="8" y="9" width="40" height="7" rx="1.5" fill="#EDE9FE" stroke="#7C3AED" strokeWidth="1.2" />
          <path d="M10 30 L19 17 M28 30 L37 17" stroke="#7C3AED" strokeWidth="2" />
          <path d="M19 12 H37" stroke={orange} strokeWidth="1.8" strokeDasharray="3 2" />
        </>
      )}
      {kind === "mg_1x1" && (
        <>
          <path d="M10 30 L28 12" stroke={green} strokeWidth="2.2" />
          <path d="M28 30 L46 12" stroke={green} strokeWidth="2.2" />
          <circle cx="19" cy="21" r="2" fill="none" stroke="#94A3B8" strokeWidth="1.3" />
          <circle cx="37" cy="21" r="2" fill="none" stroke="#94A3B8" strokeWidth="1.3" />
        </>
      )}
      {kind === "multistage" && (
        <>
          <path d="M10 30 L19 22 L28 15 L37 9" stroke={blue} strokeWidth="2" />
          <path d="M19 30 L28 22 L37 15" stroke={orange} strokeWidth="1.8" strokeDasharray="2.5 1.5" />
          <circle cx="19" cy="22" r="2" fill={blue} />
          <circle cx="28" cy="15" r="2" fill={blue} />
          <circle cx="37" cy="9" r="2" fill={orange} />
        </>
      )}
      {kind === "kw_tubular" && (
        <>
          <ellipse cx="28" cy="12" rx="18" ry="5" fill="#E0F2FE" stroke={blue} strokeWidth="1.5" />
          <path d="M12 30 L20 15 M44 30 L36 15" stroke={orange} strokeWidth="2.2" />
          <circle cx="20" cy="15" r="2.2" fill={orange} />
          <circle cx="36" cy="15" r="2.2" fill={orange} />
        </>
      )}
    </svg>
  );
};


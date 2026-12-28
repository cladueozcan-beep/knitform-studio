import {
  AgentResponse,
  AgentRole,
  BatchExportReport,
  GhostSizeEntry,
  KnitProject,
  M1plusDetectResult,
  OllamaStatus,
  ProjectEvalResponse,
  RaglanModuleDef,
  TemplateMeta,
} from "../types/knit";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

const isTauri = () => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

async function httpJson<T>(url: string, init?: RequestInit): Promise<T> {
  const res = await fetch(url, {
    headers: { "Content-Type": "application/json" },
    ...init,
  });
  if (!res.ok) {
    const text = await res.text();
    throw new Error(text || `HTTP ${res.status}`);
  }
  return res.json() as Promise<T>;
}

export async function listTemplates(): Promise<TemplateMeta[]> {
  if (isTauri()) return tauriInvoke<TemplateMeta[]>("cmd_list_templates");
  return httpJson<TemplateMeta[]>("/api/templates");
}

export async function listRaglanModules(): Promise<RaglanModuleDef[]> {
  if (isTauri()) return tauriInvoke<RaglanModuleDef[]>("cmd_list_raglan_modules");
  return httpJson<RaglanModuleDef[]>("/api/raglan-modules");
}

export async function detectM1plusDir(): Promise<M1plusDetectResult> {
  if (isTauri()) return tauriInvoke<M1plusDetectResult>("cmd_detect_m1plus_dir");
  return httpJson<M1plusDetectResult>("/api/stoll/detect");
}

export async function pickExportFolder(defaultDir?: string): Promise<string | null> {
  if (isTauri()) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      directory: true,
      multiple: false,
      defaultPath: defaultDir,
      title: "Stoll .shp Kayıt Klasörü Seçin",
    });
    return typeof selected === "string" ? selected : null;
  }
  const entered = window.prompt("Stoll .shp kayıt klasör yolu:", defaultDir ?? "KnitForm_SHP");
  return entered && entered.trim() ? entered.trim() : null;
}

export async function batchExportShp(
  project: KnitProject,
  targetDir: string,
  allSizes: boolean
): Promise<BatchExportReport> {
  if (isTauri()) {
    return tauriInvoke<BatchExportReport>("cmd_batch_export_shp", {
      project,
      targetDir,
      allSizes,
    });
  }
  return httpJson<BatchExportReport>("/api/export/shp-batch", {
    method: "POST",
    body: JSON.stringify({ project, target_dir: targetDir, all_sizes: allSizes }),
  });
}

export async function loadTemplate(templateId: string): Promise<ProjectEvalResponse> {
  if (isTauri()) return tauriInvoke<ProjectEvalResponse>("cmd_load_template", { templateId });
  return httpJson<ProjectEvalResponse>(`/api/template/${templateId}`);
}

export async function recalculateProject(project: KnitProject): Promise<ProjectEvalResponse> {
  if (isTauri()) return tauriInvoke<ProjectEvalResponse>("cmd_recalculate_project", { project });
  return httpJson<ProjectEvalResponse>("/api/project/recalculate", {
    method: "POST",
    body: JSON.stringify(project),
  });
}

export async function fetchGhosts(
  project: KnitProject,
  pieceId: string
): Promise<GhostSizeEntry[]> {
  if (isTauri()) return tauriInvoke<GhostSizeEntry[]>("cmd_get_ghosts", { project, pieceId });
  return httpJson<GhostSizeEntry[]>("/api/project/ghosts", {
    method: "POST",
    body: JSON.stringify({ project, piece_id: pieceId }),
  });
}

export async function checkOllamaStatus(baseUrl?: string): Promise<OllamaStatus> {
  if (isTauri()) return tauriInvoke<OllamaStatus>("cmd_ollama_status", { baseUrl });
  return httpJson<OllamaStatus>("/api/ollama/status");
}

export async function runAgent(params: {
  prompt: string;
  agent?: AgentRole;
  ollamaUrl?: string;
  model?: string;
  project: KnitProject;
}): Promise<AgentResponse> {
  const request = {
    prompt: params.prompt,
    agent: params.agent ?? "orchestrator",
    ollama_url: params.ollamaUrl ?? "http://127.0.0.1:11434",
    model: params.model ?? null,
    project: params.project,
  };
  if (isTauri()) return tauriInvoke<AgentResponse>("cmd_run_agent", { request });
  return httpJson<AgentResponse>("/api/agent/run", {
    method: "POST",
    body: JSON.stringify(request),
  });
}

export async function exportShpFile(
  project: KnitProject,
  pieceId: string,
  defaultDir?: string
): Promise<string> {
  if (isTauri()) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const defaultName = `${project.name}_${pieceId}_${project.active_size}.shp`;
    const sep = defaultDir?.includes("\\") ? "\\" : "/";
    const defaultPath = defaultDir ? `${defaultDir.replace(/[\\/]+$/, "")}${sep}${defaultName}` : defaultName;
    const filePath = await save({
      defaultPath,
      filters: [{ name: "Stoll Kalıp Dosyası", extensions: ["shp", "shv"] }],
    });
    if (!filePath) return "İptal edildi";
    const bytes = await tauriInvoke<number>("cmd_save_shp_to_path", {
      project,
      pieceId,
      path: filePath,
    });
    return `${defaultName} kaydedildi (${bytes} bayt — Stoll OLE2 CFB v3)`;
  }

  const data = await httpJson<{ filename: string; size_bytes: number; base64_data: string }>(
    "/api/export/shp",
    {
      method: "POST",
      body: JSON.stringify({ project, piece_id: pieceId }),
    }
  );
  triggerBase64Download(data.base64_data, data.filename, "application/octet-stream");
  return `${data.filename} indirildi (${data.size_bytes} bayt — Stoll .shp OLE2 CFB v3)`;
}

export async function importShpBase64(filename: string, base64Data: string) {
  if (isTauri()) {
    return tauriInvoke<{
      piece: KnitProject["pieces"][0];
      density: KnitProject["body_density"];
      gauge_e: number;
      mode: KnitProject["mode"];
    }>("cmd_import_shp_base64", { base64Data });
  }
  return httpJson<{
    piece: KnitProject["pieces"][0];
    density: KnitProject["body_density"];
    gauge_e: number;
    mode: KnitProject["mode"];
  }>("/api/import/shp", {
    method: "POST",
    body: JSON.stringify({ filename, base64_data: base64Data }),
  });
}

export async function exportCsvFile(project: KnitProject, pieceId: string): Promise<string> {
  const filename = `${project.name}_${pieceId}_steps.csv`;
  const content = isTauri()
    ? await tauriInvoke<string>("cmd_export_csv", { project, pieceId })
    : (
        await httpJson<{ filename: string; content: string }>("/api/export/csv", {
          method: "POST",
          body: JSON.stringify({ project, piece_id: pieceId }),
        })
      ).content;
  triggerTextDownload(content, filename, "text/csv;charset=utf-8");
  return `${filename} dışa aktarıldı`;
}

export async function exportDxfFile(project: KnitProject): Promise<string> {
  const filename = `${project.name}_${project.active_size}.dxf`;
  const content = isTauri()
    ? await tauriInvoke<string>("cmd_export_dxf", { project })
    : (
        await httpJson<{ filename: string; content: string }>("/api/export/dxf", {
          method: "POST",
          body: JSON.stringify(project),
        })
      ).content;
  triggerTextDownload(content, filename, "application/dxf");
  return `${filename} dışa aktarıldı`;
}

function triggerBase64Download(base64: string, filename: string, mime: string) {
  const bin = atob(base64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  const blob = new Blob([bytes], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

function triggerTextDownload(text: string, filename: string, mime: string) {
  const blob = new Blob([text], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

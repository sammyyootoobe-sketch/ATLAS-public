import { invoke } from "@tauri-apps/api/core";
import type { AskOpts } from "./ask";

export type SystemState = "Running" | "Paused" | "Stopped";
export interface Overview {
  state: SystemState; model: string; model_is_stub: boolean; data_root: string; fast_root: string;
  pending_approvals: number; active_tasks: number; audit_intact: boolean;
}
export interface OfficeInfo { id: string; name: string; assigned: boolean; position: number; wired: boolean }
export interface Criterion { id: number; text: string; verified: boolean; evidence: string | null; verified_by: string | null }
export interface Task {
  id: number; title: string; objective: string; office: string; status: string; model: string;
  output_path: string | null; created_at: string; updated_at: string; criteria: Criterion[];
}
export interface Approval {
  id: number; task_id: number; office: string; capability: string; summary: string; reason: string;
  state: string; created_at: string; decided_at: string | null;
}
export interface Message { id: number; channel: string; author: string; text: string; created_at: string }
export interface AuditEntry { seq: number; ts: string; actor: string; action: string; detail: string; prev_hash: string; hash: string }
/** Clip settings for "Animate:" in Visual Design (Rust: images::VideoOpts). */
export interface VideoOpts { quality: "fast" | "hd" | "faithful"; seconds: number; sharpen: boolean; smooth: boolean }

/** One ATLAS chat: "atlas" is the earlier single chat, "atlas~<id>" the separate ones (8 Dec). */
export interface ChatInfo { channel: string; title: string; updated: string; count: number }
export const isAtlas = (ch: string) => ch === "atlas" || /^atlas~[a-z0-9]+$/i.test(ch);
export const newChatId = () => "atlas~" + Date.now().toString(36);
export interface SubmitOutcome { task_id: number | null; approval_id: number | null; note: string }

export type RState = "HOT" | "WARM" | "COLD" | "FROZEN";
export interface Hardware { gpu_name: string | null; vram_total_mb: number | null; vram_used_mb: number | null; ram_total_mb: number; ram_available_mb: number; vram_budget_mb: number | null }
export interface ModelSpec { name: string; endpoint: string; model_id: string; size_gb: number; vram_gb: number; context: string; license: string; provenance: string }
export interface ModelRecord extends ModelSpec { id: number; state: RState; role: string; added_at: string }
export interface EvalResult { case_id: string; passed: boolean; latency_ms: number; output: string; evidence: string }
export interface EvalRun { id: number; model: number; suite: string; status: string; passed: number; total: number; avg_latency_ms: number | null; tokens_per_s: number | null; vram_peak_mb: number | null; error: string | null; started_at: string; finished_at: string | null; results: EvalResult[] }

export interface MainModel { installed: boolean; loaded: boolean; light: boolean; idle_minutes: number }

export const api = {
  overview: () => invoke<Overview>("overview"),
  offices: () => invoke<OfficeInfo[]>("offices"),
  tasks: () => invoke<Task[]>("tasks"),
  approvals: () => invoke<Approval[]>("approvals"),
  messages: (channel: string) => invoke<Message[]>("messages", { channel }),
  audit: (limit = 200) => invoke<AuditEntry[]>("audit", { limit }),
  verifyAudit: () => invoke<number | null>("verify_audit"),
  chats: () => invoke<ChatInfo[]>("chats"),
  renameChat: (channel: string, title: string) => invoke<void>("rename_chat", { channel, title }),
  deleteChat: (channel: string) => invoke<number>("delete_chat", { channel }),
  incognito: () => invoke<boolean>("incognito"),
  setIncognito: (on: boolean) => invoke<boolean>("set_incognito", { on }),
  submitPrompt: (channel: string, text: string, video?: VideoOpts, opts?: AskOpts, images?: string[], isClip?: boolean) =>
    invoke<SubmitOutcome>("submit_prompt", { channel, text, video: video ?? null, opts: opts ?? null, images: images ?? null, isClip: isClip ?? null }),
  motionGet: (id: string) => invoke<unknown>("motion_get", { id }),
  motionSave: (id: string, spec: unknown) => invoke<void>("motion_save", { id, spec }),
  motionReview: (desc: string, code: string, frames: string[]) => invoke<{ ok?: boolean; code?: string; problem?: string }>("motion_review", { desc, code, frames }),
  motionExportStart: (id: string, audio: string | null) => invoke<{ width: number; height: number; fps: number }>("motion_export_start", { id, audio }),
  motionExportFrames: (frames: string[]) => invoke<void>("motion_export_frames", { frames }),
  motionExportFinish: (cancel: boolean) => invoke<{ path: string; rel: string }>("motion_export_finish", { cancel }),
  motionSceneReview: (id: string, frames: string[]) => invoke<{ problems: string[]; spec: unknown | null }>("motion_scene_review", { id, frames }),
  decide: (approvalId: number, approve: boolean) => invoke<Task>("decide", { approvalId, approve }),
  setState: (state: "running" | "paused" | "stopped") => invoke<SystemState>("set_state", { state }),
  nuclear: (confirm: string) => invoke<void>("nuclear_shutdown", { confirm }),
  hardware: () => invoke<Hardware>("hardware"),
  mainModel: () => invoke<MainModel>("main_model"),
  setLightMode: (light: boolean) => invoke<void>("set_light_mode", { light }),
  models: () => invoke<ModelRecord[]>("models"),
  addModel: (spec: ModelSpec) => invoke<number>("add_model", { spec }),
  setModelState: (id: number, state: RState) => invoke<ModelRecord>("set_model_state", { id, state }),
  startEval: (id: number) => invoke<number>("start_eval", { id }),
  evalRuns: (id?: number) => invoke<EvalRun[]>("eval_runs", { id: id ?? null }),
  requestPromotion: (id: number) => invoke<SubmitOutcome>("request_promotion", { id }),
};

export const officeName = (offices: OfficeInfo[], id: string) =>
  id === "owner" ? "You" : id === "system" || id === "atlas" ? "ATLAS" : id === "safety-core" ? "Safety Core"
  : id === "council" ? "Council ruling" : id === "council-coordinator" ? "Coordinator · gpt-oss-20b"
  : id === "council-strategist" ? "Strategist · Qwen3.8" : id === "council-supervisor" ? "Supervisor · Gemma 4"
  : (offices.find((o) => o.id === id)?.name ?? id).replace(" Office", "");

export const time = (iso: string) => new Date(iso).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

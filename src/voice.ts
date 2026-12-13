import { invoke } from "@tauri-apps/api/core";

export interface VoiceInfo { installed: boolean; recording: boolean; voices: [number, string][]; default_voice: number; mics: [string, string][] }
export interface Heard { text: string; path: string; seconds: number }

export const voiceApi = {
  info: () => invoke<VoiceInfo>("voice_info"),
  start: () => invoke<string>("voice_start", { mic: voiceSettings().mic }),
  stop: (transcribe = true) => invoke<Heard>("voice_stop", { transcribe }),
  speak: (text: string, voice?: number) => invoke<ArrayBuffer>("voice_speak", { text, voice: voice ?? null }),
  warm: () => invoke<void>("voice_warm"),
};

// Settings are a light per-window convenience; storage can be missing, so every access is guarded.
const KEY = "atlas.voice";
export interface VoiceSettings { speak: boolean; voice: number | null; mic: string | null }
const DEFAULTS: VoiceSettings = { speak: false, voice: null, mic: null };
export function voiceSettings(): VoiceSettings {
  try { return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) || "{}") } } catch { return { ...DEFAULTS } }
}
export function saveVoiceSettings(s: VoiceSettings) {
  try { localStorage.setItem(KEY, JSON.stringify(s)) } catch { /* not saved; still works this session */ }
}

let ctx: AudioContext | null = null;
let current: AudioBufferSourceNode | null = null;

export function stopSpeaking() { try { current?.stop() } catch { /* already ended */ } current = null }

/** Kokoro speaks `text`; resolves when playback ends (or is stopped). */
export async function say(text: string, voice?: number | null): Promise<void> {
  const wav = await voiceApi.speak(text, voice ?? undefined);
  ctx ??= new AudioContext();
  const buf = await ctx.decodeAudioData(wav);
  stopSpeaking();
  const src = ctx.createBufferSource();
  src.buffer = buf; src.connect(ctx.destination); src.start(); current = src;
  await new Promise<void>((r) => { src.onended = () => { if (current === src) current = null; r() } });
}

import { useEffect, useRef, useState } from "react";
import { api, type VideoOpts } from "../api";
import { invoke } from "@tauri-apps/api/core";
import type { Ctx } from "../App";
import { voiceApi, stopSpeaking } from "../voice";
import { ASK_CHOICES, ASK_HELP, loadAsk, saveAsk, type AskOpts } from "../ask";
import { readAttachment, type Attachment } from "../attach";

type Mic = "off" | "on" | "hearing";

export function PromptBar(c: Ctx & {
  value: string; setValue: (v: string) => void; to: string; placeholder: string; onSent?: (channel: string) => void; onStart?: (channel: string, text: string) => void;
  video?: VideoOpts;
}) {
  const [to, setTo] = useState(c.to);
  const [sending, setSending] = useState(false);
  const ta = useRef<HTMLTextAreaElement>(null);
  useEffect(() => { setTo(c.to); }, [c.to]);
  const [voice, setVoice] = useState(false);
  const [mic, setMic] = useState<Mic>("off");
  useEffect(() => { voiceApi.info().then((i) => { setVoice(i.installed); if (i.recording) setMic("on") }).catch(() => {}) }, []);
  // Click to talk, click again to stop. Your words land in the box so you can check them before sending.
  const toggleMic = async () => {
    if (mic === "hearing") return;
    if (mic === "off") {
      stopSpeaking();
      try { await voiceApi.start(); setMic("on") } catch (e) { c.toast(`Microphone: ${e}`) }
      return;
    }
    setMic("hearing");
    try {
      const h = await voiceApi.stop(true);
      if (h.text) c.setValue((c.value.trim() ? c.value.trim() + " " : "") + h.text);
      else c.toast("Didn't catch that");
      ta.current?.focus();
    } catch (e) { c.toast(`Microphone: ${e}`) } finally { setMic("off") }
  };
  const cancelMic = async () => { if (mic !== "on") return; try { await voiceApi.stop(false) } catch { } setMic("off") };
  useEffect(() => { const t = ta.current; if (t) { t.style.height = "auto"; t.style.height = Math.min(160, t.scrollHeight) + "px" } }, [c.value]);

  const [ask, setAsk] = useState<AskOpts>(loadAsk);
  const setOne = <K extends keyof AskOpts>(k: K, v: AskOpts[K]) => { const n = { ...ask, [k]: v }; setAsk(n); saveAsk(n) };
  // Attach a picture or clip (paperclip, paste or drop); ATLAS's eyes answer about it.
  const canAttach = to !== "council" && to !== "visual";
  const [att, setAtt] = useState<Attachment | null>(null);
  const [reading, setReading] = useState(false);
  const fileIn = useRef<HTMLInputElement>(null);
  const take = async (files: File[]) => {
    if (!canAttach || !files.length) return;
    invoke("prefetch_model", { which: "qwen" }).catch(() => { }); // ATLAS's eyes (Qwen3.8) start warming up
    setReading(true);
    try { setAtt(await readAttachment(files)) } catch (e) { c.toast(e instanceof Error ? e.message : String(e)) } finally { setReading(false) }
  };

  // A ref, not just state: two Enter presses within a few ms both saw "not sending" and sent twice (8 Dec "hi" bug).
  const inFlight = useRef(false);
  const send = async () => {
    const text = c.value.trim(); if ((!text && !att) || sending || reading || inFlight.current) return;
    inFlight.current = true;
    setSending(true); c.onStart?.(to, text || (att?.clip ? "(clip)" : "(picture)"));
    try {
      const out = await api.submitPrompt(to, text, to === "visual" ? c.video : undefined, ask, att?.frames, att?.clip);
      c.setValue(""); setAtt(null); if (out.note !== "Replied") c.toast(out.note); await c.refresh(); c.onSent?.(to);
    } catch (e) { c.toast(`Couldn't send: ${e}`) } finally { setSending(false); inFlight.current = false }
  };

  return (<>
    {att && <div className="patt">
      <img src={att.frames[0]} alt="" />
      <span>{att.clip ? `Clip · ATLAS will look at ${att.frames.length} frames` : att.frames.length > 1 ? `${att.frames.length} pictures` : "1 picture"}</span>
      <button onClick={() => setAtt(null)} disabled={sending} aria-label="Remove attachment">✕</button>
    </div>}
    <div className="pbar" onDragOver={(e) => { if (canAttach) e.preventDefault() }}
      onDrop={(e) => { if (!canAttach) return; e.preventDefault(); take(Array.from(e.dataTransfer.files)) }}>
      <textarea ref={ta} rows={1} value={c.value} disabled={sending} aria-label="Prompt"
        placeholder={sending ? (att ? "Looking…" : "Thinking…") : reading ? "Reading the attachment…" : mic === "on" ? "Listening… click the mic when you're done (Esc cancels)" : mic === "hearing" ? "Writing down what you said…" : att ? "Ask about it (or just send)" : c.placeholder}
        onChange={(e) => c.setValue(e.target.value)}
        onPaste={(e) => { const f = Array.from(e.clipboardData.files); if (f.length && canAttach) { e.preventDefault(); take(f) } }}
        onKeyDown={(e) => { if (e.key === "Escape") cancelMic(); if (e.key === "Enter" && !e.shiftKey && !e.repeat && !e.nativeEvent.isComposing) { e.preventDefault(); send() } }} />
      {canAttach && <>
        <input ref={fileIn} type="file" accept="image/*,video/*" multiple hidden
          onChange={(e) => { take(Array.from(e.target.files ?? [])); e.target.value = "" }} />
        <button className="pmic" onClick={() => fileIn.current?.click()} disabled={sending || reading} aria-label="Attach a picture or video" title="Attach a picture or video">
          <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M21 11.5l-8.6 8.6a5.5 5.5 0 0 1-7.8-7.8l9.2-9.2a3.7 3.7 0 0 1 5.2 5.2l-9.2 9.2a1.8 1.8 0 0 1-2.6-2.6l8.5-8.5" /></svg>
        </button>
      </>}
      {voice && <button className={`pmic ${mic}`} onClick={toggleMic} disabled={sending || mic === "hearing"}
        aria-label={mic === "on" ? "Stop listening" : "Talk"} aria-pressed={mic === "on"} title={mic === "on" ? "Microphone is on" : "Talk to ATLAS"}>
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21" /></svg>
      </button>}
      <button className="psend" onClick={send} disabled={sending || reading || (!c.value.trim() && !att)} aria-label="Send">
        <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round"><path d="M12 19V5M5.5 11.5L12 5l6.5 6.5" /></svg>
      </button>
    </div>
    {to !== "council" && <div className="askset" role="group" aria-label="Settings for this message">
      {(Object.keys(ASK_CHOICES) as (keyof typeof ASK_CHOICES)[]).map((k) => (
        <div key={k} className="askg" title={ASK_HELP[k]}>
          <span className="askl">{k === "thinking" ? "Thinking" : k === "quality" ? "Quality" : "Security"}</span>
          <div className="seg sm" role="radiogroup" aria-label={k}>
            {ASK_CHOICES[k].map(([v, label]) => (
              <button key={v} role="radio" aria-checked={ask[k] === v} className={`${ask[k] === v ? "on" : ""}${k === "security" && v === "strict" && ask[k] === v ? " strict" : ""}`}
                onClick={() => setOne(k, v as never)}>{label}</button>))}
          </div>
        </div>))}
    </div>}
  </>);
}

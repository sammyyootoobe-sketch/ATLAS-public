import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, isAtlas, newChatId, officeName, time, type ChatInfo, type Message } from "../api";
import type { Ctx } from "../App";
import { usePoll } from "../usePoll";
import { loadAsk } from "../ask";
import { PromptBar } from "./PromptBar";
import { ClipOptions, loadClipOpts } from "./ClipOptions";
import { VideoJobs } from "./VideoJobs";
import { MessageBody, withoutImages } from "./MessageBody";
import { say, stopSpeaking, voiceApi, voiceSettings, saveVoiceSettings, type VoiceInfo, type VoiceSettings } from "../voice";

interface Prog { stage: string; estimate: number | null; since: number; steps: [number, number] | null }

/** Always shown while a request runs. Real steps when ATLAS knows them (pictures); otherwise the time
 *  so far against ATLAS's own estimate, which it learns from earlier requests. */
function ProgressBar({ p }: { p: Prog }) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => { const i = setInterval(() => setNow(Date.now()), 250); return () => clearInterval(i) }, []);
  const elapsed = Math.max(0, (now - p.since) / 1000);
  let frac: number | null = null, note = "";
  if (p.steps && p.steps[1] > 0) { frac = Math.min(1, p.steps[0] / p.steps[1]); note = p.steps[0] === 0 ? "getting ready" : `step ${p.steps[0]} of ${p.steps[1]}` }
  else if (p.estimate && p.estimate > 0) {
    frac = Math.min(0.95, elapsed / p.estimate);
    note = elapsed > p.estimate * 1.3 ? "taking longer than usual" : `about ${Math.max(1, Math.round(p.estimate - elapsed))} s left`;
  }
  return (
    <div className="prog" role="progressbar" aria-label={p.stage} aria-valuemin={0} aria-valuemax={100} aria-valuenow={frac == null ? undefined : Math.round(frac * 100)}>
      <div className="prog-top"><span>{p.stage}</span><span className="prog-n">{note}</span></div>
      <div className={`prog-track${frac == null ? " ind" : ""}`}><div className="prog-fill" style={frac == null ? undefined : { width: `${frac * 100}%` }} /></div>
    </div>
  );
}

export function Chat(c: Ctx) {
  const [ch, setCh] = useState(c.channel);
  const [clip, setClip] = useState(loadClipOpts);
  const [msgs, setMsgs] = useState<Message[]>([]);
  const [draft, setDraft] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [live, setLive] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [vs, setVs] = useState(voiceSettings());
  const [vinfo, setVinfo] = useState<VoiceInfo | null>(null);
  const hasVoice = !!vinfo?.installed;
  useEffect(() => { voiceApi.info().then(setVinfo).catch(() => {}) }, []);
  const setVoiceSetting = (p: Partial<VoiceSettings>) => { const n = { ...vs, ...p }; setVs(n); saveVoiceSettings(n) };
  const speakOn = useRef(vs.speak); speakOn.current = vs.speak && hasVoice;
  useEffect(() => { if (hasVoice && vs.speak) voiceApi.warm().catch(() => {}) }, [hasVoice, vs.speak]);
  const toggleSpeak = () => { const n = { ...vs, speak: !vs.speak }; if (!n.speak) stopSpeaking(); setVs(n); saveVoiceSettings(n) };
  // When a reply finishes and "Speak replies" is on, read the newest reply aloud.
  const speakLatest = async (channel: string) => {
    if (!speakOn.current) return;
    const last = [...await api.messages(channel)].reverse().find((m) => m.author !== "owner" && m.author !== "system");
    if (last && withoutImages(last.text)) say(withoutImages(last.text), voiceSettings().voice).catch((e) => c.toast(`Voice: ${e}`));
  };
  // Progress bar for the request in flight, and which office is answering (one box).
  const [prog, setProg] = useState<Prog | null>(null);
  const [who, setWho] = useState<string | null>(null);
  useEffect(() => {
    const fresh = (): Prog => ({ stage: "Starting", estimate: null, since: Date.now(), steps: null });
    const un = listen<{ channel: string; text?: string; status?: string; start?: boolean; done?: boolean;
      stage?: string; estimate?: number; progress?: [number, number]; office?: string }>("chat-delta", (e) => {
      const p = e.payload;
      if (p.channel !== ch) return;
      if (p.done) { setLive(null); setPending(null); setStatus(null); setProg(null); setWho(null); load(); speakLatest(ch); return; }
      if (p.start) { setLive(""); setProg((x) => x ?? fresh()); }
      if (p.office) setWho(p.office);
      if (p.stage) setProg({ ...fresh(), stage: p.stage, estimate: p.estimate ?? null });
      else if (p.estimate != null) setProg((x) => ({ ...(x ?? fresh()), estimate: p.estimate!, since: Date.now() }));
      if (p.progress) setProg((x) => ({ ...(x ?? fresh()), steps: p.progress! }));
      if (p.status) { setLive(""); setStatus(p.status); setProg((x) => ({ ...(x ?? fresh()), stage: p.status! })); load(); }
      if (p.text) { setLive((t) => (t ?? "") + p.text); setProg((x) => x && x.stage !== "Writing" ? { ...x, stage: "Writing" } : x); }
    });
    return () => { un.then((f) => f()); };
  }, [ch]);
  // "Redo with…": ask the same thing again, answered by the office you pick.
  const redo = async (m: Message, office: string) => {
    if (!office) return;
    const i = msgs.findIndex((x) => x.id === m.id);
    const asked = [...msgs.slice(0, i)].reverse().find((x) => x.author === "owner");
    if (!asked) { c.toast("Couldn't find the question to redo"); return }
    setPending(asked.text);
    try { const out = await api.submitPrompt(ch, asked.text, undefined, { ...loadAsk(), office }); if (out.note !== "Replied") c.toast(out.note) }
    catch (e) { c.toast(`Couldn't redo: ${e}`) } finally { setPending(null); load() }
  };
  const end = useRef<HTMLDivElement>(null);
  // Only redraw when something changed, so a long chat doesn't re-render every 2.5 s.
  const load = async () => {
    const m = await api.messages(ch);
    const a = (x: Message[]) => x[x.length - 1];
    setMsgs((old) => old.length === m.length && a(old)?.id === a(m)?.id && a(old)?.text === a(m)?.text && old[0]?.channel === m[0]?.channel ? old : m);
  };
  usePoll(load, 2500, [ch]);
  useEffect(() => { end.current?.scrollIntoView({ block: "end" }); }, [msgs.length, pending, live]);

  // Separate ATLAS chats (8 Dec): a list like any chat app, newest first.
  const [chats, setChats] = useState<ChatInfo[]>([]);
  const [confirmDel, setConfirmDel] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const loadChats = async () => setChats(await api.chats());
  usePoll(loadChats, 4000, [ch]);
  const opened = useRef(false);
  useEffect(() => { // Opening the chat screen from the menu shows your newest chat.
    if (!opened.current && ch === "atlas" && chats.length) { opened.current = true; setCh(chats[0].channel) }
  }, [chats]);
  const newChat = () => { setCh(newChatId()); setConfirmDel(null) };
  const removeChat = async (channel: string) => {
    try { await api.deleteChat(channel); c.toast("Chat deleted"); if (channel === ch) setCh(newChatId()); await loadChats() }
    catch (e) { c.toast(String(e)) } finally { setConfirmDel(null) }
  };
  const renameChat = async (channel: string, title: string) => {
    try { if (title.trim()) await api.renameChat(channel, title); await loadChats() } catch (e) { c.toast(String(e)) } finally { setRenaming(null) }
  };
  const thisChat = chats.find((x) => x.channel === ch);
  const name = isAtlas(ch) ? (thisChat?.title ?? "New chat") : ch === "council" ? "Council" : officeName(c.offices, ch);

  return (
    <div className="chat">
      <aside className="clist">
        <div className="cl-h">ATLAS chats</div>
        <button className="newchat" onClick={newChat}>+ New chat</button>
        {isAtlas(ch) && !thisChat && <button className="on">New chat</button>}
        {chats.map((t) => (
          <div key={t.channel} className={`chatrow ${ch === t.channel ? "on" : ""}`}>
            {renaming === t.channel
              ? <input className="chatname" autoFocus defaultValue={t.title} aria-label="Chat name" maxLength={60}
                  onKeyDown={(e) => { if (e.key === "Enter") renameChat(t.channel, e.currentTarget.value); if (e.key === "Escape") setRenaming(null) }}
                  onBlur={(e) => renameChat(t.channel, e.currentTarget.value)} />
              : <button className="chatpick" onClick={() => { setCh(t.channel); setConfirmDel(null) }} title={t.title}>{t.title}</button>}
            {ch === t.channel && renaming !== t.channel && (confirmDel === t.channel
              ? <span className="chatdel"><button className="danger" onClick={() => removeChat(t.channel)}>Delete for good</button><button onClick={() => setConfirmDel(null)}>Keep</button></span>
              : <span className="chattools">
                  <button onClick={() => setRenaming(t.channel)} aria-label="Rename this chat" title="Rename">✎</button>
                  <button onClick={() => setConfirmDel(t.channel)} aria-label="Delete this chat" title="Delete">✕</button>
                </span>)}
          </div>))}
        <div className="cl-h">Council</div>
        <button className={ch === "council" ? "on" : ""} onClick={() => setCh("council")}>Council</button>
        <div className="cl-h">Offices</div>
        {c.offices.filter((o) => o.assigned).map((o) => (
          <button key={o.id} className={ch === o.id ? "on" : ""} onClick={() => setCh(o.id)}>
            {o.name.replace(" Office", "")}
          </button>))}
      </aside>
      <section className="cmain">
        <header className="chead"><div className="ct">{name}</div>
          <div className="cs">{c.overview?.model_is_stub ? "Stub model — no AI connected" : c.overview?.model} · writes need your approval
            {hasVoice && <button className={`cspk ${vs.speak ? "on" : ""}`} onClick={toggleSpeak} aria-pressed={vs.speak}>{vs.speak ? "Speaking replies" : "Speak replies"}</button>}</div>
          {hasVoice && <div className="cvoice">
            <select aria-label="Microphone" value={vs.mic ?? ""} onChange={(e) => setVoiceSetting({ mic: e.target.value || null })}>
              <option value="">Mic: Windows default</option>
              {vinfo!.mics.map(([id, n]) => <option key={id} value={id}>Mic: {n}</option>)}
            </select>
            <select aria-label="Voice" value={vs.voice ?? vinfo!.default_voice} onChange={(e) => { setVoiceSetting({ voice: Number(e.target.value) }); say("Hello, I'm ATLAS.", Number(e.target.value)).catch(() => {}) }}>
              {vinfo!.voices.map(([id, n]) => <option key={id} value={id}>Voice: {n.replace(/^(.)(.)_/, (_, a, g) => `${a === "b" ? "British" : "American"} ${g === "f" ? "female" : "male"}, `)}</option>)}
            </select>
          </div>}</header>
        <div className="msgs"><div className="msgs-in">
          {msgs.length === 0 && <div className="c-empty"><div className="greet">Start a conversation</div><p>Ask {name} anything below.</p></div>}
          {msgs.map((m) => (
            <div key={m.id} className={`m ${m.author === "owner" ? "me" : m.author === "system" ? "sys" : "ai"}`}>
              {m.author !== "owner" && m.author !== "system" && <div className="who">{officeName(c.offices, m.author)} · {time(m.created_at)}
                {isAtlas(ch) && <select className="redo" aria-label="Redo with another office" value="" onChange={(e) => redo(m, e.target.value)}>
                  <option value="">Redo with…</option>
                  <option value="atlas">ATLAS</option>
                  {c.offices.filter((o) => o.assigned && o.id !== m.author).map((o) => <option key={o.id} value={o.id}>{o.name.replace(" Office", "")}</option>)}
                </select>}</div>}
              <div className="b"><MessageBody text={m.text} /></div>
              {m.author === "planning" && m.text.includes("Inbox") && <button className="link" onClick={() => c.go("inbox")}>Open Inbox →</button>}
            </div>))}
          {pending && <div className="m me"><div className="b">{pending}</div></div>}
          {(pending || live !== null) && <div className="m ai"><div className="who">{who ? officeName(c.offices, who) : name}</div>
            {live ? <div className="b">{live}<span className="caret" /></div> : !prog && <div className="b thinking">{status ?? "Thinking"}…</div>}
            <ProgressBar p={prog ?? { stage: status ?? "Sending", estimate: null, since: Date.now(), steps: null }} />
          </div>}
          <div ref={end} />
        </div></div>
        <div className="cfoot">{ch === "visual" && <><VideoJobs onChange={load} /><ClipOptions value={clip} onChange={setClip} /></>}<PromptBar {...c} video={clip} value={draft} setValue={setDraft} to={ch} placeholder={ch === "visual" ? "Describe a picture (or Edit: / Animate: the last one)" : isAtlas(ch) ? "Message ATLAS…" : `Message ${name}…`}
          onStart={(_, t) => setPending(t)} onSent={(to) => { setPending(null); if (to !== ch) setCh(to); load() }} /></div>
      </section>
    </div>
  );
}

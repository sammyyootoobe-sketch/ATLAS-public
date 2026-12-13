import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, type Approval, type MainModel, type OfficeInfo, type Overview, type Task } from "./api";
import { Home } from "./screens/Home";
import { Inbox } from "./screens/Inbox";
import { Mission } from "./screens/Mission";
import { Chat } from "./screens/Chat";
import { Offices } from "./screens/Offices";
import { Safety } from "./screens/Safety";
import { Activity } from "./screens/Activity";
import { Models } from "./screens/Models";
import { SceneBuilder } from "./screens/SceneBuilder";
import { Projects } from "./screens/Projects";
import { Storage } from "./screens/Storage";
import { Settings } from "./screens/Settings";
import { NotBuilt } from "./screens/NotBuilt";
import { Lessons } from "./screens/Lessons";
import { Boundary } from "./Boundary";
import { usePoll } from "./usePoll";
import { Icon } from "./Icons";
import { ALL, NAV, find, groupOf, type NavItem, type Screen } from "./nav";
import { applyAppearance, loadMotion, loadTheme, type Motion, type Theme } from "./theme";

export type { Screen } from "./nav";

export interface Ctx {
  overview: Overview | null; offices: OfficeInfo[]; tasks: Task[]; approvals: Approval[];
  refresh: () => Promise<void>; go: (s: Screen, channel?: string) => void; channel: string;
  toast: (msg: string) => void;
}

/** Which sidebar entry a screen + conversation belongs to. */
const navFor = (s: Screen, ch?: string): string => {
  if (s === "chat") return ch === "council" ? "council" : ch === "visual" ? "visual" : "chat";
  return ALL.find((i) => i.screen === s)?.id ?? "home";
};

export default function App() {
  const [navId, setNavId] = useState("home");
  const [channel, setChannel] = useState("atlas");
  const [overview, setOverview] = useState<Overview | null>(null);
  const [offices, setOffices] = useState<OfficeInfo[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [approvals, setApprovals] = useState<Approval[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [mm, setMm] = useState<MainModel | null>(null);
  const [toasts, setToasts] = useState<{ id: number; msg: string }[]>([]);
  const [theme, setThemeS] = useState<Theme>(loadTheme);
  const [motion, setMotionS] = useState<Motion>(loadMotion);
  const [palette, setPalette] = useState(false);
  const tid = useRef(0);

  useEffect(() => { applyAppearance(theme, motion) }, [theme, motion]);

  const refresh = useCallback(async () => {
    try {
      const [o, f, t, a] = await Promise.all([api.overview(), api.offices(), api.tasks(), api.approvals()]);
      setOverview(o); setOffices(f); setTasks(t); setApprovals(a); setError(null);
      api.mainModel().then(setMm).catch(() => {});
    } catch (e) { setError(String(e)) }
  }, []);
  usePoll(refresh, 3000, [refresh]);

  const toast = useCallback((msg: string) => {
    const id = ++tid.current; setToasts((t) => [...t, { id, msg }]);
    setTimeout(() => setToasts((t) => t.filter((x) => x.id !== id)), 3800);
  }, []);

  // Incognito (8 Dec): off every time ATLAS opens; ending it deletes the session.
  const [incog, setIncog] = useState(false);
  useEffect(() => { api.incognito().then(setIncog).catch(() => {}) }, []);
  const toggleIncognito = async () => {
    try {
      const on = await api.setIncognito(!incog); setIncog(on);
      toast(on ? "Incognito on: nothing from now on is saved" : "Incognito ended: that session's chats, pictures and clips are deleted");
      await refresh();
    } catch (e) { toast(String(e)) }
  };
  const open = useCallback((item: NavItem) => { if (item.channel) setChannel(item.channel); setNavId(item.id); setPalette(false) }, []);
  const go = useCallback((s: Screen, ch?: string) => { if (ch) setChannel(ch); setNavId(navFor(s, ch)) }, []);

  // Ctrl+K: jump anywhere.
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); setPalette((p) => !p) } };
    window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k);
  }, []);

  const item = find(navId) ?? ALL[0];
  const screen = item.screen;
  const ctx: Ctx = { overview, offices, tasks, approvals, refresh, go, channel, toast };
  const pending = approvals.filter((a) => a.state === "pending").length;
  const state = overview?.state ?? "Running";
  const flush = screen === "home" || screen === "chat" || screen === "scene" || screen === "projects";

  return (
    <div className="app">
      <aside className="side glass">
        <div className="brand"><div className="mark" /><div><b>ATLAS</b><small>One System. Many Intelligences.</small></div></div>
        <nav aria-label="ATLAS sections">{NAV.map(([group, items]) => <div key={group} className="ngroup">
          <h6>{group}</h6>
          {items.map((i) => (
            <button key={i.id} className={`${navId === i.id ? "on" : ""} ${i.soon ? "soon" : ""}`} onClick={() => open(i)}
              aria-current={navId === i.id ? "page" : undefined} title={i.soon ? `${i.label}: not built yet` : undefined}>
              <Icon n={i.icon} /><span>{i.label}</span>
              {i.id === "inbox" && pending > 0 && <i className="count">{pending}</i>}
              {i.soon && <em className="soon-tag">Soon</em>}
            </button>))}
        </div>)}</nav>
        <div className="side-foot"><i className={`dot ${overview?.model_is_stub ? "" : "on"}`} />{overview?.model_is_stub ? "No AI connected · stub model" : `Owner · ${overview?.model ?? "…"}`}</div>
      </aside>
      <section className="main">
        <header className="top glass">
          <div className="crumbs"><span>{groupOf(item.id)}</span><Icon n="chev" /><b>{item.label}</b></div>
          <button className="search" onClick={() => setPalette(true)} aria-label="Search ATLAS (Ctrl K)"><Icon n="search" /><span>Search ATLAS…</span><kbd>Ctrl K</kbd></button>
          {mm?.installed && <button className="pill" title={`Frees all VRAM after ${mm.idle_minutes} idle minutes`} onClick={() => go("models")}><i className={`dot ${mm.loaded ? "on" : ""}`} />gpt-oss-20b · {mm.loaded ? (mm.light ? "Light mode" : "Ready") : "Asleep"}</button>}
          <span className={`pill st-${state}`}><i className="dot" />{state === "Running" ? "Running" : state === "Paused" ? "Paused" : "Emergency Stop"}</span>
          <button className={`iconbtn incog-btn ${incog ? "on" : ""}`} onClick={toggleIncognito} aria-pressed={incog}
            aria-label={incog ? "Turn incognito off (deletes this session)" : "Turn incognito on"} title={incog ? "Incognito is on: click to end it and delete this session" : "Incognito: nothing is saved"}><Icon n="incognito" /></button>
          <button className="iconbtn" onClick={() => setThemeS(theme === "dark" ? "light" : "dark")} aria-label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"} title={theme === "dark" ? "Light theme" : "Dark theme"}><Icon n={theme === "dark" ? "sun" : "moon"} /></button>
          <button className="iconbtn" onClick={() => go("inbox")} aria-label={`Owner Inbox, ${pending} waiting`} title="Owner Inbox"><Icon n="bell" />{pending > 0 && <span className="badge">{pending}</span>}</button>
          <button className="safety-btn" onClick={() => go("safety")}><Icon n="power" />Safety</button>
        </header>
        {state !== "Running" && (
          <div className={`strip ${state}`}>{state === "Paused" ? "All offices paused. Nothing new will run until you resume." : "Emergency Stop is active. Only you can clear it."}
            <button className="btn sm" onClick={async () => { await api.setState("running"); await refresh(); toast("ATLAS resumed") }}>{state === "Paused" ? "Resume" : "Clear stop"}</button></div>)}
        {error && <div className="strip Stopped">Couldn't reach the ATLAS core: {error}</div>}
        {incog && <div className="strip incog" role="status"><Icon n="incognito" /><span><b>Incognito</b>: nothing is saved, remembered or logged. Documents, approvals, projects and the Council are off.</span>
          <button className="btn sm" onClick={toggleIncognito}>End and delete</button></div>}
        <main className={`view ${flush ? "flush" : ""}`} key={`${navId}-${channel}-${incog}`}><Boundary name={item.label}>
          {screen === "home" && <Home {...ctx} />}
          {screen === "chat" && <Chat {...ctx} />}
          {screen === "inbox" && <Inbox {...ctx} />}
          {screen === "mission" && <Mission {...ctx} />}
          {screen === "projects" && <Projects {...ctx} />}
          {screen === "storage" && <Storage {...ctx} />}
          {screen === "offices" && <Offices {...ctx} />}
          {screen === "scene" && <SceneBuilder {...ctx} />}
          {screen === "models" && <Models {...ctx} />}
          {screen === "safety" && <Safety {...ctx} />}
          {screen === "activity" && <Activity {...ctx} />}
          {screen === "settings" && <Settings {...ctx} look={{ theme, motion, setTheme: setThemeS, setMotion: setMotionS }} />}
          {screen === "lessons" && <Lessons {...ctx} />}
          {screen === "soon" && <NotBuilt item={item} />}
        </Boundary></main>
      </section>
      {palette && <Palette onPick={open} onClose={() => setPalette(false)} />}
      <div className="toasts" role="status" aria-live="polite">{toasts.map((t) => <div key={t.id} className="toast glass">{t.msg}</div>)}</div>
    </div>
  );
}

/** Ctrl+K: type to find any section; Enter opens it. */
function Palette({ onPick, onClose }: { onPick: (i: NavItem) => void; onClose: () => void }) {
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);
  const hits = useMemo(() => {
    const t = q.trim().toLowerCase();
    return ALL.filter((i) => !t || i.label.toLowerCase().includes(t) || groupOf(i.id).toLowerCase().includes(t));
  }, [q]);
  useEffect(() => setSel(0), [q]);
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowDown") { e.preventDefault(); setSel((s) => Math.min(s + 1, hits.length - 1)) }
    else if (e.key === "ArrowUp") { e.preventDefault(); setSel((s) => Math.max(s - 1, 0)) }
    else if (e.key === "Enter" && hits[sel]) onPick(hits[sel]);
  };
  return <div className="scrim" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose() }}>
    <div className="palette glass" role="dialog" aria-label="Search ATLAS">
      <input autoFocus value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={key} placeholder="Go to…" aria-label="Search sections" />
      <div className="res" role="listbox">{hits.map((i, n) => (
        <button key={i.id} role="option" aria-selected={n === sel} className={`${n === sel ? "on" : ""} ${i.soon ? "soon" : ""}`} onMouseEnter={() => setSel(n)} onClick={() => onPick(i)}>
          <Icon n={i.icon} /><span>{i.label}</span><small>{i.soon ? "Not built yet" : groupOf(i.id)}</small>
        </button>))}
        {hits.length === 0 && <div className="nores">Nothing matches “{q}”.</div>}
      </div>
    </div>
  </div>;
}

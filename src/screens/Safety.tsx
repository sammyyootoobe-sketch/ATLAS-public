import { useRef, useState } from "react";
import { api } from "../api";
import type { Ctx } from "../App";

function HoldButton({ label, cls, onDone }: { label: string; cls: string; onDone: () => void }) {
  const [held, setHeld] = useState(false); const t = useRef<number>(0);
  const start = () => { setHeld(true); t.current = window.setTimeout(() => { setHeld(false); onDone() }, 1500) };
  const stop = () => { setHeld(false); clearTimeout(t.current) };
  return <button className={`hold ${cls} ${held ? "go" : ""}`} onPointerDown={start} onPointerUp={stop} onPointerLeave={stop}><i /><span>{label}</span></button>;
}

export function Safety(c: Ctx) {
  const [confirm, setConfirm] = useState("");
  const [check, setCheck] = useState<string | null>(null);
  const set = async (s: "paused" | "stopped") => { await api.setState(s); await c.refresh(); c.toast(s === "paused" ? "All offices paused" : "Emergency Stop engaged") };

  return <>
    <div className="head"><h1>Safety</h1><p>These controls are real: they change what the ATLAS core allows. The rules below are compiled in and can't be changed by any office.</p></div>
    <section className="group danger-zone">
      <div className="controls">
        <div><HoldButton label="Hold to pause all offices" cls="" onDone={() => set("paused")} /><p>New work stops. Pending approvals are re-checked and blocked.</p></div>
        <div><HoldButton label="Hold for Emergency Stop" cls="danger" onDone={() => set("stopped")} /><p>Everything halts. Survives a restart until you clear it.</p></div>
        <div className="nuke"><input className="inp" value={confirm} onChange={(e) => setConfirm(e.target.value)} placeholder="Type SHUTDOWN" />
          <button className="btn danger" disabled={confirm !== "SHUTDOWN"} onClick={() => api.nuclear(confirm)}>Nuclear Shutdown</button>
          <p>Records an Emergency Stop and closes ATLAS.</p></div>
      </div>
    </section>
    <section className="group">
      <h2>Safety Core rules</h2>
      <ul className="rules">
        <li>Paused or stopped: every action is denied.</li>
        <li>Unassigned or unknown offices can't act.</li>
        <li>Allowed without asking: reading files, saving new files, going online and running code.</li>
        <li>Always asks you first: deleting, overwriting an existing file, files over 500 MB, passwords and logins, the camera and microphone, sending anything as you, and changing the production model.</li>
        <li>Never allowed: writing to or deleting Windows, program folders, or ATLAS's own database, audit trail and backups. Paths with <span className="mono">..</span> are refused.</li>
        <li>Approvals are re-checked at the moment of execution.</li>
      </ul>
    </section>
    <section className="group">
      <h2>Storage</h2>
      <dl className="kv"><dt>Fast NVMe (C:)</dt><dd className="mono">{c.overview?.fast_root} — models, cache, temp, sandbox, index</dd>
        <dt>Durable data (D:)</dt><dd className="mono">{c.overview?.data_root} — database, projects, logs, backups</dd></dl>
    </section>
    <section className="group">
      <h2>Audit trail</h2>
      <p className="muted">Every step is hash-chained. Editing or deleting any past entry breaks the chain.</p>
      <div className="acts"><button className="btn" onClick={async () => { const r = await api.verifyAudit(); setCheck(r === null ? "Intact — every entry verified." : `Broken at entry ${r}.`) }}>Verify audit trail</button>
        {check && <span className={check.startsWith("Intact") ? "ok-t" : "bad-t"}>{check}</span>}</div>
    </section>
  </>;
}

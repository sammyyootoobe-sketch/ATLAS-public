import { useState } from "react";
import { api, officeName, time, type AuditEntry } from "../api";
import type { Ctx } from "../App";
import { usePoll } from "../usePoll";

export function Activity(c: Ctx) {
  const [rows, setRows] = useState<AuditEntry[]>([]);
  const [tech, setTech] = useState(false);
  usePoll(() => api.audit(300).then(setRows), 3000);
  return <>
    <div className="head row-h"><div><h1>Activity</h1><p>Everything ATLAS has done, newest first.</p></div>
      <div className="seg"><button className={!tech ? "on" : ""} onClick={() => setTech(false)}>Plain</button><button className={tech ? "on" : ""} onClick={() => setTech(true)}>Technical</button></div></div>
    <div className="timeline">{(tech ? rows.map((r) => ({ r, n: 1 })) : group(quiet(rows))).map(({ r, n }) => (
      <div key={r.seq} className="tl">
        <div className="when">{time(r.ts)} · {officeName(c.offices, r.actor)}</div>
        {tech ? <div className="mono small">#{r.seq} {r.action} — {r.detail}<br /><span className="soft">hash {r.hash.slice(0, 16)}… prev {r.prev_hash.slice(0, 12)}…</span></div>
          : <div>{plain(r)}{n > 1 && <span className="soft"> ×{n}</span>}</div>}
      </div>))}</div>
  </>;
}

// UI pass (13 Dec): in Plain view, the "memory switched on / model connected" lines that come with every start are
// folded into the "ATLAS started" line next to them. Technical view still shows every entry.
const STARTUP = new Set(["memory.connected", "model.connected"]);
function quiet(rows: AuditEntry[]): AuditEntry[] {
  return rows.filter((r, i) => !STARTUP.has(r.action) || !rows.slice(Math.max(0, i - 3), i + 4).some((x) => x.action === "atlas.started"));
}

// The same plain line several times in a row ("You deleted a lesson" x4) shows once with a count.
function group(rows: AuditEntry[]): { r: AuditEntry; n: number }[] {
  const out: { r: AuditEntry; n: number }[] = [];
  for (const r of rows) {
    const last = out[out.length - 1];
    if (last && plain(last.r) === plain(r)) last.n++; else out.push({ r, n: 1 });
  }
  return out;
}

function plain(r: AuditEntry): string {
  const m: Record<string, string> = {
    "atlas.initialised": "ATLAS was set up for the first time.",
    "atlas.started": "ATLAS started (memory and the AI model connected).",
    "prompt.submitted": "You sent a prompt.",
    "task.created": "Planning turned it into a task with acceptance criteria.",
    "safety.check": "The Safety Core checked the action.",
    "safety.recheck": "The Safety Core re-checked it before running.",
    "approval.requested": "An approval request went to your Inbox.",
    "approval.approved": "You approved it.",
    "approval.rejected": "You rejected it.",
    "file.written": "The file was saved in the projects folder.",
    "criterion.verified": "Quality Assurance verified a criterion with evidence.",
    "criterion.failed": "Quality Assurance could not verify a criterion.",
    "task.status": r.detail.endsWith("complete") ? "The task is complete — every criterion verified." : "The task needs review.",
    "safety.state_change": `Safety state changed: ${r.detail}.`,
    "memory.recall": `ATLAS remembered ${r.detail.split(",").length} related note(s) before answering.`,
    "memory.indexed": `ATLAS added past conversations and files to its memory (${r.detail}).`,
    "memory.connected": "Memory switched on.",
    "chat.reply": "ATLAS replied.",
    "model.connected": "The AI model was connected.",
    "model.unloaded": "The AI model went to sleep to free the graphics card.",
    "model.light_mode": `Light mode turned ${r.detail}.`,
    "lesson.created": `Made a lesson: ${r.detail}.`,
    "web.search": `ATLAS searched the web (${r.detail.split(" for: ")[0]}): ${r.detail.split(" for: ")[1] ?? ""}`,
    "web.online": `You turned the internet ${r.detail}.`,
    "image.requested": `You asked Visual Design: ${r.detail.length > 120 ? r.detail.slice(0, 120) + "…" : r.detail}`,
    "image.generated": `Visual Design finished a picture${(r.detail.match(/ in (\d+) s/) || [])[1] ? ` in ${(r.detail.match(/ in (\d+) s/) || [])[1]} seconds` : ""}.`,
    "lesson.deleted": "You deleted a lesson.",
    "chat.deleted": "A chat was deleted.",
    "chat.routed": `ATLAS passed your message to ${r.detail.split("-> ")[1] ?? "an office"}.`,
  };
  return m[r.action] ?? `${r.action}: ${r.detail}`;
}

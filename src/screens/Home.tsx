import { useMemo, useState } from "react";
import type { Ctx } from "../App";
import { Globe } from "./Globe";
import { PromptBar } from "./PromptBar";
import { newChatId } from "../api";

// UI pass (13 Dec): things the Owner actually does, instead of old developer test prompts.
// Short labels so they fit on one line above the box (UI pass, 13 Dec); clicking fills in the full prompt.
const SUGGEST: [string, string][] = [["Revise for my mocks", "Help me revise for my mocks"], ["Night Signal animation", "Make a text animation for my game Night Signal"],
  ["Draw the Lake District", "Draw the Lake District at sunset"], ["Binary to denary", "Explain binary to denary"]];

export function Home(c: Ctx) {
  const [sheet, setSheet] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  // Each message from Orbital starts a new ATLAS chat (8 Dec).
  const [homeChat] = useState(newChatId);
  const h = new Date().getHours();
  const greet = h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
  const pending = c.approvals.filter((a) => a.state === "pending").length;
  const busy = useMemo(() => new Set(c.tasks.filter((t) => !["complete", "rejected", "blocked"].includes(t.status)).map((t) => t.office)), [c.tasks]);
  const o = c.offices.find((x) => x.id === sheet);

  return (
    <div className="home">
      <Globe offices={c.offices} busy={busy} onPick={setSheet} />
      <div className="home-top">
        <div className="greet">{greet}</div>
        <div className="home-line">
          <button onClick={() => c.go("inbox")}>{pending} approval{pending === 1 ? "" : "s"} waiting</button><span>·</span>
          <button onClick={() => c.go("mission")}>{c.overview?.active_tasks ?? 0} active task{c.overview?.active_tasks === 1 ? "" : "s"}</button>
        </div>
      </div>
      {sheet && (
        <div className="sheet glass">
          <button className="x" onClick={() => setSheet(null)} aria-label="Close">×</button>
          {sheet === "council" ? <>
            <div className="k">Leadership</div><div className="t">Executive Council</div>
            <p>Chief Coordinator, Chief Supervisor and Chief Strategist. Not wired up yet, and the voting rule is still undecided — so every decision comes to you.</p>
          </> : o && <>
            <div className="k">{!o.assigned ? `Reserved position ${o.position}` : o.wired ? "Connected" : "Not wired yet"}</div>
            <div className="t">{o.name}</div>
            <p>{!o.assigned ? "Name and responsibilities haven't been decided." : o.wired ? "Part of the first working workflow." : "This office exists in the organisation but can't take on work in this build."}</p>
            <div className="acts"><button className="btn pri" onClick={() => c.go("offices")}>Open offices</button>
              {o.assigned && <button className="btn" onClick={() => c.go("chat", o.id)}>Message</button>}</div>
          </>}
        </div>)}
      <div className="home-prompt">
        <div className="chips">{SUGGEST.map(([label, full]) => <button key={label} onClick={() => setDraft(full)}>{label}</button>)}</div>
        <PromptBar {...c} value={draft} setValue={setDraft} to={homeChat} placeholder="Ask ATLAS anything…"
          onStart={() => c.go("chat", homeChat)} />
        <div className="hint">Drag the globe to rotate · click an office</div>
      </div>
    </div>
  );
}

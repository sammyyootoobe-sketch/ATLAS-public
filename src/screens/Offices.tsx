import type { Ctx } from "../App";

export function Offices(c: Ctx) {
  return <>
    <div className="head"><h1>Offices</h1><p>18 offices, all named by you. Planning, Quality Assurance and Visual Design are wired into real work; the others can chat, and each one says what it can't do yet.</p></div>
    <div className="offices">{c.offices.map((o) => {
      const active = c.tasks.filter((t) => t.office === o.id && !["complete", "rejected", "blocked"].includes(t.status)).length;
      const done = c.tasks.filter((t) => t.office === o.id && t.status === "complete").length;
      return <div key={o.id} className={`office ${o.assigned ? "" : "un"}`}>
        <div className="num">{String(o.position).padStart(2, "0")}</div>
        <div className="grow"><div className="t">{o.name}</div>
          <div className="d">{!o.assigned ? "Unassigned position" : o.wired ? `Connected · ${active} active · ${done} complete` : "Not wired yet"}</div></div>
        {o.assigned && <button className="btn sm" onClick={() => c.go("chat", o.id)}>Message</button>}
      </div>;
    })}</div>
    <div className="head mt"><h2>Executive Council</h2><p>Chief Coordinator · Chief Supervisor · Chief Strategist. Decided: all three must agree (3/3). Any split comes to you. No tie-breaker.</p></div>
  </>;
}

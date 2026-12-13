import type { Ctx } from "../App";
import { officeName, time } from "../api";

const LABEL: Record<string, string> = {
  planned: "Planned", awaiting_approval: "Waiting for you", verifying: "Being verified", complete: "Complete",
  needs_review: "Needs review", rejected: "Rejected", blocked: "Blocked",
};

export function Mission(c: Ctx) {
  return <>
    <div className="head"><h1>Mission Control</h1><p>Progress counts verified acceptance criteria only — never estimates.</p></div>
    {c.tasks.length === 0 && <div className="empty"><b>No tasks yet</b>Send a prompt from the home screen to start one.</div>}
    <div className="tasks">{c.tasks.map((t) => {
      const v = t.criteria.filter((x) => x.verified).length, n = t.criteria.length;
      return <article key={t.id} className="task">
        <div className="task-h">
          <div><div className="k">{officeName(c.offices, t.office)} · {time(t.created_at)}</div><h2>{t.title}</h2></div>
          <div className="prog"><b>{v}</b><span>of {n} verified</span><div className="bar"><i style={{ width: `${n ? v / n * 100 : 0}%` }} /></div></div>
        </div>
        <div className="task-meta"><span className={`soft s-${t.status}`}>{LABEL[t.status] ?? t.status}</span>
          {t.output_path && <span className="mono soft">{t.output_path}</span>}
          {t.status === "awaiting_approval" && <button className="link" onClick={() => c.go("inbox")}>Review in Inbox →</button>}</div>
        {t.criteria.map((cr) => <div key={cr.id} className="check"><i className={`cbx ${cr.verified ? "on" : ""}`} />
          <div><div>{cr.text}</div>{cr.evidence && <div className="ev mono">{cr.evidence}</div>}</div></div>)}
      </article>;
    })}</div>
  </>;
}

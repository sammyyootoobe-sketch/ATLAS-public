import { useState } from "react";
import { api, officeName, time } from "../api";
import type { Ctx } from "../App";

export function Inbox(c: Ctx) {
  const [sel, setSel] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const a = c.approvals.find((x) => x.id === sel) ?? c.approvals.find((x) => x.state === "pending") ?? c.approvals[0];
  const task = a && c.tasks.find((t) => t.id === a.task_id);

  const decide = async (approve: boolean) => {
    if (!a || busy) return; setBusy(true);
    try {
      const t = await api.decide(a.id, approve);
      const v = t.criteria.filter((x) => x.verified).length;
      c.toast(approve ? (t.status === "complete" ? `Saved and verified — ${v} of ${t.criteria.length} criteria` : `Task is ${t.status.replace("_", " ")}`) : "Rejected. Nothing was written.");
      await c.refresh();
    } catch (e) { c.toast(String(e)) } finally { setBusy(false) }
  };

  return <>
    <div className="head"><h1>Inbox</h1><p>Requests that need your decision. Nothing happens until you approve.</p></div>
    {c.approvals.length === 0 ? <div className="empty"><b>Nothing waiting</b>Ask ATLAS for something from the home screen.</div> :
    <div className="split">
      <div className="list">{c.approvals.map((x) => (
        <button key={x.id} className={`row ${a?.id === x.id ? "on" : ""}`} onClick={() => setSel(x.id)}>
          <i className={`dot ${x.state}`} /><div className="grow"><div className="t">{x.summary.split(/[\\/]/).slice(-2).join("/")}</div>
          <div className="d">{officeName(c.offices, x.office)} · {time(x.created_at)}</div></div>
          {x.state !== "pending" && <span className="soft">{x.state}</span>}
        </button>))}</div>
      {a && <div className="detail">
        <div className="k">{officeName(c.offices, a.office)} is asking</div>
        <h2>{task?.title ?? `Task ${a.task_id}`}</h2>
        <dl className="kv">
          <dt>Action</dt><dd className="mono">{a.summary}</dd>
          <dt>Why it needs you</dt><dd>{a.reason}</dd>
          <dt>Model</dt><dd>{task?.model}</dd>
          <dt>Status</dt><dd>{a.state}{a.decided_at ? ` · ${time(a.decided_at)}` : ""}</dd>
        </dl>
        {task && <><div className="k mt">Acceptance criteria</div>
          {task.criteria.map((cr) => <div key={cr.id} className="check"><i className={`cbx ${cr.verified ? "on" : ""}`} />{cr.text}</div>)}</>}
        {a.state === "pending" && <div className="acts">
          <button className="btn ok" disabled={busy} onClick={() => decide(true)}>Approve</button>
          <button className="btn danger" disabled={busy} onClick={() => decide(false)}>Reject</button></div>}
      </div>}
    </div>}
  </>;
}

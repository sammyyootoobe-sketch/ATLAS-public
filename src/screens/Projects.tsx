import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Ctx } from "../App";
import { officeName } from "../api";

interface Item { id: number; title: string; office: string | null; deadline: string | null; done: boolean; done_at: string | null;
  depends_on: number[]; status: "done" | "ready" | "blocked"; waiting_on: number[]; overdue: boolean }
interface Project { id: number; name: string; goal: string; deadline: string | null; archived: boolean; created_at: string;
  items: Item[]; done: number; total: number; overdue: boolean }

const day = (d: string | null) => d ? new Date(d + "T00:00:00").toLocaleDateString("en-GB", { day: "numeric", month: "short" }) : "";

/** Projects: tasks with an office, a deadline and dependencies. A task can't be ticked until what it needs is done. */
export function Projects(c: Ctx) {
  const [list, setList] = useState<Project[]>([]);
  const [sel, setSel] = useState<number | null>(null);
  const [archived, setArchived] = useState(false);
  const [np, setNp] = useState({ name: "", goal: "", deadline: "" });
  const [nt, setNt] = useState({ title: "", office: "", deadline: "", needs: [] as number[] });
  const [draft, setDraft] = useState<{ title: string; office: string | null; needs: number[] }[] | null>(null);
  const [drafting, setDrafting] = useState(false);
  const planWithAtlas = async () => {
    if (!p) return; const goal = p.goal.trim() || p.name;
    setDrafting(true);
    try { setDraft(await invoke("project_draft", { goal })) } catch (e) { c.toast(`Planning Office: ${e}`) } finally { setDrafting(false) }
  };
  // Accept: create the drafted tasks in order, turning draft positions into the new task ids.
  const acceptDraft = () => p && draft && run(async () => {
    const ids: number[] = [];
    for (const d of draft) ids.push(await invoke<number>("project_add_task", { project: p.id, title: d.title, office: d.office, deadline: null, needs: d.needs.map((n) => ids[n]) }));
    setDraft(null); c.toast(`Added ${ids.length} tasks`);
  });
  const load = async () => {
    try { const l = await invoke<Project[]>("projects", { archived }); setList(l); if (sel === null || !l.some((p) => p.id === sel)) setSel(l[0]?.id ?? null) }
    catch (e) { c.toast(String(e)) }
  };
  useEffect(() => { load() }, [archived]);
  const run = async (f: () => Promise<unknown>) => { try { await f(); await load() } catch (e) { c.toast(String(e)) } };
  const p = list.find((x) => x.id === sel) ?? null;
  const title = (id: number) => p?.items.find((i) => i.id === id)?.title ?? `#${id}`;

  const create = () => run(async () => {
    const id = await invoke<number>("project_create", { name: np.name, goal: np.goal, deadline: np.deadline || null });
    setNp({ name: "", goal: "", deadline: "" }); setSel(id);
  });
  const addTask = () => p && run(async () => {
    await invoke("project_add_task", { project: p.id, title: nt.title, office: nt.office || null, deadline: nt.deadline || null, needs: nt.needs });
    setNt({ title: "", office: nt.office, deadline: "", needs: [] });
  });
  const groups: [string, Item[]][] = p ? [["Ready now", p.items.filter((i) => i.status === "ready")],
    ["Waiting on something", p.items.filter((i) => i.status === "blocked")], ["Done", p.items.filter((i) => i.status === "done")]] : [];

  return (
    <div className="proj">
      <aside className="proj-list">
        {list.map((x) => (
          <button key={x.id} className={`proj-pick ${x.id === sel ? "on" : ""}`} onClick={() => setSel(x.id)}>
            <b>{x.name}</b>
            <span>{x.total ? `${x.done} of ${x.total} done` : "No tasks yet"}{x.deadline ? ` · due ${day(x.deadline)}` : ""}{x.overdue ? " · overdue" : ""}</span>
            <i className="bar"><i style={{ width: `${x.total ? (x.done / x.total) * 100 : 0}%` }} /></i>
          </button>))}
        <div className="proj-new">
          <input placeholder="New project" value={np.name} onChange={(e) => setNp({ ...np, name: e.target.value })} onKeyDown={(e) => e.key === "Enter" && np.name.trim() && create()} />
          {np.name && <>
            <input placeholder="Goal (optional)" value={np.goal} onChange={(e) => setNp({ ...np, goal: e.target.value })} />
            <label>Deadline <input type="date" value={np.deadline} onChange={(e) => setNp({ ...np, deadline: e.target.value })} /></label>
            <button className="btn sm primary" onClick={create}>Create</button></>}
        </div>
        <label className="proj-arch"><input type="checkbox" checked={archived} onChange={(e) => setArchived(e.target.checked)} /> Show archived</label>
      </aside>

      <section className="proj-main">
        {!p && <div className="empty"><b>No projects yet</b>Start one on the left.</div>}
        {p && <>
          <div className="head"><h1>{p.name}{p.archived && <em className="soft"> archived</em>}</h1>
            <p>{p.goal || "No goal written"}{p.deadline && <> · due {day(p.deadline)}</>}{p.overdue && <b className="late"> · overdue</b>}</p>
            <div className="proj-prog"><i className="bar"><i style={{ width: `${p.total ? (p.done / p.total) * 100 : 0}%` }} /></i>
              <span>{p.done} of {p.total} tasks done</span>
              <button className="link" onClick={() => run(() => invoke("project_archive", { id: p.id, archived: !p.archived }))}>{p.archived ? "Restore" : "Archive"}</button></div>
          </div>

          {!draft && <button className="link plan-btn" disabled={drafting} onClick={planWithAtlas}>{drafting ? "The Planning Office is thinking…" : p.items.length ? "Suggest more tasks with the Planning Office" : "Plan this with the Planning Office"}</button>}
          {draft && <div className="proj-draft glass"><h3>The Planning Office suggests</h3>
            {draft.map((d, i) => <div key={i} className="proj-task ready"><i className="num">{i + 1}</i><div className="t"><div>{d.title}</div>
              <small>{[d.office && officeName(c.offices, d.office), d.needs.length > 0 && `after ${d.needs.map((n) => n + 1).join(", ")}`].filter(Boolean).join(" · ")}</small></div></div>)}
            <div className="row"><button className="btn sm primary" onClick={acceptDraft}>Add these tasks</button><button className="btn sm" onClick={() => setDraft(null)}>Discard</button></div>
          </div>}

          {groups.map(([label, items]) => items.length > 0 && <div key={label} className="proj-group"><h3>{label}</h3>
            {items.map((i) => (
              <div key={i.id} className={`proj-task ${i.status}`}>
                <button className={`cbx ${i.done ? "on" : ""}`} disabled={i.status === "blocked"} aria-label={i.done ? "Mark not done" : "Mark done"}
                  title={i.status === "blocked" ? `Waiting on: ${i.waiting_on.map(title).join(", ")}` : ""}
                  onClick={() => run(() => invoke("project_task_done", { id: i.id, done: !i.done }))} />
                <div className="t"><div>{i.title}</div>
                  <small>{[i.office && officeName(c.offices, i.office), i.deadline && `due ${day(i.deadline)}`,
                    i.depends_on.length > 0 && `needs ${i.depends_on.map(title).join(", ")}`].filter(Boolean).join(" · ")}
                    {i.overdue && <b className="late"> · overdue</b>}</small></div>
                <button className="x" aria-label="Remove task" title="Remove task" onClick={() => run(() => invoke("project_task_remove", { id: i.id }))}>×</button>
              </div>))}
          </div>)}

          <div className="proj-add glass">
            <input placeholder="Add a task" value={nt.title} onChange={(e) => setNt({ ...nt, title: e.target.value })} onKeyDown={(e) => e.key === "Enter" && nt.title.trim() && addTask()} />
            <select value={nt.office} onChange={(e) => setNt({ ...nt, office: e.target.value })} aria-label="Office">
              <option value="">No office</option>{c.offices.map((o) => <option key={o.id} value={o.id}>{o.name.replace(" Office", "")}</option>)}
            </select>
            <input type="date" value={nt.deadline} onChange={(e) => setNt({ ...nt, deadline: e.target.value })} aria-label="Deadline" />
            {p.items.filter((i) => !i.done).length > 0 && <select value="" aria-label="Needs" onChange={(e) => { const v = Number(e.target.value); if (v && !nt.needs.includes(v)) setNt({ ...nt, needs: [...nt.needs, v] }) }}>
              <option value="">{nt.needs.length ? `Needs ${nt.needs.length}…` : "Needs…"}</option>
              {p.items.filter((i) => !i.done && !nt.needs.includes(i.id)).map((i) => <option key={i.id} value={i.id}>{i.title}</option>)}
            </select>}
            <button className="btn sm primary" disabled={!nt.title.trim()} onClick={addTask}>Add</button>
            {nt.needs.length > 0 && <div className="needs">Needs: {nt.needs.map((n) => <span key={n} className="chip" onClick={() => setNt({ ...nt, needs: nt.needs.filter((x) => x !== n) })}>{title(n)} ×</span>)}</div>}
          </div>
        </>}
      </section>
    </div>
  );
}

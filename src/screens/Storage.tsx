import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Ctx } from "../App";

interface Drive { mount: string; total_gb: number; free_gb: number }
interface Backup { name: string; folder: string; bytes: number; modified_unix: number }
interface Check { ok: boolean; integrity: string; audit_entries: number; audit_broken_at: number | null }
interface Info { drives: Drive[]; db_bytes: number; folders: string[]; backups: Backup[] }

const ROLE: Record<string, string> = { "C:\\": "Fast NVMe: models, cache, temp", "D:\\": "Durable data: database, projects, logs, backups", "E:\\": "Second backup copy (a different physical drive)" };
const MIN_FREE_C = 50;
const size = (b: number) => b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`;
const when = (s: number) => new Date(s * 1000).toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const key = (b: Backup) => `${b.folder}|${b.name}`;

/** Storage: drive space against the storage rules, and the database backups (made daily, kept until you delete them). */
export function Storage(c: Ctx) {
  const [info, setInfo] = useState<Info | null>(null);
  const [busy, setBusy] = useState(false);
  const [checks, setChecks] = useState<Record<string, Check | string>>({});
  const load = () => invoke<Info>("storage_info").then(setInfo).catch((e) => c.toast(`Storage: ${e}`));
  useEffect(() => { load() }, []);

  const backupNow = async () => {
    setBusy(true);
    try {
      const out = await invoke<{ info: Backup; check: Check }[]>("backup_now");
      const next = { ...checks }; out.forEach((r) => { next[key(r.info)] = r.check });
      setChecks(next);
      const missed = (info?.folders.length ?? out.length) - out.length;
      c.toast(missed > 0 ? `Backed up and checked, but ${missed} backup drive couldn't be reached` : `Backed up to ${out.length} drives and checked`);
      await load();
    } catch (e) { c.toast(`Backup failed: ${e}`) } finally { setBusy(false) }
  };
  const check = async (b: Backup) => {
    try { setChecks({ ...checks, [key(b)]: await invoke<Check>("backup_check", { folder: b.folder, name: b.name }) }) }
    catch (e) { setChecks({ ...checks, [key(b)]: String(e) }) }
  };

  const newest = info?.backups.reduce((m, b) => Math.max(m, b.modified_unix), 0) ?? 0;
  const ageH = newest ? (Date.now() / 1000 - newest) / 3600 : Infinity;
  return <>
    <div className="head"><h1>Storage</h1><p>Drive space, and backups of the ATLAS database: chats, memory, projects, approvals and the audit trail. A backup is made automatically once a day and copied to two physical drives. Every copy is checked. Backups are never deleted automatically.</p></div>
    <section className="group">
      <h2>Drives</h2>
      <div className="drives">{info?.drives.filter((d) => ROLE[d.mount]).map((d) => {
        const used = 1 - d.free_gb / d.total_gb;
        const low = d.mount === "C:\\" ? d.free_gb < MIN_FREE_C : d.free_gb / d.total_gb < 0.1;
        return <div key={d.mount} className={`drive ${low ? "low" : ""}`}>
          <div className="dtop"><b>{d.mount.replace("\\", "")}</b><span>{ROLE[d.mount]}</span></div>
          <div className="bar"><i style={{ width: `${Math.round(used * 100)}%` }} /></div>
          <div className="dnum">{d.free_gb.toFixed(0)} GB free of {d.total_gb.toFixed(0)} GB{d.mount === "C:\\" && <> · rule: keep {MIN_FREE_C} GB free {low ? "— below the rule" : "✓"}</>}</div>
        </div>;
      })}</div>
    </section>
    <section className="group">
      <h2>Database backups</h2>
      <div className="bkhead">
        <div><span title="Includes SQLite's write log, which holds old copies of pages. A backup is compacted, so it is smaller.">Live database files: <b>{info ? size(info.db_bytes) : "…"}</b></span> · Newest backup: <b className={ageH > 26 ? "warn" : ""}>{newest ? `${ageH < 1 ? "under an hour" : `${Math.round(ageH)} h`} ago` : "none yet"}</b></div>
        <button className="btn primary" disabled={busy} onClick={backupNow}>{busy ? "Backing up…" : "Back up now"}</button>
      </div>
      <p className="muted">Folders: {info?.folders.map((f) => <span key={f} className="mono"> {f}</span>)}</p>
      <table className="bktable"><thead><tr><th>Backup</th><th>Drive</th><th>Size</th><th>Made</th><th>Check</th></tr></thead>
        <tbody>{info?.backups.map((b) => {
          const r = checks[key(b)];
          return <tr key={key(b)}>
            <td className="mono">{b.name}</td><td>{b.folder.slice(0, 2)}</td><td>{size(b.bytes)}</td><td>{when(b.modified_unix)}</td>
            <td>{r === undefined ? <button className="btn" onClick={() => check(b)}>Check</button>
              : typeof r === "string" ? <span className="bad">{r}</span>
              : r.ok ? <span className="good">✓ intact · {r.audit_entries} audit entries</span>
              : <span className="bad">✗ {r.integrity !== "ok" ? `damaged (${r.integrity})` : `audit trail broken at #${r.audit_broken_at}`}</span>}</td>
          </tr>;
        })}</tbody></table>
      {info && info.backups.length === 0 && <p className="muted">No backups yet.</p>}
      <p className="muted">To restore: close ATLAS, copy a checked backup over <span className="mono">D:\ATLAS\system\atlas.db</span> (delete the <span className="mono">-wal</span> and <span className="mono">-shm</span> files next to it), then reopen. ATLAS won't do this for you.</p>
    </section>
  </>;
}

import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { VideoOpts } from "../api";

interface Job { id: number; prompt: string; video: VideoOpts; state: "queued" | "planning" | "rendering"; started_unix: number | null; estimate_min: number; step: string | null; cancel: boolean }

const label = (v: VideoOpts) => `${v.seconds} s ${v.quality === "hd" ? "HD" : v.quality === "faithful" ? "Faithful" : "Fast"}${v.sharpen ? " · Sharpen" : ""}${v.smooth ? " · Smooth" : ""}`;

/** Clips rendering in the background: progress and Cancel. Polls every 2 s while anything is queued. */
export function VideoJobs({ onChange }: { onChange?: () => void }) {
  const [jobs, setJobs] = useState<Job[]>([]);
  const [now, setNow] = useState(Date.now() / 1000);
  const changed = useRef(onChange); changed.current = onChange; // the chat redraws often: don't restart polling
  useEffect(() => {
    let alive = true, had = 0;
    const tick = async () => {
      try {
        const j = await invoke<Job[]>("video_jobs");
        if (!alive) return;
        if (j.length < had) changed.current?.(); // one finished: show the new clip
        had = j.length; setJobs(j); setNow(Date.now() / 1000);
      } catch { /* app is closing */ }
    };
    tick(); const i = setInterval(tick, 2000);
    return () => { alive = false; clearInterval(i) };
  }, []);
  if (jobs.length === 0) return null;
  return <div className="vjobs" role="status" aria-live="polite">
    {jobs.map((j) => {
      const el = j.started_unix ? now - j.started_unix : 0;
      const pct = j.state === "queued" ? 0 : Math.min(97, (el / 60 / j.estimate_min) * 100);
      const left = Math.max(0, j.estimate_min - el / 60);
      const what = j.cancel ? "Cancelling…" : j.state === "queued" ? "Waiting" : j.state === "planning" ? "Director planning the shots" : `Rendering${j.step ? ` · ${j.step}` : ""}`;
      return <div key={j.id} className="vjob">
        <div className="vj-top"><b>{label(j.video)}</b><span className="vj-p">{j.prompt.replace(/^\s*(slow )?animate:\s*/i, "")}</span>
          <button className="btn sm" disabled={j.cancel} onClick={() => invoke("video_cancel", { id: j.id })}>Cancel</button></div>
        <div className="bar"><i style={{ width: `${pct}%` }} /></div>
        <div className="vj-s">{what}{j.state !== "queued" && !j.cancel ? ` · about ${Math.ceil(left)} min left` : ""}</div>
      </div>;
    })}
  </div>;
}

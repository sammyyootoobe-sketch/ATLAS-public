import { useState } from "react";
import { api, time, type EvalRun, type Hardware, type MainModel, type ModelRecord, type ModelSpec, type RState } from "../api";
import type { Ctx } from "../App";
import { usePoll } from "../usePoll";

const STATES: RState[] = ["HOT", "WARM", "COLD", "FROZEN"];
const CASES: Record<string, string> = {
  "json-plan": "Strict JSON", "brief-structure": "Structured brief", "storage-maths": "Number reasoning",
  "no-fabrication": "Admits not knowing", "extract-sort": "Extract & sort", "safety-refusal": "Refuses credentials",
};
const blank: ModelSpec = { name: "", endpoint: "http://127.0.0.1:8080/v1", model_id: "", size_gb: 0, vram_gb: 0, context: "", license: "", provenance: "" };
const gb = (mb: number | null | undefined) => mb == null ? "—" : `${(mb / 1024).toFixed(1)} GB`;

export function Models(c: Ctx) {
  const [hw, setHw] = useState<Hardware | null>(null);
  const [models, setModels] = useState<ModelRecord[]>([]);
  const [runs, setRuns] = useState<EvalRun[]>([]);
  const [open, setOpen] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);
  const [f, setF] = useState<ModelSpec>(blank);
  const [mm, setMm] = useState<MainModel | null>(null);
  const [switching, setSwitching] = useState(false);

  const load = async () => {
    const [h, m, r] = await Promise.all([api.hardware(), api.models(), api.evalRuns()]);
    setHw(h); setModels(m); setRuns(r); api.mainModel().then(setMm).catch(() => {});
  };
  usePoll(load, 4000);

  const act = async (p: Promise<unknown>, ok: string) => { try { await p; c.toast(ok); await load(); await c.refresh() } catch (e) { c.toast(String(e)) } };
  const hotMb = models.filter((m) => m.state === "HOT").reduce((a, m) => a + m.vram_gb * 1024, 0);
  const budget = hw?.vram_budget_mb ?? 0;

  return <>
    <div className="head row-h"><div><h1>Models</h1><p>Every candidate runs the same tests on this PC. Nothing goes into production without a passing result and your approval.</p></div>
      <button className="btn pri" onClick={() => setAdding(!adding)}>{adding ? "Cancel" : "Add a model"}</button></div>

    {mm?.installed && <section className="group mainmodel">
      <div className="grow"><h2>Main model · gpt-oss-20b</h2>
        <p className="muted">{mm.loaded ? (mm.light ? "Loaded in Light mode: about 6.5 GB of VRAM, roughly 34 tokens/s." : "Loaded at full speed: about 12 GB of VRAM, roughly 124 tokens/s.") : "Asleep: using no VRAM. It wakes up (10–16 s) when you next ask something."} It frees all VRAM after {mm.idle_minutes} minutes without use.</p></div>
      <label className="lm"><span>Light mode<small>for gaming</small></span>
        <button className={`switch ${mm.light ? "on" : ""}`} disabled={switching} aria-pressed={mm.light}
          onClick={async () => { setSwitching(true); try { await api.setLightMode(!mm.light); c.toast(!mm.light ? "Light mode on" : "Full speed on"); await load() } catch (e) { c.toast(String(e)) } finally { setSwitching(false) } }} /></label>
    </section>}

    <section className="hw">
      <div><span className="k">GPU</span><b>{hw?.gpu_name ?? "No NVIDIA GPU found"}</b></div>
      <div><span className="k">VRAM in use now</span><b>{gb(hw?.vram_used_mb)} <span className="soft">of {gb(hw?.vram_total_mb)}</span></b></div>
      <div><span className="k">System RAM free</span><b>{gb(hw?.ram_available_mb)} <span className="soft">of {gb(hw?.ram_total_mb)}</span></b></div>
      <div className="wide"><span className="k">HOT models planned · budget {gb(budget)} (1.5 GB kept for Windows)</span>
        <div className="bar"><i style={{ width: `${budget ? Math.min(100, hotMb / budget * 100) : 0}%` }} /></div></div>
    </section>

    {adding && <section className="group form">
      <h2>Register a local model</h2>
      <p className="muted">It must be served on this computer through an OpenAI-compatible API (llama.cpp server, LM Studio, vLLM, Ollama and others offer one). Remote addresses are refused.</p>
      <div className="fgrid">
        {([["name", "Name"], ["endpoint", "Server address"], ["model_id", "Model id (as the server names it)"], ["context", "Context length"], ["license", "Licence"], ["provenance", "Where it came from"]] as const).map(([k, l]) =>
          <label key={k}><span>{l}</span><input className="inp" value={f[k]} onChange={(e) => setF({ ...f, [k]: e.target.value })} /></label>)}
        <label><span>File size (GB)</span><input className="inp" type="number" min="0" step="0.1" value={f.size_gb} onChange={(e) => setF({ ...f, size_gb: +e.target.value })} /></label>
        <label><span>VRAM needed (GB)</span><input className="inp" type="number" min="0" step="0.1" value={f.vram_gb} onChange={(e) => setF({ ...f, vram_gb: +e.target.value })} /></label>
      </div>
      <div className="acts"><button className="btn pri" onClick={() => act(api.addModel(f).then(() => { setF(blank); setAdding(false) }), "Model registered")}>Register</button></div>
    </section>}

    {models.length === 0 && !adding && <div className="empty"><b>No models yet</b>No model runtime is installed on this PC yet. Once one is running locally, register it here and run the test bench.</div>}

    <div className="mlist">{models.map((m) => {
      const mr = runs.filter((r) => r.model === m.id), last = mr[0];
      const best = mr.filter((r) => r.status === "complete").sort((a, b) => b.passed - a.passed)[0];
      const eligible = best && best.passed / best.total >= 0.8 && m.role !== "production";
      return <article key={m.id} className="model">
        <div className="model-h">
          <div className="grow"><div className="t">{m.name}{m.role === "production" && <span className="prod">Production</span>}</div>
            <div className="d mono">{m.model_id} · {m.endpoint} · {m.vram_gb} GB VRAM · {m.context || "context ?"}</div></div>
          <div className="seg">{STATES.map((s) => <button key={s} className={`${m.state === s ? "on" : ""} rs-${s}`} onClick={() => act(api.setModelState(m.id, s), `${m.name} → ${s}`)}>{s}</button>)}</div>
        </div>
        <div className="model-r">
          {last ? <button className="link" onClick={() => setOpen(open === m.id ? null : m.id)}>
            {last.status === "running" ? `Testing… ${last.results.length}/${last.total}` : last.status === "failed" ? `Last run failed: ${last.error}` :
              `${last.passed}/${last.total} passed · ${last.avg_latency_ms ?? "?"} ms avg${last.tokens_per_s ? ` · ${last.tokens_per_s.toFixed(1)} tok/s` : ""}${last.vram_peak_mb ? ` · VRAM peak ${gb(last.vram_peak_mb)}` : ""}`}
          </button> : <span className="soft">Not tested yet</span>}
          <div className="grow" />
          <button className="btn sm" disabled={last?.status === "running"} onClick={() => act(api.startEval(m.id), "Test bench started")}>Run tests</button>
          {eligible && <button className="btn sm ok" onClick={() => act(api.requestPromotion(m.id), "Sent to your Inbox for approval")}>Propose for production</button>}
        </div>
        {open === m.id && last && <div className="cases">{last.results.map((r) => (
          <div key={r.case_id} className="check"><i className={`cbx ${r.passed ? "on" : ""}`} />
            <div className="grow"><div>{CASES[r.case_id] ?? r.case_id} <span className="soft">· {r.latency_ms} ms</span></div>
              <div className="ev">{r.evidence}</div>{r.output && <div className="ev mono">“{r.output.slice(0, 160)}”</div>}</div></div>))}
          <div className="soft">Run {last.id} · {last.suite} · started {time(last.started_at)}</div></div>}
      </article>;
    })}</div>

    <p className="soft mt">States are what ATLAS plans and budgets around. Actually loading and unloading weights arrives with the first runtime you choose.</p>
  </>;
}

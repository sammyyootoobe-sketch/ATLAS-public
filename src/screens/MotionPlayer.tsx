// An animation in the chat (Owner, 9 Dec): plays, pauses and scrubs. The first time it opens, ATLAS
// checks its own custom parts: it runs each in the sandbox, looks at three frames and fixes it (twice at
// most). A part that still doesn't work is left out, so you always get a working animation.
import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { invoke } from "@tauri-apps/api/core";
import { type Spec, type Block, type Pics, drawFrame, total, sceneAt, colorsOf, sizeOf, clamp } from "../motion/render";
import { CustomPart } from "../motion/sandbox";
import { MessageBody as MessageVideoBody } from "./MessageBody";
const MessageVideo = ({ rel }: { rel: string }) => <MessageVideoBody text={`[[video:${rel}]]`} />;

type Live = { part: CustomPart; latest: ImageBitmap | null; busy: boolean };
const FIXES = 2;
const PART_W = 900;
const fmt = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
const partH = (b: Block) => Math.round(PART_W * clamp(Number(b.height ?? 0.6), 0.2, 1.2));

/** A frame on the theme's background, as a JPEG, and whether the part drew (almost) nothing. */
function snapshot(bmp: ImageBitmap, bg: string): { url: string; blank: boolean } {
  const c = document.createElement("canvas"); c.width = 512; c.height = Math.round(512 * bmp.height / bmp.width);
  const g = c.getContext("2d")!; g.fillStyle = bg; g.fillRect(0, 0, c.width, c.height); g.drawImage(bmp, 0, 0, c.width, c.height);
  const s = document.createElement("canvas"); s.width = 48; s.height = 48;
  const sg = s.getContext("2d")!; sg.drawImage(bmp, 0, 0, 48, 48);
  const d = sg.getImageData(0, 0, 48, 48).data; let n = 0;
  for (let i = 3; i < d.length; i += 4) if (d[i] > 16) n++;
  return { url: c.toDataURL("image/jpeg", 0.85), blank: n < 12 };
}

/** Runs, looks at and (if needed) fixes one custom part. Null: leave it out. */
async function checkPart(b: Block, dur: number, spec: Spec, say: (s: string) => void): Promise<Block | null> {
  let code = String(b.code ?? "");
  const c = colorsOf(spec);
  for (let attempt = 0; attempt <= FIXES; attempt++) {
    say(attempt === 0 ? "ATLAS is checking its custom part…" : `ATLAS is checking its fix (${attempt} of ${FIXES})…`);
    const part = new CustomPart(code);
    const r = await part.ready;
    let problem = r.ok ? "" : `it doesn't run: ${r.error}`;
    const frames: string[] = [];
    if (!problem) {
      let blanks = 0;
      for (const f of [0.2, 0.55, 0.9]) {
        const bmp = await part.frame(f * dur, PART_W, partH(b), c);
        if (!bmp) { problem = `it crashed while drawing: ${part.error}`; break }
        const shot = snapshot(bmp, c.bg2); bmp.close(); frames.push(shot.url); if (shot.blank) blanks++;
      }
      if (!problem && blanks === frames.length) problem = "it draws nothing you can see";
      else if (!problem && frames[0] === frames[frames.length - 1]) problem = "it doesn't move";
    }
    part.kill();
    let v: { ok?: boolean; code?: string };
    try { v = await api.motionReview(String(b.desc ?? "a custom visual"), problem ? `${code}\n// When ATLAS ran it: ${problem}` : code, frames) }
    catch { return problem ? null : { ...b, code, checked: true } }
    if (!problem && v.ok) return { ...b, code, checked: true };
    if (attempt === FIXES || typeof v.code !== "string" || !v.code.trim()) break;
    code = v.code;
  }
  return null;
}

/** Loads the scenes' background pictures (made by Visual Design) once. */
async function loadPics(spec: Spec): Promise<Map<string, ImageBitmap>> {
  const m = new Map<string, ImageBitmap>();
  for (const sc of spec.scenes) {
    const f = sc.picture_file ? String(sc.picture_file) : ""; if (!f || m.has(f)) continue;
    try { m.set(f, await createImageBitmap(new Blob([await invoke<ArrayBuffer>("media_image", { file: f })]))) } catch { /* scene plays without it */ }
  }
  return m;
}

const blobUrl = (b: Blob) => new Promise<string>((ok, bad) => { const r = new FileReader(); r.onload = () => ok(String(r.result)); r.onerror = bad; r.readAsDataURL(b) });

/** Draws every frame at full size (custom parts included) and sends them to the encoder. */
async function saveVideo(id: string, spec: Spec, sound: string | null, progress: (done: number, all: number) => void, cancelled: () => boolean) {
  const st = await api.motionExportStart(id, sound);
  const c = colorsOf(spec), [W, H] = sizeOf(spec);
  const cv = new OffscreenCanvas(st.width, st.height), g = cv.getContext("2d")!;
  const parts = new Map<string, CustomPart>();
  spec.scenes.forEach((s, i) => s.blocks.forEach((b, j) => { if (b.type === "custom" && b.code) parts.set(`${i}:${j}`, new CustomPart(String(b.code))) }));
  const pics = await loadPics(spec), pic: Pics = (f) => pics.get(f);
  const n = Math.round(total(spec) * st.fps);
  let batch: string[] = [];
  // One batch is sent while the next is drawn (optimisation day), instead of waiting for each send.
  let sending: Promise<void> = Promise.resolve();
  const t0 = performance.now();
  try {
    for (let k = 0; k < n; k++) {
      if (cancelled()) throw new Error("cancelled");
      const t = k / st.fps, { i, local } = sceneAt(spec, t);
      const shots = new Map<string, ImageBitmap>();
      const need: [number, number][] = i > 0 && local < 0.55 ? [[i - 1, spec.scenes[i - 1].dur + local], [i, local]] : [[i, local]];
      for (const [si, lt] of need) for (let j = 0; j < spec.scenes[si].blocks.length; j++) {
        const part = parts.get(`${si}:${j}`); if (!part) continue;
        const bmp = await part.frame(lt, PART_W, partH(spec.scenes[si].blocks[j]), c);
        if (bmp) shots.set(`${si}:${j}`, bmp);
      }
      g.setTransform(st.width / W, 0, 0, st.height / H, 0, 0);
      drawFrame(g, spec, t, (key) => shots.get(key) ?? null, pic);
      shots.forEach((b) => b.close());
      batch.push(await blobUrl(await cv.convertToBlob({ type: "image/jpeg", quality: 0.93 })));
      if (batch.length === 10 || k === n - 1) { const b = batch; batch = []; await sending; sending = api.motionExportFrames(b); progress(k + 1, n) }
    }
    await sending;
    const r = await api.motionExportFinish(false);
    return { ...r, secs: (performance.now() - t0) / 1000, frames: n };
  } catch (e) { await api.motionExportFinish(true).catch(() => { }); throw e }
  finally { parts.forEach((p) => p.kill()) }
}

/** One frame near the end of every scene (custom parts included), for the whole-scene check. */
async function sceneFrames(spec: Spec, pics: Pics): Promise<string[]> {
  const c = colorsOf(spec), [W, H] = sizeOf(spec), k = 640 / Math.max(W, H);
  const cv = new OffscreenCanvas(Math.round(W * k), Math.round(H * k)), g = cv.getContext("2d")!;
  const out: string[] = [];
  let start = 0;
  for (let i = 0; i < spec.scenes.length; i++) {
    const sc = spec.scenes[i], local = sc.dur * 0.75, shots = new Map<string, ImageBitmap>();
    for (let j = 0; j < sc.blocks.length; j++) {
      const b = sc.blocks[j]; if (b.type !== "custom" || !b.code) continue;
      const part = new CustomPart(String(b.code)); await part.ready;
      const bmp = await part.frame(local, PART_W, partH(b), c); part.kill();
      if (bmp) shots.set(`${i}:${j}`, bmp);
    }
    g.setTransform(k, 0, 0, k, 0, 0);
    drawFrame(g, spec, start + local, (key) => shots.get(key) ?? null, pics);
    shots.forEach((b) => b.close());
    out.push(await blobUrl(await cv.convertToBlob({ type: "image/jpeg", quality: 0.82 })));
    start += sc.dur;
  }
  return out;
}
const REVIEW_ROUNDS = 2;

export function MotionPlayer({ id }: { id: string }) {
  const [spec, setSpec] = useState<Spec | null>(null);
  const [failed, setFailed] = useState(false);
  const [playing, setPlaying] = useState(true);
  const [now, setNow] = useState(0);
  const [note, setNote] = useState("");
  const cv = useRef<HTMLCanvasElement>(null);
  const t = useRef(0);
  const live = useRef(new Map<string, Live>());
  const pics = useRef(new Map<string, ImageBitmap>());
  // Saving as a video, with optional sound (your voice or music: kept uncompressed).
  const [sound, setSound] = useState<{ name: string; url: string } | null>(null);
  const [saving, setSaving] = useState<string | null>(null);
  const [saved, setSaved] = useState<{ path: string; rel: string; secs?: number; frames?: number } | null>(null);
  const stopSave = useRef(false);
  const soundIn = useRef<HTMLInputElement>(null);
  const save = async () => {
    if (!spec || saving) return;
    stopSave.current = false; setSaved(null); setSaving("Starting…"); setPlaying(false);
    try { setSaved(await saveVideo(id, spec, sound?.url ?? null, (d, a) => setSaving(`Saving video… ${Math.round(100 * d / a)}%`), () => stopSave.current)) }
    catch (e) { if (!stopSave.current) setNote(`Couldn't save the video: ${e instanceof Error ? e.message : e}`) }
    finally { setSaving(null) }
  };

  useEffect(() => {
    api.motionGet(id).then(async (s) => { pics.current = await loadPics(s as Spec); setSpec(s as Spec) }).catch(() => setFailed(true));
    return () => { pics.current.forEach((b) => b.close()) };
  }, [id]);

  // Each custom part runs in its own sandbox while the animation plays.
  useEffect(() => {
    if (!spec) return;
    const m = new Map<string, Live>();
    spec.scenes.forEach((s, i) => s.blocks.forEach((b, j) => {
      if (b.type === "custom" && b.code) m.set(`${i}:${j}`, { part: new CustomPart(String(b.code)), latest: null, busy: false });
    }));
    live.current = m;
    return () => { for (const l of m.values()) { l.part.kill(); l.latest?.close() } };
  }, [spec]);

  // Look-and-fix, once per new or changed animation.
  useEffect(() => {
    if (!spec) return;
    const todo: [number, number][] = [];
    spec.scenes.forEach((s, i) => s.blocks.forEach((b, j) => { if (b.type === "custom" && !b.checked) todo.push([i, j]) }));
    if (!todo.length) return;
    let stop = false;
    (async () => {
      const next: Spec = JSON.parse(JSON.stringify(spec));
      let fixed = 0, dropped = 0;
      for (const [i, j] of todo) {
        if (stop) return;
        const b = next.scenes[i].blocks[j];
        const r = await checkPart(b, next.scenes[i].dur, next, setNote);
        if (r) { if (r.code !== b.code) fixed++; next.scenes[i].blocks[j] = r } else { next.scenes[i].blocks[j] = { type: "removed" }; dropped++ }
      }
      if (stop) return;
      next.scenes.forEach((s) => { s.blocks = s.blocks.filter((b) => b.type !== "removed") });
      try { await api.motionSave(id, next) } catch { /* plays anyway */ }
      setNote(dropped ? `${dropped} custom part${dropped > 1 ? "s" : ""} still looked wrong after ${FIXES} fixes, so ATLAS left ${dropped > 1 ? "them" : "it"} out.`
        : fixed ? "ATLAS looked at its custom part and fixed it ✓" : "ATLAS checked its custom part ✓");
      setSpec(next);
    })();
    return () => { stop = true };
  }, [spec, id]);

  // Whole-scene check, once custom parts are checked: up to REVIEW_ROUNDS rounds of look-and-fix.
  useEffect(() => {
    if (!spec || (spec as any).reviewed) return;
    if (spec.scenes.some((s) => s.blocks.some((b) => b.type === "custom" && !b.checked))) return;
    let stop = false;
    (async () => {
      const round = Number((spec as any).reviewRound ?? 0);
      setNote(`ATLAS is checking every scene${round ? ` again (${round + 1} of ${REVIEW_ROUNDS})` : ""}…`);
      let next: any = { ...spec, reviewed: true };
      try {
        const r = await api.motionSceneReview(id, await sceneFrames(spec, (f) => pics.current.get(f)));
        if (stop) return;
        if (r.spec) {
          next = { ...(r.spec as object), reviewRound: round + 1, reviewed: round + 1 >= REVIEW_ROUNDS };
          const n = (r.problems ?? []).length, first = String((r.problems ?? [])[0] ?? "").split(/[.;(]/)[0].slice(0, 70);
          setNote(n ? `ATLAS fixed ${n} thing${n > 1 ? "s" : ""}${first ? `: ${first}${n > 1 ? "…" : ""}` : ""}` : "ATLAS fixed a few things");
        } else setNote("ATLAS checked every scene ✓");
      } catch { if (stop) return; setNote("") }
      try { await api.motionSave(id, next) } catch { /* plays anyway */ }
      setSpec(next as Spec);
    })();
    return () => { stop = true };
  }, [spec, id]);

  useEffect(() => {
    if (!spec) return;
    const T = total(spec), [W, H] = sizeOf(spec), c = colorsOf(spec);
    let raf = 0, last = performance.now(), shown = 0;
    const tick = (ms: number) => {
      const dt = Math.min(0.1, (ms - last) / 1000); last = ms;
      if (playing) { t.current += dt; if (t.current >= T) t.current = 0 }
      const el = cv.current;
      if (el) {
        const { i, local } = sceneAt(spec, t.current);
        spec.scenes[i].blocks.forEach((b, j) => {
          const l = live.current.get(`${i}:${j}`);
          if (!l || l.busy || l.part.dead) return;
          l.busy = true;
          l.part.frame(local, PART_W, partH(b), c).then((bmp) => { l.busy = false; if (bmp) { l.latest?.close(); l.latest = bmp } });
        });
        const g = el.getContext("2d")!;
        g.setTransform(el.width / W, 0, 0, el.height / H, 0, 0);
        drawFrame(g, spec, t.current, (k) => live.current.get(k)?.latest ?? null, (f) => pics.current.get(f));
      }
      if (ms - shown > 120) { shown = ms; setNow(t.current) }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [spec, playing]);

  if (failed) return <div className="pic missing">Animation not found</div>;
  if (!spec) return <div className="pic loading" />;
  const T = total(spec), [W, H] = sizeOf(spec), k = 960 / Math.max(W, H);
  return (
    <div className={`motion ${spec.format}`}>
      <canvas ref={cv} width={Math.round(W * k)} height={Math.round(H * k)} onClick={() => setPlaying(!playing)} aria-label={`Animation: ${spec.title}`} />
      <div className="mctl">
        <button onClick={() => setPlaying(!playing)} aria-label={playing ? "Pause" : "Play"}>{playing ? "❚❚" : "▶"}</button>
        <input type="range" min={0} max={T} step={0.01} value={now} aria-label="Position"
          onChange={(e) => { t.current = Number(e.target.value); setNow(t.current) }} />
        <span>{fmt(now)} / {fmt(T)}</span>
      </div>
      <div className="mctl">
        {saving ? <><span>{saving}</span><button className="mbtn" onClick={() => { stopSave.current = true }}>Cancel</button></>
          : <><button className="mbtn" onClick={save}>Save video</button>
            <button className="mbtn" onClick={() => soundIn.current?.click()} title="Add your voice or music (kept uncompressed)">{sound ? `Sound: ${sound.name}` : "Add sound"}</button>
            {sound && <button className="mbtn" onClick={() => setSound(null)} aria-label="Remove sound">✕</button>}</>}
        <input ref={soundIn} type="file" accept="audio/*,.wav,.flac,.mp3" hidden onChange={async (e) => {
          const f = e.target.files?.[0]; e.target.value = ""; if (f) setSound({ name: f.name, url: await blobUrl(f) }) }} />
      </div>
      {saved && <div className="mfor">Saved: {saved.path}{saved.secs ? ` (in ${saved.secs.toFixed(0)} s, ${((saved.frames ?? 0) / saved.secs).toFixed(0)} frames a second)` : ""}</div>}
      {saved?.rel.endsWith(".mp4") && <MessageVideo rel={saved.rel} />}
      {spec.purpose && <div className="mfor">For: {spec.purpose}</div>}
      {note && <div className="mfor">{note}</div>}
    </div>
  );
}

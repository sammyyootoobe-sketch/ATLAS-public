import type { VideoOpts } from "../api";

// Same numbers as atlas-core images.rs (measured on the RTX 5060 Ti); keep them in step.
const PER5 = { fast: 5.0, hd: 10.5 };
const EXTRA5 = { fast: 3.5, hd: 10.2 };
// Longest clip per quality (HD joins use a lot of RAM; Faithful is the big model).
const MAX = { fast: 20, hd: 10, faithful: 5 };
const FAITHFUL_2S = 11.2;
export const QUALITY: [VideoOpts["quality"], string, string][] = [
  ["fast", "Fast", "704×704, quickest"],
  ["hd", "HD", "960×960, sharper"],
  ["faithful", "Faithful", "bigger model, stays closest to the picture"],
];
export const LENGTHS = [2, 5, 10, 15, 20];

const pieces = (o: VideoOpts) => (o.quality !== "faithful" && o.seconds > 5 ? Math.ceil(o.seconds / 5) : 1);
// RTX steps: same rules as images.rs VideoOpts::base / sharpen_scale / output.
const BUDGET = 6.5e9;
function base(o: VideoOpts): [number, number, number] {
  if (o.quality === "faithful") return [16 * o.seconds + 1, 640, 16];
  const n = pieces(o);
  return [n > 1 ? 121 + 120 * (n - 1) : 24 * o.seconds + 1, o.quality === "hd" ? 960 : 704, 24];
}
export function sharpenScale(o: VideoOpts) {
  if (!o.sharpen) return 0;
  const [frames, size] = base(o);
  const fit = Math.sqrt(BUDGET / (frames * (o.smooth ? 2 : 1) * size * size * 12));
  const s = Math.floor(Math.min(3, fit) * 4) / 4;
  return s < 1.25 ? 0 : s;
}
export function output(o: VideoOpts): [number, number] {
  const [, size, fps] = base(o); const s = sharpenScale(o);
  return [s > 0 ? Math.round(size * s / 8) * 8 : size, o.smooth ? fps * 2 : fps];
}
export function estimateMinutes(o: VideoOpts) {
  const s = pieces(o) > 1 ? pieces(o) * 5 : o.seconds;
  const rtx = ((o.sharpen ? 0.7 : 0) + (o.smooth ? 0.3 : 0)) * Math.max(1, s / 5);
  return rtx + gen(o, s);
}
function gen(o: VideoOpts, s: number) {
  const n = pieces(o);
  if (o.quality === "fast") return n > 1 ? PER5.fast + EXTRA5.fast * (n - 1) : Math.max(2, PER5.fast * s / 5);
  if (o.quality === "hd") return n > 1 ? PER5.hd + EXTRA5.hd * (n - 1) : Math.max(4, PER5.hd * s / 5);
  return FAITHFUL_2S * Math.pow(s / 2, 1.25);
}
const fmt = (m: number) => (m < 60 ? `about ${Math.round(m)} min` : `about ${Math.floor(m / 60)} h ${Math.round(m % 60)} min`);

export function loadClipOpts(): VideoOpts {
  try { const v = JSON.parse(localStorage.getItem("atlas.clip") ?? "null"); if (v && ["fast", "hd", "faithful"].includes(v.quality) && LENGTHS.includes(v.seconds) && v.seconds <= MAX[v.quality as VideoOpts["quality"]]) return { ...v, sharpen: !!v.sharpen, smooth: !!v.smooth } } catch { /* default */ }
  return { quality: "fast", seconds: 5, sharpen: false, smooth: false };
}
export function saveClipOpts(o: VideoOpts) { try { localStorage.setItem("atlas.clip", JSON.stringify(o)) } catch { /* fine */ } }

/** Quality + length for "Animate:", with the time it will take. HD is up to 10 s, Faithful (big model) up to 5 s. */
export function ClipOptions({ value, onChange }: { value: VideoOpts; onChange: (o: VideoOpts) => void }) {
  const set = (o: VideoOpts) => { if (o.seconds > MAX[o.quality]) o = { ...o, seconds: MAX[o.quality] }; onChange(o); saveClipOpts(o) };
  const n = pieces(value);
  const out = output(value);
  return <div className="clipopts" role="group" aria-label="Clip settings for Animate">
    <span className="co-k">Animate clips</span>
    <div className="seg" role="radiogroup" aria-label="Quality">
      {QUALITY.map(([q, label, hint]) => <button key={q} role="radio" aria-checked={value.quality === q} title={hint} className={value.quality === q ? "on" : ""} onClick={() => set({ ...value, quality: q })}>{label}</button>)}
    </div>
    <div className="seg" role="radiogroup" aria-label="Length">
      {LENGTHS.map((s) => { const off = s > MAX[value.quality];
        return <button key={s} role="radio" aria-checked={value.seconds === s} disabled={off} title={off ? `${value.quality === "hd" ? "HD" : "Faithful"} clips are up to ${MAX[value.quality]} seconds` : undefined}
          className={value.seconds === s ? "on" : ""} onClick={() => set({ ...value, seconds: s })}>{s} s</button> })}
    </div>
    <div className="seg" role="group" aria-label="NVIDIA RTX">
      <button aria-pressed={value.sharpen} className={value.sharpen ? "on" : ""} title="NVIDIA RTX Video Super Resolution: sharper, bigger video in seconds" onClick={() => set({ ...value, sharpen: !value.sharpen })}>Sharpen</button>
      <button aria-pressed={value.smooth} className={value.smooth ? "on" : ""} title="NVIDIA RTX Frame Generation: doubles the frame rate" onClick={() => set({ ...value, smooth: !value.smooth })}>Smooth</button>
    </div>
    <span className="co-est">{fmt(estimateMinutes(value))}{n > 1 ? ` · ${n} pieces joined` : ""} · {out[0]}×{out[0]}, {out[1]} fps{value.sharpen && sharpenScale(value) === 0 ? " (too long to sharpen)" : ""}</span>
  </div>;
}

// The sandbox for the animator's own drawing code (Owner, 9 Dec: "it can only draw").
// The code runs in a Web Worker: no page, no ATLAS commands (workers can't reach Tauri), and the
// network and storage APIs are removed before it runs. An endless loop is stopped after 1.5 s.

const WORKER = `
const gone = ["fetch","XMLHttpRequest","WebSocket","EventSource","importScripts","indexedDB","caches","BroadcastChannel","Worker","SharedWorker","WebTransport","navigator","location"];
const strip = (o) => { for (const k of gone) { try { Object.defineProperty(o, k, { value: undefined, writable: false, configurable: false }) } catch (e) {} } };
strip(self); for (let p = Object.getPrototypeOf(self); p; p = Object.getPrototypeOf(p)) strip(p);
const ease = (x) => { x = Math.min(1, Math.max(0, x)); return 1 - Math.pow(1 - x, 3) };
const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
const lerp = (a, b, x) => a + (b - a) * x;
const rand = (i) => { const s = Math.sin(i * 12.9898) * 43758.5453; return s - Math.floor(s) };
let draw = null, canvas = null, ctx = null;
self.onmessage = (ev) => {
  const m = ev.data;
  try {
    if (typeof m.code === "string") { draw = new Function("ctx", "t", "w", "h", "c", "ease", "clamp", "lerp", "rand", m.code); postMessage({ id: m.id, ok: true }); return }
    if (!canvas || canvas.width !== m.w || canvas.height !== m.h) { canvas = new OffscreenCanvas(m.w, m.h); ctx = canvas.getContext("2d") }
    ctx.setTransform(1, 0, 0, 1, 0, 0); ctx.clearRect(0, 0, m.w, m.h); ctx.globalAlpha = 1; ctx.filter = "none";
    ctx.save(); draw(ctx, m.t, m.w, m.h, m.c, ease, clamp, lerp, rand); ctx.restore();
    const bmp = canvas.transferToImageBitmap();
    postMessage({ id: m.id, ok: true, bmp }, [bmp]);
  } catch (e) { postMessage({ id: m.id, ok: false, error: String((e && e.message) || e) }) }
};`;

type Reply = { ok: boolean; error?: string; bmp?: ImageBitmap };

export class CustomPart {
  private w: Worker;
  private url: string;
  private seq = 0;
  private pending = new Map<number, (r: Reply) => void>();
  dead = false;
  error: string | null = null;
  /** Resolves when the code has been read: ok false if it doesn't even compile. */
  ready: Promise<Reply>;

  constructor(code: string) {
    this.url = URL.createObjectURL(new Blob([WORKER], { type: "text/javascript" }));
    this.w = new Worker(this.url);
    this.w.onmessage = (ev: MessageEvent) => { const r = this.pending.get(ev.data.id); if (r) { this.pending.delete(ev.data.id); r(ev.data) } };
    this.w.onerror = (e) => { this.error = e.message || "the code crashed" };
    this.ready = this.call({ code });
  }

  private call(msg: object): Promise<Reply> {
    if (this.dead) return Promise.resolve({ ok: false, error: this.error ?? "stopped" });
    const id = ++this.seq;
    return new Promise((res) => {
      const timer = setTimeout(() => { this.pending.delete(id); this.kill("it took too long to draw (an endless loop?)"); res({ ok: false, error: this.error! }) }, 1500);
      this.pending.set(id, (r) => { clearTimeout(timer); if (!r.ok) this.error = r.error ?? "error"; res(r) });
      this.w.postMessage({ ...msg, id });
    });
  }

  /** One frame, t seconds into the scene. Null if the code failed. */
  async frame(t: number, w: number, h: number, c: object): Promise<ImageBitmap | null> {
    const r = await this.call({ t, w: Math.round(w), h: Math.round(h), c });
    return r.ok && r.bmp ? r.bmp : null;
  }

  kill(why = "stopped") {
    if (this.dead) return;
    this.dead = true; this.error = this.error ?? why; this.w.terminate(); URL.revokeObjectURL(this.url);
    for (const r of this.pending.values()) r({ ok: false, error: why });
    this.pending.clear();
  }
}

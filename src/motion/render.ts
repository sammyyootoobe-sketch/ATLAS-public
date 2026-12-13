// Motion renderer (Owner, 9 Dec): draws one frame of an animation from its scene list. Everything is
// worked out from the time t, so playing, scrubbing and (later) saving a video all give the same frames.
// The look follows the "Pocket Planner pitch" example: dark navy, small label, big headline, cards.

/* eslint-disable @typescript-eslint/no-explicit-any */
export type Block = { type: string; [k: string]: any };
export type Scene = {
  dur: number; camera?: string; picture?: string; picture_file?: string; layout?: string; eyebrow?: string; headline?: string; accent?: string; sub?: string;
  enter?: string; transition?: string; orb?: string; blocks: Block[];
};
export type Spec = { title: string; purpose?: string; format: string; theme: string; bg?: string; scenes: Scene[] };
export type Colors = { bg: string; bg2: string; fg: string; dim: string; accent: string; accent2: string; good: string; bad: string; card: string; line: string };
type Ctx = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;

export const SIZES: Record<string, [number, number]> = { portrait: [1080, 1920], landscape: [1920, 1080], square: [1080, 1080] };
export const THEMES: Record<string, Colors> = {
  navy: { bg: "#0c2433", bg2: "#050e15", fg: "#f3f7fa", dim: "#93a8b8", accent: "#62d2f2", accent2: "#f2b866", good: "#4cd38a", bad: "#f08a5d", card: "rgba(255,255,255,0.045)", line: "rgba(255,255,255,0.10)" },
  light: { bg: "#ffffff", bg2: "#dde6ee", fg: "#0d1b26", dim: "#5a6a77", accent: "#1690c2", accent2: "#d9792a", good: "#1e9a5a", bad: "#d4473d", card: "rgba(10,30,50,0.05)", line: "rgba(10,30,50,0.12)" },
  neon: { bg: "#1b0630", bg2: "#06010c", fg: "#ffffff", dim: "#b9a3d6", accent: "#ff3fcf", accent2: "#3ff3ff", good: "#3dff9c", bad: "#ff5577", card: "rgba(255,255,255,0.05)", line: "rgba(255,63,207,0.25)" },
  sunset: { bg: "#40182f", bg2: "#140712", fg: "#fff6ee", dim: "#e2b8a6", accent: "#ffb25a", accent2: "#ff7096", good: "#7fe0a0", bad: "#ff6a5a", card: "rgba(255,255,255,0.05)", line: "rgba(255,255,255,0.12)" },
  mono: { bg: "#1c1c1c", bg2: "#050505", fg: "#ffffff", dim: "#9b9b9b", accent: "#e8443a", accent2: "#c8c8c8", good: "#e6e6e6", bad: "#9b9b9b", card: "rgba(255,255,255,0.05)", line: "rgba(255,255,255,0.12)" },
};
const FONT = `"Segoe UI Variable Display", "Segoe UI", Inter, system-ui, sans-serif`;

export const clamp = (x: number, a = 0, b = 1) => Math.min(b, Math.max(a, x));
export const ease = (x: number) => 1 - Math.pow(1 - clamp(x), 3);
const back = (x: number) => { const k = 1.6, y = clamp(x) - 1; return 1 + (k + 1) * y * y * y + k * y * y };
export const lerp = (a: number, b: number, x: number) => a + (b - a) * x;
export const rand = (i: number) => { const s = Math.sin(i * 12.9898) * 43758.5453; return s - Math.floor(s) };
const p = (t: number, start: number, len = 0.6) => ease((t - start) / len);

export const total = (s: Spec) => s.scenes.reduce((a, x) => a + x.dur, 0);
export function sceneAt(s: Spec, t: number): { i: number; local: number } {
  let acc = 0;
  for (let i = 0; i < s.scenes.length; i++) { if (t < acc + s.scenes[i].dur) return { i, local: t - acc }; acc += s.scenes[i].dur }
  const i = s.scenes.length - 1; return { i, local: s.scenes[i].dur };
}
export const colorsOf = (s: Spec) => THEMES[s.theme] ?? THEMES.navy;
export const sizeOf = (s: Spec) => SIZES[s.format] ?? SIZES.portrait;

/** Draws the frame at time t (seconds) in the animation's own size (e.g. 1080 x 1920). */
export type Pics = (file: string) => CanvasImageSource | null | undefined;
export function drawFrame(ctx: Ctx, s: Spec, t: number, custom?: (key: string) => CanvasImageSource | null | undefined, pics?: Pics) {
  const [W, H] = sizeOf(s), c = colorsOf(s), u = Math.min(W, H) / 1080;
  background(ctx, W, H, c, s.bg ?? "glow", t, u);
  const { i, local } = sceneAt(s, t);
  // Scenes crossfade: the new one comes in over the old one, never through a blank screen.
  const inP = ease(local / 0.55), tr = s.scenes[i].transition ?? "fade";
  if (i > 0 && inP < 1) layer(ctx, s, i - 1, s.scenes[i - 1].dur + local, 1 - inP, false, tr, W, H, c, u, custom, pics);
  layer(ctx, s, i, local, inP, true, tr, W, H, c, u, custom, pics);
  finish(ctx, W, H, c, s.theme, t, u);
}

function layer(ctx: Ctx, s: Spec, i: number, local: number, a: number, incoming: boolean, tr: string, W: number, H: number, c: Colors, u: number,
  custom?: (key: string) => CanvasImageSource | null | undefined, pics?: Pics) {
  const sc = s.scenes[i], k = 1 - a;
  ctx.save();
  if (tr === "slide") ctx.translate(0, incoming ? k * 110 * u : -k * 110 * u);
  if (tr === "zoom") { const z = incoming ? 0.9 + 0.1 * a : 1 + 0.12 * k; ctx.translate(W / 2, H / 2); ctx.scale(z, z); ctx.translate(-W / 2, -H / 2) }
  if (tr === "wipe" && incoming && a < 1) { ctx.beginPath(); ctx.rect(0, 0, W * a, H); ctx.clip() }
  ctx.globalAlpha = tr === "wipe" ? (incoming ? 1 : 1) : a;
  // (Optimisation day: no whole-scene blur here. Blurring a 1080x1920 scene every frame made saving videos ~3x slower.)
  // A picture behind the scene (made by Visual Design), drifting slowly and darkened so text reads.
  const pic = sc.picture_file ? pics?.(String(sc.picture_file)) : null;
  if (pic) picture(ctx, pic, W, H, local / sc.dur, c);
  // Camera: every scene moves a little, so nothing is ever completely still.
  const q = local / sc.dur, cam = sc.camera ?? "push";
  ctx.translate(W / 2, H * 0.45);
  if (cam === "dolly") { ctx.translate(lerp(-50, 50, q) * u, 0); ctx.scale(1.03, 1.03) }
  else if (cam === "tilt") ctx.translate(0, lerp(40, -40, q) * u);
  else if (cam === "orbit") { ctx.rotate(lerp(-0.025, 0.025, q)); ctx.scale(1 + 0.05 * q, 1 + 0.05 * q) }
  else if (cam === "pull") ctx.scale(1.06 - 0.06 * q, 1.06 - 0.06 * q);
  else if (cam !== "still") ctx.scale(1 + 0.04 * q, 1 + 0.04 * q);
  ctx.translate(-W / 2, -H * 0.45);
  scene(ctx, sc, local, W, H, c, u, (j) => custom?.(`${i}:${j}`) ?? null);
  ctx.restore();
}

function picture(ctx: Ctx, img: CanvasImageSource, W: number, H: number, q: number, c: Colors) {
  const iw = (img as any).width ?? W, ih = (img as any).height ?? H, k = Math.max(W / iw, H / ih) * (1.1 - 0.08 * q);
  ctx.save();
  ctx.drawImage(img, W / 2 - iw * k / 2 + lerp(-20, 20, q), H / 2 - ih * k / 2, iw * k, ih * k);
  const g = ctx.createLinearGradient(0, 0, 0, H);
  g.addColorStop(0, hexA(c.bg2, 0.82)); g.addColorStop(0.55, hexA(c.bg2, 0.45)); g.addColorStop(1, hexA(c.bg2, 0.9));
  ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
  ctx.restore();
}

/** Simple line icons for the "icons" block. */
function icon(ctx: Ctx, name: string, cx: number, cy: number, r: number, col: string, u: number) {
  ctx.save(); ctx.strokeStyle = col; ctx.fillStyle = col; ctx.lineWidth = 4 * u; ctx.lineCap = "round"; ctx.lineJoin = "round";
  ctx.translate(cx, cy); ctx.beginPath();
  const R = r;
  switch (name) {
    case "lock": rrect(ctx, -R * 0.6, -R * 0.1, R * 1.2, R * 0.9, R * 0.15); ctx.stroke(); ctx.beginPath(); ctx.arc(0, -R * 0.1, R * 0.4, Math.PI, 0); ctx.stroke(); break;
    case "bolt": ctx.moveTo(R * 0.15, -R * 0.9); ctx.lineTo(-R * 0.45, R * 0.1); ctx.lineTo(R * 0.05, R * 0.1); ctx.lineTo(-R * 0.15, R * 0.9); ctx.lineTo(R * 0.45, -R * 0.1); ctx.lineTo(-R * 0.05, -R * 0.1); ctx.closePath(); ctx.stroke(); break;
    case "eye": ctx.ellipse(0, 0, R * 0.9, R * 0.5, 0, 0, Math.PI * 2); ctx.stroke(); ctx.beginPath(); ctx.arc(0, 0, R * 0.22, 0, 7); ctx.fill(); break;
    case "heart": ctx.moveTo(0, R * 0.75); ctx.bezierCurveTo(-R * 1.1, -R * 0.05, -R * 0.55, -R * 0.95, 0, -R * 0.35); ctx.bezierCurveTo(R * 0.55, -R * 0.95, R * 1.1, -R * 0.05, 0, R * 0.75); ctx.stroke(); break;
    case "star": for (let k = 0; k < 10; k++) { const a = -Math.PI / 2 + k * Math.PI / 5, rr = k % 2 ? R * 0.4 : R * 0.9; ctx.lineTo(Math.cos(a) * rr, Math.sin(a) * rr) } ctx.closePath(); ctx.stroke(); break;
    case "shield": ctx.moveTo(0, -R * 0.9); ctx.lineTo(R * 0.75, -R * 0.55); ctx.lineTo(R * 0.65, R * 0.25); ctx.quadraticCurveTo(R * 0.4, R * 0.75, 0, R * 0.95); ctx.quadraticCurveTo(-R * 0.4, R * 0.75, -R * 0.65, R * 0.25); ctx.lineTo(-R * 0.75, -R * 0.55); ctx.closePath(); ctx.stroke(); break;
    case "clock": ctx.arc(0, 0, R * 0.85, 0, 7); ctx.stroke(); ctx.beginPath(); ctx.moveTo(0, 0); ctx.lineTo(0, -R * 0.5); ctx.moveTo(0, 0); ctx.lineTo(R * 0.35, R * 0.2); ctx.stroke(); break;
    case "globe": ctx.arc(0, 0, R * 0.85, 0, 7); ctx.stroke(); ctx.beginPath(); ctx.ellipse(0, 0, R * 0.35, R * 0.85, 0, 0, 7); ctx.moveTo(-R * 0.85, 0); ctx.lineTo(R * 0.85, 0); ctx.stroke(); break;
    case "cpu": rrect(ctx, -R * 0.55, -R * 0.55, R * 1.1, R * 1.1, R * 0.12); ctx.stroke(); ctx.beginPath(); for (const d of [-0.3, 0, 0.3]) { ctx.moveTo(d * R, -R * 0.55); ctx.lineTo(d * R, -R * 0.85); ctx.moveTo(d * R, R * 0.55); ctx.lineTo(d * R, R * 0.85); ctx.moveTo(-R * 0.55, d * R); ctx.lineTo(-R * 0.85, d * R); ctx.moveTo(R * 0.55, d * R); ctx.lineTo(R * 0.85, d * R) } ctx.stroke(); break;
    case "skull": ctx.arc(0, -R * 0.15, R * 0.7, Math.PI * 0.85, Math.PI * 2.15); ctx.lineTo(R * 0.35, R * 0.75); ctx.lineTo(-R * 0.35, R * 0.75); ctx.closePath(); ctx.stroke(); ctx.beginPath(); ctx.arc(-R * 0.28, -R * 0.1, R * 0.15, 0, 7); ctx.arc(R * 0.28, -R * 0.1, R * 0.15, 0, 7); ctx.fill(); break;
    case "play": ctx.moveTo(-R * 0.4, -R * 0.6); ctx.lineTo(R * 0.6, 0); ctx.lineTo(-R * 0.4, R * 0.6); ctx.closePath(); ctx.stroke(); break;
    default: ctx.arc(0, 0, R * 0.85, 0, 7); ctx.stroke(); ctx.beginPath(); ctx.moveTo(-R * 0.4, 0); ctx.lineTo(-R * 0.1, R * 0.3); ctx.lineTo(R * 0.45, -R * 0.3); ctx.stroke();
  }
  ctx.restore();
}

const tiles: Record<string, OffscreenCanvas> = {};
function grainTile(strong: boolean): OffscreenCanvas {
  const key = strong ? "s" : "n";
  if (tiles[key]) return tiles[key];
  const c = new OffscreenCanvas(256, 256), g = c.getContext("2d")!, n = strong ? 1400 : 600;
  for (let k = 0; k < n; k++) {
    g.fillStyle = rand(k * 5 + 1) > 0.5 ? `rgba(255,255,255,${strong ? 0.07 : 0.04})` : "rgba(0,0,0,0.09)";
    g.fillRect(rand(k * 3 + 2) * 256, rand(k * 7 + 3) * 256, 2, 2);
  }
  return (tiles[key] = c);
}

/** The film look on top of everything: a vignette and a little moving grain (more for horror/mono). */
function finish(ctx: Ctx, W: number, H: number, c: Colors, theme: string, t: number, u: number) {
  const dark = theme !== "light";
  const v = ctx.createRadialGradient(W / 2, H / 2, Math.min(W, H) * 0.35, W / 2, H / 2, Math.max(W, H) * 0.75);
  v.addColorStop(0, "rgba(0,0,0,0)"); v.addColorStop(1, `rgba(0,0,0,${dark ? 0.5 : 0.12})`);
  ctx.fillStyle = v; ctx.fillRect(0, 0, W, H);
  // Grain from a pre-made noise tile, moved a little each frame (was up to 900 separate dots per frame).
  const tile = grainTile(theme === "mono"), f = Math.floor(t * 24);
  const pat = ctx.createPattern(tile, "repeat");
  if (pat) {
    ctx.save(); ctx.translate(rand(f) * 256, rand(f + 7) * 256); ctx.scale(u * 1.2, u * 1.2);
    ctx.fillStyle = pat; ctx.fillRect(-256, -256, W / (u * 1.2) + 512, H / (u * 1.2) + 512); ctx.restore();
  }
  if (theme === "mono" && rand(Math.floor(t * 12)) > 0.93) { ctx.fillStyle = "rgba(255,255,255,0.03)"; ctx.fillRect(0, 0, W, H) }
  void c;
}

function background(ctx: Ctx, W: number, H: number, c: Colors, kind: string, t: number, u: number) {
  ctx.fillStyle = c.bg2; ctx.fillRect(0, 0, W, H);
  const g = ctx.createRadialGradient(W * 0.25, H * 0.1, 0, W * 0.25, H * 0.1, Math.max(W, H) * 0.95);
  g.addColorStop(0, c.bg); g.addColorStop(1, c.bg2); ctx.fillStyle = g; ctx.fillRect(0, 0, W, H);
  if (kind === "none") return;
  const gx = W * (0.7 + 0.15 * Math.sin(t * 0.21)), gy = H * (0.75 + 0.1 * Math.cos(t * 0.17)), gr = Math.max(W, H) * 0.45;
  const glow = ctx.createRadialGradient(gx, gy, 0, gx, gy, gr);
  glow.addColorStop(0, hexA(c.accent, 0.07)); glow.addColorStop(1, hexA(c.accent, 0));
  ctx.fillStyle = glow; ctx.fillRect(0, 0, W, H);
  if (kind === "particles") for (let k = 0; k < 46; k++) {
    const x = rand(k) * W, sp = 18 + rand(k + 99) * 40, y = H - ((rand(k + 7) * H + t * sp * u) % (H + 40)) + 20;
    ctx.fillStyle = hexA(c.accent, 0.12 + 0.25 * rand(k + 3)); ctx.beginPath(); ctx.arc(x, y, (1.5 + rand(k + 5) * 3) * u, 0, 7); ctx.fill();
  }
  if (kind === "stars") for (let k = 0; k < 140; k++) {
    const a = 0.15 + 0.5 * (0.5 + 0.5 * Math.sin(t * (0.8 + rand(k + 1) * 2) + k));
    ctx.fillStyle = hexA(c.fg, a * rand(k + 11)); ctx.fillRect(rand(k) * W, rand(k + 50) * H, 2.2 * u, 2.2 * u);
  }
  if (kind === "grid") {
    ctx.strokeStyle = hexA(c.accent, 0.07); ctx.lineWidth = 1.5 * u; const step = 90 * u, off = (t * 12 * u) % step;
    for (let x = -step + off; x < W + step; x += step) { ctx.beginPath(); ctx.moveTo(x, 0); ctx.lineTo(x, H); ctx.stroke() }
    for (let y = -step + off; y < H + step; y += step) { ctx.beginPath(); ctx.moveTo(0, y); ctx.lineTo(W, y); ctx.stroke() }
  }
}

function font(ctx: Ctx, size: number, weight = 600) { ctx.font = `${weight} ${size}px ${FONT}`; (ctx as any).letterSpacing = "0px" }
function spacing(ctx: Ctx, px: number) { (ctx as any).letterSpacing = `${px}px` }
function wrap(ctx: Ctx, text: string, maxW: number): string[][] {
  const out: string[][] = [];
  for (const para of text.split("\n")) {
    let line: string[] = [];
    for (const w of para.split(/\s+/).filter(Boolean)) {
      const test = [...line, w].join(" ");
      if (line.length && ctx.measureText(test).width > maxW) { out.push(line); line = [w] } else line.push(w);
    }
    out.push(line);
  }
  return out;
}
const norm = (w: string) => w.toLowerCase().replace(/[^\p{L}\p{N}£$%]/gu, "");
function paragraph(ctx: Ctx, text: string, x: number, y: number, maxW: number, size: number, color: string, align: "left" | "center", lh = 1.3, weight = 500) {
  font(ctx, size, weight); ctx.fillStyle = color; ctx.textAlign = align;
  const lines = wrap(ctx, text, maxW);
  lines.forEach((l, i) => ctx.fillText(l.join(" "), x, y + size * 0.9 + i * size * lh));
  ctx.textAlign = "left";
  return lines.length * size * lh;
}
function eyebrow(ctx: Ctx, text: string, x: number, y: number, size: number, color: string, align: "left" | "center") {
  font(ctx, size, 650); spacing(ctx, size * 0.2); ctx.fillStyle = color; ctx.textAlign = align;
  ctx.fillText(text.toUpperCase(), x, y + size); ctx.textAlign = "left"; spacing(ctx, 0);
  return size * 1.4;
}
function rrect(ctx: Ctx, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath(); ctx.moveTo(x + r, y); ctx.arcTo(x + w, y, x + w, y + h, r); ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r); ctx.arcTo(x, y, x + w, y, r); ctx.closePath();
}
function card(ctx: Ctx, x: number, y: number, w: number, h: number, c: Colors, u: number) {
  rrect(ctx, x, y, w, h, 26 * u); ctx.fillStyle = c.card; ctx.fill(); ctx.strokeStyle = c.line; ctx.lineWidth = 2 * u; ctx.stroke();
}
function hexA(hex: string, a: number) {
  if (!hex.startsWith("#")) return hex;
  const n = parseInt(hex.slice(1), 16); return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a})`;
}
const tone = (c: Colors, t?: string) => t === "good" ? c.good : t === "bad" ? c.bad : t === "accent2" ? c.accent2 : c.accent;

function headline(ctx: Ctx, text: string, accent: string, x: number, y: number, maxW: number, size: number, align: "left" | "center",
  t: number, start: number, enter: string, c: Colors, u: number) {
  font(ctx, size, 720); spacing(ctx, -0.02 * size);
  const lines = wrap(ctx, text, maxW), acc = new Set(accent.split(/\s+/).map(norm).filter(Boolean));
  const space = ctx.measureText(" ").width, lh = size * 1.06;
  let wi = 0, ci = 0;
  lines.forEach((words, li) => {
    const lw = ctx.measureText(words.join(" ")).width;
    let lx = align === "center" ? x - lw / 2 : x;
    const ly = y + li * lh + size * 0.86, lp = p(t, start + li * 0.12, 0.7);
    for (const w of words) {
      const ww = ctx.measureText(w).width;
      let a = 1, dy = 0, k = 1, blur = 0, shown = w;
      if (enter === "split") { const q = p(t, start + wi * 0.08, 0.55); a = q; dy = (1 - q) * 44 * u }
      else if (enter === "slam") { const q = clamp((t - start - li * 0.1) / 0.5); a = clamp(q * 3); k = lerp(1.45, 1, back(q)); blur = (1 - q) * 10 * u }
      else if (enter === "type") { const n = Math.floor((t - start) / 0.045) - ci; shown = w.slice(0, clamp(n, 0, w.length)) }
      else if (enter === "blur") { a = lp; blur = (1 - lp) * 16 * u }
      else { a = lp; dy = (1 - lp) * 48 * u }
      ctx.save(); ctx.globalAlpha *= a;
      if (blur > 0.4) ctx.filter = `blur(${blur}px)`;
      const isAcc = acc.has(norm(w));
      ctx.fillStyle = isAcc ? c.accent : c.fg;
      // The highlighted word glows once it has landed.
      if (isAcc && t > start + 0.6) { ctx.shadowColor = c.accent; ctx.shadowBlur = (18 + 10 * Math.sin(t * 2.4)) * u * clamp((t - start - 0.6) / 0.5) }
      if (k !== 1) { const cx = lx + ww / 2, cy = ly - size * 0.35; ctx.translate(cx, cy); ctx.scale(k, k); ctx.translate(-cx, -cy) }
      if (shown) ctx.fillText(shown, lx, ly + dy);
      // A light sweep across the headline once it has landed.
      const sq = (t - start - 0.9) / 0.9;
      if (shown && sq > 0 && sq < 1) {
        const x0 = align === "center" ? x - maxW / 2 : x, sx = x0 + lerp(-0.15, 1.15, sq) * maxW;
        const g = ctx.createLinearGradient(sx - maxW * 0.14, 0, sx + maxW * 0.14, 0);
        g.addColorStop(0, "rgba(255,255,255,0)"); g.addColorStop(0.5, "rgba(255,255,255,0.55)"); g.addColorStop(1, "rgba(255,255,255,0)");
        ctx.filter = "none"; ctx.fillStyle = g; ctx.fillText(shown, lx, ly + dy);
      }
      ctx.restore();
      lx += ww + space; wi++; ci += w.length + 1;
    }
  });
  spacing(ctx, 0);
  return lines.length * lh;
}

/** The globe with a ring and orbiting dots (ATLAS's brand mark). */
export function orb(ctx: Ctx, cx: number, cy: number, r: number, t: number, c: Colors, a = 1) {
  ctx.save(); ctx.globalAlpha *= a;
  const glow = ctx.createRadialGradient(cx, cy, r * 0.4, cx, cy, r * 2.2);
  glow.addColorStop(0, hexA(c.accent, 0.22)); glow.addColorStop(1, hexA(c.accent, 0)); ctx.fillStyle = glow; ctx.fillRect(cx - r * 2.3, cy - r * 2.3, r * 4.6, r * 4.6);
  const body = ctx.createRadialGradient(cx - r * 0.35, cy - r * 0.4, r * 0.1, cx, cy, r);
  body.addColorStop(0, hexA(c.accent, 0.35)); body.addColorStop(1, hexA(c.bg2, 0.9));
  ctx.fillStyle = body; ctx.beginPath(); ctx.arc(cx, cy, r, 0, Math.PI * 2); ctx.fill();
  const rot = t * 0.35;
  for (let lat = -70; lat <= 70; lat += 14) for (let lon = 0; lon < 360; lon += 11) {
    const la = lat * Math.PI / 180, lo = lon * Math.PI / 180 + rot;
    const z = Math.cos(la) * Math.sin(lo); if (z < 0) continue;
    ctx.fillStyle = hexA(c.accent, 0.15 + 0.6 * z);
    ctx.fillRect(cx + Math.cos(la) * Math.cos(lo) * r * 0.97, cy + Math.sin(la) * r * 0.97, r * 0.025, r * 0.025);
  }
  ctx.translate(cx, cy); ctx.rotate(-0.32);
  ctx.strokeStyle = hexA(c.accent, 0.45); ctx.lineWidth = Math.max(1, r * 0.012);
  ctx.beginPath(); ctx.ellipse(0, 0, r * 1.55, r * 0.42, 0, 0, Math.PI * 2); ctx.stroke();
  for (let k = 0; k < 9; k++) {
    const ang = t * 0.5 + k * 0.7;
    ctx.fillStyle = hexA(c.fg, 0.55 + 0.4 * Math.sin(ang)); ctx.beginPath();
    ctx.arc(Math.cos(ang) * r * 1.55, Math.sin(ang) * r * 0.42, r * 0.03, 0, Math.PI * 2); ctx.fill();
  }
  ctx.restore();
}

/** One scene. In "center" layout it is measured on a scratch canvas first so it can be centred. */
function scene(ctx: Ctx, s: Scene, t: number, W: number, H: number, c: Colors, u: number, custom: (j: number) => CanvasImageSource | null) {
  const land = W > H * 1.2, center = s.layout === "center", pad = (land ? 120 : 90) * u;
  if (s.orb === "corner") orb(ctx, W - pad - 60 * u, pad + 60 * u, 52 * u, t, c, p(t, 0.1, 0.8));
  const split = land && !center && s.blocks.length > 0;
  const textW = split ? W * 0.46 - pad : W - 2 * pad;
  const draw = (g: Ctx, y0: number) => {
    const align: "left" | "center" = center ? "center" : "left", x = center ? W / 2 : pad;
    let y = y0;
    if (s.eyebrow) { g.save(); g.globalAlpha *= p(t, 0.05, 0.5); y += eyebrow(g, s.eyebrow, x, y, 27 * u, c.accent, align); g.restore(); y += 14 * u }
    if (s.headline) {
      // Centre scenes use the biggest type that fits the width (like a trailer card); top scenes stay at 106.
      let size = (land ? 100 : 106) * u;
      if (center) {
        size = (s.headline.length <= 9 && !s.headline.includes("\n") ? 230 : 172) * u;
        const lines = s.headline.split("\n");
        for (; size > 96 * u; size -= 6 * u) { font(g, size, 720); spacing(g, -0.02 * size); if (lines.every((l) => g.measureText(l).width <= textW)) break }
        spacing(g, 0);
      }
      y += headline(g, s.headline, s.accent ?? "", x, y, textW, size, align, t, 0.18, s.enter ?? "rise", c, u) + 26 * u;
    }
    if (s.orb === "big") { const r = (land ? 150 : 175) * u; orb(g, center ? W / 2 : x + r * 1.6, y + r * 1.35, r, t, c, p(t, 0.3, 1)); y += r * 2.9 }
    if (s.sub) { g.save(); g.globalAlpha *= p(t, 0.55, 0.6); y += paragraph(g, s.sub, x, y, textW, 44 * u, c.dim, align) + 20 * u; g.restore() }
    let by = split ? (land ? 170 : 300) * u : y + 44 * u;
    const bx = split ? W * 0.52 : pad, bw = split ? W * 0.48 - pad : W - 2 * pad;
    s.blocks.forEach((b, j) => { by += block(g, b, bx, by, bw, t, 0.75 + j * 0.45, c, u, custom(j), center) + 46 * u });
    return Math.max(y, by) - y0;
  };
  const scratch = new OffscreenCanvas(1, 1).getContext("2d")!;
  const h = draw(scratch, 0);
  if (center) draw(ctx, Math.max(pad, (H - h) / 2));
  // Top layout: near the top like the pitch video, but a scene with little in it sits lower so
  // the screen isn't half empty.
  else draw(ctx, split ? 150 * u : Math.max((land ? 150 : 300) * u, (H - h) * 0.4));
}

/** A building block; returns its height. `t0` is when it starts appearing. */
function block(ctx: Ctx, b: Block, x: number, y: number, w: number, t: number, t0: number, c: Colors, u: number, img: CanvasImageSource | null, center: boolean): number {
  const items: any[] = Array.isArray(b.items) ? b.items : [];
  const title = (yy: number) => { if (!b.title) return 0; ctx.save(); ctx.globalAlpha *= p(t, t0, 0.5); eyebrow(ctx, String(b.title), x, yy, 22 * u, c.accent, "left"); ctx.restore(); return 52 * u };
  switch (b.type) {
    case "checks": case "list": {
      const chk = b.type === "checks", rowH = chk ? 118 * u : 100 * u;
      items.forEach((it, k) => {
        const q = p(t, t0 + k * 0.35, 0.55), cy = y + k * rowH + rowH / 2, s = String(it);
        ctx.save(); ctx.globalAlpha *= q;
        if (chk) {
          ctx.strokeStyle = c.accent; ctx.lineWidth = 3.2 * u; ctx.beginPath(); ctx.arc(x + 32 * u, cy, 29 * u, 0, Math.PI * 2); ctx.stroke();
          const q2 = p(t, t0 + k * 0.35 + 0.25, 0.45), pts = [[-12, 1], [-3, 10], [14, -9]];
          ctx.beginPath(); ctx.moveTo(x + 32 * u + pts[0][0] * u, cy + pts[0][1] * u);
          for (let n = 1; n <= 2; n++) { const f = clamp(q2 * 2 - (n - 1)); if (f <= 0) break; ctx.lineTo(x + 32 * u + lerp(pts[n - 1][0], pts[n][0], f) * u, cy + lerp(pts[n - 1][1], pts[n][1], f) * u) }
          ctx.stroke();
        } else { ctx.fillStyle = c.accent; ctx.beginPath(); ctx.arc(x + 14 * u, cy, 8 * u, 0, 7); ctx.fill() }
        font(ctx, chk ? 44 * u : 48 * u, 600); ctx.fillStyle = c.fg;
        const lines = wrap(ctx, s, w - 100 * u), lh = (chk ? 50 : 54) * u;
        lines.forEach((l, li) => ctx.fillText(l.join(" "), x + (chk ? 92 : 44) * u + (1 - q) * 24 * u, cy + 15 * u + (li - (lines.length - 1) / 2) * lh));
        ctx.restore();
      });
      return items.length * rowH;
    }
    case "bars": {
      const rows: any[] = Array.isArray(b.rows) ? b.rows : [], rowH = 74 * u;
      const h = 36 * u + (b.title ? 52 * u : 0) + rows.length * rowH + 20 * u;
      ctx.save(); ctx.globalAlpha *= p(t, t0, 0.5); card(ctx, x, y, w, h, c, u); ctx.restore();
      let yy = y + 30 * u;
      if (b.title) { ctx.save(); ctx.globalAlpha *= p(t, t0, 0.5); eyebrow(ctx, String(b.title), x + 40 * u, yy, 22 * u, c.accent, "left"); ctx.restore(); yy += 52 * u }
      rows.forEach((r, k) => {
        const q = p(t, t0 + 0.3 + k * 0.3, 0.9), ry = yy + k * rowH + 30 * u, col = tone(c, r.tone);
        const lx = x + 40 * u, tx = x + w * 0.3, tw = w * 0.36;
        ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.2 + k * 0.3, 0.4);
        font(ctx, 30 * u, 550); ctx.fillStyle = c.dim; ctx.fillText(String(r.label ?? ""), lx, ry + 10 * u);
        rrect(ctx, tx, ry - 6 * u, tw, 12 * u, 6 * u); ctx.fillStyle = c.line; ctx.fill();
        rrect(ctx, tx, ry - 6 * u, Math.max(12 * u, tw * clamp(Number(r.value ?? 0.5)) * q), 12 * u, 6 * u); ctx.fillStyle = col; ctx.fill();
        font(ctx, 30 * u, 600); ctx.fillStyle = col; ctx.fillText(String(r.text ?? ""), tx + tw + 26 * u, ry + 10 * u);
        ctx.restore();
      });
      return h;
    }
    case "counter": {
      const q = p(t, t0, 1.5), d = clamp(Number(b.decimals ?? 0), 0, 3);
      const v = lerp(Number(b.from ?? 0), Number(b.to ?? 0), q).toLocaleString("en-GB", { minimumFractionDigits: d, maximumFractionDigits: d });
      const txt = `${b.prefix ?? ""}${v}${b.suffix ?? ""}`;
      ctx.save(); ctx.globalAlpha *= p(t, t0, 0.4);
      font(ctx, 150 * u, 720); spacing(ctx, -3 * u); ctx.fillStyle = c.fg; ctx.textAlign = center ? "center" : "left";
      ctx.fillText(txt, center ? x + w / 2 : x, y + 140 * u); const nw = ctx.measureText(txt).width; spacing(ctx, 0); ctx.textAlign = "left";
      if (b.badge) {
        font(ctx, 24 * u, 700); spacing(ctx, 3 * u);
        const label = `✓ ${String(b.badge).toUpperCase()}`, bw = ctx.measureText(label).width + 40 * u;
        const bxx = center ? x + w / 2 - bw / 2 : x + nw + 40 * u, byy = center ? y + 170 * u : y + 80 * u;
        ctx.globalAlpha *= p(t, t0 + 1.5, 0.4); rrect(ctx, bxx, byy, bw, 46 * u, 23 * u); ctx.fillStyle = hexA(c.good, 0.15); ctx.fill();
        ctx.strokeStyle = hexA(c.good, 0.5); ctx.lineWidth = 2 * u; ctx.stroke(); ctx.fillStyle = c.good; ctx.fillText(label, bxx + 20 * u, byy + 32 * u); spacing(ctx, 0);
      }
      ctx.restore();
      let h = 170 * u + (center && b.badge ? 70 * u : 0);
      if (b.label) { ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.4, 0.5); h += paragraph(ctx, String(b.label), center ? x + w / 2 : x, y + h - 10 * u, w, 36 * u, c.dim, center ? "center" : "left"); ctx.restore() }
      return h;
    }
    case "stats": {
      const cw = w / Math.max(1, items.length);
      items.forEach((it, k) => {
        const q = p(t, t0 + k * 0.25, 0.6); ctx.save(); ctx.globalAlpha *= q;
        font(ctx, 112 * u, 720); ctx.fillStyle = c.fg; ctx.fillText(String(it?.value ?? ""), x + k * cw, y + 110 * u + (1 - q) * 30 * u);
        font(ctx, 32 * u, 550); ctx.fillStyle = c.dim; ctx.fillText(String(it?.label ?? ""), x + k * cw, y + 160 * u);
        ctx.restore();
      });
      return 180 * u;
    }
    case "progress": {
      const segs: any[] = Array.isArray(b.segments) ? b.segments : [], n = Math.max(1, segs.length), gap = 16 * u, sw = (w - gap * (n - 1)) / n;
      const yy = y + title(y);
      segs.forEach((sg, k) => {
        const q = p(t, t0 + 0.3 + k * 0.4, 0.5), sx = x + k * (sw + gap);
        ctx.save(); ctx.globalAlpha *= p(t, t0 + k * 0.15, 0.4);
        font(ctx, 21 * u, 650); spacing(ctx, 3 * u); ctx.fillStyle = c.dim; ctx.fillText(String(sg?.label ?? "").toUpperCase(), sx, yy + 24 * u); spacing(ctx, 0);
        rrect(ctx, sx, yy + 40 * u, sw, 11 * u, 5.5 * u); ctx.fillStyle = c.line; ctx.fill();
        rrect(ctx, sx, yy + 40 * u, Math.max(11 * u, sw * q), 11 * u, 5.5 * u); ctx.fillStyle = c.good; ctx.fill();
        font(ctx, 31 * u, 600); ctx.fillStyle = c.fg; ctx.globalAlpha *= q; ctx.fillText(String(sg?.text ?? ""), sx, yy + 95 * u);
        ctx.restore();
      });
      return yy - y + 115 * u;
    }
    case "chips": {
      let yy = y + title(y), xx = x;
      const ch = 62 * u;
      items.forEach((it, k) => {
        font(ctx, 31 * u, 550);
        const s = String(it), cw = ctx.measureText(s).width + 48 * u;
        if (xx + cw > x + w && xx > x) { xx = x; yy += ch + 16 * u }
        const q = clamp((t - t0 - k * 0.12) / 0.45), sc = q <= 0 ? 0 : back(q);
        if (sc > 0) {
          ctx.save(); ctx.translate(xx + cw / 2, yy + ch / 2); ctx.scale(sc, sc); ctx.translate(-(xx + cw / 2), -(yy + ch / 2));
          rrect(ctx, xx, yy, cw, ch, ch / 2); ctx.fillStyle = c.card; ctx.fill(); ctx.strokeStyle = c.line; ctx.lineWidth = 2 * u; ctx.stroke();
          font(ctx, 31 * u, 550); ctx.fillStyle = c.fg; ctx.fillText(s, xx + 24 * u, yy + ch / 2 + 11 * u); ctx.restore();
        }
        xx += cw + 14 * u;
      });
      return yy - y + ch;
    }
    case "callout": case "card": {
      const padIn = 40 * u, iw = w - padIn * 2;
      font(ctx, 40 * u, 600); const tl = wrap(ctx, String(b.text ?? ""), iw).length;
      font(ctx, 32 * u, 500); const sl = b.sub ? wrap(ctx, String(b.sub), iw).length : 0;
      const h = padIn + (b.label ? 48 * u : 0) + tl * 52 * u + (sl ? 14 * u + sl * 42 * u : 0) + padIn - 10 * u;
      const q = p(t, t0, 0.6);
      // Cards land with a small pop.
      const k = lerp(0.94, 1, back(clamp((t - t0) / 0.55)));
      ctx.save(); ctx.globalAlpha *= q; ctx.translate(x + w / 2, y + h / 2); ctx.scale(k, k); ctx.translate(-(x + w / 2), -(y + h / 2));
      card(ctx, x, y, w, h, c, u);
      let yy = y + padIn - 6 * u;
      if (b.label) { eyebrow(ctx, String(b.label), x + padIn, yy, 21 * u, b.type === "callout" ? c.accent2 : c.accent, "left"); yy += 48 * u }
      yy += paragraph(ctx, String(b.text ?? ""), x + padIn, yy - 8 * u, iw, 40 * u, c.fg, "left", 1.3, 600);
      if (b.sub) paragraph(ctx, String(b.sub), x + padIn, yy + 6 * u, iw, 32 * u, c.dim, "left");
      ctx.restore();
      return h;
    }
    case "steps": {
      let yy = y;
      items.forEach((it, k) => {
        const q = p(t, t0 + k * 0.45, 0.6), rowH = (it?.sub ? 116 : 76) * u;
        ctx.save(); ctx.globalAlpha *= q;
        ctx.strokeStyle = c.accent; ctx.lineWidth = 3 * u; ctx.beginPath(); ctx.arc(x + 14 * u, yy + 22 * u, 12 * u, 0, 7); ctx.stroke();
        if (k < items.length - 1 || it?.sub) { ctx.save(); ctx.globalAlpha *= 0.6; ctx.beginPath(); ctx.moveTo(x + 14 * u, yy + 40 * u); ctx.lineTo(x + 14 * u, yy + 40 * u + (rowH - 30 * u) * p(t, t0 + k * 0.45 + 0.3, 0.6)); ctx.stroke(); ctx.restore() }
        font(ctx, 42 * u, 620); ctx.fillStyle = c.fg; ctx.fillText(String(it?.title ?? it ?? ""), x + 54 * u + (1 - q) * 20 * u, yy + 36 * u);
        if (it?.sub) { font(ctx, 30 * u, 500); ctx.fillStyle = c.dim; ctx.fillText(String(it.sub), x + 54 * u, yy + 80 * u) }
        ctx.restore(); yy += rowH;
      });
      return yy - y;
    }
    case "quote": {
      const al: "left" | "center" = center ? "center" : "left", qx = center ? x + w / 2 : x;
      ctx.save(); ctx.globalAlpha *= p(t, t0, 0.5); font(ctx, 200 * u, 700); ctx.fillStyle = c.accent; ctx.textAlign = al; ctx.fillText("“", qx, y + 150 * u); ctx.restore(); ctx.textAlign = "left";
      const full = String(b.text ?? "");
      font(ctx, 56 * u, 600); const lines = wrap(ctx, full, w);
      let shown = Math.floor(clamp((t - t0 - 0.3) / 0.03, 0, full.length)), yy = y + 170 * u;
      ctx.fillStyle = c.fg; ctx.textAlign = al;
      for (const l of lines) { const s = l.join(" "); if (shown <= 0) break; ctx.fillText(s.slice(0, shown), qx, yy); shown -= s.length + 1; yy += 72 * u }
      ctx.textAlign = "left";
      const h = 170 * u + lines.length * 72 * u;
      if (b.by) { ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.4 + full.length * 0.03, 0.5); paragraph(ctx, `— ${b.by}`, qx, y + h - 20 * u, w, 34 * u, c.dim, al); ctx.restore() }
      return h + 60 * u;
    }
    case "logo": {
      const txt = String(b.text ?? "ATLAS"), q = p(t, t0 - 0.4, 1.1), cx = x + w / 2, size = 190 * u;
      font(ctx, size, 760); spacing(ctx, 14 * u);
      const tw = ctx.measureText(txt).width; let lx = cx - tw / 2;
      [...txt].forEach((ch, k) => {
        const cw = ctx.measureText(ch).width, off = (k - (txt.length - 1) / 2) * 90 * u * (1 - q);
        ctx.save(); ctx.globalAlpha *= clamp(q * 1.6); if (q < 0.95) ctx.filter = `blur(${(1 - q) * 14 * u}px)`;
        if (q >= 1) { ctx.shadowColor = c.accent; ctx.shadowBlur = (24 + 16 * Math.sin(t * 2.2)) * u }
        ctx.fillStyle = c.fg; ctx.fillText(ch, lx + off, y + size * 0.85); ctx.restore(); lx += cw;
      });
      spacing(ctx, 0);
      const lq = p(t, t0 + 0.7, 0.7); ctx.fillStyle = c.accent; rrect(ctx, cx - tw * 0.35 * lq, y + size + 24 * u, Math.max(1, tw * 0.7 * lq), 6 * u, 3 * u); ctx.fill();
      let h = size + 60 * u;
      if (b.sub) { ctx.save(); ctx.globalAlpha *= p(t, t0 + 1.1, 0.6); h += paragraph(ctx, String(b.sub), cx, y + h, w, 42 * u, c.dim, "center"); ctx.restore() }
      return h + 20 * u;
    }
    case "chart": {
      const its: any[] = items.slice(0, 8), kind = String(b.kind ?? "bar"), top = title(y), ch = 380 * u, y0 = y + top;
      const max = Math.max(1, ...its.map((it) => Number(it?.value ?? 0)));
      if (kind === "pie") {
        const r = ch * 0.45, cx = x + r + 10 * u, cy = y0 + ch / 2, tot = its.reduce((a, it) => a + Number(it?.value ?? 0), 0) || 1;
        let a0 = -Math.PI / 2; const q = p(t, t0, 1.2), cols = [c.accent, c.accent2, c.good, c.bad, c.dim, c.fg];
        its.forEach((it, k) => {
          const a1 = a0 + (Number(it?.value ?? 0) / tot) * Math.PI * 2 * q;
          ctx.beginPath(); ctx.moveTo(cx, cy); ctx.arc(cx, cy, r, a0, a1); ctx.closePath(); ctx.fillStyle = cols[k % cols.length]; ctx.fill();
          ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.3 + k * 0.15, 0.4);
          ctx.fillStyle = cols[k % cols.length]; ctx.fillRect(x + r * 2 + 60 * u, y0 + 40 * u + k * 58 * u, 22 * u, 22 * u);
          font(ctx, 32 * u, 550); ctx.fillStyle = c.fg; ctx.fillText(`${it?.label ?? ""}`, x + r * 2 + 96 * u, y0 + 62 * u + k * 58 * u); ctx.restore();
          a0 = a1;
        });
        ctx.save(); ctx.globalCompositeOperation = "destination-out"; ctx.beginPath(); ctx.arc(cx, cy, r * 0.55, 0, 7); ctx.fill(); ctx.restore();
        return top + ch;
      }
      const n = Math.max(1, its.length), gap = 18 * u, bw = (w - gap * (n - 1)) / n;
      ctx.save(); ctx.strokeStyle = c.line; ctx.lineWidth = 2 * u; ctx.beginPath(); ctx.moveTo(x, y0 + ch); ctx.lineTo(x + w, y0 + ch); ctx.stroke(); ctx.restore();
      if (kind === "line") {
        const q = p(t, t0, 1.4), pts = its.map((it, k) => [x + (n === 1 ? w / 2 : k * w / (n - 1)), y0 + ch - (Number(it?.value ?? 0) / max) * ch * 0.85]);
        ctx.save(); ctx.strokeStyle = c.accent; ctx.lineWidth = 6 * u; ctx.lineJoin = "round"; ctx.beginPath();
        const upto = q * (pts.length - 1);
        pts.forEach(([px, py], k) => { if (k === 0) ctx.moveTo(px, py); else if (k <= upto) ctx.lineTo(px, py); else if (k - 1 < upto) { const f = upto - (k - 1); ctx.lineTo(lerp(pts[k - 1][0], px, f), lerp(pts[k - 1][1], py, f)) } });
        ctx.stroke(); ctx.restore();
        pts.forEach(([px, py], k) => { if (k > upto + 0.01) return; ctx.fillStyle = c.accent; ctx.beginPath(); ctx.arc(px, py, 9 * u, 0, 7); ctx.fill();
          font(ctx, 26 * u, 550); ctx.fillStyle = c.dim; ctx.textAlign = "center"; ctx.fillText(String(its[k]?.label ?? ""), px, y0 + ch + 40 * u); ctx.textAlign = "left" });
        return top + ch + 56 * u;
      }
      its.forEach((it, k) => {
        const q = p(t, t0 + k * 0.15, 0.9), v = Number(it?.value ?? 0), bh = (v / max) * ch * 0.85 * q, bx2 = x + k * (bw + gap);
        rrect(ctx, bx2, y0 + ch - bh, bw, Math.max(2 * u, bh), 10 * u); ctx.fillStyle = k === its.length - 1 ? c.accent : hexA(c.accent, 0.45); ctx.fill();
        ctx.save(); ctx.globalAlpha *= q; font(ctx, 30 * u, 650); ctx.fillStyle = c.fg; ctx.textAlign = "center";
        ctx.fillText(String(it?.text ?? v), bx2 + bw / 2, y0 + ch - bh - 16 * u); font(ctx, 26 * u, 550); ctx.fillStyle = c.dim;
        ctx.fillText(String(it?.label ?? ""), bx2 + bw / 2, y0 + ch + 40 * u); ctx.restore(); ctx.textAlign = "left";
      });
      return top + ch + 56 * u;
    }
    case "timeline": {
      const its: any[] = items.slice(0, 5), n = Math.max(1, its.length), top = title(y), ly = y + top + 60 * u;
      const lq = p(t, t0, 1.2);
      ctx.strokeStyle = c.line; ctx.lineWidth = 4 * u; ctx.beginPath(); ctx.moveTo(x, ly); ctx.lineTo(x + w * lq, ly); ctx.stroke();
      its.forEach((it, k) => {
        const px = x + (n === 1 ? w / 2 : 20 * u + k * (w - 40 * u) / (n - 1)), q = p(t, t0 + 0.2 + k * 0.3, 0.5);
        ctx.save(); ctx.globalAlpha *= q; ctx.fillStyle = k === n - 1 ? c.accent : c.fg; ctx.beginPath(); ctx.arc(px, ly, (10 + 4 * back(q)) * u, 0, 7); ctx.fill();
        font(ctx, 30 * u, 700); ctx.fillStyle = c.accent; ctx.textAlign = "center"; ctx.fillText(String(it?.label ?? ""), px, ly - 30 * u);
        font(ctx, 27 * u, 550); ctx.fillStyle = c.fg; wrap(ctx, String(it?.text ?? ""), Math.min(260 * u, w / n)).forEach((l, li) => ctx.fillText(l.join(" "), px, ly + 56 * u + li * 34 * u));
        ctx.restore(); ctx.textAlign = "left";
      });
      return top + 200 * u;
    }
    case "kinetic": {
      const words: string[] = (Array.isArray(b.words) ? b.words : String(b.text ?? "").split(/\s+/)).map(String).filter(Boolean).slice(0, 8);
      const style = String(b.style ?? "stack"); let yy = y;
      words.forEach((wd, k) => {
        const st = t0 + k * 0.28, q = clamp((t - st) / 0.45);
        if (q <= 0) { yy += 0; return }
        let size = 150 * u; font(ctx, size, 820); spacing(ctx, -0.02 * size);
        while (ctx.measureText(wd.toUpperCase()).width > w && size > 60 * u) { size -= 8 * u; font(ctx, size, 820); spacing(ctx, -0.02 * size) }
        const tx = center ? x + w / 2 : x, ty = yy + size * 0.85;
        ctx.save(); ctx.textAlign = center ? "center" : "left"; ctx.fillStyle = k % 2 ? c.accent : c.fg;
        if (style === "bounce") { ctx.translate(tx, ty); ctx.scale(back(q), back(q)); ctx.translate(-tx, -ty) }
        else if (style === "wave") { ctx.globalAlpha *= q; ctx.translate(0, Math.sin(t * 3 + k) * 10 * u + (1 - q) * 60 * u) }
        else { ctx.globalAlpha *= q; ctx.translate((1 - ease(q)) * (k % 2 ? 120 : -120) * u, 0) }
        ctx.fillText(wd.toUpperCase(), tx, ty); ctx.restore(); spacing(ctx, 0);
        yy += size * 0.98;
      });
      return yy - y + 10 * u;
    }
    case "ring": {
      const r = 150 * u, cx = center ? x + w / 2 : x + r + 10 * u, cy = y + r + 10 * u, q = p(t, t0, 1.4), v = clamp(Number(b.value ?? 0.75));
      ctx.lineWidth = 26 * u; ctx.lineCap = "round"; ctx.strokeStyle = c.line; ctx.beginPath(); ctx.arc(cx, cy, r, 0, 7); ctx.stroke();
      ctx.strokeStyle = c.accent; ctx.beginPath(); ctx.arc(cx, cy, r, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * v * q); ctx.stroke(); ctx.lineCap = "butt";
      font(ctx, 84 * u, 760); ctx.fillStyle = c.fg; ctx.textAlign = "center"; ctx.fillText(String(b.text ?? `${Math.round(v * q * 100)}%`), cx, cy + 28 * u); ctx.textAlign = "left";
      if (b.label) { ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.6, 0.5); paragraph(ctx, String(b.label), center ? x + w / 2 : cx + r + 50 * u, center ? cy + r + 30 * u : cy - 40 * u, center ? w : w - r * 2 - 70 * u, 38 * u, c.dim, center ? "center" : "left"); ctx.restore() }
      return r * 2 + 20 * u + (center && b.label ? 90 * u : 0);
    }
    case "countdown": {
      const from = clamp(Math.round(Number(b.from ?? 3)), 1, 10), step = 0.7, k = Math.floor((t - t0) / step), q = ((t - t0) / step) % 1;
      if (t < t0) return 340 * u;
      const label = k < from ? String(from - k) : String(b.then ?? "GO");
      ctx.save(); const cx = x + w / 2, cy = y + 170 * u, s = k < from ? lerp(1.5, 1, ease(q * 2)) : back(clamp(q * 2));
      ctx.globalAlpha *= k < from ? 1 - clamp((q - 0.75) * 4) : 1; ctx.translate(cx, cy); ctx.scale(s, s);
      font(ctx, 300 * u, 820); ctx.fillStyle = k < from ? c.fg : c.accent; ctx.textAlign = "center"; ctx.fillText(label, 0, 105 * u); ctx.restore(); ctx.textAlign = "left";
      return 340 * u;
    }
    case "split": {
      const L = b.left ?? {}, Rt = b.right ?? {}, gap = 30 * u, cw = (w - gap) / 2, h = 330 * u;
      [[L, 0, c.bad], [Rt, 1, c.good]].forEach(([side, k, col]: any) => {
        const q = p(t, t0 + k * 0.35, 0.6), sx = x + k * (cw + gap) + (1 - q) * (k ? 60 : -60) * u;
        ctx.save(); ctx.globalAlpha *= q; card(ctx, sx, y, cw, h, c, u);
        eyebrow(ctx, String(side.label ?? (k ? "AFTER" : "BEFORE")), sx + 32 * u, y + 30 * u, 21 * u, col, "left");
        font(ctx, 58 * u, 760); ctx.fillStyle = c.fg; wrap(ctx, String(side.title ?? ""), cw - 64 * u).slice(0, 2).forEach((l, li) => ctx.fillText(l.join(" "), sx + 32 * u, y + 140 * u + li * 64 * u));
        if (side.text) paragraph(ctx, String(side.text), sx + 32 * u, y + 220 * u, cw - 64 * u, 28 * u, c.dim, "left");
        ctx.restore();
      });
      ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.7, 0.4); font(ctx, 30 * u, 800); ctx.fillStyle = c.accent; ctx.textAlign = "center";
      ctx.beginPath(); ctx.arc(x + w / 2, y + h / 2, 34 * u, 0, 7); ctx.fillStyle = c.bg2; ctx.fill(); ctx.strokeStyle = c.accent; ctx.lineWidth = 3 * u; ctx.stroke();
      ctx.fillStyle = c.accent; ctx.fillText("VS", x + w / 2, y + h / 2 + 11 * u); ctx.restore(); ctx.textAlign = "left";
      return h;
    }
    case "icons": {
      const its: any[] = items.slice(0, 4), n = Math.max(1, its.length), cw = w / n, r = 44 * u;
      its.forEach((it, k) => {
        const q = clamp((t - t0 - k * 0.2) / 0.5), cx = x + k * cw + cw / 2;
        if (q <= 0) return;
        ctx.save(); ctx.globalAlpha *= clamp(q * 2); ctx.translate(cx, y + 70 * u); ctx.scale(back(q), back(q)); ctx.translate(-cx, -(y + 70 * u));
        ctx.beginPath(); ctx.arc(cx, y + 70 * u, 70 * u, 0, 7); ctx.fillStyle = hexA(c.accent, 0.12); ctx.fill();
        icon(ctx, String(it?.icon ?? ""), cx, y + 70 * u, r, c.accent, u); ctx.restore();
        ctx.save(); ctx.globalAlpha *= q; font(ctx, 30 * u, 600); ctx.fillStyle = c.fg; ctx.textAlign = "center";
        wrap(ctx, String(it?.label ?? ""), cw - 20 * u).slice(0, 2).forEach((l, li) => ctx.fillText(l.join(" "), cx, y + 190 * u + li * 36 * u)); ctx.restore(); ctx.textAlign = "left";
      });
      return 250 * u;
    }
    case "map": {
      const h = 420 * u, q = p(t, t0 + 0.4, 1.6), ax = x + w * 0.18, ay = y + h * 0.72, bx2 = x + w * 0.82, by2 = y + h * 0.28, mx = x + w * 0.45, my = y + h * 0.05;
      ctx.save(); ctx.globalAlpha *= p(t, t0, 0.5); card(ctx, x, y, w, h, c, u);
      ctx.strokeStyle = hexA(c.dim, 0.18); ctx.lineWidth = 2 * u;
      for (let k = 1; k < 6; k++) { ctx.beginPath(); ctx.moveTo(x, y + k * h / 6 + Math.sin(k) * 20 * u); ctx.bezierCurveTo(x + w * 0.3, y + k * h / 6 - 30 * u, x + w * 0.6, y + k * h / 6 + 30 * u, x + w, y + k * h / 6); ctx.stroke() }
      ctx.restore();
      ctx.save(); ctx.setLineDash([14 * u, 12 * u]); ctx.strokeStyle = c.accent; ctx.lineWidth = 5 * u; ctx.beginPath(); ctx.moveTo(ax, ay);
      const N = 40; for (let k = 1; k <= N * q; k++) { const f = k / N, ix = (1 - f) * (1 - f) * ax + 2 * (1 - f) * f * mx + f * f * bx2, iy = (1 - f) * (1 - f) * ay + 2 * (1 - f) * f * my + f * f * by2; ctx.lineTo(ix, iy) }
      ctx.stroke(); ctx.restore();
      const pin = (px: number, py: number, label: string, a: number, col: string) => { if (a <= 0) return; ctx.save(); ctx.globalAlpha *= a; ctx.fillStyle = col; ctx.beginPath(); ctx.arc(px, py - 26 * u, 18 * u, Math.PI, 0); ctx.lineTo(px, py); ctx.closePath(); ctx.fill(); ctx.beginPath(); ctx.arc(px, py - 26 * u, 7 * u, 0, 7); ctx.fillStyle = c.bg2; ctx.fill();
        font(ctx, 30 * u, 650); ctx.fillStyle = c.fg; ctx.textAlign = "center"; ctx.fillText(label, px, py + 44 * u); ctx.restore(); ctx.textAlign = "left" };
      pin(ax, ay, String(b.from ?? ""), p(t, t0 + 0.2, 0.4), c.fg); pin(bx2, by2, String(b.to ?? ""), p(t, t0 + 2, 0.4), c.accent);
      return h;
    }
    case "flip": {
      const h = 300 * u, q = clamp((t - t0 - 0.8) / 0.7), ang = ease(q) * Math.PI, sx = Math.abs(Math.cos(ang)) || 0.001, back2 = ang > Math.PI / 2;
      const side = back2 ? b.back : b.front, cx = x + w / 2;
      ctx.save(); ctx.globalAlpha *= p(t, t0, 0.5); ctx.translate(cx, y + h / 2); ctx.scale(sx, 1); ctx.translate(-cx, -(y + h / 2));
      card(ctx, x, y, w, h, c, u); if (back2) { rrect(ctx, x, y, w, h, 26 * u); ctx.strokeStyle = c.accent; ctx.lineWidth = 3 * u; ctx.stroke() }
      eyebrow(ctx, String(side?.label ?? (back2 ? "THE TRUTH" : "THE MYTH")), cx, y + 40 * u, 22 * u, back2 ? c.accent : c.dim, "center");
      paragraph(ctx, String(side?.text ?? ""), cx, y + 100 * u, w - 80 * u, 46 * u, c.fg, "center", 1.25, 650);
      ctx.restore();
      return h;
    }
    case "endcard": {
      const cx = x + w / 2, r = 90 * u;
      orb(ctx, cx, y + r * 1.4, r, t, c, p(t, t0, 0.8));
      let yy = y + r * 3.2;
      ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.3, 0.6); font(ctx, 110 * u, 780); spacing(ctx, 4 * u); ctx.fillStyle = c.fg; ctx.textAlign = "center";
      ctx.fillText(String(b.title ?? "ATLAS"), cx, yy + 90 * u); spacing(ctx, 0); ctx.restore(); ctx.textAlign = "left"; yy += 130 * u;
      if (b.sub) { ctx.save(); ctx.globalAlpha *= p(t, t0 + 0.6, 0.6); yy += paragraph(ctx, String(b.sub), cx, yy, w, 40 * u, c.dim, "center"); ctx.restore() }
      if (b.cta) {
        const q = clamp((t - t0 - 1) / 0.5); if (q > 0) {
          font(ctx, 34 * u, 700); const bw = ctx.measureText(String(b.cta)).width + 90 * u, by3 = yy + 40 * u;
          ctx.save(); ctx.translate(cx, by3 + 40 * u); ctx.scale(back(q), back(q)); ctx.translate(-cx, -(by3 + 40 * u));
          rrect(ctx, cx - bw / 2, by3, bw, 80 * u, 40 * u); ctx.fillStyle = c.accent; ctx.fill(); ctx.fillStyle = c.bg2; ctx.textAlign = "center"; ctx.fillText(String(b.cta), cx, by3 + 52 * u); ctx.restore(); ctx.textAlign = "left";
        }
        yy += 140 * u;
      }
      return yy - y;
    }
    case "custom": {
      const h = w * clamp(Number(b.height ?? 0.6), 0.2, 1.2);
      if (img) ctx.drawImage(img, x, y, w, h);
      return h;
    }
  }
  return 0;
}

import { useEffect, useRef, useState } from "react";
import type { OfficeInfo } from "../api";

/** The Orbital globe. Office nodes show real state only: wired offices are
 *  bright, offices not yet connected are dimmed, unassigned positions dashed. */
export function Globe({ offices, busy, onPick }: {
  offices: OfficeInfo[]; busy: Set<string>; onPick: (id: string) => void;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [tip, setTip] = useState<{ x: number; y: number; text: string; sub: string } | null>(null);
  const live = useRef({ offices, busy, onPick });
  live.current = { offices, busy, onPick };

  useEffect(() => {
    const cv = ref.current!; const ctx = cv.getContext("2d")!;
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    let W = 0, H = 0, R = 100, cx = 0, cy = 0;
    const size = () => {
      const dpr = Math.min(2, devicePixelRatio || 1); W = cv.clientWidth; H = cv.clientHeight;
      cv.width = W * dpr; cv.height = H * dpr; ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const top = 120, bottom = 190, avail = Math.max(200, H - top - bottom);
      R = Math.max(64, Math.min(W / 6.2, avail / 2.5)); cx = W / 2; cy = top + avail / 2 + R * 0.1;
    };
    const ro = new ResizeObserver(size); ro.observe(cv); size();
    let a = 0.6; const tilt = -0.3, F = 14; let drag: { x: number; a: number } | null = null, moved = 0, hover: string | null = null;
    let hits: { id: string; x: number; y: number; r: number; z: number }[] = [];
    const proj = (x: number, y: number, z: number) => {
      const ca = Math.cos(a), sa = Math.sin(a), x1 = x * ca + z * sa, z1 = -x * sa + z * ca;
      const ct = Math.cos(tilt), st = Math.sin(tilt), y2 = y * ct - z1 * st, z2 = y * st + z1 * ct, s = F / (F - z2);
      return [cx + x1 * s * R, cy + y2 * s * R, z2, s] as const;
    };
    const ring = (r: number, inc: number, th: number) => [r * Math.cos(th), -r * Math.sin(th) * Math.sin(inc), r * Math.sin(th) * Math.cos(inc)] as const;
    const pos = (o: OfficeInfo) => o.position <= 9 ? ring(1.85, 0.12, (o.position - 1) * 2 * Math.PI / 9) : ring(2.45, -0.22, (o.position - 10) * 2 * Math.PI / 9 + Math.PI / 9);
    const path = (r: number, inc: number, front: boolean) => {
      ctx.beginPath(); let pen = false;
      for (let i = 0; i <= 160; i++) { const p = proj(...ring(r, inc, i / 160 * Math.PI * 2)); if ((p[2] >= 0) === front) { pen ? ctx.lineTo(p[0], p[1]) : ctx.moveTo(p[0], p[1]); pen = true } else pen = false }
      ctx.stroke();
    };
    let INK = "235,242,250"; // lines and labels drawn on the background: dark ink in the light theme
    const sphere = () => {
      const g = ctx.createRadialGradient(cx - R * .35, cy - R * .45, R * .1, cx, cy, R * 1.05);
      g.addColorStop(0, "rgba(120,200,240,.16)"); g.addColorStop(.55, "rgba(40,80,120,.16)"); g.addColorStop(1, "rgba(10,25,40,.35)");
      ctx.fillStyle = g; ctx.beginPath(); ctx.arc(cx, cy, R, 0, 7); ctx.fill();
      ctx.lineWidth = 1;
      for (let lat = -60; lat <= 60; lat += 30) { const phi = lat * Math.PI / 180; ctx.beginPath(); let pen = false;
        for (let i = 0; i <= 96; i++) { const th = i / 96 * Math.PI * 2; const p = proj(Math.cos(phi) * Math.cos(th), Math.sin(phi), Math.cos(phi) * Math.sin(th)); if (p[2] > 0) { pen ? ctx.lineTo(p[0], p[1]) : ctx.moveTo(p[0], p[1]); pen = true } else pen = false }
        ctx.strokeStyle = `rgba(${INK},.11)`; ctx.stroke() }
      for (let lo = 0; lo < 180; lo += 30) { const th = lo * Math.PI / 180; ctx.beginPath(); let pen = false;
        for (let i = 0; i <= 96; i++) { const ph = i / 96 * Math.PI * 2; const p = proj(Math.cos(ph) * Math.cos(th), Math.sin(ph), Math.cos(ph) * Math.sin(th)); if (p[2] > 0) { pen ? ctx.lineTo(p[0], p[1]) : ctx.moveTo(p[0], p[1]); pen = true } else pen = false }
        ctx.strokeStyle = `rgba(${INK},.07)`; ctx.stroke() }
      const rim = ctx.createLinearGradient(cx - R, cy - R, cx + R, cy + R); rim.addColorStop(0, "rgba(255,255,255,.7)"); rim.addColorStop(.45, "rgba(255,255,255,.04)"); rim.addColorStop(1, "rgba(255,255,255,.3)");
      ctx.strokeStyle = rim; ctx.lineWidth = 1.4; ctx.beginPath(); ctx.arc(cx, cy, R, 0, 7); ctx.stroke();
      const sp = ctx.createLinearGradient(0, cy - R, 0, cy - R * .35); sp.addColorStop(0, "rgba(255,255,255,.13)"); sp.addColorStop(1, "rgba(255,255,255,0)");
      ctx.fillStyle = sp; ctx.beginPath(); ctx.ellipse(cx - R * .18, cy - R * .66, R * .46, R * .2, -.25, 0, 7); ctx.fill();
    };
    const council = (t: number) => {
      const pul = 1 + Math.sin(t / 900) * .06, g = ctx.createRadialGradient(cx, cy, 0, cx, cy, R * .42 * pul);
      g.addColorStop(0, "rgba(82,201,245,.5)"); g.addColorStop(.5, "rgba(82,201,245,.12)"); g.addColorStop(1, "rgba(82,201,245,0)");
      ctx.fillStyle = g; ctx.beginPath(); ctx.arc(cx, cy, R * .42 * pul, 0, 7); ctx.fill();
      ["CC", "CS", "CT"].forEach((ab, i) => { const th = i * 2 * Math.PI / 3 + t / 6000; const p = proj(.42 * Math.cos(th), .1 * Math.sin(th * 1.3), .42 * Math.sin(th)); const r = Math.max(9, R * .085) * p[3];
        ctx.beginPath(); ctx.arc(p[0], p[1], r, 0, 7); ctx.fillStyle = "rgba(16,34,52,.9)"; ctx.fill(); ctx.strokeStyle = "rgba(82,201,245,.8)"; ctx.lineWidth = 1.2; ctx.stroke();
        ctx.fillStyle = "rgba(235,242,250,.95)"; ctx.font = `650 ${Math.round(r * .78)}px Inter,-apple-system,sans-serif`; ctx.textAlign = "center"; ctx.textBaseline = "middle"; ctx.fillText(ab, p[0], p[1] + .5) });
    };
    const node = (o: OfficeInfo, p: readonly [number, number, number, number], t: number) => {
      const front = p[2] > -0.05, kk = Math.min(1.08, p[3]); ctx.globalAlpha = Math.max(.28, Math.min(1, .62 + p[2] * .32));
      if (!o.assigned) { const r = Math.max(7, R * .065) * kk; ctx.setLineDash([3, 4]); ctx.strokeStyle = `rgba(${INK},.45)`; ctx.lineWidth = 1; ctx.beginPath(); ctx.arc(p[0], p[1], r, 0, 7); ctx.stroke(); ctx.setLineDash([]);
        if (front) { ctx.fillStyle = `rgba(${INK},.55)`; ctx.font = `600 ${Math.round(r * .8)}px Inter,sans-serif`; ctx.textAlign = "center"; ctx.textBaseline = "middle"; ctx.fillText(String(o.position), p[0], p[1]) }
        hits.push({ id: o.id, x: p[0], y: p[1], r: r + 6, z: p[2] }); ctx.globalAlpha = 1; return }
      const isBusy = live.current.busy.has(o.id), r = Math.max(13, R * .12) * kk * (hover === o.id ? 1.12 : 1);
      if (isBusy && !reduced) { ctx.fillStyle = "rgba(82,201,245,.12)"; ctx.beginPath(); ctx.arc(p[0], p[1], r * (1.35 + .12 * Math.sin(t / 600)), 0, 7); ctx.fill() }
      const g = ctx.createRadialGradient(p[0] - r * .35, p[1] - r * .45, r * .1, p[0], p[1], r);
      g.addColorStop(0, o.wired ? "rgba(110,150,185,.95)" : "rgba(70,90,110,.7)"); g.addColorStop(1, "rgba(14,28,44,.95)");
      ctx.fillStyle = g; ctx.beginPath(); ctx.arc(p[0], p[1], r, 0, 7); ctx.fill(); ctx.strokeStyle = o.wired ? "rgba(82,201,245,.8)" : "rgba(255,255,255,.3)"; ctx.lineWidth = o.wired ? 1.6 : 1; ctx.stroke();
      ctx.fillStyle = "rgba(235,242,250,.9)"; ctx.font = `600 ${Math.round(r * .62)}px Inter,sans-serif`; ctx.textAlign = "center"; ctx.textBaseline = "middle"; ctx.fillText(o.name.replace(" Office", "").slice(0, 2).toUpperCase(), p[0], p[1] + .5);
      if (front || hover === o.id) { ctx.font = `600 ${Math.round(12 * kk)}px Inter,-apple-system,sans-serif`; ctx.textBaseline = "top"; ctx.fillStyle = `rgba(${INK},${o.wired ? .92 : .6})`; ctx.fillText(o.name.replace(" Office", "").replace("Research & Intelligence", "Research"), p[0], p[1] + r + 8) }
      hits.push({ id: o.id, x: p[0], y: p[1], r: r + 4, z: p[2] }); ctx.globalAlpha = 1;
    };
    const t0 = performance.now(); let raf = 0;
    // Don't draw while the window is hidden; resume cleanly when it's back.
    const onVis = () => { cancelAnimationFrame(raf); if (!document.hidden) { size(); raf = requestAnimationFrame(frame) } };
    document.addEventListener("visibilitychange", onVis);
    const frame = (now: number) => {
      if (document.hidden) return;
      const t = now - t0; if (!drag && !reduced) a += 0.0016 * (hover ? .25 : 1);
      ctx.clearRect(0, 0, W, H); hits = [];
      INK = document.documentElement.dataset.theme === "light" ? "10,22,34" : "235,242,250";
      const offs = live.current.offices; const P = new Map(offs.map((o) => [o.id, proj(...pos(o))]));
      ctx.lineWidth = 1; ctx.strokeStyle = `rgba(${INK},.10)`; path(1.85, .12, false); ctx.setLineDash([2, 6]); path(2.45, -.22, false); ctx.setLineDash([]);
      offs.filter((o) => P.get(o.id)![2] < 0).sort((x, y) => P.get(x.id)![2] - P.get(y.id)![2]).forEach((o) => node(o, P.get(o.id)!, t));
      sphere(); council(t);
      ctx.strokeStyle = `rgba(${INK},.22)`; path(1.85, .12, true); ctx.setLineDash([2, 6]); ctx.strokeStyle = `rgba(${INK},.16)`; path(2.45, -.22, true); ctx.setLineDash([]);
      const pl = P.get("planning"), qa = P.get("qa");
      if (pl && qa) { ctx.strokeStyle = "rgba(82,201,245,.4)"; ctx.beginPath(); ctx.moveTo(pl[0], pl[1]); ctx.lineTo(qa[0], qa[1]); ctx.stroke() }
      offs.filter((o) => P.get(o.id)![2] >= 0).sort((x, y) => P.get(x.id)![2] - P.get(y.id)![2]).forEach((o) => node(o, P.get(o.id)!, t));
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    const pick = (e: PointerEvent) => { const b = cv.getBoundingClientRect(), x = e.clientX - b.left, y = e.clientY - b.top; let best: typeof hits[0] | null = null;
      for (const h of hits) if (Math.hypot(h.x - x, h.y - y) < h.r && (!best || h.z > best.z)) best = h;
      return best ? best.id : Math.hypot(x - cx, y - cy) < R ? "council" : null };
    const down = (e: PointerEvent) => { drag = { x: e.clientX, a }; moved = 0; cv.setPointerCapture(e.pointerId) };
    const move = (e: PointerEvent) => { if (drag) { moved = Math.max(moved, Math.abs(e.clientX - drag.x)); a = drag.a + (e.clientX - drag.x) * .006; return }
      hover = pick(e); cv.style.cursor = hover ? "pointer" : "grab";
      if (hover) { const o = live.current.offices.find((x) => x.id === hover); const b = cv.getBoundingClientRect();
        setTip({ x: e.clientX - b.left + 16, y: e.clientY - b.top + 16, text: hover === "council" ? "Executive Council" : o!.name,
          sub: hover === "council" ? "Not wired yet — decisions go to you" : !o!.assigned ? "Reserved position" : o!.wired ? "Connected" : "Not wired yet" }) } else setTip(null) };
    const up = (e: PointerEvent) => { const d = moved > 4; drag = null; setTip(null); if (!d) { const id = pick(e); if (id) live.current.onPick(id) } };
    const leave = () => { hover = null; setTip(null) };
    cv.addEventListener("pointerdown", down); cv.addEventListener("pointermove", move); cv.addEventListener("pointerup", up); cv.addEventListener("pointerleave", leave);
    return () => { cancelAnimationFrame(raf); ro.disconnect(); document.removeEventListener("visibilitychange", onVis); cv.removeEventListener("pointerdown", down); cv.removeEventListener("pointermove", move); cv.removeEventListener("pointerup", up); cv.removeEventListener("pointerleave", leave) };
  }, []);

  return <>
    <canvas ref={ref} className="globe" aria-label="Orbital globe of the ATLAS organisation" />
    {tip && <div className="gtip" style={{ left: tip.x, top: tip.y }}><b>{tip.text}</b>{tip.sub}</div>}
  </>;
}

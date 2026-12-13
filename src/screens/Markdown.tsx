// Chat formatting (optimisation day, 13 Dec): the models answer in Markdown with bits of LaTeX maths. This shows
// headings, bold/italic, lists, tables, code blocks, quotes and simple maths properly. It builds React elements only
// (never raw HTML), so a reply can't inject anything into the app.
import React from "react";
import { openUrl } from "@tauri-apps/plugin-opener";

const SUP: Record<string, string> = { "0": "⁰", "1": "¹", "2": "²", "3": "³", "4": "⁴", "5": "⁵", "6": "⁶", "7": "⁷", "8": "⁸", "9": "⁹", "-": "⁻", "+": "⁺", n: "ⁿ" };
const SUB: Record<string, string> = { "0": "₀", "1": "₁", "2": "₂", "3": "₃", "4": "₄", "5": "₅", "6": "₆", "7": "₇", "8": "₈", "9": "₉" };

/** LaTeX that models use in school answers, as plain readable text. */
export function plainMaths(t: string): string {
  let s = t;
  for (let i = 0; i < 3; i++) s = s.replace(/\\[td]?frac\{([^{}]*)\}\{([^{}]*)\}/g, "($1)/($2)").replace(/\\sqrt\{([^{}]*)\}/g, "√($1)");
  s = s.replace(/\\(?:text|mathrm|mathbf|boxed|operatorname)\{([^{}]*)\}/g, "$1")
    .replace(/\^\{([^{}]*)\}/g, (_, x: string) => [...x].every((c) => SUP[c]) ? [...x].map((c) => SUP[c]).join("") : `^(${x})`)
    .replace(/\^([0-9n])/g, (_, c: string) => SUP[c] ?? c)
    .replace(/_\{([0-9]+)\}/g, (_, x: string) => [...x].map((c) => SUB[c]).join(""))
    .replace(/\\(?:times)/g, "×").replace(/\\cdot/g, "·").replace(/\\div/g, "÷").replace(/\\pm/g, "±").replace(/\\approx/g, "≈")
    .replace(/\\(?:Longrightarrow|Rightarrow|implies)/g, "⇒").replace(/\\(?:rightarrow|to)/g, "→").replace(/\\leq?/g, "≤").replace(/\\geq?/g, "≥")
    .replace(/\\neq/g, "≠").replace(/\\pi/g, "π").replace(/\\theta/g, "θ").replace(/\\Delta/g, "Δ").replace(/\\degree|\^\\circ/g, "°")
    .replace(/\\\\/g, " ").replace(/\\[;,!: ]|\\quad|\\qquad/g, " ").replace(/\\left|\\right|\\begin\{[a-z*]+\}|\\end\{[a-z*]+\}|&/g, "").replace(/\\\\/g, " ").replace(/[{}]/g, "");
  return s.replace(/ {2,}/g, " ").replace(/\(([A-Za-z0-9.]+)\)\/\(([A-Za-z0-9.]+)\)/g, "$1/$2");
}

/** Bold, italic, inline code and maths inside one line. */
function inline(text: string, key: string): React.ReactNode[] {
  const out: React.ReactNode[] = [];
  const re = /(\*\*[^*]+\*\*|__[^_]+__|`[^`]+`|\\\((.+?)\\\)|\$([^$\n]+)\$|\*[^*\s][^*]*\*|\[([^\]]+)\]\((https?:[^)]+)\))/g;
  let at = 0, i = 0;
  for (const m of text.matchAll(re)) {
    if ((m.index ?? 0) > at) out.push(text.slice(at, m.index));
    const t = m[0], k = `${key}-${i++}`;
    if (t.startsWith("**") || t.startsWith("__")) out.push(<b key={k}>{inline(t.slice(2, -2), k)}</b>);
    else if (t.startsWith("`")) out.push(<code key={k}>{t.slice(1, -1)}</code>);
    else if (m[2] !== undefined || m[3] !== undefined) out.push(<span key={k} className="mmath">{plainMaths(m[2] ?? m[3])}</span>);
    else if (m[4] !== undefined) { const url = m[5]; out.push(<button key={k} className="mlink" title={url} onClick={() => openUrl(url).catch(() => { })}>{m[4]}</button>) }
    else out.push(<i key={k}>{t.slice(1, -1)}</i>);
    at = (m.index ?? 0) + t.length;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}

const cells = (row: string) => row.trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim());

export function Markdown({ text }: { text: string }) {
  const lines = text.replace(/\r/g, "").split("\n");
  const out: React.ReactNode[] = [];
  let i = 0, n = 0;
  const k = () => `md${n++}`;
  while (i < lines.length) {
    const l = lines[i];
    if (/^\s*```/.test(l)) {
      const lang = l.trim().slice(3); const body: string[] = []; i++;
      while (i < lines.length && !/^\s*```/.test(lines[i])) body.push(lines[i++]);
      i++;
      out.push(<pre key={k()} className="mcode" data-lang={lang || undefined}><code>{body.join("\n")}</code></pre>);
      continue;
    }
    if (/^\s*\\\[\s*$/.test(l) || /^\s*\$\$\s*$/.test(l)) {
      const body: string[] = []; i++;
      while (i < lines.length && !/^\s*(\\\]|\$\$)\s*$/.test(lines[i])) body.push(lines[i++]);
      i++;
      out.push(<div key={k()} className="mblock">{plainMaths(body.join(" "))}</div>);
      continue;
    }
    if (/^\s*\|.*\|\s*$/.test(l) && i + 1 < lines.length && /^\s*\|?\s*:?-{2,}/.test(lines[i + 1])) {
      const head = cells(l); i += 2; const rows: string[][] = [];
      while (i < lines.length && /^\s*\|.*\|\s*$/.test(lines[i])) rows.push(cells(lines[i++]));
      out.push(<div key={k()} className="mtable"><table><thead><tr>{head.map((h, j) => <th key={j}>{inline(h.replace(/<br\s*\/?>/g, " "), `h${n}${j}`)}</th>)}</tr></thead>
        <tbody>{rows.map((r, ri) => <tr key={ri}>{r.map((c, j) => <td key={j}>{inline(c.replace(/<br\s*\/?>/g, " "), `c${n}${ri}${j}`)}</td>)}</tr>)}</tbody></table></div>);
      continue;
    }
    const h = l.match(/^(#{1,4})\s+(.*)$/);
    if (h) { const T = (["h3", "h3", "h4", "h5"] as const)[h[1].length - 1]; out.push(<T key={k()} className="mh">{inline(h[2], k())}</T>); i++; continue }
    if (/^\s*(---+|\*\*\*+)\s*$/.test(l)) { out.push(<hr key={k()} />); i++; continue }
    if (/^\s*>/.test(l)) {
      const body: string[] = [];
      while (i < lines.length && /^\s*>/.test(lines[i])) body.push(lines[i++].replace(/^\s*>\s?/, ""));
      out.push(<blockquote key={k()}>{inline(body.join(" "), k())}</blockquote>);
      continue;
    }
    const li = l.match(/^(\s*)([-*•]|\d+[.)])\s+(.*)$/);
    if (li) {
      const ordered = /\d/.test(li[2]); const items: string[] = [];
      while (i < lines.length) {
        const m = lines[i].match(/^(\s*)([-*•]|\d+[.)])\s+(.*)$/);
        if (m) { items.push(m[3]); i++; continue }
        if (/^\s{2,}\S/.test(lines[i]) && items.length) { items[items.length - 1] += " " + lines[i].trim(); i++; continue }
        break;
      }
      const L = ordered ? "ol" : "ul";
      out.push(<L key={k()} className="mlist">{items.map((it, j) => <li key={j}>{inline(it, `l${n}${j}`)}</li>)}</L>);
      continue;
    }
    if (!l.trim()) { i++; continue }
    const para: string[] = [];
    while (i < lines.length && lines[i].trim() && !/^(\s*```|#{1,4}\s|\s*\||\s*>|\s*([-*•]|\d+[.)])\s|\s*\\\[\s*$|\s*\$\$)/.test(lines[i])) para.push(lines[i++]);
    if (!para.length) { para.push(lines[i++]) }
    out.push(<p key={k()}>{inline(para.join(" "), k())}</p>);
  }
  return <div className="md">{out}</div>;
}

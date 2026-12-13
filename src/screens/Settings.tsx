import type { Ctx } from "../App";
import type { Motion, Theme } from "../theme";

export interface Appearance { theme: Theme; motion: Motion; setTheme: (t: Theme) => void; setMotion: (m: Motion) => void }

/** Settings: appearance now; more as sections get built. */
export function Settings(c: Ctx & { look: Appearance }) {
  const { look } = c;
  return <>
    <div className="head"><h1>Settings</h1><p>How ATLAS looks on this PC.</p></div>
    <section className="group">
      <h2>Appearance</h2>
      <div className="set-row"><div><b>Theme</b><small>Dark is the original Liquid Glass look. Light uses the palette from your mockup.</small></div>
        <div className="seg" role="radiogroup" aria-label="Theme">
          {(["dark", "light"] as Theme[]).map((t) => <button key={t} role="radio" aria-checked={look.theme === t} className={look.theme === t ? "on" : ""} onClick={() => look.setTheme(t)}>{t === "dark" ? "Dark" : "Light"}</button>)}
        </div></div>
      <div className="set-row"><div><b>Motion</b><small>Reduced turns off animations. Windows' own "reduce animations" setting is also respected.</small></div>
        <div className="seg" role="radiogroup" aria-label="Motion">
          {(["full", "reduced"] as Motion[]).map((m) => <button key={m} role="radio" aria-checked={look.motion === m} className={look.motion === m ? "on" : ""} onClick={() => look.setMotion(m)}>{m === "full" ? "Full" : "Reduced"}</button>)}
        </div></div>
      <div className="set-row"><div><b>Text size</b><small>Ctrl + and Ctrl − make everything bigger or smaller. Ctrl 0 resets it.</small></div></div>
    </section>
    <section className="group">
      <h2>About</h2>
      <dl className="kv"><dt>Build</dt><dd>Owner Edition · development build</dd>
        <dt>Data</dt><dd className="mono">{c.overview?.data_root ?? "…"}</dd>
        <dt>Models</dt><dd className="mono">{c.overview?.fast_root ?? "…"}</dd>
        <dt>Search</dt><dd>Ctrl K jumps to any section</dd></dl>
    </section>
  </>;
}

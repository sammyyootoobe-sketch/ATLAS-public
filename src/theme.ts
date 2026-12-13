// Appearance settings, kept in this window's storage (it can be unavailable: always fall back to defaults).
export type Theme = "dark" | "light";
export type Motion = "full" | "reduced";

const get = <T extends string>(k: string, d: T, ok: readonly T[]): T => {
  try { const v = localStorage.getItem("atlas." + k) as T | null; return v && ok.includes(v) ? v : d } catch { return d }
};
const set = (k: string, v: string) => { try { localStorage.setItem("atlas." + k, v) } catch { /* not saved: fine */ } };

export const loadTheme = () => get<Theme>("theme", "dark", ["dark", "light"]);
export const loadMotion = () => get<Motion>("motion", "full", ["full", "reduced"]);

export function applyAppearance(theme: Theme, motion: Motion) {
  document.documentElement.dataset.theme = theme;
  document.documentElement.dataset.motion = motion;
  set("theme", theme); set("motion", motion);
}

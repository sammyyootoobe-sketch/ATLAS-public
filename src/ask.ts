// The one box's settings (Owner, 8 Dec): Thinking, Quality and Security. Remembered on this PC.
export type Thinking = "quick" | "normal" | "deep";
export type Quality = "fast" | "best";
export type Security = "strict" | "standard";
export interface AskOpts { thinking: Thinking; quality: Quality; security: Security; office?: string | null }

const KEY = "atlas.ask";
export const DEFAULT_ASK: AskOpts = { thinking: "normal", quality: "fast", security: "standard" };

export function loadAsk(): AskOpts {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      thinking: ["quick", "normal", "deep"].includes(v.thinking) ? v.thinking : DEFAULT_ASK.thinking,
      quality: ["fast", "best"].includes(v.quality) ? v.quality : DEFAULT_ASK.quality,
      security: ["strict", "standard"].includes(v.security) ? v.security : DEFAULT_ASK.security,
    };
  } catch { return { ...DEFAULT_ASK } }
}

export function saveAsk(o: AskOpts) {
  try { localStorage.setItem(KEY, JSON.stringify({ thinking: o.thinking, quality: o.quality, security: o.security })) } catch { /* not kept */ }
}

export const ASK_CHOICES = {
  thinking: [["quick", "Quick"], ["normal", "Normal"], ["deep", "Deep"]],
  quality: [["fast", "Fast"], ["best", "Best"]],
  security: [["strict", "Strict"], ["standard", "Standard"]],
} as const;

export const ASK_HELP = {
  thinking: "How long ATLAS thinks before answering. Deep is slower but better for maths and logic.",
  quality: "Best: bigger pictures with full-size weights, HD clips and longer answers. Slower.",
  security: "Standard is your rules. Strict asks before every action, even saving a new file.",
} as const;

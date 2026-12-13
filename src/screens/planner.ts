// Revision planner (13 Dec): a day-by-day plan to the mocks, built from every topic in the specs (topics.ts) and
// the weakest topics (Revise next). One session a day. Science counts twice (it's a double GCSE).
import { TOPICS } from "./topics";

export type Weak = { subject: string; topic: string; percent: number };
export type Session = { date: string; subject: string; topic: string; kind: string; minutes: number; why: string };
export type PlanSettings = { mocks: string; minutes: number; start: string };

const CYCLE = ["maths", "science", "computing", "english-lang", "science", "electronics", "english-lit"];
const KINDS = ["lesson", "practice", "flashcards"];
const day = (d: Date) => d.toISOString().slice(0, 10);
const addDays = (s: string, n: number) => { const d = new Date(s + "T12:00:00Z"); d.setUTCDate(d.getUTCDate() + n); return day(d); };

/** Every topic of a subject, taking one from each group in turn so the plan covers the whole spec early. */
function spread(subject: string): { topic: string; practical: boolean }[] {
  const groups = TOPICS[subject] ?? [];
  const out: { topic: string; practical: boolean }[] = [];
  for (let i = 0; groups.some((g) => i < g.topics.length); i++)
    for (const g of groups) if (i < g.topics.length) out.push({ topic: g.topics[i], practical: !!g.practicals });
  return out;
}

export function buildPlan(s: PlanSettings, weak: Weak[]): Session[] {
  const out: Session[] = [];
  const queues: Record<string, { topic: string; practical: boolean; weak?: number }[]> = {};
  const visits: Record<string, number> = {};
  for (const subj of new Set(CYCLE)) {
    const w = weak.filter((x) => x.subject === subj).sort((a, b) => a.percent - b.percent).map((x) => ({ topic: x.topic, practical: false, weak: x.percent }));
    queues[subj] = [...w, ...spread(subj).filter((t) => !w.some((x) => x.topic.toLowerCase() === t.topic.toLowerCase()))];
  }
  const total = Math.max(0, Math.round((Date.parse(s.mocks) - Date.parse(s.start)) / 86400000));
  for (let i = 0; i < total; i++) {
    const date = addDays(s.start, i);
    const daysLeft = total - i;
    // Every 7th day: the weakest topic of all comes back, so it sticks.
    if (i % 7 === 6 && weak.length) {
      const w = [...weak].sort((a, b) => a.percent - b.percent)[Math.floor(i / 7) % weak.length];
      out.push({ date, subject: w.subject, topic: w.topic, kind: daysLeft <= 21 ? "exam" : "practice", minutes: s.minutes, why: `Weak spot (${w.percent}%): coming back so it sticks` });
      continue;
    }
    const subj = CYCLE[i % CYCLE.length];
    const q = queues[subj];
    const n = visits[subj] = (visits[subj] ?? 0) + 1;
    const t = q.length ? q[(n - 1) % q.length] : { topic: "Mixed revision", practical: false };
    const kind = daysLeft <= 21 ? "exam" : t.practical ? "practical" : t.weak !== undefined ? "practice" : KINDS[(n - 1) % KINDS.length];
    const why = daysLeft <= 21 ? "Last 3 weeks: exam practice with real past-paper style questions"
      : t.weak !== undefined ? `You scored ${t.weak}% last time` : t.practical ? "Required practical" : "Next topic in your spec";
    out.push({ date, subject: subj, topic: t.topic, kind, minutes: s.minutes, why });
  }
  return out;
}

export const today = () => day(new Date(Date.now() - new Date().getTimezoneOffset() * 60000));

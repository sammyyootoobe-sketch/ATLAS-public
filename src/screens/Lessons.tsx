// Lessons (Owner, 9 Dec): interactive lessons, flashcards and exam practice for GCSE subjects, matched to the
// exam boards. Scores are kept so "Revise next" can suggest the weakest topics.
import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Ctx } from "../App";
import { TOPICS, isPractical } from "./topics";
import { MotionPlayer } from "./MotionPlayer";
import { openUrl } from "@tauri-apps/plugin-opener";
import { buildPlan, today, type PlanSettings, type Session } from "./planner";

/* eslint-disable @typescript-eslint/no-explicit-any */
type Subj = { id: string; name: string; board: string };
type Info = { id: string; title: string; subject: string; topic: string; kind: string; minutes: number; created: number };
type Revise = { subject: string; topic: string; percent: number; attempts: number; days_ago: number; why: string };
type Form = { subject: string; topic: string; kind: string; minutes: number };
const KINDS: [string, string][] = [["lesson", "Lesson"], ["video", "Video"], ["flashcards", "Flashcards"], ["exam", "Exam practice"], ["practical", "Practical"], ["practice", "Practice"]];
type Stats = { streak: number; points: number; today: boolean };
const LENGTHS = [10, 20, 40];
const DAY = 86400;
const now = () => Math.floor(Date.now() / 1000);
const kindName = (k: string) => KINDS.find((x) => x[0] === k)?.[1] ?? k;

export function Lessons(c: Ctx) {
  const [subjects, setSubjects] = useState<Subj[]>([]);
  const [list, setList] = useState<Info[]>([]);
  const [revise, setRevise] = useState<Revise[]>([]);
  const [form, setForm] = useState<Form>({ subject: "science", topic: "", kind: "lesson", minutes: 20 });
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState<any | null>(null);
  const [del, setDel] = useState<string | null>(null);
  const [stats, setStats] = useState<Stats | null>(null);
  const [online, setOnline] = useState<boolean | null>(null);
  const [stage, setStage] = useState("");
  const load = () => {
    invoke<Stats>("lesson_stats").then(setStats).catch(() => { });
    invoke<Info[]>("lesson_list").then(setList).catch(() => { });
    invoke<Revise[]>("lesson_revise").then(setRevise).catch(() => { });
  };
  // Lessons are written by Qwen3.8: start reading it into spare RAM now so it loads fast (optimisation day).
  // Opening Lessons starts the search server in the background, so the first lesson doesn't wait for it (16:00).
  useEffect(() => { invoke<boolean>("web_online").then((on) => { setOnline(on); if (on) invoke("search_warm").catch(() => { }) }).catch(() => { }) }, []);
  useEffect(() => { invoke<Subj[]>("lesson_subjects").then(setSubjects); load(); invoke("prefetch_model", { which: "qwen" }).catch(() => { }) }, []);
  const subj = (id: string) => subjects.find((s) => s.id === id);

  const create = async (f: Form) => {
    if (!f.topic.trim() || busy) return;
    setBusy(true);
    // The lesson streams in: each finished section shows straight away (optimisation day).
    const stop = await listen<any>("lesson-progress", (ev) => setOpen({ ...ev.payload, writing: true }));
    const stop2 = await listen<string>("lesson-stage", (ev) => setStage(ev.payload));
    try { setOpen(await invoke("lesson_create", { ...f })); load() } catch (e) { setOpen(null); c.toast(`Couldn't make it: ${e}`) } finally { stop(); stop2(); setStage(""); setBusy(false) }
  };
  const openLesson = async (id: string) => { try { setOpen(await invoke("lesson_get", { id })) } catch (e) { c.toast(String(e)) } };

  if (open) return <LessonView lesson={open} c={c} onClose={() => { if (!open.writing) { setOpen(null); load() } }} />;
  return <>
    {stats && <div className="lstats" aria-label="Your progress"><span>🔥 {stats.streak} day{stats.streak === 1 ? "" : "s"} in a row</span><span>⭐ {stats.points} points</span>
      {online !== null && <button className={`lonline ${online ? "on" : ""}`} title="Lessons use real past papers always; online they also read revision sites and find videos"
        onClick={async () => setOnline(await invoke<boolean>("web_online", { set: !online }).catch(() => online))}>{online ? "🌐 Online: revision sites + videos" : "Offline: past papers only"}</button>}
      {!stats.today && <span className="muted">{stats.streak ? "Do one today to keep your streak" : "Do one today to start a streak"}</span>}</div>}
    <div className="head"><h1>Lessons</h1><p>Lessons, flashcards and exam practice for your GCSEs, matched to your exam boards.
      Made by ATLAS on your PC: check anything important against your textbook or teacher.</p></div>
    <Plan revise={revise} subj={subj} busy={busy} doneToday={!!stats?.today} start={(x) => create({ subject: x.subject, topic: x.topic, kind: x.kind, minutes: x.minutes })} c={c} />
    <section className="group">
      <h2>New</h2>
      <div className="lform">
        <label>Subject<select className="inp" value={form.subject} onChange={(e) => setForm({ ...form, subject: e.target.value })}>
          {subjects.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}</select></label>
        <div className="muted lboard">{subj(form.subject)?.board}</div>
        <label>Pick a topic<select className="inp" value={(TOPICS[form.subject] ?? []).some((g) => g.topics.includes(form.topic)) ? form.topic : ""}
          onChange={(e) => { const t = e.target.value; if (t) setForm({ ...form, topic: t, kind: isPractical(form.subject, t) ? "practical" : form.kind === "practical" ? "lesson" : form.kind }) }}>
          <option value="">Choose from every topic in your specification…</option>
          {(TOPICS[form.subject] ?? []).map((g) => <optgroup key={g.group} label={g.group}>{g.topics.map((t) => <option key={t} value={t}>{t}</option>)}</optgroup>)}
        </select></label>
        <label>Or type your own<input className="inp" value={form.topic} placeholder="e.g. Photosynthesis, Pythagoras, Binary, An Inspector Calls" maxLength={200}
          onChange={(e) => setForm({ ...form, topic: e.target.value })} onKeyDown={(e) => { if (e.key === "Enter") create(form) }} /></label>
        {form.kind === "practice" && <div className="muted">{practiceHint(form.subject)}</div>}
        <div className="lrow">
          <div className="seg" role="radiogroup" aria-label="Type">{KINDS.map(([k, n]) =>
            <button key={k} role="radio" aria-checked={form.kind === k} className={form.kind === k ? "on" : ""} onClick={() => setForm({ ...form, kind: k })}>{n}</button>)}</div>
          <div className="seg" role="radiogroup" aria-label="Length">{LENGTHS.map((m) =>
            <button key={m} role="radio" aria-checked={form.minutes === m} className={form.minutes === m ? "on" : ""} onClick={() => setForm({ ...form, minutes: m })}>{m} min</button>)}</div>
          <button className="btn primary" disabled={busy || !form.topic.trim()} onClick={() => create(form)}>{busy ? (stage ? `${stage}…` : form.kind === "video" ? "Animating it… (about 2-3 minutes)" : "Writing it… (about 2 minutes)") : "Make it"}</button>
        </div>
      </div>
    </section>
    {revise.length > 0 && <section className="group">
      <h2>Revise next</h2>
      <div className="llist">{revise.map((r) => <div key={r.subject + r.topic} className="lrev">
        <div><b>{r.topic}</b> <span className="muted">· {subj(r.subject)?.name ?? r.subject}</span><div className="muted">{r.percent}% over {r.attempts} go{r.attempts > 1 ? "es" : ""} · {r.why}</div></div>
        <div className="lbtns">{KINDS.map(([k, n]) => <button key={k} className="btn sm" disabled={busy} onClick={() => create({ subject: r.subject, topic: r.topic, kind: k, minutes: 10 })}>{n}</button>)}</div>
      </div>)}</div>
    </section>}
    <section className="group">
      <h2>Your lessons</h2>
      {list.length === 0 && <p className="muted">Nothing yet. Make your first one above.</p>}
      <div className="llist">{list.map((l) => <div key={l.id} className="litem">
        <button className="lopen" onClick={() => openLesson(l.id)}><b>{l.title}</b><span className="muted">{subj(l.subject)?.name} · {kindName(l.kind)} · {l.minutes} min · {new Date(l.created * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "short" })}</span></button>
        {del === l.id ? <span className="lbtns"><button className="btn sm" onClick={async () => { await invoke("lesson_delete", { id: l.id }).catch((e) => c.toast(String(e))); setDel(null); load() }}>Delete for good</button><button className="btn sm" onClick={() => setDel(null)}>Keep</button></span>
          : <button className="btn sm" aria-label="Delete" onClick={() => setDel(l.id)}>✕</button>}
      </div>)}</div>
    </section>
  </>;
}

function LessonView({ lesson, c, onClose }: { lesson: any; c: Ctx; onClose: () => void }) {
  const score = (got: number, outOf: number) => invoke("lesson_score", { subject: lesson.subject, topic: lesson.topic, kind: lesson.kind, got, outOf }).catch(() => { });
  return <div className="lesson">
    <button className="btn sm" onClick={onClose} disabled={!!lesson.writing}>← Lessons</button>
    <div className="head"><h1>{lesson.title}</h1><p>{lesson.subject_name} · {lesson.board} · {lesson.minutes} min{lesson.spec_point ? ` · ${lesson.spec_point}` : ""}</p></div>
    {lesson.writing && <div className="lwriting">ATLAS is still writing{lesson.kind === "lesson" ? " the next parts. Start reading now" : `: ${(lesson.cards ?? lesson.questions ?? []).length} done so far`}…</div>}
    {lesson.kind === "video" && lesson.writing && <div className="lwriting">The animator is writing the video and its questions…</div>}
    {lesson.writing && ["video", "practical", "practice"].includes(lesson.kind) ? null
      : lesson.kind === "flashcards" ? (lesson.writing ? null : <Cards lesson={lesson} score={score} c={c} />)
      : lesson.kind === "exam" ? (lesson.writing ? null : <Exam lesson={lesson} score={score} c={c} />)
      : lesson.kind === "practice" ? (lesson.writing ? null : <Practice lesson={lesson} score={score} c={c} />)
      : lesson.kind === "practical" ? <Practical lesson={lesson} score={score} c={c} />
      : lesson.kind === "video" ? <Video lesson={lesson} score={score} />
      : <Teach lesson={lesson} score={score} />}
    {!lesson.writing && <Extras lesson={lesson} />}
  </div>;
}

const paras = (t: unknown) => String(t ?? "").split(/\n\s*\n|\n/).filter((x) => x.trim()).map((x, i) => <p key={i}>{x}</p>);

function Teach({ lesson, score }: { lesson: any; score: (g: number, o: number) => void }) {
  const secs: any[] = lesson.sections ?? [];
  const [at, setAt] = useState(0);
  const [picked, setPicked] = useState<Record<number, number>>({});
  const [steps, setSteps] = useState<Record<number, number>>({});
  const checks = secs.map((s, i) => [s, i] as const).filter(([s]) => s.type === "check");
  const right = checks.filter(([s, i]) => picked[i] === Number(s.answer)).length;
  const done = at >= secs.length && !lesson.writing;
  useEffect(() => { if (done && checks.length) score(right, checks.length) }, [done]);
  const cur = secs[at];
  const canGo = !cur || cur.type !== "check" || picked[at] !== undefined;
  return <div className="lteach">
    {lesson.intro && <div className="lcard intro">{paras(lesson.intro)}</div>}
    {secs.slice(0, Math.min(at + 1, secs.length)).map((s, i) => <div key={i} className={`lcard ${s.type}`}>
      {s.type === "explain" && <><h3>{s.title}</h3>{paras(s.text)}
        {Array.isArray(s.keyterms) && s.keyterms.length > 0 && <dl className="lterms">{s.keyterms.map((k: any, j: number) => <div key={j}><dt>{k.term}</dt><dd>{k.meaning}</dd></div>)}</dl>}</>}
      {s.type === "example" && <><h3>{s.title ?? "Worked example"}</h3><p className="lq">{s.question}</p>
        <ol>{(s.steps ?? []).slice(0, steps[i] ?? 1).map((st: string, j: number) => <li key={j}>{st}</li>)}</ol>
        {(steps[i] ?? 1) < (s.steps ?? []).length ? <button className="btn sm" onClick={() => setSteps({ ...steps, [i]: (steps[i] ?? 1) + 1 })}>Next step</button>
          : <p className="lans">Answer: {s.answer}</p>}</>}
      {s.type === "check" && <><h3>Quick check</h3><p className="lq">{s.question}</p>
        <div className="lopts">{(s.options ?? []).map((o: string, j: number) => {
          const p = picked[i], isRight = j === Number(s.answer);
          return <button key={j} disabled={p !== undefined} className={p === undefined ? "" : isRight ? "right" : p === j ? "wrong" : ""}
            onClick={() => setPicked({ ...picked, [i]: j })}>{o}</button>;
        })}</div>
        {picked[i] !== undefined && <p className={picked[i] === Number(s.answer) ? "lok" : "lno"}>{picked[i] === Number(s.answer) ? "✓ Right. " : "✗ Not quite. "}{s.why}</p>}</>}
    </div>)}
    {!done ? <button className="btn primary" disabled={!canGo || (lesson.writing && at >= secs.length - 1)} onClick={() => setAt(at + 1)}>{lesson.writing && at >= secs.length - 1 ? "Writing the next part…" : at === secs.length - 1 ? "Finish" : "Next"}</button>
      : <div className="lcard summary"><h3>Summary</h3><ul>{(lesson.summary ?? []).map((p: string, i: number) => <li key={i}>{p}</li>)}</ul>
        {checks.length > 0 && <p className="lscore">Quick checks: {right} / {checks.length}</p>}</div>}
  </div>;
}

const GAP = [0, 0, 1, 3, 7, 14]; // days until a card in box n comes back

function Cards({ lesson, score, c }: { lesson: any; score: (g: number, o: number) => void; c: Ctx }) {
  const [cards, setCards] = useState<any[]>(lesson.cards ?? []);
  const [queue, setQueue] = useState<number[]>(() => (lesson.cards ?? []).map((_: any, i: number) => i).filter((i: number) => !(lesson.cards[i].due > now())));
  const [flip, setFlip] = useState(false);
  const [round, setRound] = useState({ got: 0, seen: 0 });
  const answer = (gotIt: boolean) => {
    const i = queue[0], next = [...cards], box = gotIt ? Math.min(5, (next[i].box ?? 1) + 1) : 1;
    next[i] = { ...next[i], box, due: gotIt ? now() + GAP[box] * DAY : 0 };
    setCards(next); setFlip(false);
    const q = queue.slice(1); if (!gotIt) q.push(i);   // missed cards come back this round
    setQueue(q);
    const r = { got: round.got + (gotIt ? 1 : 0), seen: round.seen + 1 }; setRound(r);
    if (q.length === 0) { invoke("lesson_save_cards", { id: lesson.id, cards: next }).catch((e) => c.toast(String(e))); score(r.got, r.seen) }
  };
  if (queue.length === 0) {
    const due = cards.map((x) => x.due ?? 0).filter((d) => d > now()).sort()[0];
    return <div className="lcard"><h3>All done for now ✓</h3><p>{round.seen ? `This round: ${round.got} of ${round.seen} first time.` : ""} {due ? `Next cards come back ${new Date(due * 1000).toLocaleDateString("en-GB", { weekday: "long" })}.` : ""}</p>
      <button className="btn sm" onClick={() => { setQueue(cards.map((_, i) => i)); setRound({ got: 0, seen: 0 }) }}>Go through them all again</button></div>;
  }
  const card = cards[queue[0]];
  return <div className="lcards">
    <div className="muted">{queue.length} left · box {card.box ?? 1} of 5</div>
    <button className={`flash ${flip ? "back" : ""}`} onClick={() => setFlip(!flip)}>{flip ? card.back : card.front}<span className="muted">{flip ? "" : "Tap to see the answer"}</span></button>
    {flip && <div className="lbtns"><button className="btn" onClick={() => answer(false)}>Again</button><button className="btn primary" onClick={() => answer(true)}>Got it</button></div>}
  </div>;
}

function Exam({ lesson, score, c }: { lesson: any; score: (g: number, o: number) => void; c: Ctx }) {
  const qs: any[] = lesson.questions ?? [];
  const [ans, setAns] = useState<Record<number, string>>({});
  const [res, setRes] = useState<Record<number, any>>({});
  const [busy, setBusy] = useState<number | null>(null);
  const [show, setShow] = useState<Record<number, boolean>>({});
  const [sent, setSent] = useState(false);
  const total = qs.reduce((a, q) => a + Number(q.marks ?? 1), 0);
  const got = Object.values(res).reduce((a: number, r: any) => a + Number(r.marks ?? 0), 0);
  const mark = async (i: number) => {
    setBusy(i);
    try { setRes({ ...res, [i]: await invoke("lesson_mark", { id: lesson.id, index: i, answer: ans[i] ?? "" }) }) } catch (e) { c.toast(String(e)) } finally { setBusy(null) }
  };
  const allMarked = qs.every((_, i) => res[i]);
  useEffect(() => { if (allMarked && qs.length && !sent) { setSent(true); score(got, total) } }, [allMarked]);
  return <div className="lexam">
    <div className="lscore">Marked so far: {got} / {qs.filter((_, i) => res[i]).reduce((a, q) => a + Number(q.marks ?? 1), 0)} · paper total {total} marks</div>
    {qs.map((q, i) => <div key={i} className="lcard">
      <h3>Question {i + 1} <span className="muted">[{q.marks} mark{q.marks > 1 ? "s" : ""}]</span></h3>
      {paras(q.question)}
      <textarea className="inp" rows={Math.min(10, 2 + Number(q.marks ?? 1))} value={ans[i] ?? ""} disabled={!!res[i]} placeholder="Your answer"
        onChange={(e) => setAns({ ...ans, [i]: e.target.value })} />
      {!res[i] ? <button className="btn primary sm" disabled={busy !== null || !(ans[i] ?? "").trim()} onClick={() => mark(i)}>{busy === i ? "Marking…" : "Mark it"}</button>
        : <div className="lmark"><b>{res[i].marks} / {res[i].out_of}</b>
          {(res[i].got ?? []).length > 0 && <ul className="lok">{res[i].got.map((g: string, j: number) => <li key={j}>✓ {g}</li>)}</ul>}
          {(res[i].missed ?? []).length > 0 && <ul className="lno">{res[i].missed.map((g: string, j: number) => <li key={j}>✗ {g}</li>)}</ul>}
          {res[i].tip && <p>Tip: {res[i].tip}</p>}</div>}
      <button className="btn sm" onClick={() => setShow({ ...show, [i]: !show[i] })}>{show[i] ? "Hide" : "Show"} mark scheme</button>
      {show[i] && <div className="lms"><ul>{(q.markscheme ?? []).map((m: string, j: number) => <li key={j}>{m}</li>)}</ul><p><b>Model answer:</b> {q.model_answer}</p></div>}
    </div>)}
  </div>;
}

/** Four options, one right: a quick question with instant feedback. */
function Quiz({ q, onAnswer }: { q: any; onAnswer: (right: boolean) => void }) {
  const [p, setP] = useState<number | null>(null);
  const ok = p === Number(q.answer);
  return <div className="lcard check"><h3>Quick check</h3><p className="lq">{q.question}</p>
    <div className="lopts">{(q.options ?? []).map((o: string, j: number) =>
      <button key={j} disabled={p !== null} className={p === null ? "" : j === Number(q.answer) ? "right" : p === j ? "wrong" : ""} onClick={() => { setP(j); onAnswer(j === Number(q.answer)) }}>{o}</button>)}</div>
    {p !== null && <p className={ok ? "lok" : "lno"}>{ok ? "✓ Right. " : "✗ Not quite. "}{q.why}</p>}</div>;
}

const shuffle = <T,>(a: T[]) => { const b = [...a]; for (let i = b.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [b[i], b[j]] = [b[j], b[i]] } return b; };

/** Explainer video in chapters: watch, answer the question, go on. */
function Video({ lesson, score }: { lesson: any; score: (g: number, o: number) => void }) {
  const ch: any[] = lesson.chapters ?? [];
  const [at, setAt] = useState(0);
  const [asked, setAsked] = useState(false);
  const [right, setRight] = useState(0);
  const [answered, setAnswered] = useState<boolean | null>(null);
  const [whole, setWhole] = useState(false);
  const checks = ch.filter((x) => x.check).length;
  const done = at >= ch.length;
  useEffect(() => { if (done && checks) score(right, checks) }, [done]);
  if (whole) return <div className="lvideo"><MotionPlayer id={lesson.motion} /><button className="btn sm" onClick={() => setWhole(false)}>← Back to the chapters</button></div>;
  if (done) return <div className="lcard summary"><h3>Done ✓</h3>
    {Array.isArray(lesson.summary) && <ul>{lesson.summary.map((p: string, i: number) => <li key={i}>{p}</li>)}</ul>}
    {checks > 0 && <p className="lscore">Questions: {right} / {checks}{right === checks ? " — perfect!" : ""}</p>}
    <div className="lbtns"><button className="btn sm" onClick={() => { setAt(0); setRight(0); setAsked(false); setAnswered(null) }}>Watch again</button>
      <button className="btn sm" onClick={() => setWhole(true)}>Watch it in one go (and save as a video)</button></div></div>;
  const cur = ch[at];
  return <div className="lvideo">
    <div className="muted">Chapter {at + 1} of {ch.length}</div>
    {!asked ? <>
      <MotionPlayer key={cur.motion} id={cur.motion} />
      <button className="btn primary" onClick={() => cur.check ? setAsked(true) : setAt(at + 1)}>{cur.check ? "I've watched it: question time" : at === ch.length - 1 ? "Finish" : "Next chapter"}</button>
    </> : <>
      <Quiz key={at} q={cur.check} onAnswer={(r) => { setAnswered(r); if (r) setRight(right + 1) }} />
      {answered !== null && <button className="btn primary" onClick={() => { setAt(at + 1); setAsked(false); setAnswered(null) }}>{at === ch.length - 1 ? "Finish" : "Next chapter"}</button>}
    </>}
  </div>;
}

/** A required practical: plan it, put the method in order, spot the variables, read the results, then exam questions. */
function Practical({ lesson, score, c }: { lesson: any; score: (g: number, o: number) => void; c: Ctx }) {
  const method: string[] = lesson.method ?? [];
  const v = lesson.variables ?? {};
  const [order, setOrder] = useState<string[]>([]);
  const [pool] = useState(() => shuffle(method));
  const [miss, setMiss] = useState<string | null>(null);
  const [wrongs, setWrongs] = useState(0);
  const [varPick, setVarPick] = useState<Record<string, string>>({});
  const [checksRight, setChecksRight] = useState(0);
  const [checksDone, setChecksDone] = useState(0);
  const [stage, setStage] = useState(0);
  const varOpts = useState(() => shuffle([v.independent, v.dependent, ...(v.control ?? []).slice(0, 2)].filter(Boolean)))[0];
  const methodDone = order.length === method.length;
  const pick = (st: string) => {
    if (method[order.length] === st) { setOrder([...order, st]); setMiss(null) } else { setMiss(st); setWrongs(wrongs + 1) }
  };
  const checks: any[] = lesson.checks ?? [];
  useEffect(() => { if (stage === 3 && checks.length && checksDone === checks.length) score(checksRight, checks.length) }, [checksDone]);
  return <div className="lpractical">
    <div className="lcard"><h3>Aim</h3><p>{lesson.aim}</p>
      {Array.isArray(lesson.equipment) && <><h4>Equipment</h4><ul>{lesson.equipment.map((x: string, i: number) => <li key={i}>{x}</li>)}</ul></>}
      {Array.isArray(lesson.risks) && lesson.risks.length > 0 && <><h4>Stay safe</h4><ul>{lesson.risks.map((r: any, i: number) => <li key={i}><b>{r.hazard}</b>: {r.precaution}</li>)}</ul></>}</div>

    <div className="lcard"><h3>1 · Spot the variables</h3>
      {[["independent", "the one you change"], ["dependent", "the one you measure"]].map(([k, hint]) => <div key={k}>
        <p className="lq">Which is the <b>{k}</b> variable ({hint})?</p>
        <div className="lopts">{varOpts.map((o: string) => <button key={o} disabled={!!varPick[k]} className={!varPick[k] ? "" : o === v[k] ? "right" : varPick[k] === o ? "wrong" : ""} onClick={() => setVarPick({ ...varPick, [k]: o })}>{o}</button>)}</div>
      </div>)}
      {varPick.independent && varPick.dependent && <p className="lok">Control variables (kept the same): {(v.control ?? []).join("; ")}.</p>}</div>

    {varPick.independent && varPick.dependent && <div className="lcard"><h3>2 · Put the method in order</h3>
      <p className="muted">Tap the steps in the order you'd do them.{wrongs ? ` Wrong taps: ${wrongs}.` : ""}</p>
      <ol>{order.map((st, i) => <li key={i} className="lok">{st}</li>)}</ol>
      {!methodDone && <div className="lsteps">{pool.filter((st) => !order.includes(st)).map((st) =>
        <button key={st} className={`btn ${miss === st ? "lshake" : ""}`} onClick={() => pick(st)}>{st}</button>)}</div>}
      {methodDone && <p className="lok">✓ {wrongs === 0 ? "Perfect order first time!" : "Method complete."}</p>}</div>}

    {methodDone && <div className="lcard"><h3>3 · Results</h3>
      {lesson.results?.columns && <div className="scroll"><table className="ltable"><thead><tr>{lesson.results.columns.map((h: string, i: number) => <th key={i}>{h}</th>)}</tr></thead>
        <tbody>{(lesson.results.rows ?? []).map((r: any[], i: number) => <tr key={i}>{r.map((x, j) => <td key={j}>{String(x)}</td>)}</tr>)}</tbody></table></div>}
      <p className="muted">Example results: yours will differ.</p>
      {lesson.results?.note && <p>{lesson.results.note}</p>}
      {lesson.analysis && <><h4>Analysis</h4>{paras(lesson.analysis)}</>}
      {Array.isArray(lesson.errors) && lesson.errors.length > 0 && <><h4>Errors and improvements</h4><ul>{lesson.errors.map((x: string, i: number) => <li key={i}>{x}</li>)}</ul></>}
      {stage < 3 && <button className="btn primary" onClick={() => setStage(3)}>Quick checks</button>}</div>}

    {stage >= 3 && <>{checks.map((q, i) => <Quiz key={i} q={q} onAnswer={(r) => { setChecksDone((d) => d + 1); if (r) setChecksRight((n) => n + 1) }} />)}
      {checksDone === checks.length && <div className="lscore">Quick checks: {checksRight} / {checks.length}</div>}
      {checksDone === checks.length && (lesson.questions ?? []).length > 0 && <><h3>Exam questions on this practical</h3><Exam lesson={lesson} score={score} c={c} /></>}</>}
  </div>;
}

/* ---------- Practice (13 Dec): hands-on for every subject ---------- */
const PRACTICE_HINT: Record<string, string> = {
  computing: "Coding challenges: write Python, ATLAS runs it and checks it",
  photography: "A photo shoot: take the shots, upload them, get feedback",
  maths: "Problems where ATLAS checks every line of your working",
  science: "Calculations where ATLAS checks every line of your working",
  "english-lang": "Writing tasks marked against AQA's levels",
  "english-lit": "Writing tasks marked against AQA's levels",
  electronics: "Truth tables and circuit calculations, checked instantly",
};
export const practiceHint = (subject: string) => PRACTICE_HINT[subject] ?? "Hands-on practice";

type Fb = Record<string, any> | null;
function Feedback({ fb }: { fb: Fb }) {
  if (!fb) return null;
  const list = (k: string, cls: string, mark: string) => Array.isArray(fb[k]) && fb[k].length > 0 && <ul className={cls}>{fb[k].map((x: string, i: number) => <li key={i}>{mark} {x}</li>)}</ul>;
  return <div className="lmark">
    {fb.level && <b>{fb.level}{fb.marks !== undefined ? ` · ${fb.marks} / ${fb.out_of}` : ""}</b>}
    {fb.correct === true && <b className="lok">✓ All correct</b>}
    {fb.correct === false && fb.first_wrong_line && <b className="lno">✗ First mistake on line {fb.first_wrong_line}</b>}
    {fb.brief_met !== undefined && <b className={fb.brief_met ? "lok" : "lno"}>{fb.brief_met ? "✓ Brief met" : "Not quite the brief yet"}</b>}
    {fb.what_went_wrong && fb.correct === false && <p>{fb.what_went_wrong}</p>}
    {list("good", "lok", "✓")}{list("improve", "lno", "→")}
    {fb.ao && <p className="muted">{fb.ao}</p>}
    {fb.tip && <p>Tip: {fb.tip}</p>}
  </div>;
}

function Practice({ lesson, score, c }: { lesson: any; score: (g: number, o: number) => void; c: Ctx }) {
  const tasks: any[] = lesson.tasks ?? [];
  const [res, setRes] = useState<Record<number, boolean>>({});
  const [sent, setSent] = useState(false);
  const done = (i: number, right: boolean) => setRes((r) => (i in r ? r : { ...r, [i]: right }));
  const n = Object.keys(res).length, right = Object.values(res).filter(Boolean).length;
  useEffect(() => { if (tasks.length && n === tasks.length && !sent) { setSent(true); score(right, tasks.length) } }, [n]);
  const ask = (i: number, answer: string, image?: string) => invoke<Fb>("lesson_feedback", { id: lesson.id, index: i, answer, image: image ?? null });
  return <div className="lpractice">
    {lesson.inspiration && <div className="lcard intro"><h3>Inspiration</h3>{paras(lesson.inspiration)}</div>}
    <div className="lscore">Done {n} of {tasks.length}{n ? ` · ${right} right first time` : ""}</div>
    {tasks.map((t, i) => <div key={i} className="lcard">
      <h3>{i + 1} · {t.title ?? (t.type === "steps" ? "Problem" : t.type === "calc" ? "Calculation" : "Task")}</h3>
      {t.type === "code" ? <CodeTask t={t} onDone={(r) => done(i, r)} c={c} />
        : t.type === "photo" ? <PhotoTask t={t} ask={(img) => ask(i, "", img)} onDone={(r) => done(i, r)} c={c} />
        : t.type === "writing" ? <WritingTask t={t} ask={(a) => ask(i, a)} onDone={(r) => done(i, r)} c={c} />
        : t.type === "truth" ? <TruthTask t={t} onDone={(r) => done(i, r)} />
        : t.type === "calc" ? <CalcTask t={t} onDone={(r) => done(i, r)} />
        : <StepsTask t={t} ask={(a) => ask(i, a)} onDone={(r) => done(i, r)} c={c} />}
    </div>)}
  </div>;
}

const same = (a: string, b: string) => a.replace(/\r/g, "").trim().split("\n").map((l) => l.trimEnd()).join("\n") === b.replace(/\r/g, "").trim().split("\n").map((l) => l.trimEnd()).join("\n");
type Run = { stdout: string; stderr: string; ms: number; timed_out: boolean };

function CodeTask({ t, onDone, c }: { t: any; onDone: (r: boolean) => void; c: Ctx }) {
  const [code, setCode] = useState<string>(t.starter ?? "");
  const [out, setOut] = useState<Run | null>(null);
  const [tests, setTests] = useState<{ ok: boolean; got: string }[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [show, setShow] = useState<"" | "hint" | "solution">("");
  const run = (input: string) => invoke<Run>("lesson_run_code", { code, input });
  const tryIt = async () => { setBusy(true); try { setOut(await run(t.tests?.[0]?.input ?? "")) } catch (e) { c.toast(String(e)) } finally { setBusy(false) } };
  const check = async () => {
    setBusy(true);
    try {
      const r = [];
      for (const x of t.tests ?? []) { const o = await run(x.input ?? ""); r.push({ ok: !o.timed_out && same(o.stdout, x.expected), got: o.timed_out ? "(stopped after 5 seconds: is there a loop that never ends?)" : (o.stdout || o.stderr) }) }
      setTests(r); onDone(r.every((x) => x.ok));
    } catch (e) { c.toast(String(e)) } finally { setBusy(false) }
  };
  return <>
    {paras(t.task)}
    <textarea className="inp lcode" spellCheck={false} rows={Math.max(6, code.split("\n").length + 1)} value={code} onChange={(e) => setCode(e.target.value)}
      onKeyDown={(e) => { if (e.key === "Tab") { e.preventDefault(); const el = e.currentTarget, a = el.selectionStart; setCode(code.slice(0, a) + "    " + code.slice(el.selectionEnd)); requestAnimationFrame(() => { el.selectionStart = el.selectionEnd = a + 4 }) } }} />
    <div className="lbtns"><button className="btn sm" disabled={busy} onClick={tryIt}>▶ Run</button><button className="btn primary sm" disabled={busy} onClick={check}>{busy ? "Running…" : "Check against the tests"}</button>
      <button className="btn sm" onClick={() => setShow(show === "hint" ? "" : "hint")}>Hint</button>{tests && <button className="btn sm" onClick={() => setShow(show === "solution" ? "" : "solution")}>Model solution</button>}</div>
    {out && !tests && <pre className="lout">{out.timed_out ? "Stopped after 5 seconds: is there a loop that never ends?\n" : ""}{out.stdout}{out.stderr && <span className="lno">{out.stderr}</span>}</pre>}
    {tests && <div className="ltests">{(t.tests ?? []).map((x: any, i: number) => <div key={i} className={tests[i]?.ok ? "lok" : "lno"}>
      {tests[i]?.ok ? "✓" : "✗"} Test {i + 1}{x.input ? ` (typing ${JSON.stringify(x.input)})` : ""}{!tests[i]?.ok && <pre className="lout">Expected:{"\n"}{x.expected}{"\n"}Got:{"\n"}{tests[i]?.got}</pre>}</div>)}</div>}
    {show === "hint" && <p className="muted">Hint: {t.hint}</p>}
    {show === "solution" && <pre className="lout">{t.solution}</pre>}
  </>;
}

/** A photo from the file picker, shrunk to at most 1280 px so it's quick to look at. */
const shrink = (f: File) => new Promise<string>((ok, bad) => {
  const img = new Image(); img.onerror = () => bad(new Error("that file isn't a picture")); img.onload = () => {
    const k = Math.min(1, 1280 / Math.max(img.width, img.height)), cv = document.createElement("canvas");
    cv.width = Math.round(img.width * k); cv.height = Math.round(img.height * k); cv.getContext("2d")!.drawImage(img, 0, 0, cv.width, cv.height);
    URL.revokeObjectURL(img.src); ok(cv.toDataURL("image/jpeg", 0.88));
  }; img.src = URL.createObjectURL(f);
});

function PhotoTask({ t, ask, onDone, c }: { t: any; ask: (img: string) => Promise<Fb>; onDone: (r: boolean) => void; c: Ctx }) {
  const [img, setImg] = useState<string | null>(null);
  const [fb, setFb] = useState<Fb>(null);
  const [busy, setBusy] = useState(false);
  const pick = async (f?: File) => {
    if (!f) return; setFb(null);
    try { const d = await shrink(f); setImg(d); setBusy(true); const r = await ask(d); setFb(r); onDone(!!r?.brief_met) } catch (e) { c.toast(String(e)) } finally { setBusy(false) }
  };
  return <>
    {paras(t.brief)}
    {Array.isArray(t.tips) && <ul>{t.tips.map((x: string, i: number) => <li key={i}>{x}</li>)}</ul>}
    {t.ao && <p className="muted">{t.ao}</p>}
    <label className="btn sm lfile">{img ? "Try another photo" : "Upload your photo"}<input type="file" accept="image/*" hidden onChange={(e) => pick(e.target.files?.[0])} /></label>
    {img && <img className="lphoto" src={img} alt="Your photo for this brief" />}
    {busy && <p className="lwriting">ATLAS is looking at your photo…</p>}
    <Feedback fb={fb} />
  </>;
}

function WritingTask({ t, ask, onDone, c }: { t: any; ask: (a: string) => Promise<Fb>; onDone: (r: boolean) => void; c: Ctx }) {
  const [text, setText] = useState("");
  const [fb, setFb] = useState<Fb>(null);
  const [busy, setBusy] = useState(false);
  const [model, setModel] = useState(false);
  const words = text.trim() ? text.trim().split(/\s+/).length : 0;
  const mark = async () => { setBusy(true); try { const r = await ask(text); setFb(r); onDone(Number(r?.marks ?? 0) >= 0.6 * Number(r?.out_of ?? t.marks ?? 1)) } catch (e) { c.toast(String(e)) } finally { setBusy(false) } };
  return <>
    {paras(t.prompt)}
    {Array.isArray(t.criteria) && <details><summary>What the top level needs</summary><ul>{t.criteria.map((x: string, i: number) => <li key={i}>{x}</li>)}</ul></details>}
    <textarea className="inp" rows={10} value={text} onChange={(e) => setText(e.target.value)} placeholder="Write here" />
    <div className="lbtns"><span className="muted">{words} words{t.words ? ` (aim for about ${t.words})` : ""}</span>
      <button className="btn primary sm" disabled={busy || words < 5} onClick={mark}>{busy ? "Marking…" : "Mark it"}</button>
      {fb && <button className="btn sm" onClick={() => setModel(!model)}>Model answer</button>}</div>
    <Feedback fb={fb} />
    {model && <div className="lms">{paras(t.model)}</div>}
  </>;
}

function StepsTask({ t, ask, onDone, c }: { t: any; ask: (a: string) => Promise<Fb>; onDone: (r: boolean) => void; c: Ctx }) {
  const [text, setText] = useState("");
  const [fb, setFb] = useState<Fb>(null);
  const [busy, setBusy] = useState(false);
  const [show, setShow] = useState(false);
  const check = async () => { setBusy(true); try { const r = await ask(text); setFb(r); onDone(r?.correct === true) } catch (e) { c.toast(String(e)) } finally { setBusy(false) } };
  const lines = text.split("\n");
  return <>
    <p className="lq">{t.question}{t.marks ? <span className="muted"> [{t.marks} marks]</span> : null}</p>
    <textarea className="inp lcode" rows={Math.max(4, lines.length + 1)} value={text} onChange={(e) => { setText(e.target.value); setFb(null) }} placeholder={"Your working, one step per line\ne.g. 3x + 7 = 22\n3x = 15\nx = 5"} />
    {fb?.first_wrong_line && <p className="lno">Line {fb.first_wrong_line}: “{lines[Number(fb.first_wrong_line) - 1] ?? ""}”</p>}
    <div className="lbtns"><button className="btn primary sm" disabled={busy || !text.trim()} onClick={check}>{busy ? "Checking…" : "Check my working"}</button>
      <button className="btn sm" onClick={() => setShow(!show)}>{show ? "Hide" : "Show"} worked answer</button></div>
    <Feedback fb={fb} />
    {show && <div className="lms"><ol>{(t.worked ?? []).map((x: string, i: number) => <li key={i}>{x}</li>)}</ol><p><b>Answer:</b> {t.answer}</p></div>}
  </>;
}

/** Works out a logic expression (A-D, NOT, AND, NAND, XOR, OR, NOR, brackets). Precedence: NOT, AND/NAND, XOR, OR/NOR. */
export function logic(expr: string, v: Record<string, boolean>): boolean {
  const tk = expr.replace(/\(/g, " ( ").replace(/\)/g, " ) ").trim().split(/\s+/);
  let i = 0;
  const atom = (): boolean => { const x = tk[i++]; if (x === "NOT") return !atom(); if (x === "(") { const r = or(); i++; return r } return !!v[x] };
  const and = (): boolean => { let r = atom(); while (tk[i] === "AND" || tk[i] === "NAND") { const op = tk[i++], b = atom(); r = op === "AND" ? r && b : !(r && b) } return r };
  const xor = (): boolean => { let r = and(); while (tk[i] === "XOR") { i++; r = r !== and() } return r };
  const or = (): boolean => { let r = xor(); while (tk[i] === "OR" || tk[i] === "NOR") { const op = tk[i++], b = xor(); r = op === "OR" ? r || b : !(r || b) } return r };
  return or();
}

function TruthTask({ t, onDone }: { t: any; onDone: (r: boolean) => void }) {
  const ins = ["A", "B", "C", "D"].filter((x) => new RegExp(`\\b${x}\\b`).test(t.expression));
  const rows = Array.from({ length: 2 ** ins.length }, (_, r) => Object.fromEntries(ins.map((x, k) => [x, !!(r >> (ins.length - 1 - k) & 1)])));
  const [q, setQ] = useState<(0 | 1 | null)[]>(rows.map(() => null));
  const [checked, setChecked] = useState(false);
  const want = rows.map((r) => logic(t.expression, r) ? 1 : 0);
  const check = () => { setChecked(true); onDone(q.every((x, i) => x === want[i])) };
  return <>
    <p className="lq">Fill in the output Q for <code>Q = {t.expression}</code></p>
    <div className="scroll"><table className="ltable ltruth"><thead><tr>{ins.map((x) => <th key={x}>{x}</th>)}<th>Q</th></tr></thead>
      <tbody>{rows.map((r, i) => <tr key={i}>{ins.map((x) => <td key={x}>{r[x] ? 1 : 0}</td>)}
        <td><button className={`lbit ${checked ? (q[i] === want[i] ? "right" : "wrong") : ""}`} onClick={() => { if (!checked) setQ(q.map((v, j) => j === i ? (v === 1 ? 0 : 1) : v)) }}>{q[i] ?? "?"}</button>
          {checked && q[i] !== want[i] && <span className="lno"> → {want[i]}</span>}</td></tr>)}</tbody></table></div>
    {!checked ? <button className="btn primary sm" disabled={q.some((x) => x === null)} onClick={check}>Check</button>
      : <p className={q.every((x, i) => x === want[i]) ? "lok" : "lno"}>{q.every((x, i) => x === want[i]) ? "✓ All right!" : `✗ ${q.filter((x, i) => x !== want[i]).length} wrong.`} {t.explain}</p>}
  </>;
}

function CalcTask({ t, onDone }: { t: any; onDone: (r: boolean) => void }) {
  const [a, setA] = useState("");
  const [res, setRes] = useState<boolean | null>(null);
  const want = Number(t.answer);
  const check = () => { const x = Number(a.replace(/[^0-9.eE+-]/g, "")); const ok = Math.abs(x - want) <= Math.max(Math.abs(want) * 0.02, 1e-9); setRes(ok); onDone(ok) };
  return <>
    <p className="lq">{t.question}</p>
    <div className="lbtns"><input className="inp lnum" inputMode="decimal" value={a} disabled={res !== null} onChange={(e) => setA(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && a.trim()) check() }} placeholder="Your answer" /><span>{t.unit}</span>
      {res === null && <button className="btn primary sm" disabled={!a.trim()} onClick={check}>Check</button>}</div>
    {res !== null && <><p className={res ? "lok" : "lno"}>{res ? "✓ Right!" : `✗ The answer is ${want} ${t.unit ?? ""}`}</p>
      <ol>{(t.worked ?? []).map((x: string, i: number) => <li key={i}>{x}</li>)}</ol></>}
  </>;
}

/** Where the lesson's material came from, and videos to watch next (13 Dec). Links open in your browser. */
function Extras({ lesson }: { lesson: any }) {
  const src: any[] = Array.isArray(lesson.sources) ? lesson.sources : [];
  const watch: any[] = Array.isArray(lesson.watch) ? lesson.watch : [];
  const go = (u: string) => { if (/^https?:\/\//.test(u)) openUrl(u).catch(() => { }) };
  if (!src.length && !watch.length) return null;
  return <div className="lextras">
    {watch.length > 0 && <div className="lcard"><h3>▶ Watch next</h3><ul className="llinks">{watch.map((w, i) => <li key={i}><button className="llink" onClick={() => go(w.url)}>{w.title}</button></li>)}</ul></div>}
    {src.length > 0 && <details className="lcard"><summary>Made using {src.length} source{src.length > 1 ? "s" : ""}: real past papers{src.some((x) => x.kind === "revision guide") ? " and revision guides" : ""}</summary>
      <ul className="llinks">{src.map((x, i) => <li key={i}><button className="llink" onClick={() => go(x.url)}>{x.label}</button> <span className="muted">· {x.kind}</span></li>)}</ul></details>}
  </div>;
}

/** The revision plan to the mocks: today's session with one tap, and the week ahead (13 Dec). */
function Plan({ revise, subj, busy, doneToday, start, c }: { revise: Revise[]; subj: (id: string) => Subj | undefined; busy: boolean; doneToday: boolean; start: (s: Session) => void; c: Ctx }) {
  const [set, setSet] = useState<PlanSettings | null | undefined>(undefined);
  const [edit, setEdit] = useState(false);
  const [form, setForm] = useState({ mocks: "", minutes: 30 });
  useEffect(() => { invoke<PlanSettings | null>("planner_get").then((p) => { setSet(p); if (p) setForm({ mocks: p.mocks, minutes: p.minutes }) }).catch(() => setSet(null)) }, []);
  const save = async () => {
    const s = { mocks: form.mocks, minutes: form.minutes, start: set?.start && set.start <= today() ? set.start : today() };
    try { await invoke("planner_save", s); setSet(s); setEdit(false) } catch (e) { c.toast(String(e)) }
  };
  if (set === undefined) return null;
  if (!set || edit) return <section className="group"><h2>Revision plan</h2>
    <div className="lform"><label>When do your mocks start?<input className="inp" type="date" value={form.mocks} onChange={(e) => setForm({ ...form, mocks: e.target.value })} /></label>
      <div className="lrow"><div className="seg" role="radiogroup" aria-label="Minutes a day">{[20, 30, 45, 60].map((m) =>
        <button key={m} role="radio" aria-checked={form.minutes === m} className={form.minutes === m ? "on" : ""} onClick={() => setForm({ ...form, minutes: m })}>{m} min a day</button>)}</div>
        <button className="btn primary" disabled={!form.mocks} onClick={save}>Make my plan</button>{set && <button className="btn" onClick={() => setEdit(false)}>Cancel</button>}</div></div></section>;
  const plan = buildPlan(set, revise);
  const t = today();
  const i = Math.max(0, plan.findIndex((p) => p.date >= t));
  const now = plan[i];
  const daysLeft = Math.max(0, Math.round((Date.parse(set.mocks) - Date.parse(t)) / 86400000));
  const name = (k: string) => ({ lesson: "Lesson", practice: "Practice", flashcards: "Flashcards", exam: "Exam practice", practical: "Practical", video: "Video" } as Record<string, string>)[k] ?? k;
  const when = (d: string) => new Date(d + "T12:00:00").toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });
  return <section className="group lplan">
    <div className="lplanhead"><h2>Revision plan</h2><span className="muted">{daysLeft} days to your mocks ({when(set.mocks)}) · {set.minutes} min a day</span><button className="btn sm" onClick={() => setEdit(true)}>Change</button></div>
    {!now ? <p className="muted">Your mocks have started. Good luck!</p> : <>
      <div className={`lcard ltoday ${doneToday && now.date === t ? "done" : ""}`}>
        <div><div className="muted">{now.date === t ? "Today" : when(now.date)}{doneToday && now.date === t ? " · done ✓" : ""}</div>
          <b>{subj(now.subject)?.name ?? now.subject}: {now.topic}</b><div className="muted">{name(now.kind)} · {now.minutes} min · {now.why}</div></div>
        <button className="btn primary" disabled={busy} onClick={() => start(now)}>{doneToday && now.date === t ? "Do it again" : "Start"}</button></div>
      <details><summary>The next 7 days</summary><ul className="lweek">{plan.slice(i + 1, i + 8).map((p) =>
        <li key={p.date}><span className="muted">{when(p.date)}</span> {subj(p.subject)?.name ?? p.subject}: {p.topic} <span className="muted">· {name(p.kind)}</span></li>)}</ul></details>
    </>}
  </section>;
}

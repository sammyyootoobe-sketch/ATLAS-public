//! Lessons (Owner, 9 Dec): interactive lessons, flashcards and exam-style questions for GCSE subjects,
//! matched to the exam boards. Made by the chat model on the PC. Quiz and exam scores are kept so ATLAS can
//! suggest what to revise next.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The supported GCSE subjects and exam boards.
pub const SUBJECTS: [(&str, &str, &str); 7] = [
    ("maths", "Maths", "Pearson Edexcel GCSE Mathematics (1MA1)"),
    ("science", "Combined Science", "AQA GCSE Combined Science: Trilogy (8464)"),
    ("english-lang", "English Language", "AQA GCSE English Language (8700)"),
    ("english-lit", "English Literature", "AQA GCSE English Literature (8702)"),
    ("computing", "Computer Science", "OCR GCSE Computer Science (J277)"),
    ("electronics", "Electronics", "WJEC Eduqas GCSE Electronics"),
    ("photography", "Photography", "AQA GCSE Art and Design: Photography (8206)"),
];

pub fn subject(id: &str) -> Option<(&'static str, &'static str, &'static str)> { SUBJECTS.iter().copied().find(|s| s.0 == id) }

pub const KINDS: [&str; 6] = ["lesson", "flashcards", "exam", "practical", "video", "practice"];

/// How much goes in, by length in minutes.
fn amounts(minutes: u32) -> (u32, u32, u32, u32) {
    // (explain/example sections, check questions, flashcards, exam marks)
    match minutes { 0..=12 => (3, 4, 12, 10), 13..=25 => (5, 8, 20, 20), _ => (8, 12, 30, 40) }
}

fn system(board: &str, name: &str) -> String {
    format!("You are an excellent, friendly GCSE teacher for {name}, teaching a GCSE student in England who sits {board}. \
Teach exactly what this specification requires, with its vocabulary, units and command words, at GCSE level. \
Stay strictly inside the GCSE specification: never include anything only taught at A-level or university (for example, \
in biology no light-dependent reactions, Calvin cycle, ATP or NADPH; in maths nothing beyond GCSE Higher tier). \
Be accurate: check every fact, number and answer twice; if you are not sure something is right, leave it out. \
Make sure every model answer answers exactly what its question asks. Use British English. Keep explanations short and clear, \
build up step by step, and use everyday examples. Reply with ONLY one JSON object, no other text.")
}

/// The request for a new lesson, flashcard set or exam practice.
pub fn prompt(kind: &str, board: &str, name: &str, topic: &str, minutes: u32) -> (String, String) {
    let (secs, checks, cards, marks) = amounts(minutes);
    let head = format!("Make a {minutes}-minute {kind} on \"{topic}\" for {board}.\n\
JSON fields: \"title\" (short), \"topic\", \"spec_point\" (which part of the specification it covers, in a few words).\n");
    let body = match kind {
        "flashcards" => format!("Also \"cards\": exactly {cards} flashcards [{{\"front\":\"question or term\",\"back\":\"short answer\"}}]. \
Cover the key facts, definitions, equations (with units) and common exam traps for this topic. Backs under 25 words."),
        "exam" => format!("Also \"questions\": exam-style questions worth about {marks} marks in total, from short recall (1-2 marks) up to \
one longer question, in the board's style and command words [{{\"question\":\"...\",\"marks\":3,\"markscheme\":[\"one point per mark\"],\
\"model_answer\":\"a full-mark answer\"}}]. Include calculations where the topic has them."),
        "practice" => practice_body(name, minutes),
        "practical" => format!("This is a required practical. Follow the exam board's method exactly. Also: \"aim\" (one sentence), \
\"equipment\": [\"item\"], \"variables\": {{\"independent\":\"...\",\"dependent\":\"...\",\"control\":[\"...\"]}}, \
\"method\": 6-10 numbered steps in the right order [\"step\"], \"risks\": [{{\"hazard\":\"...\",\"precaution\":\"...\"}}], \
\"results\": {{\"columns\":[\"heading with unit\"],\"rows\":[[\"realistic example value\"]],\"note\":\"what the results show\"}} \
(4-6 rows of believable example data, clearly typical values), \"analysis\": \"how to process the results (graph, calculation with the equation and units)\", \
\"errors\": [\"a source of error and how to reduce it\"], \"checks\": {checks} quick questions [{{\"question\":\"...\",\"options\":[\"four options\"],\
\"answer\":0,\"why\":\"...\"}}], and \"questions\": exam-style questions on this practical worth about {marks} marks in the board's style \
[{{\"question\":\"...\",\"marks\":3,\"markscheme\":[\"one point per mark\"],\"model_answer\":\"...\"}}]."),
        _ => format!("Also \"intro\" (one or two sentences: what you'll learn), \"sections\": {secs} teaching sections, mixing \
{{\"type\":\"explain\",\"title\":\"...\",\"text\":\"2-4 short paragraphs\",\"keyterms\":[{{\"term\":\"...\",\"meaning\":\"...\"}}]}} and \
{{\"type\":\"example\",\"title\":\"Worked example\",\"question\":\"...\",\"steps\":[\"step\"],\"answer\":\"...\"}}, \
with {checks} quick check questions placed after the parts they test: {{\"type\":\"check\",\"question\":\"...\",\
\"options\":[\"four options\"],\"answer\":0,\"why\":\"why that's right\"}} (answer = index of the right option), \
and \"summary\": 3-6 key points to remember."),
    };
    (system(board, name), head + &body)
}

/// Hands-on practice (13 Dec), different for each subject: code to run, photos to take, working to check, writing to mark,
/// truth tables and circuit calculations.
fn practice_body(name: &str, minutes: u32) -> String {
    let n = match minutes { 0..=12 => 3, 13..=25 => 5, _ => 8 };
    let common = "Start easy and get harder. Everything must be correct and inside the GCSE specification.";
    match name {
        "Computer Science" => format!("This is a coding practice. Also \"tasks\": exactly {n} Python 3 challenges on this topic \
[{{\"type\":\"code\",\"title\":\"...\",\"task\":\"what the program must do, with an example\",\"starter\":\"a few lines of Python to start from (comments and input() lines)\",\
\"tests\":[{{\"input\":\"the lines typed in, separated by \\n (empty if none)\",\"expected\":\"exactly what the program prints\"}}],\
\"hint\":\"...\",\"solution\":\"a short correct Python program\"}}]. Programs read with input() and write with print() only: no files, \
no imports except math and random (and no random in tests). 2-4 tests each, and the solution must pass every test exactly. {common}"),
        "Photography" => format!("This is a photo shoot. Also \"inspiration\": one or two sentences naming a real photographer known for this \
and what to notice in their work, and \"tasks\": exactly {n} shots to take with a phone or camera at home or outside, safely \
[{{\"type\":\"photo\",\"title\":\"...\",\"brief\":\"what to photograph and how\",\"tips\":[\"camera or composition tip\"],\"ao\":\"which AQA assessment objective it builds (AO1-AO4) and how\"}}]. \
Never ask for photos of strangers or of anyone without their permission. {common}"),
        "English Language" | "English Literature" => format!("This is writing practice. Also \"tasks\": exactly {} writing tasks in the style of the exam \
[{{\"type\":\"writing\",\"title\":\"...\",\"prompt\":\"the task (include any short extract it needs, written by you, never copied)\",\
\"words\":150,\"marks\":8,\"criteria\":[\"what the top level needs\"],\"model\":\"a short model answer\"}}]. Keep extracts and model answers your own words. {common}", n.min(4)),
        "Electronics" => format!("This is electronics practice. Also \"tasks\": exactly {n} tasks mixing truth tables and calculations: \
{{\"type\":\"truth\",\"title\":\"...\",\"expression\":\"a logic expression using only A, B, C, D, AND, OR, NOT, NAND, NOR, XOR and brackets\",\
\"explain\":\"what the circuit does\"}} (the app works out the right table) and {{\"type\":\"calc\",\"question\":\"...\",\"answer\":12.5,\
\"unit\":\"V\",\"worked\":[\"step\"]}} (answer is a number). {common}"),
        _ => format!("This is step-by-step practice. Also \"tasks\": exactly {n} problems where the working matters \
[{{\"type\":\"steps\",\"question\":\"...\",\"answer\":\"final answer with units\",\"marks\":3,\"worked\":[\"each step of a full-mark method\"]}}]. {common}"),
    }
}

/// Feedback on one practice answer: working, writing, or a photo (the photo goes to the model's eyes).
pub fn feedback_prompt(board: &str, name: &str, task: &Value, answer: &str) -> (String, String) {
    let t = serde_json::to_string(task).unwrap_or_default();
    match task["type"].as_str() {
        Some("writing") => (format!("You are a fair, encouraging GCSE examiner for {board} ({name}). Mark the student's writing against the task, \
using the board's levels. Reply with ONLY JSON: {{\"level\":\"e.g. Level 3: clear\",\"marks\":N,\"out_of\":N,\"good\":[\"what works, quoting a few words\"],\
\"improve\":[\"specific things to improve\"],\"tip\":\"the one change that would gain most marks\"}}."), format!("Task: {t}\n\nStudent's writing:\n{answer}")),
        Some("photo") => (format!("You are an encouraging GCSE Photography teacher ({board}). Look carefully at the student's photo for this brief. \
Talk only about what you can actually see: composition, light, focus, viewpoint, mood. Reply with ONLY JSON: {{\"brief_met\":true,\
\"good\":[\"...\"],\"improve\":[\"...\"],\"ao\":\"which assessment objective this shows evidence for and why\",\"tip\":\"one thing to try next shoot\"}}."),
            format!("Brief: {t}")),
        _ => (format!("You are a patient GCSE {name} teacher ({board}). Check the student's working line by line against the problem. \
Lines are numbered from 1. Reply with ONLY JSON: {{\"correct\":true,\"first_wrong_line\":null,\"what_went_wrong\":\"...\",\
\"good\":[\"what they did right\"],\"tip\":\"...\"}} (first_wrong_line = the number of the first line with a mistake, or null if all right; \
correct = the final answer is right with correct working)."),
            format!("Problem: {t}\n\nStudent's working:\n{}", answer.lines().enumerate().map(|(i, l)| format!("{}: {l}", i + 1)).collect::<Vec<_>>().join("\n"))),
    }
}

/// The usual ways of writing logic, turned into the words the app understands: "Q = A·B + ¬C" -> "A AND B OR NOT C".
pub fn normalize_expression(e: &str) -> String {
    let mut t = e.trim().to_string();
    if let Some(i) = t.find('=') { if t[..i].trim().len() <= 2 { t = t[i + 1..].to_string(); } }
    let t = t.replace('·', " AND ").replace('.', " AND ").replace('&', " AND ").replace('∧', " AND ")
        .replace('+', " OR ").replace('|', " OR ").replace('∨', " OR ").replace('⊕', " XOR ")
        .replace('¬', " NOT ").replace('~', " NOT ").replace('!', " NOT ").replace('(', " ( ").replace(')', " ) ");
    t.split_whitespace().map(|w| { let u = w.to_uppercase(); if u.len() == 1 || ["AND", "OR", "NOT", "NAND", "NOR", "XOR"].contains(&u.as_str()) { u } else { w.to_string() } })
        .collect::<Vec<_>>().join(" ").replace("( ", "(").replace(" )", ")")
}

/// A logic expression from a practice task, checked to use only what the app's truth-table evaluator understands.
pub fn valid_expression(e: &str) -> bool {
    !e.trim().is_empty() && e.len() <= 120 && e.split(|c: char| c.is_whitespace() || c == '(' || c == ')').filter(|w| !w.is_empty())
        .all(|w| ["A", "B", "C", "D", "AND", "OR", "NOT", "NAND", "NOR", "XOR"].contains(&w))
}

/// The examiner's instructions for marking one answer.
pub fn mark_prompt(board: &str, name: &str, q: &Value, answer: &str) -> (String, String) {
    (format!("You are a fair but strict GCSE examiner for {board} ({name}). Mark the student's answer against the mark scheme, \
giving credit for correct ideas in different words. Reply with ONLY JSON: {{\"marks\":N,\"got\":[\"points they earned\"],\
\"missed\":[\"points they missed\"],\"tip\":\"one short tip to get full marks next time\"}}."),
     format!("Question ({} marks): {}\nMark scheme: {}\nModel answer: {}\n\nStudent's answer:\n{}", q["marks"], q["question"], q["markscheme"], q["model_answer"], answer))
}

/// Keeps a lesson safe to store and show: known kind, text fields only where expected, sensible sizes.
pub fn sanitize(mut v: Value, kind: &str) -> Option<Value> {
    let o = v.as_object_mut()?;
    if !o.get("title").map(|t| t.is_string()).unwrap_or(false) { o.insert("title".into(), "Lesson".into()); }
    let list = |o: &serde_json::Map<String, Value>, k: &str, max: usize| -> Vec<Value> {
        o.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter(|x| x.is_object()).take(max).cloned().collect()).unwrap_or_default()
    };
    match kind {
        "flashcards" => {
            let cards: Vec<Value> = list(o, "cards", 60).into_iter().filter(|c| c["front"].is_string() && c["back"].is_string()).collect();
            if cards.is_empty() { return None; }
            o.insert("cards".into(), Value::Array(cards));
        }
        "exam" => {
            let qs: Vec<Value> = list(o, "questions", 20).into_iter().filter(|q| q["question"].is_string()).map(|mut q| {
                let m = q["marks"].as_u64().unwrap_or(1).clamp(1, 12); q["marks"] = m.into(); q }).collect();
            if qs.is_empty() { return None; }
            o.insert("questions".into(), Value::Array(qs));
        }
        "practice" => {
            let tasks: Vec<Value> = list(o, "tasks", 12).into_iter().filter(|t| match t["type"].as_str() {
                Some("code") => t["task"].is_string() && t["tests"].as_array().map(|a| !a.is_empty() && a.iter().all(|x| x["expected"].is_string())).unwrap_or(false),
                Some("photo") => t["brief"].is_string(),
                Some("writing") => t["prompt"].is_string(),
                Some("steps") => t["question"].is_string(),
                Some("truth") => t["expression"].as_str().map(|e| valid_expression(&normalize_expression(e))).unwrap_or(false),
                Some("calc") => t["question"].is_string() && t["answer"].as_f64().is_some(),
                _ => false,
            }).collect();
            if tasks.is_empty() { return None; }
            let tasks: Vec<Value> = tasks.into_iter().map(|mut t| { if t["type"] == "truth" { let e = normalize_expression(t["expression"].as_str().unwrap_or("")); t["expression"] = e.into(); } t }).collect();
            o.insert("tasks".into(), Value::Array(tasks));
        }
        "practical" => {
            let method: Vec<Value> = o.get("method").and_then(|x| x.as_array()).map(|a| a.iter().filter(|x| x.is_string()).take(15).cloned().collect()).unwrap_or_default();
            if method.len() < 2 { return None; }
            o.insert("method".into(), Value::Array(method));
            let checks: Vec<Value> = list(o, "checks", 15).into_iter().filter(|c| c["question"].is_string() && c["options"].as_array().map(|a| !a.is_empty()).unwrap_or(false)).map(|mut c| {
                let n = c["options"].as_array().map(|a| a.len()).unwrap_or(1) as u64;
                if c["answer"].as_u64().unwrap_or(0) >= n { c["answer"] = 0.into(); } c }).collect();
            o.insert("checks".into(), Value::Array(checks));
            let qs: Vec<Value> = list(o, "questions", 12).into_iter().filter(|q| q["question"].is_string()).map(|mut q| {
                let m = q["marks"].as_u64().unwrap_or(1).clamp(1, 12); q["marks"] = m.into(); q }).collect();
            o.insert("questions".into(), Value::Array(qs));
        }
        _ => {
            let secs: Vec<Value> = list(o, "sections", 30).into_iter().filter(|s| matches!(s["type"].as_str(), Some("explain" | "example" | "check"))).map(|mut s| {
                if s["type"] == "check" {
                    let n = s["options"].as_array().map(|a| a.len()).unwrap_or(0);
                    let a = s["answer"].as_u64().unwrap_or(0) as usize;
                    if n == 0 { s["type"] = "explain".into(); s["text"] = s["question"].clone(); } else if a >= n { s["answer"] = 0.into(); }
                }
                s }).collect();
            if secs.is_empty() { return None; }
            o.insert("sections".into(), Value::Array(secs));
        }
    }
    o.insert("kind".into(), kind.into());
    Some(v)
}

/// The request for an explainer video: an animation (the Motion animator's JSON) that teaches the topic, with
/// pause-and-answer questions. Sent with motion::system_prompt() as the system message.
pub fn video_message(board: &str, name: &str, topic: &str) -> String {
    format!("Make an educational explainer video that TEACHES \"{topic}\" to a GCSE student studying {board} ({name}). \
This is a lesson, not an advert: 10-14 scenes in landscape, theme \"navy\", each scene teaching one idea in order, building up step by step. \
Use the blocks to show things: lists for steps and key points, counters for numbers, equations written out with units, labelled \
comparisons, and a worked example if the topic has calculations. Headlines short; put the explanation in blocks, under 20 words each. \
Give each scene enough time to read (5-8 s). Stay strictly inside the GCSE specification and be accurate: check every fact twice; \
leave out anything you are not sure of. End with a recap scene of the 3-5 key points. \
Also add \"checks\": 3 or 4 pause-and-answer questions placed through the video [{{\"after_scene\":3,\"question\":\"...\",\
\"options\":[\"four options\"],\"answer\":0,\"why\":\"why it's right\"}}] (after_scene = index of the scene, from 0, that the question comes after), \
and \"summary\": [\"3-5 key points\"]. Reply with ONLY the JSON object.")
}

/// Splits an explainer video into chapters that each end with a question. Returns (first scene, last scene, check).
pub fn video_chapters(scenes: usize, checks: &[Value]) -> Vec<(usize, usize, Option<Value>)> {
    if scenes == 0 { return vec![]; }
    let mut cs: Vec<(usize, Value)> = checks.iter().filter(|c| c["question"].is_string() && c["options"].as_array().map(|a| a.len() >= 2).unwrap_or(false))
        .map(|c| { let mut c = c.clone(); let n = c["options"].as_array().unwrap().len() as u64;
            if c["answer"].as_u64().unwrap_or(0) >= n { c["answer"] = 0.into(); }
            ((c["after_scene"].as_u64().unwrap_or(scenes as u64) as usize).min(scenes - 1), c) }).collect();
    cs.sort_by_key(|c| c.0);
    let mut out = Vec::new();
    let mut from = 0;
    for (end, c) in cs {
        if end < from { if let Some(last) = out.last_mut() { let l: &mut (usize, usize, Option<Value>) = last; if l.2.is_none() { l.2 = Some(c); } } continue; }
        out.push((from, end, Some(c)));
        from = end + 1;
    }
    if from < scenes { out.push((from, scenes - 1, None)); }
    out
}

/// Streak (days in a row with practice, counting today or yesterday) and points (10 a mark or right answer).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Stats { pub streak: u32, pub points: u64, pub today: bool }

pub fn stats(scores: &[Score], now: u64) -> Stats {
    let day = |t: u64| t / 86_400;
    let days: std::collections::BTreeSet<u64> = scores.iter().map(|s| day(s.at)).collect();
    let today = days.contains(&day(now));
    let mut d = if today { day(now) } else { day(now).saturating_sub(1) };
    let mut streak = 0;
    while days.contains(&d) { streak += 1; if d == 0 { break } d -= 1; }
    Stats { streak, points: scores.iter().map(|s| (s.got * 10.0).round() as u64).sum(), today }
}

/// One finished quiz, flashcard round or exam attempt.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Score { pub subject: String, pub topic: String, pub kind: String, pub got: f64, pub out_of: f64, pub at: u64 }

/// A topic worth revising, weakest first.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Revise { pub subject: String, pub topic: String, pub percent: u32, pub attempts: u32, pub days_ago: u64, pub why: String }

/// Topics to revise next: an average under 70%, or 70-85% and not practised for a week. Weakest first, at most `n`.
pub fn revise_next(scores: &[Score], now: u64, n: usize) -> Vec<Revise> {
    let mut by: std::collections::BTreeMap<(String, String), (f64, f64, u32, u64)> = Default::default();
    for s in scores.iter().filter(|s| s.out_of > 0.0) {
        let e = by.entry((s.subject.clone(), s.topic.trim().to_lowercase())).or_default();
        e.0 += s.got; e.1 += s.out_of; e.2 += 1; e.3 = e.3.max(s.at);
    }
    let mut out: Vec<Revise> = by.into_iter().filter_map(|((subject, topic), (got, of, attempts, last))| {
        let pct = (100.0 * got / of).round() as u32;
        let days = now.saturating_sub(last) / 86_400;
        let why = if pct < 50 { "Not secure yet".to_string() } else if pct < 70 { "Getting there".to_string() } else if pct < 85 && days >= 7 { format!("Not practised for {days} days") } else { return None };
        Some(Revise { subject, topic, percent: pct, attempts, days_ago: days, why })
    }).collect();
    out.sort_by_key(|r| (r.percent, std::cmp::Reverse(r.days_ago)));
    out.truncate(n);
    out
}

/// The part of a lesson written so far, from a reply that is still arriving (optimisation day: lessons appear section
/// by section instead of after a 1-2 minute wait). Cuts the text after the last complete object or list and closes
/// whatever is still open, so it parses. None until at least one section is complete.
pub fn partial(raw: &str, kind: &str) -> Option<Value> {
    let start = raw.find('{')?;
    let b = raw[start..].as_bytes();
    let (mut stack, mut in_str, mut esc) = (Vec::new(), false, false);
    let (mut cut, mut cut_stack): (usize, Vec<u8>) = (0, Vec::new());
    for (i, &c) in b.iter().enumerate() {
        if in_str { if esc { esc = false } else if c == b'\\' { esc = true } else if c == b'"' { in_str = false } continue; }
        match c {
            b'"' => in_str = true,
            b'{' | b'[' => stack.push(c),
            // Cut only where a whole section/card/question (or a whole list) has just finished, never inside one.
            b'}' | b']' => { stack.pop(); if !stack.is_empty() && stack.len() <= 2 { cut = i + 1; cut_stack = stack.clone(); } }
            _ => {}
        }
    }
    if cut == 0 { return None; }
    let mut text = raw[start..start + cut].to_string();
    for o in cut_stack.iter().rev() { text.push(if *o == b'{' { '}' } else { ']' }); }
    sanitize(serde_json::from_str(&text).ok()?, kind)
}

/// A lesson id: letters and digits only.
pub fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric()) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn subjects_and_prompts() {
        assert_eq!(subject("computing").unwrap().2, "OCR GCSE Computer Science (J277)");
        let (sys, user) = prompt("exam", subject("maths").unwrap().2, "Maths", "Pythagoras", 20);
        assert!(sys.contains("Edexcel") && user.contains("20 marks") && user.contains("Pythagoras"));
        assert!(prompt("flashcards", "b", "n", "t", 40).1.contains("exactly 30"));
    }

    #[test]
    fn lessons_are_cleaned() {
        let v = sanitize(json!({"sections":[{"type":"explain","text":"a"},{"type":"check","question":"q","options":["a","b"],"answer":9},{"type":"rm"}]}), "lesson").unwrap();
        let s = v["sections"].as_array().unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[1]["answer"], 0, "an impossible answer is fixed");
        assert_eq!(v["title"], "Lesson");
        assert!(sanitize(json!({"cards":[]}), "flashcards").is_none());
        let e = sanitize(json!({"questions":[{"question":"q","marks":99}]}), "exam").unwrap();
        assert_eq!(e["questions"][0]["marks"], 12);
    }

    #[test]
    fn half_written_lessons_show_what_is_done() {
        let raw = r#"{"title":"Cells","intro":"Hi","sections":[{"type":"explain","title":"A","text":"one"},{"type":"check","question":"q","options":["a","b"],"answer":1,"why":"bec"#;
        let v = partial(raw, "lesson").unwrap();
        assert_eq!(v["sections"].as_array().unwrap().len(), 1);
        assert_eq!(v["title"], "Cells");
        assert!(partial(r#"{"title":"Cells","sections":[{"type":"expl"#, "lesson").is_none());
        let done = r#"{"title":"T","sections":[{"type":"explain","text":"x"},{"type":"explain","text":"y"}],"summary":["a"]}"#;
        assert_eq!(partial(done, "lesson").unwrap()["sections"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn practicals_and_videos() {
        let (_, user) = prompt("practical", "AQA", "Combined Science", "RP4 Enzymes", 20);
        assert!(user.contains("\"method\"") && user.contains("independent"));
        assert!(sanitize(json!({"method":["one"]}), "practical").is_none());
        let p = sanitize(json!({"method":["a","b"],"checks":[{"question":"q","options":["x","y"],"answer":5}],"questions":[{"question":"q","marks":40}]}), "practical").unwrap();
        assert_eq!(p["checks"][0]["answer"], 0);
        assert_eq!(p["questions"][0]["marks"], 12);
        let q = |a: u64| json!({"after_scene":a,"question":"q","options":["a","b"],"answer":1});
        let ch = video_chapters(10, &[q(6), q(2), q(20)]);
        assert_eq!(ch.iter().map(|c| (c.0, c.1, c.2.is_some())).collect::<Vec<_>>(), vec![(0, 2, true), (3, 6, true), (7, 9, true)]);
        assert_eq!(video_chapters(5, &[]), vec![(0, 4, None)]);
    }

    #[test]
    fn practice_for_each_subject() {
        assert!(prompt("practice", "OCR", "Computer Science", "Loops", 20).1.contains("\"code\""));
        assert!(prompt("practice", "AQA", "Photography", "Light", 20).1.contains("\"photo\""));
        assert!(prompt("practice", "Edexcel", "Maths", "Surds", 10).1.contains("\"steps\""));
        assert!(prompt("practice", "AQA", "English Language", "Q5", 10).1.contains("\"writing\""));
        assert!(prompt("practice", "Eduqas", "Electronics", "Logic", 10).1.contains("\"truth\""));
        assert!(valid_expression("(A AND B) OR NOT C") && !valid_expression("A; rm") && !valid_expression("E OR A"));
        assert_eq!(normalize_expression("Q = A·B + ¬C"), "A AND B OR NOT C");
        assert_eq!(normalize_expression("not (a and b)"), "NOT (A AND B)");
        assert!(valid_expression(&normalize_expression("Q = (A ⊕ B)")));
        let v = sanitize(json!({"tasks":[{"type":"truth","expression":"A XOR B"},{"type":"truth","expression":"import os"},
            {"type":"code","task":"t","tests":[{"input":"","expected":"1"}]},{"type":"calc","question":"q","answer":"x"}]}), "practice").unwrap();
        assert_eq!(v["tasks"].as_array().unwrap().len(), 2);
        assert!(sanitize(json!({"tasks":[]}), "practice").is_none());
        let (_, u) = feedback_prompt("b", "Maths", &json!({"type":"steps","question":"q"}), "x = 2\nx = 3");
        assert!(u.contains("1: x = 2") && u.contains("2: x = 3"));
    }

    #[test]
    fn streaks_and_points() {
        let day = 86_400;
        let s = |d: u64, got: f64| Score { subject: "s".into(), topic: "t".into(), kind: "lesson".into(), got, out_of: 10.0, at: d * day + 100 };
        let st = stats(&[s(10, 5.0), s(11, 3.0), s(12, 2.0), s(8, 1.0)], 12 * day + 500);
        assert_eq!((st.streak, st.points, st.today), (3, 110, true));
        assert_eq!(stats(&[s(10, 5.0), s(11, 3.0)], 12 * day + 500).streak, 2, "yesterday still counts");
        assert_eq!(stats(&[s(5, 1.0)], 12 * day).streak, 0);
    }

    #[test]
    fn weakest_topics_come_first() {
        let day = 86_400;
        let s = |t: &str, got: f64, at: u64| Score { subject: "science".into(), topic: t.into(), kind: "lesson".into(), got, out_of: 10.0, at };
        let scores = vec![s("Cells", 3.0, 10 * day), s("Cells", 5.0, 11 * day), s("Atoms", 9.0, 11 * day), s("Forces", 8.0, 1 * day), s("Waves", 6.5, 11 * day)];
        let r = revise_next(&scores, 12 * day, 5);
        assert_eq!(r.iter().map(|x| x.topic.as_str()).collect::<Vec<_>>(), vec!["cells", "waves", "forces"]);
        assert_eq!(r[0].percent, 40);
        assert!(r[2].why.contains("11 days"));
    }
}

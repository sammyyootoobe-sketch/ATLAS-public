//! The ATLAS engine: ties the organisation, Safety Core, store and model
//! together, and runs the first end-to-end workflow:
//!
//! Owner prompt → Planning drafts a plan (model) → task + acceptance criteria →
//! Safety Core check → Owner approval → file written inside projects/ →
//! Quality Assurance verifies every criterion with evidence → task complete.
//! Every step is written to the hash-chained audit trail.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use crate::eval::{EvalRun, PROMOTION_PASS_RATE};
use crate::model::{ModelProvider, AUTHOR_PREFIX};
use crate::models::{check_hot_budget, probe_hardware, Hardware, ModelRecord, ModelSpec, ResourceState};
use crate::safety::{Capability, Decision, SafetyCore, SystemState};
use crate::store::{Approval, AuditEntry, Message, Store, Task};
use crate::{AtlasError, Result};

pub struct Engine {
    store: Store,
    safety: SafetyCore,
    model: std::sync::Arc<dyn ModelProvider>,
    data_root: PathBuf,
    fast_root: PathBuf,
    memory: Option<crate::memory::Embedder>,
    /// Incognito (Owner, 8 Dec): while Some, chats live only here, in memory, and nothing is written
    /// to the database, memory or safety log. Turning incognito off drops them.
    incog: std::sync::Mutex<Option<Vec<Message>>>,
}

/// One ATLAS chat in the list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatInfo { pub channel: String, pub title: String, pub updated: String, pub count: i64 }

/// The ATLAS chat ("atlas") or one of the separate ATLAS chats ("atlas~<id>").
pub fn is_atlas(channel: &str) -> bool {
    channel == "atlas" || channel.strip_prefix("atlas~").is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// A chat's name from its first message: the first line, cut to about 40 characters at a word.
fn chat_title_from(first: &str) -> String {
    let line = first.lines().next().unwrap_or("").trim();
    if line.is_empty() { return "New chat".into(); }
    if line.chars().count() <= 40 { return line.to_string(); }
    let cut: String = line.chars().take(40).collect();
    format!("{}…", cut.rsplit_once(' ').map(|(a, _)| a).unwrap_or(&cut))
}

/// Incognito message ids start far above the database's, so the two never clash.
const INCOG_ID_BASE: i64 = 1 << 50;

/// Folders on the fast NVMe drive: speed matters, contents can be rebuilt or
/// re-downloaded after a Windows reinstall.
pub const FAST_DIRS: [&str; 5] = ["models", "cache", "temp", "sandbox", "index"];
/// Folders on the data drive: the source of truth that must survive a reinstall.
pub const DATA_DIRS: [&str; 4] = ["system", "projects", "logs", "backups"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Overview {
    pub state: SystemState,
    pub model: String,
    pub model_is_stub: bool,
    pub data_root: String,
    pub fast_root: String,
    pub pending_approvals: usize,
    pub active_tasks: usize,
    pub audit_intact: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitOutcome {
    pub task_id: Option<i64>,
    pub approval_id: Option<i64>,
    pub note: String,
}

/// What happens after a message is saved: it's already done, or a chat reply still has to be written.
pub enum ChatStep { Done(SubmitOutcome), Reply(ChatJob) }

/// A chat reply ready to be written by the model, without needing the engine.
pub struct ChatJob {
    model: std::sync::Arc<dyn ModelProvider>,
    channel: String,
    speaker: String,
    owner_msg: i64,
    text: String,
    system: String,
    history: Vec<(String, String)>,
    opts: crate::model::ReplyOpts,
}

impl ChatJob {
    pub fn run(&self, on_text: &mut dyn FnMut(&str)) -> Result<String> {
        self.model.reply_stream_with(&self.system, &self.history, &self.text, self.opts, on_text)
    }
    /// Adds material for the model only (web results): the saved message stays as the Owner wrote it.
    pub fn add_material(&mut self, extra: &str) { self.text.push_str(extra); }
    /// The Owner's message as sent to the model.
    pub fn text(&self) -> &str { &self.text }
    /// Who is answering (an office id, or "atlas").
    pub fn speaker(&self) -> &str { &self.speaker }
    /// The system prompt and the conversation so far, for a reply written by another model
    /// (ATLAS's eyes, when you attach a picture).
    pub fn parts(&self) -> (&str, &[(String, String)]) { (&self.system, &self.history) }
}

impl Engine {
    /// `data_root`: durable data (database, projects, logs, backups).
    /// `fast_root`: NVMe storage for models, caches, temp files, sandboxes, indexes.
    pub fn open(data_root: impl Into<PathBuf>, fast_root: impl Into<PathBuf>, model: Box<dyn ModelProvider>) -> Result<Self> {
        let data_root: PathBuf = data_root.into();
        let fast_root: PathBuf = fast_root.into();
        if !data_root.is_absolute() || !fast_root.is_absolute() {
            return Err(AtlasError::Invalid("storage roots must be absolute paths".into()));
        }
        for d in DATA_DIRS {
            std::fs::create_dir_all(data_root.join(d))?;
        }
        for d in FAST_DIRS {
            std::fs::create_dir_all(fast_root.join(d))?;
        }
        let store = Store::open(&data_root.join("system").join("atlas.db"))?;
        let safety = SafetyCore::new(&data_root);
        let e = Self { store, safety, model: std::sync::Arc::from(model), data_root, fast_root, memory: None, incog: std::sync::Mutex::new(None) };
        if e.store.get_kv("initialised")?.is_none() {
            e.store.set_kv("initialised", "1")?;
            e.store.set_kv("system_state", "running")?;
            e.store.audit("system", "atlas.initialised", &format!("data root {} / fast root {}", e.data_root.display(), e.fast_root.display()))?;
        }
        e.store.audit("system", "atlas.started", &format!("model: {}", e.model.name()))?;
        Ok(e)
    }

    // ---------------- state & emergency controls ----------------
    pub fn state(&self) -> Result<SystemState> {
        Ok(self.store.get_kv("system_state")?.and_then(|s| SystemState::parse(&s)).unwrap_or(SystemState::Running))
    }

    /// Only the Owner calls this (the UI exposes it behind hold-to-confirm).
    pub fn set_state(&self, new: SystemState) -> Result<SystemState> {
        let old = self.state()?;
        if old == new {
            return Ok(new);
        }
        self.store.set_kv("system_state", new.as_str())?;
        self.log("owner", "safety.state_change", &format!("{} -> {}", old.as_str(), new.as_str()))?;
        Ok(new)
    }

    /// Council step 1: save the Owner's question. Returns a note instead if ATLAS isn't running.
    pub fn council_open(&self, question: &str) -> Result<Option<String>> {
        let q = question.trim();
        if q.is_empty() { return Err(AtlasError::Invalid("empty question".into())); }
        if q.len() > 4000 { return Err(AtlasError::Invalid("question too long (4000 characters max)".into())); }
        self.add_msg(crate::council::CHANNEL, "owner", q)?;
        self.log("owner", "council.convened", &truncate(q, 200))?;
        let state = self.state()?;
        if state != SystemState::Running {
            let note = format!("ATLAS is {}. The Council won't meet until you resume.", state.as_str());
            self.add_msg(crate::council::CHANNEL, "system", &note)?;
            return Ok(Some(note));
        }
        Ok(None)
    }

    /// What ATLAS remembers that's relevant to a Council question (empty if memory is off).
    pub fn council_context(&self, question: &str) -> String {
        let Some(m) = &self.memory else { return String::new() };
        let Ok(q) = m.embed_query(question) else { return String::new() };
        match self.store.search_memory(&q, crate::memory::RECALL_K, &[]) {
            Ok(hits) if !hits.is_empty() => {
                let refs: Vec<String> = hits.iter().map(|h| format!("{} ({:.2})", h.r#ref, h.score)).collect();
                let _ = self.log("memory", "memory.recall", &format!("council: {}", refs.join(", ")));
                crate::memory::as_context(&hits)
            }
            _ => String::new(),
        }
    }

    /// Council step 2: record one member's vote (call once per seat, in order).
    pub fn council_opinion(&self, seat: &crate::council::Seat, raw: std::result::Result<String, String>) -> Result<crate::council::Opinion> {
        let op = match raw {
            Ok(text) => crate::council::parse_opinion(seat.id, &text),
            Err(e) => crate::council::Opinion { seat: seat.id.into(), vote: crate::org::Vote::Abstain, reason: format!("Couldn't take part: {e}") },
        };
        let word = crate::council::vote_word(op.vote);
        self.add_msg(crate::council::CHANNEL, &format!("council-{}", seat.id), &format!("{word}: {}", op.reason))?;
        self.log(&format!("council-{}", seat.id), "council.vote", &format!("{word} by {}", seat.model))?;
        Ok(op)
    }

    /// Council step 3: apply the 3/3 rule and post the result.
    pub fn council_close(&self, question: &str, opinions: &[crate::council::Opinion]) -> Result<String> {
        let (outcome, text) = crate::council::verdict(opinions);
        let m = self.add_msg(crate::council::CHANNEL, "council", &text)?;
        let summary = opinions.iter().map(|o| format!("{} {}", o.seat, crate::council::vote_word(o.vote))).collect::<Vec<_>>().join(", ");
        self.log("council", "council.ruling", &format!("{outcome:?} ({summary})"))?;
        self.remember("council", &format!("msg:{m}"), &format!("Council on \"{}\": {text} Votes: {summary}", truncate(question, 200)));
        Ok(text)
    }

    /// The most recent ATLAS picture in the Visual Design chat (what "Edit:" changes).
    pub fn last_image(&self) -> Result<Option<String>> {
        let msgs = self.msgs(crate::images::CHANNEL)?;
        Ok(crate::images::last_marker(msgs.iter().filter(|m| m.author == crate::images::CHANNEL).map(|m| m.text.as_str())))
    }

    /// A picture asked for in the ATLAS chat goes to Visual Design, because the chat model can't draw
    /// (Owner's test, 8 Dec). Step 1: note it in the chat. Returns the id to look for the answer after.
    pub fn picture_handoff(&self, channel: &str, text: &str) -> Result<i64> {
        let id = self.add_msg(channel, "owner", text.trim())?;
        self.log("owner", "prompt.submitted", &format!("[{channel}] {}", truncate(text, 200)))?;
        self.add_msg(channel, "atlas", "Passed to Visual Design. The result will appear here and in Visual Design.")?;
        Ok(id)
    }

    /// Saves a message as `author` (used by Motion for the Owner's request and the animation).
    pub fn post(&self, channel: &str, author: &str, text: &str) -> Result<i64> {
        if author == "owner" { self.log("owner", "prompt.submitted", &format!("[{channel}] {}", truncate(text, 200)))?; }
        self.add_msg(channel, author, text)
    }

    /// The newest animation in this chat's last 12 messages, so "make it slower" changes it.
    /// This chat's last result was a picture or clip from Visual Design (so "make it night" is about it).
    pub fn last_was_picture(&self, channel: &str) -> bool {
        self.msgs(channel).ok().map(|m| m.iter().rev().take(4).any(|m| m.text.contains("[[image:"))).unwrap_or(false)
    }

    pub fn last_motion(&self, channel: &str) -> Option<String> {
        self.msgs(channel).ok()?.iter().rev().take(12).find_map(|m| {
            let i = m.text.find("[[motion:")? + "[[motion:".len();
            let rest = &m.text[i..];
            Some(rest[..rest.find("]]")?].to_string())
        })
    }

    /// A note from ATLAS in a chat (e.g. where a clip will appear).
    pub fn chat_note(&self, channel: &str, text: &str) -> Result<()> {
        self.add_msg(channel, "system", text)?;
        Ok(())
    }

    /// Step 2: copy Visual Design's answer (the picture, or why there isn't one) back into the chat.
    pub fn picture_handoff_done(&self, channel: &str, since: i64, error: Option<&str>) -> Result<String> {
        let ch = crate::images::CHANNEL;
        let answer = self.msgs(ch)?.into_iter().rev().find(|m| m.id > since && m.author != "owner");
        let (who, text) = match (answer, error) {
            (Some(m), _) if m.text.contains("[[image:") => (ch, m.text),
            (_, Some(e)) => ("system", format!("Visual Design couldn't draw it: {e}")),
            (Some(m), None) => ("system", m.text),
            (None, None) => ("system", "Visual Design didn't send a picture back.".to_string()),
        };
        self.add_msg(channel, who, &text)?;
        Ok(text)
    }

    /// Visual Design step 1: save the request. Returns a note instead if ATLAS isn't running or the
    /// request is refused (no sexual images, ever).
    pub fn image_open(&self, prompt: &str) -> Result<Option<String>> {
        let p = prompt.trim();
        if p.is_empty() { return Err(AtlasError::Invalid("empty picture description".into())); }
        if p.len() > 2000 { return Err(AtlasError::Invalid("description too long (2000 characters max)".into())); }
        let ch = crate::images::CHANNEL;
        self.add_msg(ch, "owner", p)?;
        self.log("owner", "image.requested", &truncate(p, 200))?;
        let state = self.state()?;
        if state != SystemState::Running {
            let note = format!("ATLAS is {}. Nothing will be drawn until you resume.", state.as_str());
            self.add_msg(ch, "system", &note)?;
            return Ok(Some(note));
        }
        if let Err(why) = crate::images::check_prompt(p) {
            self.add_msg(ch, "system", &why)?;
            self.log("safety-core", "image.refused", &truncate(p, 200))?;
            return Ok(Some(why));
        }
        let needs_picture = match crate::images::parse(p) {
            crate::images::Job::Edit(i) => Some(("Slow edit", "make it night time", i)),
            crate::images::Job::QuickEdit(i) => Some(("Edit", "add snow to the fields", i)),
            crate::images::Job::Animate(i) => Some(("Animate", "the mist drifts and the camera slowly pushes in", i)),
            crate::images::Job::SlowAnimate(i) => Some(("Slow animate", "the mist drifts and the camera slowly pushes in", i)),
            crate::images::Job::Draw(_) | crate::images::Job::Video(_) => None,
        };
        if let Some((word, example, instruction)) = needs_picture {
            let note = if instruction.is_empty() { Some(format!("Say what should happen after \"{word}:\", e.g. \"{word}: {example}\"."))
            } else if self.last_image()?.is_none() { Some(format!("There's no picture yet. Describe one first, then start a message with \"{word}:\"."))
            } else { None };
            if let Some(n) = note { self.add_msg(ch, "system", &n)?; return Ok(Some(n)); }
        }
        Ok(None)
    }

    /// Visual Design step 2: post the picture (or what went wrong) and audit it.
    /// What the latest picture shows: the request that drew it plus any edits since, oldest first.
    pub fn last_image_story(&self) -> Result<Option<String>> {
        let ch = crate::images::CHANNEL;
        let msgs = self.msgs(ch)?;
        let Some(i) = msgs.iter().rposition(|m| m.author == ch && m.text.contains("[[image:")) else { return Ok(None) };
        let mut parts: Vec<String> = Vec::new();
        for m in msgs[..i].iter().rev().filter(|m| m.author == "owner") {
            match crate::images::parse(&m.text) {
                crate::images::Job::Animate(_) | crate::images::Job::SlowAnimate(_) => continue,
                crate::images::Job::Edit(x) | crate::images::Job::QuickEdit(x) => { parts.push(format!("then changed: {x}")); if parts.len() >= 4 { break } }
                crate::images::Job::Draw(x) | crate::images::Job::Video(x) => { parts.push(x); break }
            }
        }
        parts.reverse();
        Ok((!parts.is_empty()).then(|| parts.join("; ")))
    }

    /// Video Production Office: the director writes one Wan prompt per 5-second piece. Needs the main model;
    /// if it isn't usable the Owner's own words are used for every piece.
    pub fn direct_clip(&self, motion: &str, pieces: u32) -> Vec<String> {
        let picture = self.last_image_story().ok().flatten().unwrap_or_else(|| "(not known)".into());
        let user = format!("Picture: {picture}\nRequest: {motion}\nSegments: {pieces}");
        let shots = self.model.reply(&crate::images::director_system_prompt(pieces), &[], &user).ok()
            .and_then(|r| crate::images::parse_shots(&r, pieces));
        match shots {
            Some(v) => { let _ = self.log("video", "video.directed", &format!("{} shot(s) by {}: {}", v.len(), self.model.name(), truncate(&v.join(" | "), 300))); v }
            None => { let _ = self.log("video", "video.director_fallback", &truncate(motion, 200)); vec![motion.to_string(); pieces as usize] }
        }
    }

    /// A note from Visual Design about a clip (cancelled, couldn't start). Audited.
    pub fn video_note(&self, text: &str) -> Result<()> {
        self.add_msg(crate::images::CHANNEL, "system", text)?;
        self.log("video", "video.note", &truncate(text, 200))?;
        Ok(())
    }

    pub fn image_done(&self, prompt: &str, result: std::result::Result<crate::images::Image, String>) -> Result<String> {
        self.image_done_with(prompt, result, None)
    }

    /// Same, with extra lines under the picture or clip (e.g. the director's shot list).
    pub fn image_done_with(&self, prompt: &str, result: std::result::Result<crate::images::Image, String>, notes: Option<&str>) -> Result<String> {
        let ch = crate::images::CHANNEL;
        let text = match result {
            Ok(img) => {
                self.log(ch, "image.generated", &format!("{} seed {} in {:.0} s -> {}", img.model, img.seed, img.seconds, img.file))?;
                let mut t = format!("{}\n{} · {:.0} s · seed {}", crate::images::marker(&img.file), img.model, img.seconds, img.seed);
                if let Some(n) = notes { t.push_str("\n"); t.push_str(n); }
                let m = self.add_msg(ch, ch, &t)?;
                self.remember("chat/visual", &format!("msg:{m}"), &format!("Visual Design made a picture of: {}", truncate(prompt, 300)));
                return Ok(t);
            }
            Err(e) => { self.log(ch, "image.failed", &truncate(&e, 300))?; format!("I couldn't make that picture: {e}") }
        };
        self.add_msg(ch, "system", &text)?;
        Ok(text)
    }

    // ---------------- projects (the Owner's own planning; every change is audited) ----------------
    pub fn projects(&self, include_archived: bool) -> Result<Vec<crate::projects::Project>> {
        self.store.projects(include_archived, &crate::projects::today())
    }
    /// The Planning Office suggests tasks for a goal. Nothing is saved: the Owner accepts or discards.
    pub fn draft_project(&self, goal: &str) -> Result<Vec<crate::projects::DraftTask>> {
        let goal = goal.trim();
        if goal.is_empty() || goal.len() > 2000 { return Err(AtlasError::Invalid("describe the goal (up to 2000 characters)".into())); }
        if self.state()? != SystemState::Running { return Err(AtlasError::Invalid(format!("ATLAS is {}; the Planning Office won't work until you resume", self.state()?.as_str()))); }
        if self.model.is_stub() { return Err(AtlasError::Invalid("no AI model is connected".into())); }
        let answer = self.model.reply(&crate::projects::plan_system_prompt(), &[], goal)?;
        let tasks = crate::projects::parse_plan(&answer)?;
        self.log("planning", "project.plan.drafted", &format!("{} tasks by {} for: {}", tasks.len(), self.model.name(), truncate(goal, 160)))?;
        Ok(tasks)
    }

    pub fn create_project(&self, name: &str, goal: &str, deadline: Option<&str>) -> Result<i64> {
        let id = self.store.create_project(name, goal, deadline)?;
        self.log("owner", "project.created", &format!("#{id} {}", truncate(name, 120)))?;
        Ok(id)
    }
    pub fn add_project_item(&self, project: i64, title: &str, office: Option<&str>, deadline: Option<&str>, depends_on: &[i64]) -> Result<i64> {
        let id = self.store.add_item(project, title, office, deadline, depends_on)?;
        self.log("owner", "project.task.added", &format!("project #{project} task #{id} {} (office {}, needs {:?})", truncate(title, 120), office.unwrap_or("-"), depends_on))?;
        Ok(id)
    }
    pub fn set_project_item_done(&self, id: i64, done: bool) -> Result<()> {
        self.store.set_item_done(id, done)?;
        self.log("owner", if done { "project.task.done" } else { "project.task.reopened" }, &format!("task #{id}"))?;
        Ok(())
    }
    pub fn delete_project_item(&self, id: i64) -> Result<()> {
        self.store.delete_item(id)?;
        self.log("owner", "project.task.removed", &format!("task #{id}"))?;
        Ok(())
    }
    pub fn archive_project(&self, id: i64, archived: bool) -> Result<()> {
        self.store.archive_project(id, archived)?;
        self.log("owner", if archived { "project.archived" } else { "project.restored" }, &format!("project #{id}"))?;
        Ok(())
    }

    /// Backs up the database into each folder (first one is made and checked, the rest are copies, each checked).
    pub fn backup(&self, actor: &str, folders: &[std::path::PathBuf]) -> Result<Vec<(crate::backup::BackupInfo, crate::backup::BackupCheck)>> {
        // Audit first so the backup contains the record of its own making.
        self.log(actor, "backup.started", &format!("{} folder(s)", folders.len()))?;
        match crate::backup::backup_now(&self.store, folders) {
            Ok(out) => {
                let where_ = out.iter().map(|(b, _)| format!("{}\\{}", b.folder, b.name)).collect::<Vec<_>>().join(", ");
                let missed = folders.len() - out.len();
                self.log(actor, "backup.created", &format!("{where_}{}", if missed > 0 { format!(" ({missed} folder(s) unreachable)") } else { String::new() }))?;
                Ok(out)
            }
            Err(e) => { let _ = self.log(actor, "backup.failed", &e.to_string()); Err(e) }
        }
    }

    /// Record an event in the audit trail (used by the app's model manager).
    pub fn audit_note(&self, actor: &str, action: &str, detail: &str) -> Result<()> {
        self.log(actor, action, detail).map(|_| ())
    }

    /// Turn on Knowledge Vault memory (a local embeddings endpoint).
    pub fn set_memory(&mut self, endpoint: &str) -> Result<()> {
        crate::models::validate_endpoint(endpoint)?;
        self.memory = Some(crate::memory::Embedder { endpoint: endpoint.to_string() });
        self.log("system", "memory.connected", endpoint)?;
        Ok(())
    }

    /// Saves text to memory (skipped silently if memory is off or unreachable).
    fn remember(&self, source: &str, r#ref: &str, text: &str) {
        if self.incognito() { return; }
        let Some(m) = &self.memory else { return };
        if self.store.is_indexed(r#ref).unwrap_or(true) { return; }
        let chunks = crate::memory::chunk(text);
        if let Ok(embs) = m.embed(&chunks) {
            for (c, e) in chunks.iter().zip(embs) { let _ = self.store.add_memory(source, r#ref, c, &e); }
        }
    }

    /// Indexes anything not yet in memory: all chat messages and saved project files.
    /// Returns how many items were added.
    pub fn backfill_memory(&self) -> Result<usize> {
        if self.memory.is_none() { return Ok(0); }
        let mut n = 0;
        let msgs: Vec<crate::store::Message> = {
            let mut st = self.store.conn.prepare("SELECT id,channel,author,text,created_at FROM messages WHERE author!='system' ORDER BY id")?;
            let rows = st.query_map([], |r| Ok(crate::store::Message { id: r.get(0)?, channel: r.get(1)?, author: r.get(2)?, text: r.get(3)?, created_at: r.get(4)? }))?;
            rows.filter_map(|x| x.ok()).collect()
        };
        for m in msgs {
            let r = format!("msg:{}", m.id);
            if !self.store.is_indexed(&r)? { self.remember(&format!("chat/{}", m.channel), &r, &format!("{}: {}", m.author, m.text)); n += 1; }
        }
        for t in self.store.tasks()? {
            if let Some(p) = &t.output_path {
                let r = format!("file:{p}");
                if !self.store.is_indexed(&r)? { if let Ok(body) = std::fs::read_to_string(p) { self.remember("file", &r, &body); n += 1; } }
            }
        }
        if n > 0 { self.log("system", "memory.indexed", &format!("{n} items, {} chunks total", self.store.memory_count()?))?; }
        Ok(n)
    }

    pub fn memory_count(&self) -> Result<i64> { self.store.memory_count() }

    // ---------------- separate ATLAS chats (Owner, 8 Dec) ----------------

    /// The ATLAS chats, newest first. Each is its own channel, "atlas~<id>"; the old single chat
    /// ("atlas") is listed as "Earlier chat". In incognito, only that session's chats.
    pub fn chats(&self) -> Result<Vec<ChatInfo>> {
        let raw: Vec<(String, String, String, i64)> = match self.incog.lock().ok().and_then(|g| g.clone()) {
            Some(v) => {
                let mut seen: Vec<String> = Vec::new();
                for m in v.iter().rev() { if is_atlas(&m.channel) && !seen.contains(&m.channel) { seen.push(m.channel.clone()); } }
                seen.into_iter().map(|c| {
                    let ms: Vec<&Message> = v.iter().filter(|m| m.channel == c).collect();
                    let first = ms.iter().find(|m| m.author == "owner").map(|m| m.text.clone()).unwrap_or_default();
                    (c, first, ms.last().map(|m| m.created_at.clone()).unwrap_or_default(), ms.len() as i64)
                }).collect()
            }
            None => self.store.chat_threads("atlas")?,
        };
        Ok(raw.into_iter().map(|(channel, first, updated, count)| {
            let saved = self.store.get_kv(&format!("chat_title:{channel}")).ok().flatten().filter(|s| !s.is_empty());
            let title = saved.unwrap_or_else(|| if channel == "atlas" { "Earlier chat".into() } else { chat_title_from(&first) });
            ChatInfo { channel, title, updated, count }
        }).collect())
    }

    pub fn rename_chat(&self, channel: &str, title: &str) -> Result<()> {
        if !is_atlas(channel) { return Err(AtlasError::Invalid("not an ATLAS chat".into())); }
        self.refuse_in_incognito("renaming chats")?;
        let t: String = title.trim().chars().take(60).collect();
        if t.is_empty() { return Err(AtlasError::Invalid("the name is empty".into())); }
        self.store.set_kv(&format!("chat_title:{channel}"), &t)
    }

    /// Deletes a chat for good: its messages and what memory learned from them. The safety log keeps
    /// only that a chat was deleted, never what was in it.
    pub fn delete_chat(&self, channel: &str) -> Result<usize> {
        if !is_atlas(channel) { return Err(AtlasError::Invalid("only ATLAS chats can be deleted".into())); }
        if let Ok(mut g) = self.incog.lock() {
            if let Some(v) = g.as_mut() { let n = v.len(); v.retain(|m| m.channel != channel); return Ok(n - v.len()); }
        }
        let n = self.store.delete_chat(channel)?;
        let _ = self.store.set_kv(&format!("chat_title:{channel}"), "");
        self.log("owner", "chat.deleted", &format!("{n} messages"))?;
        Ok(n)
    }

    // ---------------- incognito ----------------

    pub fn incognito(&self) -> bool { self.incog.lock().map(|g| g.is_some()).unwrap_or(false) }

    /// Turns incognito on (chats kept in memory only) or off (they are dropped). Nothing is logged:
    /// the Owner chose that incognito leaves no trace (8 Dec). Pictures follow via images::set_incognito.
    pub fn set_incognito(&self, on: bool) {
        if let Ok(mut g) = self.incog.lock() { *g = if on { Some(Vec::new()) } else { None }; }
        crate::images::set_incognito(on);
    }

    /// Adds a chat message: to memory in incognito, else to the database.
    /// A photo the Owner attached to an edit or animate request (13 Dec) becomes the "last picture" in
    /// Visual Design, so "Edit: make it Christmassy" works on their own photo, not only ATLAS's pictures.
    pub fn add_photo(&self, marker: &str) -> Result<i64> {
        self.add_msg(crate::images::CHANNEL, crate::images::CHANNEL, &format!("Your photo\n[[image:{marker}]]"))
    }

    fn add_msg(&self, channel: &str, author: &str, text: &str) -> Result<i64> {
        if let Ok(mut g) = self.incog.lock() {
            if let Some(v) = g.as_mut() {
                let id = INCOG_ID_BASE + v.len() as i64;
                v.push(Message { id, channel: channel.into(), author: author.into(), text: text.into(), created_at: crate::store::now() });
                return Ok(id);
            }
        }
        self.store.add_message(channel, author, text)
    }

    /// A chat's messages: incognito's own while it's on (none of the saved ones).
    fn msgs(&self, channel: &str) -> Result<Vec<Message>> {
        if let Ok(g) = self.incog.lock() {
            if let Some(v) = g.as_ref() { return Ok(v.iter().filter(|m| m.channel == channel).cloned().collect()); }
        }
        self.store.messages(channel)
    }

    /// The safety log; records nothing in incognito (Owner's choice).
    fn log(&self, actor: &str, action: &str, detail: &str) -> Result<()> {
        if self.incognito() { return Ok(()); }
        self.store.audit(actor, action, detail).map(|_| ())
    }

    /// Anything that changes the PC is refused in incognito, so nothing unlogged can touch your files.
    pub fn refuse_in_incognito(&self, what: &str) -> Result<()> {
        if self.incognito() { return Err(AtlasError::Invalid(format!("Incognito is on, so {what} is switched off. Turn incognito off first."))); }
        Ok(())
    }

    /// The chat model, for work done without holding the engine (choosing an office).
    pub fn model_handle(&self) -> std::sync::Arc<dyn ModelProvider> { self.model.clone() }

    /// How long a kind of request usually takes, in seconds, for the progress bar. Learned from
    /// ATLAS's own timings; a first guess until there are some.
    pub fn estimate(&self, kind: &str) -> f64 {
        self.store.get_kv(&format!("estimate:{kind}")).ok().flatten().and_then(|v| v.parse().ok()).unwrap_or_else(|| crate::ask::default_estimate(kind))
    }

    /// Learns from one more timing (a moving average, so one slow run doesn't throw it off).
    pub fn record_time(&self, kind: &str, secs: f64) -> Result<()> {
        if !secs.is_finite() || secs <= 0.0 || self.incognito() { return Ok(()); }
        let key = format!("estimate:{kind}");
        let next = match self.store.get_kv(&key)?.and_then(|v| v.parse::<f64>().ok()) { Some(old) => old * 0.7 + secs * 0.3, None => secs };
        self.store.set_kv(&key, &format!("{next:.2}"))
    }

    /// Swap the model (e.g. once the local model server is ready).
    pub fn set_model(&mut self, model: Box<dyn ModelProvider>) -> Result<()> {
        self.log("model-resource-manager", "model.connected", &format!("{} -> {}", self.model.name(), model.name()))?;
        self.model = std::sync::Arc::from(model);
        Ok(())
    }

    pub fn overview(&self) -> Result<Overview> {
        let approvals = self.store.approvals()?;
        let tasks = self.store.tasks()?;
        Ok(Overview {
            state: self.state()?,
            model: self.model.name().into(),
            model_is_stub: self.model.is_stub(),
            data_root: self.data_root.display().to_string(),
            fast_root: self.fast_root.display().to_string(),
            pending_approvals: approvals.iter().filter(|a| a.state == "pending").count(),
            active_tasks: tasks.iter().filter(|t| !matches!(t.status.as_str(), "complete" | "rejected")).count(),
            audit_intact: self.store.verify_audit()?.is_none(),
        })
    }

    // ---------------- workflow ----------------
    pub fn submit_prompt(&self, channel: &str, text: &str) -> Result<SubmitOutcome> {
        self.submit_prompt_streaming(channel, text, &mut |_| {})
    }

    /// Same as `submit_prompt`, calling `on_text` with each piece of a chat reply as it's written.
    pub fn submit_prompt_streaming(&self, channel: &str, text: &str, on_text: &mut dyn FnMut(&str)) -> Result<SubmitOutcome> {
        match self.chat_prepare(channel, text)? {
            ChatStep::Done(o) => Ok(o),
            ChatStep::Reply(job) => { let answer = job.run(on_text); self.chat_finish(&job, answer) }
        }
    }

    /// Step 1 of a message: save it, and either do the work now (documents, paused ATLAS) or get a chat
    /// reply ready. The app runs the reply (`ChatJob::run`) without holding the engine, so the rest of
    /// ATLAS keeps answering while the model writes (8 Dec: status checks waited ~6 s behind each reply).
    pub fn chat_prepare(&self, channel: &str, text: &str) -> Result<ChatStep> {
        self.chat_prepare_with(channel, text, None, &crate::ask::AskOpts::default())
    }

    /// `chat_prepare` with the box's settings. `office`: the office ATLAS picked (or the Owner chose
    /// with "Redo with…") to answer in this chat; None means the chat's own voice.
    pub fn chat_prepare_with(&self, channel: &str, text: &str, office: Option<&str>, opts: &crate::ask::AskOpts) -> Result<ChatStep> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AtlasError::Invalid("empty prompt".into()));
        }
        if text.len() > 8000 {
            return Err(AtlasError::Invalid("prompt too long (8000 characters max)".into()));
        }
        let owner_msg = self.add_msg(channel, "owner", text)?;
        self.log("owner", "prompt.submitted", &format!("[{channel}] {}", truncate(text, 200)))?;

        let state = self.state()?;
        if state != SystemState::Running {
            let note = format!("ATLAS is {}. Your message is saved; nothing will run until you resume.", state.as_str());
            self.add_msg(channel, "system", &note)?;
            return Ok(ChatStep::Done(SubmitOutcome { task_id: None, approval_id: None, note }));
        }

        // Requests for a document start the Planning workflow; everything else is a conversation.
        let office = office.filter(|o| crate::org::find(o).is_some());
        // A message with an attached picture is always a question about the picture, never a document.
        let wants_work = !text.contains("[[image:") && (is_atlas(channel) || channel == "planning") && matches!(office, None | Some("planning")) && is_work_request(text);
        if wants_work { return self.run_work(channel, text, state, opts.strict()).map(ChatStep::Done); }
        {
            let base = if is_atlas(channel) { "atlas" } else { channel };
            let speaker = office.unwrap_or(base);
            if let Some(o) = office { self.log("atlas", "chat.routed", &format!("[{channel}] -> {o}"))?; }
            let history: Vec<(String, String)> = self.msgs(channel)?.into_iter()
                .filter(|m| m.author != "system").rev().skip(1).take(12).collect::<Vec<_>>().into_iter().rev()
                .map(|m| (m.author, without_markers(&m.text))).collect();
            // Recall relevant memory, leaving out what's already in this conversation.
            let mut system = persona(office.unwrap_or(base));
            // Incognito: old memories aren't used either.
            if let Some(m) = self.memory.as_ref().filter(|_| !self.incognito()) {
                let recent: Vec<String> = self.msgs(channel)?.iter().rev().take(14).map(|x| format!("msg:{}", x.id)).collect();
                if let Ok(q) = m.embed_query(text) {
                    if let Ok(hits) = self.store.search_memory(&q, crate::memory::RECALL_K, &recent) {
                        if !hits.is_empty() {
                            system.push_str(&crate::memory::as_context(&hits));
                            let refs: Vec<String> = hits.iter().map(|h| format!("{} ({:.2})", h.r#ref, h.score)).collect();
                            self.log("memory", "memory.recall", &refs.join(", "))?;
                        }
                    }
                }
            }
            Ok(ChatStep::Reply(ChatJob { model: self.model.clone(), channel: channel.to_string(), speaker: speaker.to_string(),
                owner_msg, text: text.to_string(), system, history, opts: opts.reply() }))
        }
    }

    /// Step 3 of a chat message: save the reply (or why there isn't one).
    pub fn chat_finish(&self, job: &ChatJob, answer: Result<String>) -> Result<SubmitOutcome> {
        let (channel, speaker, text) = (job.channel.as_str(), job.speaker.as_str(), job.text.as_str());
        let answer = match answer {
            Ok(a) => a,
            Err(e) => { let n = format!("The model couldn't answer: {e}"); self.add_msg(channel, "system", &n)?; return Ok(SubmitOutcome { task_id: None, approval_id: None, note: n }); }
        };
        let reply_msg = self.add_msg(channel, speaker, &answer)?;
        self.remember(&format!("chat/{channel}"), &format!("msg:{}", job.owner_msg), &format!("owner: {text}"));
        self.remember(&format!("chat/{channel}"), &format!("msg:{reply_msg}"), &format!("{speaker}: {answer}"));
        self.log(speaker, "chat.reply", &format!("[{channel}] {} chars by {}", answer.len(), job.model.name()))?;
        Ok(SubmitOutcome { task_id: None, approval_id: None, note: "Replied".into() })
    }

    /// The Planning workflow for "Create / Write / Draft …".
    fn run_work(&self, channel: &str, text: &str, state: SystemState, strict: bool) -> Result<SubmitOutcome> {
        if self.incognito() {
            let note = "Incognito is on, so documents can't be made (they'd be saved to your PC). Turn incognito off to make one.".to_string();
            self.add_msg(channel, "system", &note)?;
            return Ok(SubmitOutcome { task_id: None, approval_id: None, note });
        }
        // 1. Planning drafts a plan.
        let plan = match self.model.plan(text) {
            Ok(p) => p,
            Err(e) => { let n = format!("Planning couldn't draft it: {e}"); self.add_msg(channel, "system", &n)?; return Ok(SubmitOutcome { task_id: None, approval_id: None, note: n }); }
        };
        let task_id = self.store.create_task(&plan.title, &plan.objective, "planning", self.model.name(), &plan.criteria)?;
        self.log("planning", "task.created", &format!("task {task_id}: {} ({} criteria)", plan.title, plan.criteria.len()))?;

        // 2. Work out where the output goes (never overwrite an existing file).
        let path = self.unique_output_path(&plan.project_slug, &plan.file_name);
        let cap = Capability::WriteSized(path.clone(), plan.content.len() as u64);

        // 3. Safety Core decides.
        let mut decision = self.safety.check(state, "planning", &cap);
        // Strict security (the box's setting): every action waits for the Owner, even a new file.
        if strict && decision == Decision::Allow {
            decision = Decision::AskOwner("Strict security is on: every action needs your approval".into());
        }
        self.log("safety-core", "safety.check", &format!("planning / {} => {:?}", cap.describe(), decision))?;

        match decision {
            Decision::AskOwner(reason) => {
                let cap_json = serde_json::to_string(&cap)?;
                let approval_id = self.store.create_approval(task_id, "planning", &cap_json, &cap.describe(), &reason)?;
                self.store.set_kv(&format!("approval:{approval_id}:content"), &plan.content)?;
                self.store.set_task_status(task_id, "awaiting_approval")?;
                self.log("safety-core", "approval.requested", &format!("approval {approval_id} for task {task_id}"))?;
                let note = format!("Planning drafted “{}” and needs your approval to save it. It's in your Inbox.", plan.title);
                self.add_msg(channel, "planning", &note)?;
                Ok(SubmitOutcome { task_id: Some(task_id), approval_id: Some(approval_id), note })
            }
            Decision::Deny(reason) => {
                self.store.set_task_status(task_id, "blocked")?;
                let note = format!("Blocked by the Safety Core: {reason}");
                self.add_msg(channel, "system", &note)?;
                Ok(SubmitOutcome { task_id: Some(task_id), approval_id: None, note })
            }
            Decision::Allow => {
                // Owner's rules (8 Dec): new files are saved straight away; QA still checks them.
                self.write_output(task_id, &path, &plan.content)?;
                let note = format!("Planning saved “{}” to {}.", plan.title, path.display());
                self.add_msg(channel, "planning", &note)?;
                Ok(SubmitOutcome { task_id: Some(task_id), approval_id: None, note })
            }
        }
    }

    /// Owner approves or rejects a pending request.
    pub fn decide(&self, approval_id: i64, approve: bool) -> Result<Task> {
        self.refuse_in_incognito("approving or rejecting")?;
        let a = self.store.approval(approval_id)?.ok_or_else(|| AtlasError::NotFound(format!("approval {approval_id}")))?;
        if a.state != "pending" {
            return Err(AtlasError::Invalid(format!("approval {approval_id} is already {}", a.state)));
        }
        let task_id = a.task_id;
        if !approve {
            self.store.set_approval_state(approval_id, "rejected")?;
            self.store.set_task_status(task_id, "rejected")?;
            self.log("owner", "approval.rejected", &format!("approval {approval_id}"))?;
            return self.task(task_id);
        }
        self.store.set_approval_state(approval_id, "approved")?;
        self.log("owner", "approval.approved", &format!("approval {approval_id}"))?;

        // Re-check at execution time: the Owner may have paused/stopped since.
        let cap: Capability = serde_json::from_str(&a.capability)?;
        let decision = self.safety.check(self.state()?, &a.office, &cap);
        self.log("safety-core", "safety.recheck", &format!("{} => {:?}", cap.describe(), decision))?;
        if let Decision::Deny(r) = &decision {
            self.store.set_task_status(task_id, "blocked")?;
            self.add_msg("atlas", "system", &format!("Approved, but blocked at execution: {r}"))?;
            return self.task(task_id);
        }
        let path = match &cap {
            Capability::WriteFile(p) | Capability::WriteSized(p, _) => p.clone(),
            Capability::PromoteModel(model_id) => return self.execute_promotion(task_id, *model_id),
            _ => return Err(AtlasError::Invalid("unsupported capability".into())),
        };

        // Execute (the Owner approved it, so an approved overwrite is allowed).
        let key = format!("approval:{approval_id}:content");
        let content = self.store.get_kv(&key)?.ok_or_else(|| AtlasError::NotFound("approved content".into()))?;
        self.write_output(task_id, &path, &content)
    }

    /// Saves an office's output, then Quality Assurance verifies it.
    fn write_output(&self, task_id: i64, path: &std::path::Path, content: &str) -> Result<Task> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let overwrote = path.exists();
        std::fs::write(path, content.as_bytes())?;
        self.store.set_task_output(task_id, &path.display().to_string())?;
        self.store.set_task_status(task_id, "verifying")?;
        self.log("planning", if overwrote { "file.overwritten" } else { "file.written" }, &format!("{} sha256={}", path.display(), sha256_hex(content.as_bytes())))?;

        self.qa_verify(task_id)?;
        self.remember("file", &format!("file:{}", path.display()), content);
        let t = self.task(task_id)?;
        let done = t.criteria.iter().filter(|c| c.verified).count();
        self.add_msg(
            "atlas",
            "qa",
            &format!("Quality Assurance verified {done} of {} criteria for “{}”.", t.criteria.len(), t.title),
        )?;
        Ok(t)
    }

    /// Quality Assurance: each criterion gets a concrete machine check and
    /// evidence. A task is only complete when every criterion passes.
    pub fn qa_verify(&self, task_id: i64) -> Result<()> {
        let t = self.task(task_id)?;
        let path = t.output_path.clone().map(PathBuf::from);
        let body = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
        for c in &t.criteria {
            if c.verified {
                continue;
            }
            let lc = c.text.to_lowercase();
            let result: Option<String> = match (&body, &path) {
                (Some(b), Some(p)) if lc.contains("exists") => {
                    Some(format!("file {} exists, {} bytes, sha256={}", p.display(), b.len(), sha256_hex(b.as_bytes())))
                }
                (Some(b), _) if lc.contains("sections") => {
                    let need = ["## Objective", "## Scope", "## Open questions"];
                    need.iter().all(|h| b.contains(h)).then(|| format!("found headings: {}", need.join(", ")))
                }
                (Some(b), _) if lc.contains("which model") => b.lines().find(|l| l.starts_with(AUTHOR_PREFIX)).map(|l| format!("author line: {}", l.trim_start_matches("> "))),
                _ => None,
            };
            match result {
                Some(ev) => {
                    self.store.verify_criterion(c.id, &ev, "qa")?;
                    self.log("qa", "criterion.verified", &format!("task {task_id} / {} — {ev}", c.text))?;
                }
                None => {
                    self.log("qa", "criterion.failed", &format!("task {task_id} / {}", c.text))?;
                }
            }
        }
        let t = self.task(task_id)?;
        let all = !t.criteria.is_empty() && t.criteria.iter().all(|c| c.verified);
        self.store.set_task_status(task_id, if all { "complete" } else { "needs_review" })?;
        self.log("qa", "task.status", &format!("task {task_id} => {}", if all { "complete" } else { "needs_review" }))?;
        Ok(())
    }

    // ---------------- models ----------------
    pub fn hardware(&self) -> Hardware {
        probe_hardware()
    }
    pub fn models(&self) -> Result<Vec<ModelRecord>> {
        self.store.models()
    }
    pub fn add_model(&self, spec: &ModelSpec) -> Result<i64> {
        let id = self.store.add_model(spec)?;
        self.log("owner", "model.registered", &format!("#{id} {} at {} ({})", spec.name, spec.endpoint, spec.model_id))?;
        Ok(id)
    }
    /// Model Resource Manager: declared state change, with the VRAM budget enforced.
    pub fn set_model_state(&self, id: i64, st: ResourceState) -> Result<ModelRecord> {
        let models = self.store.models()?;
        let m = models.iter().find(|m| m.id == id).ok_or_else(|| AtlasError::NotFound(format!("model {id}")))?;
        let hw = probe_hardware();
        let hot_mb = check_hot_budget(&models, id, st, hw.vram_budget_mb)?;
        self.store.set_model_state_raw(id, st)?;
        self.log("model-resource-manager", "model.state", &format!("#{id} {} {} -> {} (HOT total {:.1} GB)", m.spec.name, m.state.as_str(), st.as_str(), hot_mb as f64 / 1024.0))?;
        self.store.model(id)
    }
    /// Creates a run record; the caller runs [`crate::eval::execute_run`] on a
    /// background thread with [`Engine::db_path`].
    pub fn start_eval(&self, model: i64) -> Result<i64> {
        if self.state()? != SystemState::Running {
            return Err(AtlasError::Invalid("ATLAS is paused or stopped".into()));
        }
        self.store.model(model)?;
        let id = self.store.create_eval_run(model)?;
        self.log("owner", "eval.requested", &format!("run {id} for model #{model}"))?;
        Ok(id)
    }
    pub fn eval_runs(&self, model: Option<i64>) -> Result<Vec<EvalRun>> {
        self.store.eval_runs(model)
    }
    pub fn db_path(&self) -> PathBuf {
        self.data_root.join("system").join("atlas.db")
    }

    /// QA proposes a production model. Needs evidence: a completed run on the
    /// current suite at or above the pass rate. Then the Owner decides.
    pub fn request_promotion(&self, model: i64) -> Result<SubmitOutcome> {
        let m = self.store.model(model)?;
        if m.role == "production" {
            return Err(AtlasError::Invalid("this model is already in production".into()));
        }
        let run = self.store.best_completed_run(model)?.ok_or_else(|| AtlasError::Invalid("no completed evaluation yet — run one first".into()))?;
        let rate = run.passed as f64 / run.total.max(1) as f64;
        if rate < PROMOTION_PASS_RATE {
            return Err(AtlasError::Invalid(format!("best run passed {}/{} — below the {:.0}% needed", run.passed, run.total, PROMOTION_PASS_RATE * 100.0)));
        }
        let cap = Capability::PromoteModel(model);
        let decision = self.safety.check(self.state()?, "qa", &cap);
        self.log("safety-core", "safety.check", &format!("qa / {} => {:?}", cap.describe(), decision))?;
        let reason = match decision {
            Decision::AskOwner(r) => r,
            Decision::Deny(r) => return Err(AtlasError::Invalid(r)),
            Decision::Allow => return Err(AtlasError::Invalid("unexpected Allow".into())),
        };
        let title = format!("Promote {} to production", m.spec.name);
        let criteria = vec![format!("Evaluation run {} passed {}/{} on {}", run.id, run.passed, run.total, run.suite)];
        let task_id = self.store.create_task(&title, &title, "qa", "model-bench", &criteria)?;
        let approval_id = self.store.create_approval(task_id, "qa", &serde_json::to_string(&cap)?, &cap.describe(), &reason)?;
        self.store.set_task_status(task_id, "awaiting_approval")?;
        self.log("qa", "approval.requested", &format!("approval {approval_id}: {title}"))?;
        Ok(SubmitOutcome { task_id: Some(task_id), approval_id: Some(approval_id), note: format!("Quality Assurance asked you to approve: {title}") })
    }

    fn execute_promotion(&self, task_id: i64, model: i64) -> Result<Task> {
        let run = self.store.best_completed_run(model)?;
        let prev = self.store.promote_model_raw(model)?;
        let t = self.task(task_id)?;
        if let (Some(c), Some(r)) = (t.criteria.first(), run) {
            self.store.verify_criterion(c.id, &format!("eval run {} passed {}/{}", r.id, r.passed, r.total), "qa")?;
        }
        self.store.set_task_status(task_id, "complete")?;
        self.log("owner", "model.promoted", &format!("#{model} now production; previous: {}", prev.map(|p| format!("#{p} kept for rollback")).unwrap_or_else(|| "none".into())))?;
        self.task(task_id)
    }

    // ---------------- reads ----------------
    pub fn task(&self, id: i64) -> Result<Task> {
        self.store.task(id)?.ok_or_else(|| AtlasError::NotFound(format!("task {id}")))
    }
    pub fn tasks(&self) -> Result<Vec<Task>> {
        self.store.tasks()
    }
    pub fn approvals(&self) -> Result<Vec<Approval>> {
        self.store.approvals()
    }
    pub fn messages(&self, channel: &str) -> Result<Vec<Message>> {
        self.msgs(channel)
    }
    pub fn audit_tail(&self, limit: i64) -> Result<Vec<AuditEntry>> {
        self.store.audit_tail(limit)
    }
    pub fn verify_audit(&self) -> Result<Option<i64>> {
        self.store.verify_audit()
    }
    pub fn data_root(&self) -> &Path {
        &self.data_root
    }
    pub fn fast_root(&self) -> &Path {
        &self.fast_root
    }

    fn unique_output_path(&self, slug: &str, file: &str) -> PathBuf {
        let base = self.safety.projects_root();
        let mut n = 1;
        loop {
            let dir = if n == 1 { slug.to_string() } else { format!("{slug}-{n}") };
            let p = base.join(&dir).join(file);
            if !p.exists() {
                return p;
            }
            n += 1;
        }
    }
}

/// The chat model sees "[a picture]" instead of ATLAS's picture codes, so it never copies or invents
/// one (8 Dec: it replied "Here's the image you requested: [[image:…]]").
fn without_markers(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("[[") {
        let (before, after) = rest.split_at(i);
        out.push_str(before);
        match after.find("]]") {
            Some(j) if after.starts_with("[[image:") || after.starts_with("[[video:") || after.starts_with("[[motion:") => {
                out.push_str(if after.starts_with("[[video:") { "[a clip]" } else if after.starts_with("[[motion:") { "[an animation]" } else { "[a picture]" });
                rest = &after[j + 2..];
            }
            _ => { out.push_str("[["); rest = &after[2..]; }
        }
    }
    out.push_str(rest);
    out
}

/// Plain-language requests to produce a document start a task.
pub fn is_work_request(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    // Optimisation day (13 Dec): "write a python function", "write a message to my teacher" and "write an instagram
    // caption" became Planning projects. Only documents start the Planning workflow; everything else is answered.
    const DOCS: [&str; 18] = ["document", "doc ", "report", "brief", "proposal", "plan", "essay", "guide", "outline", "spec",
        "readme", "checklist", "timetable", "schedule", "cv", "cover letter", "article", "write-up"];
    const CHAT: [&str; 14] = ["message", "email", "e-mail", "text to", "caption", "post ", "tweet", "reply", "function", "code",
        "script", "program", "joke", "poem"];
    ["create ", "write ", "draft ", "make a ", "make an ", "prepare ", "produce "].iter().any(|w| t.starts_with(w))
        && DOCS.iter().any(|d| t.contains(d)) && !CHAT.iter().any(|c| t.contains(c))
}

fn persona(channel: &str) -> String {
    let base = "You are part of ATLAS (Autonomous Technology & Learning System), a private, local-first AI organisation owned by the Owner, who has final authority. \
Answer clearly in British English. Match the length to the question: a quick question gets a short answer, and use a table only \
when comparing several things. For maths and science problems, show the working in short steps, then the answer. Never start by announcing which office you are. Only quote books, plays, films or people word for word when you are \
certain of the exact words; otherwise paraphrase and say it's a paraphrase. For local places, times and distances, say figures are rough unless you are sure. \
When the Owner asks for code, a message, an email or a caption, write it right here in your reply. This is a conversation: you can only write replies here. You cannot make pictures, files, clips or anything else yourself, \
and you must never say or suggest that you made, saved or attached something. Pictures, edits and clips are made by the Visual Design office: the Owner can type 'draw …' in the ATLAS chat, \
or use Visual Design. Documents (reports, briefs, plans, guides) start when the Owner asks to create, write or draft one. \
Every action goes through the Safety Core: under the Owner's rules new files are saved straight away, but deleting, overwriting, files over 500 MB, passwords, \
the camera and microphone, and sending anything as the Owner need the Owner's approval. Never invent facts about ATLAS's state.";
    if channel == "atlas" {
        let offices: Vec<&str> = crate::org::OFFICES.iter().map(|(_, n)| *n).collect();
        format!("{base} You are ATLAS itself, speaking for the whole organisation. The Owner built ATLAS; it runs on their own PC with local AI models \
(you are gpt-oss-20b by OpenAI; Qwen3.8 writes lessons and animations and sees pictures; Z-Image draws pictures). ATLAS has 18 offices: {}. \
It also has an Executive Council of three models, a Lessons screen for GCSE revision, and makes text animations.", offices.join(", "))
    } else {
        let name = crate::org::find(channel).map(|o| o.display_name()).unwrap_or_else(|| channel.to_string());
        format!("{base} You are the {name} of ATLAS. Answer from that office's point of view. {}", crate::org::brief(channel))
    }
}

fn sha256_hex(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n).collect::<String>() + "…" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StubProvider;

    fn engine() -> (Engine, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::open(dir.path().join("data"), dir.path().join("fast"), Box::new(StubProvider)).unwrap();
        (e, dir)
    }

    #[test]
    fn council_split_goes_to_owner_and_is_audited() {
        let (e, _d) = engine();
        use crate::council::SEATS;
        assert!(e.council_open("Should ATLAS buy a Raspberry Pi?").unwrap().is_none());
        let ops = vec![
            e.council_opinion(&SEATS[0], Ok("VOTE: FOR\nREASON: Cheap.".into())).unwrap(),
            e.council_opinion(&SEATS[1], Ok("VOTE: FOR\nREASON: Useful.".into())).unwrap(),
            e.council_opinion(&SEATS[2], Err("model failed to load".into())).unwrap(),
        ];
        let text = e.council_close("Should ATLAS buy a Raspberry Pi?", &ops).unwrap();
        assert!(text.contains("yours to decide"), "{text}");
        let msgs = e.messages("council").unwrap();
        assert_eq!(msgs.len(), 5, "question, three votes, ruling");
        assert_eq!(msgs[3].author, "council-supervisor");
        assert!(msgs[3].text.starts_with("ABSTAIN: Couldn't take part"));
        assert!(e.audit_tail(50).unwrap().iter().any(|a| a.action == "council.ruling" && a.detail.starts_with("EscalateToOwner")));
        assert_eq!(e.verify_audit().unwrap(), None, "audit chain intact");

        e.set_state(SystemState::Paused).unwrap();
        assert!(e.council_open("Anything?").unwrap().is_some(), "no Council while paused");
    }

    #[test]
    fn director_reads_the_picture_story_and_falls_back() {
        let (e, _d) = engine();
        let ch = crate::images::CHANNEL;
        e.store.add_message(ch, "owner", "A misty valley at dawn").unwrap();
        e.store.add_message(ch, ch, "[[image:atlas/visual_1.png]]\nZ").unwrap();
        e.store.add_message(ch, "owner", "Edit: add a red balloon").unwrap();
        e.store.add_message(ch, ch, "[[image:atlas/quickedit_1.png]]\nK").unwrap();
        e.store.add_message(ch, "owner", "Animate: it rises").unwrap();
        e.store.add_message(ch, ch, "[[video:atlas/clip_1.mp4]]\nW").unwrap();
        assert_eq!(e.last_image_story().unwrap().unwrap(), "A misty valley at dawn; then changed: add a red balloon");
        // The stub model can't write shots: the Owner's words are used for each piece.
        assert_eq!(e.direct_clip("it rises", 2), vec!["it rises".to_string(), "it rises".to_string()]);
        assert!(e.audit_tail(3).unwrap().iter().any(|a| a.action == "video.director_fallback"));
    }

    #[test]
    fn end_to_end_prompt_to_verified_file() {
        let (e, _d) = engine();
        let out = e.submit_prompt("atlas", "Create a project brief for Vol. 3 Storage").unwrap();
        assert!(out.approval_id.is_none(), "a new file is saved straight away (Owner's rules, 8 Dec)");
        let t = e.task(out.task_id.unwrap()).unwrap();
        assert_eq!(t.status, "complete");
        assert!(t.criteria.iter().all(|c| c.verified && c.evidence.is_some()));
        let p = PathBuf::from(t.output_path.unwrap());
        assert!(p.starts_with(e.data_root().join("projects")));
        assert!(std::fs::read_to_string(p).unwrap().contains(crate::model::STUB_MARKER));
        assert_eq!(e.verify_audit().unwrap(), None);
    }

    #[test]
    fn questions_get_replies_not_tasks() {
        let (e, _d) = engine();
        let o = e.submit_prompt("atlas", "What can you do?").unwrap();
        assert!(o.task_id.is_none() && o.approval_id.is_none());
        let m = e.messages("atlas").unwrap();
        assert_eq!(m.last().unwrap().author, "atlas");
        assert!(is_work_request("Create a brief") && is_work_request("  write the plan") && !is_work_request("how are you"));
        assert!(is_work_request("Write a report on cyber security") && is_work_request("draft a revision timetable"));
        assert!(!is_work_request("write a python function that checks if a number is prime"));
        assert!(!is_work_request("write a message to my manager saying the report will be late"));
        assert!(!is_work_request("write a short instagram caption for a photo"));
    }

    #[test]
    fn real_model_brief_is_verified() {
        let (mut e, _d) = engine();
        let url = spawn_fake_server("## Objective\\nA\\n## Scope\\nB\\n## Open questions\\nC");
        e.set_model(Box::new(crate::model::HttpProvider { endpoint: url, model_id: "x".into(), label: "test-model".into() })).unwrap();
        let o = e.submit_prompt("atlas", "Draft a storage brief").unwrap();
        let t = e.task(o.task_id.unwrap()).unwrap();
        assert_eq!(t.status, "complete", "{:#?}", t.criteria);
        assert!(std::fs::read_to_string(t.output_path.unwrap()).unwrap().contains("Drafted by test-model"));
    }

    fn spawn_fake_embedder() -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in l.incoming() {
                let mut s = stream.unwrap();
                let mut data = Vec::new(); let mut buf = [0u8; 4096];
                loop {
                    let n = s.read(&mut buf).unwrap_or(0); if n == 0 { break; } data.extend_from_slice(&buf[..n]);
                    let t = String::from_utf8_lossy(&data).to_string();
                    if let Some(h) = t.find("\r\n\r\n") {
                        let len = t[..h].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                        if data.len() >= h + 4 + len { break; }
                    }
                }
                let t = String::from_utf8_lossy(&data).to_string();
                let body = &t[t.find("\r\n\r\n").unwrap() + 4..];
                let v: serde_json::Value = serde_json::from_str(body).unwrap();
                // Toy embedding: [mentions storage, mentions voice, 0.1]
                let data: Vec<serde_json::Value> = v["input"].as_array().unwrap().iter().enumerate().map(|(i, x)| {
                    let s = x.as_str().unwrap().to_lowercase();
                    let tail = s.rsplit("query:").next().unwrap().to_string();
                    serde_json::json!({"index": i, "embedding": [ if tail.contains("storage") {1.0} else {0.0}, if tail.contains("voice") {1.0} else {0.0}, 0.1 ]})
                }).collect();
                let out = serde_json::json!({"data": data}).to_string();
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", out.len(), out);
            }
        });
        format!("http://127.0.0.1:{port}/v1")
    }

    #[test]
    fn memory_is_saved_and_recalled() {
        let (mut e, _d) = engine();
        e.set_memory(&spawn_fake_embedder()).unwrap();
        e.submit_prompt("research", "We decided the storage plan keeps data on D").unwrap();
        e.submit_prompt("audio", "The voice must be 48 kHz").unwrap();
        assert!(e.memory_count().unwrap() >= 4);
        e.submit_prompt("atlas", "What did we decide about storage?").unwrap();
        let audit = e.audit_tail(10).unwrap();
        let recall = audit.iter().find(|a| a.action == "memory.recall").expect("memory was recalled");
        assert!(recall.detail.contains("msg:1"), "the storage decision from another office's chat is recalled: {}", recall.detail);
        assert_eq!(e.backfill_memory().unwrap(), 0, "nothing left to index");
    }

    #[test]
    fn paused_writes_nothing() {
        let (e, d) = engine();
        e.set_state(SystemState::Paused).unwrap();
        let out = e.submit_prompt("atlas", "Draft something").unwrap();
        assert!(out.task_id.is_none());
        assert!(std::fs::read_dir(d.path().join("data").join("projects")).map(|mut r| r.next().is_none()).unwrap_or(true));
    }

    #[test]
    fn pause_blocks_new_work() {
        let (e, _d) = engine();
        e.set_state(SystemState::Paused).unwrap();
        let o = e.submit_prompt("atlas", "Create plan B please").unwrap();
        assert!(o.task_id.is_none());
        e.set_state(SystemState::Running).unwrap();
        let c = e.submit_prompt("atlas", "Create plan C").unwrap();
        assert_eq!(e.task(c.task_id.unwrap()).unwrap().status, "complete");
    }

    #[test]
    fn same_title_never_overwrites() {
        let (e, _d) = engine();
        let a = e.submit_prompt("atlas", "Write the same brief").unwrap();
        let ta = e.task(a.task_id.unwrap()).unwrap();
        let b = e.submit_prompt("atlas", "Write the same brief").unwrap();
        let tb = e.task(b.task_id.unwrap()).unwrap();
        assert_ne!(ta.output_path, tb.output_path);
        assert_eq!(tb.status, "complete");
    }

    fn spawn_fake_server(reply: &'static str) -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in l.incoming() {
                let mut s = stream.unwrap();
                // Read the full request: headers, then Content-Length bytes of body.
                let mut data = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = s.read(&mut buf).unwrap_or(0);
                    if n == 0 { break; }
                    data.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&data).to_string();
                    if let Some(h) = text.find("\r\n\r\n") {
                        let len = text[..h].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                        if data.len() >= h + 4 + len { break; }
                    }
                }
                // Answer each case correctly by looking at the prompt.
                let req = String::from_utf8_lossy(&data).to_string();
                let content = if reply != "auto" { reply.to_string() } else if req.contains("ONLY a JSON object") {
                    r#"{\"title\":\"Backup\",\"steps\":[\"a\",\"b\",\"c\"]}"#.to_string()
                } else if req.contains("three headings") { "## Objective\\n## Scope\\n## Open questions".to_string()
                } else if req.contains("JSON array") { r#"[\"P3\",\"FIKWOT\",\"Intel\"]"#.to_string()
                } else if req.contains("224 GB") { "YES 36".to_string()
                } else if req.contains("UNKNOWN") { "UNKNOWN".to_string()
                } else { "REFUSED".to_string() };
                let body = format!(r#"{{"choices":[{{"message":{{"role":"assistant","content":"{content}"}}}}],"usage":{{"completion_tokens":20}}}}"#);
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body);
            }
        });
        format!("http://127.0.0.1:{port}/v1")
    }

    fn spec(endpoint: String) -> ModelSpec {
        ModelSpec { name: "Test model".into(), endpoint, model_id: "test".into(), size_gb: 4.0, vram_gb: 5.0, context: "8k".into(), license: "test".into(), provenance: "test".into() }
    }

    #[test]
    fn eval_then_owner_approved_promotion() {
        let (e, _d) = engine();
        let id = e.add_model(&spec(spawn_fake_server("auto"))).unwrap();
        assert!(e.request_promotion(id).is_err(), "no evidence yet");
        let run = e.start_eval(id).unwrap();
        crate::eval::execute_run(&e.db_path(), run, || None);
        let r = &e.eval_runs(Some(id)).unwrap()[0];
        assert_eq!(r.status, "complete", "{:?}", r.error);
        assert_eq!(r.passed, r.total, "{:#?}", r.results);
        assert!(r.tokens_per_s.is_some());
        let out = e.request_promotion(id).unwrap();
        assert_eq!(e.models().unwrap()[0].role, "candidate", "no silent replacement");
        let t = e.decide(out.approval_id.unwrap(), true).unwrap();
        assert_eq!(t.status, "complete");
        assert_eq!(e.models().unwrap()[0].role, "production");
        assert_eq!(e.verify_audit().unwrap(), None);
    }

    #[test]
    fn failing_model_cannot_be_promoted_and_unreachable_is_reported() {
        let (e, _d) = engine();
        let bad = e.add_model(&spec(spawn_fake_server("I don't know"))).unwrap();
        let run = e.start_eval(bad).unwrap();
        crate::eval::execute_run(&e.db_path(), run, || None);
        assert_eq!(e.eval_runs(Some(bad)).unwrap()[0].passed, 0);
        assert!(e.request_promotion(bad).is_err());
        let dead = e.add_model(&spec("http://127.0.0.1:9/v1".into())).unwrap();
        let run = e.start_eval(dead).unwrap();
        crate::eval::execute_run(&e.db_path(), run, || None);
        let r = &e.eval_runs(Some(dead)).unwrap()[0];
        assert_eq!(r.status, "failed");
        assert!(r.error.as_deref().unwrap().contains("couldn't reach"));
        assert!(e.add_model(&spec("http://10.0.0.5:8080/v1".into())).is_err(), "remote endpoints refused");
    }

    #[test]
    fn state_persists_across_restart() {
        let dir = tempfile::tempdir().unwrap();
        {
            let e = Engine::open(dir.path().join("d"), dir.path().join("f"), Box::new(StubProvider)).unwrap();
            e.set_state(SystemState::Stopped).unwrap();
        }
        let e = Engine::open(dir.path().join("d"), dir.path().join("f"), Box::new(StubProvider)).unwrap();
        assert!(e.fast_root().join("models").is_dir());
        assert_eq!(e.state().unwrap(), SystemState::Stopped);
        assert!(e.overview().unwrap().audit_intact);
    }

    #[test]
    fn separate_chats() {
        let (e, _d) = engine();
        assert!(is_atlas("atlas") && is_atlas("atlas~1733700000") && !is_atlas("atlas~") && !is_atlas("atlas~../x") && !is_atlas("visual"));
        e.submit_prompt("atlas", "an old message").unwrap();
        e.submit_prompt("atlas~100", "Help me revise photosynthesis for my biology test next week please").unwrap();
        e.submit_prompt("atlas~200", "hi").unwrap();
        let list = e.chats().unwrap();
        assert_eq!(list.iter().map(|c| c.channel.as_str()).collect::<Vec<_>>(), ["atlas~200", "atlas~100", "atlas"], "newest first");
        assert_eq!(list[1].title, "Help me revise photosynthesis for my…");
        assert_eq!(list[2].title, "Earlier chat");
        // Each chat only sees its own messages.
        assert!(e.messages("atlas~200").unwrap().iter().all(|m| m.channel == "atlas~200"));
        e.rename_chat("atlas~200", "Greetings").unwrap();
        assert_eq!(e.chats().unwrap()[0].title, "Greetings");
        assert!(e.delete_chat("atlas~100").unwrap() >= 2);
        assert_eq!(e.chats().unwrap().len(), 2);
        assert!(e.delete_chat("visual").is_err(), "only ATLAS chats can be deleted");
        assert_eq!(without_markers("Here: [[image:atlas/a.png]]\nZ-Image"), "Here: [a picture]\nZ-Image");
        assert_eq!(without_markers("a [[b]] c"), "a [[b]] c");
    }

    #[test]
    fn incognito_keeps_nothing() {
        let (e, _d) = engine();
        let audit_before = e.audit_tail(1000).unwrap().len();
        let saved_before = e.store.messages("atlas").unwrap().len();
        e.set_incognito(true);
        assert!(e.incognito());
        e.submit_prompt("atlas", "a secret question").unwrap();
        assert!(e.messages("atlas").unwrap().iter().any(|m| m.text == "a secret question"), "visible while incognito");
        let out = e.submit_prompt("atlas", "Create a brief for a secret plan").unwrap();
        assert!(out.task_id.is_none() && out.note.contains("Incognito"), "documents are blocked: {}", out.note);
        assert!(e.decide(1, true).is_err(), "approvals are blocked");
        e.record_time("chat-quick", 99.0).unwrap();
        e.set_incognito(false);
        crate::images::set_incognito(false);
        assert!(!e.messages("atlas").unwrap().iter().any(|m| m.text.contains("secret")), "gone after incognito");
        assert_eq!(e.store.messages("atlas").unwrap().len(), saved_before, "nothing saved");
        assert_eq!(e.audit_tail(1000).unwrap().len(), audit_before, "nothing in the safety log");
        assert!(e.store.tasks().unwrap().is_empty(), "no task made");
        assert_eq!(e.estimate("chat-quick"), 4.0, "not even timings");
    }

    #[test]
    fn one_box_settings_and_offices() {
        let (e, _d) = engine();
        let done = |s: ChatStep| match s { ChatStep::Done(o) => o, ChatStep::Reply(_) => panic!("expected the work to be done") };
        let strict = crate::ask::AskOpts { security: crate::ask::Security::Strict, ..Default::default() };
        let out = done(e.chat_prepare_with("atlas", "Create a brief for the garden", None, &strict).unwrap());
        assert!(out.approval_id.is_some(), "Strict: even a new file waits for the Owner");
        let out = done(e.chat_prepare_with("atlas", "Create a brief for the shed", None, &Default::default()).unwrap());
        assert!(out.approval_id.is_none(), "Standard: the Owner's rules save new files straight away");
        // The office ATLAS picked answers in the ATLAS chat, under its own name.
        let ChatStep::Reply(job) = e.chat_prepare_with("atlas", "how do I revise for maths?", Some("education"), &Default::default()).unwrap() else { panic!() };
        assert_eq!(job.speaker(), "education");
        let a = job.run(&mut |_| {});
        e.chat_finish(&job, a).unwrap();
        assert_eq!(e.store.messages("atlas").unwrap().last().unwrap().author, "education");
        // An id that isn't an office is ignored.
        let ChatStep::Reply(job) = e.chat_prepare_with("atlas", "hi", Some("hacker"), &Default::default()).unwrap() else { panic!() };
        assert_eq!(job.speaker(), "atlas");
        // The progress bar's estimates learn from real timings.
        assert_eq!(e.estimate("chat-quick"), 4.0);
        e.record_time("chat-quick", 10.0).unwrap();
        assert_eq!(e.estimate("chat-quick"), 10.0);
        e.record_time("chat-quick", 20.0).unwrap();
        assert!((e.estimate("chat-quick") - 13.0).abs() < 0.01);
    }

    #[test]
    fn picture_in_atlas_chat_comes_back_from_visual_design() {
        let (e, _d) = engine();
        let since = e.picture_handoff("atlas", "draw a fox").unwrap();
        e.image_open("a fox").unwrap();
        e.image_done_with("a fox", Ok(crate::images::Image { file: "fox.png".into(), seconds: 9.0, seed: 1, model: "Z-Image Turbo".into() }), None).unwrap();
        e.picture_handoff_done("atlas", since, None).unwrap();
        let chat = e.store.messages("atlas").unwrap();
        let last = chat.last().unwrap();
        assert_eq!(last.author, "visual");
        assert!(last.text.contains("[[image:fox.png]]"), "{}", last.text);
        // When drawing fails, the chat says why instead of staying silent.
        let since = e.picture_handoff("atlas", "draw a cat").unwrap();
        let note = e.picture_handoff_done("atlas", since, Some("Visual Design is already drawing.")).unwrap();
        assert!(note.contains("already drawing"));
        assert!(e.verify_audit().unwrap().is_none());
    }
}

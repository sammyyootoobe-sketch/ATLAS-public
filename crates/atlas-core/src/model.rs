//! Model access goes through one trait so the real model can be chosen later,
//! after the evidence-based evaluation. No runtime or model is assumed here.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub title: String,
    pub objective: String,
    /// Plain-English acceptance criteria. Each one has a machine check in QA.
    pub criteria: Vec<String>,
    /// Folder name (inside projects/) and file name the work produces.
    pub project_slug: String,
    pub file_name: String,
    pub content: String,
}

pub trait ModelProvider: Send + Sync {
    /// Shown in the UI and audit log so nobody mistakes stub output for AI.
    fn name(&self) -> &str;
    fn is_stub(&self) -> bool;
    fn plan(&self, prompt: &str) -> crate::Result<Plan>;
    /// A conversational answer. `system` sets who is speaking (ATLAS or an
    /// office); `history` is (author, text) oldest first.
    fn reply(&self, system: &str, history: &[(String, String)], prompt: &str) -> crate::Result<String>;
    /// Like `reply`, but calls `on_text` with each new piece as it is written.
    fn reply_stream(&self, system: &str, history: &[(String, String)], prompt: &str, on_text: &mut dyn FnMut(&str)) -> crate::Result<String> {
        let r = self.reply(system, history, prompt)?;
        on_text(&r);
        Ok(r)
    }
    /// `reply_stream` with the box's settings: how hard to think and how long the answer may be.
    fn reply_stream_with(&self, system: &str, history: &[(String, String)], prompt: &str, _opts: ReplyOpts, on_text: &mut dyn FnMut(&str)) -> crate::Result<String> {
        self.reply_stream(system, history, prompt, on_text)
    }
    /// A short one-off answer, e.g. which office a message is for. Models that can't: an error.
    fn quick_answer(&self, _system: &str, _prompt: &str) -> crate::Result<String> {
        Err(crate::AtlasError::Invalid("no model to ask".into()))
    }
}

/// How a chat reply is written (from the box's Thinking and Quality settings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReplyOpts { pub effort: &'static str, pub max_tokens: u32 }
impl Default for ReplyOpts { fn default() -> Self { Self { effort: "low", max_tokens: 2000 } } }

/// Every brief ends with a line saying which model wrote it; QA checks for it.
pub const AUTHOR_PREFIX: &str = "> Drafted by ";
pub const STUB_MARKER: &str = "> Drafted by the ATLAS stub model — no AI is connected yet.";

/// Deterministic stand-in used until a real model is selected.
pub struct StubProvider;

impl ModelProvider for StubProvider {
    fn name(&self) -> &str {
        "Stub (no AI connected)"
    }
    fn is_stub(&self) -> bool {
        true
    }
    fn reply(&self, _system: &str, _history: &[(String, String)], _prompt: &str) -> crate::Result<String> {
        Ok("No AI model is connected yet, so I can't answer. Your message is saved.".into())
    }
    fn plan(&self, prompt: &str) -> crate::Result<Plan> {
        let clean = prompt.trim();
        let title = title_from(clean);
        let slug = slugify(&title);
        let content = format!(
            "# {title}\n\n{STUB_MARKER}\n\n## Objective\n\n{clean}\n\n## Scope\n\n- To be defined by the Owner.\n\n## Open questions\n\n- What does \"done\" look like for this?\n"
        );
        Ok(Plan { title: title.clone(), objective: clean.to_string(), criteria: brief_criteria(), project_slug: slug, file_name: "brief.md".into(), content })
    }
}

pub fn brief_criteria() -> Vec<String> {
    vec![
        "Brief file exists in the project folder".into(),
        "Brief has Objective, Scope and Open questions sections".into(),
        "Brief records which model wrote it".into(),
    ]
}

/// A real local model served through an OpenAI-compatible API on this PC.
pub struct HttpProvider {
    pub endpoint: String,
    pub model_id: String,
    pub label: String,
}

impl HttpProvider {
    fn ask(&self, messages: serde_json::Value, max_tokens: u32, effort: &str) -> crate::Result<String> {
        crate::models::validate_endpoint(&self.endpoint)?;
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(300))).build().into();
        let body = serde_json::json!({ "model": self.model_id, "messages": messages, "max_tokens": max_tokens, "temperature": 0.4, "stream": false,
            // Raw text: ATLAS removes the thinking itself (see final_part).
            "reasoning_format": "none",
            // gpt-oss reasoning effort; other models ignore it.
            // Qwen/Gemma: answer directly without a long hidden think step. Templates ignore keys they don't use.
            "chat_template_kwargs": { "reasoning_effort": effort, "enable_thinking": false } });
        // gpt-oss sometimes stops after thinking without answering (about 1 in 10 in the 8 Dec test): ask once more.
        for _ in 0..EMPTY_RETRIES {
            let v: serde_json::Value = agent
                .post(&format!("{}/chat/completions", self.endpoint.trim_end_matches('/')))
                .send_json(&body)
                .map_err(|e| crate::AtlasError::Invalid(format!("model server error: {e}")))?
                .body_mut()
                .read_json()
                .map_err(|e| crate::AtlasError::Invalid(format!("unreadable reply: {e}")))?;
            let answer = final_part(v["choices"][0]["message"]["content"].as_str().unwrap_or(""));
            if !answer.is_empty() { return Ok(answer); }
        }
        Err(crate::AtlasError::Invalid("the model returned an empty reply".into()))
    }

    /// One question, one answer, no history (used by the Council).
    pub fn ask_once(&self, system: &str, prompt: &str, max_tokens: u32, effort: &str) -> crate::Result<String> {
        self.ask(serde_json::json!([{"role":"system","content":system},{"role":"user","content":prompt}]), max_tokens, effort)
    }

    /// A reply about attached pictures (`images` are data URLs, in order; a clip's frames are in time
    /// order). The conversation before it stays text only.
    pub fn ask_with_images(&self, system: &str, history: &[(String, String)], prompt: &str, images: &[String], max_tokens: u32) -> crate::Result<String> {
        let mut msgs = chat_messages(system, history, prompt);
        let mut content: Vec<serde_json::Value> = images.iter()
            .map(|u| serde_json::json!({"type": "image_url", "image_url": {"url": u}})).collect();
        content.push(serde_json::json!({"type": "text", "text": prompt}));
        if let Some(last) = msgs.as_array_mut().and_then(|a| a.last_mut()) { last["content"] = serde_json::Value::Array(content); }
        self.ask(msgs, max_tokens, "low")
    }
}

/// Tries per question when the model thinks but writes no answer.
const EMPTY_RETRIES: usize = 2;

/// The answer part of a model's raw output, with its private thinking removed. Handles gpt-oss
/// ("<|channel|>analysis<|message|>…<|end|>answer", with or without the "final" header) and Qwen-style
/// "<think>…</think>". Returns "" while the model is still thinking. Owner's test, 8 Dec: llama.cpp's own
/// splitter sometimes put the thinking into the answer ("User wants photo. We can create.Create a photo…"),
/// so ATLAS asks for the raw text and does this itself.
pub fn final_part(raw: &str) -> String {
    let mut s = visible_so_far(raw);
    s.truncate(s.trim_end().len());
    s
}

/// Like `final_part`, but safe to call on a half-written reply: a special token that has only partly
/// arrived is held back so it never flashes on screen.
fn visible_so_far(raw: &str) -> String {
    let mut s = raw.trim_start();
    loop {
        if s.starts_with("<think>") {
            match s.split_once("</think>") { Some((_, rest)) => { s = rest.trim_start(); continue } None => return String::new() }
        }
        if let Some(rest) = s.strip_prefix("<|start|>") {
            if rest.len() < "assistant".len() && "assistant".starts_with(rest) { return String::new(); }
            s = rest.strip_prefix("assistant").unwrap_or(rest);
            continue;
        }
        if let Some(rest) = s.strip_prefix("<|channel|>") {
            let Some((channel, body)) = rest.split_once("<|message|>") else { return String::new() };
            if channel.trim().starts_with("analysis") {
                match body.split_once("<|end|>") { Some((_, after)) => { s = after; continue } None => return String::new() }
            }
            s = body;
            continue;
        }
        // Gemma 4 thinks in "<|channel>thought …<channel|>" (8 Dec look test: it leaked into the reply).
        if let Some(rest) = s.strip_prefix("<|channel>") {
            match rest.split_once("<channel|>") { Some((_, after)) => { s = after.trim_start(); continue } None => return String::new() }
        }
        break;
    }
    // Stop at the end-of-message token; hold back a token or "<think>" that's still arriving.
    let mut end = ["<|end|>", "<|return|>", "<|call|>", "<turn|>"].iter().filter_map(|t| s.find(t)).min().unwrap_or(s.len());
    if let Some(i) = s[..end].rfind("<|") { if !s[i..end].contains("|>") { end = i; } }
    if s[..end].ends_with('<') { end -= 1; }
    let out = &s[..end];
    if !out.is_empty() && "<think>".starts_with(out) { return String::new(); }
    out.trim_start().to_string()
}

fn chat_messages(system: &str, history: &[(String, String)], prompt: &str) -> serde_json::Value {
    let mut msgs = vec![serde_json::json!({"role": "system", "content": system})];
    for (who, text) in history {
        let role = if who == "owner" { "user" } else { "assistant" };
        msgs.push(serde_json::json!({"role": role, "content": text}));
    }
    msgs.push(serde_json::json!({"role": "user", "content": prompt}));
    serde_json::Value::Array(msgs)
}

impl ModelProvider for HttpProvider {
    fn name(&self) -> &str { &self.label }
    fn is_stub(&self) -> bool { false }
    fn reply(&self, system: &str, history: &[(String, String)], prompt: &str) -> crate::Result<String> {
        self.ask(chat_messages(system, history, prompt), 2000, "low")
    }
    fn reply_stream(&self, system: &str, history: &[(String, String)], prompt: &str, on_text: &mut dyn FnMut(&str)) -> crate::Result<String> {
        self.reply_stream_with(system, history, prompt, ReplyOpts::default(), on_text)
    }
    fn quick_answer(&self, system: &str, prompt: &str) -> crate::Result<String> {
        self.ask_once(system, prompt, 400, "low")
    }
    fn reply_stream_with(&self, system: &str, history: &[(String, String)], prompt: &str, opts: ReplyOpts, on_text: &mut dyn FnMut(&str)) -> crate::Result<String> {
        use std::io::BufRead;
        crate::models::validate_endpoint(&self.endpoint)?;
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(600))).build().into();
        let body = serde_json::json!({ "model": self.model_id, "messages": chat_messages(system, history, prompt), "max_tokens": opts.max_tokens,
            "temperature": 0.4, "stream": true, "reasoning_format": "none", "chat_template_kwargs": { "reasoning_effort": opts.effort } });
        for _ in 0..EMPTY_RETRIES {
            let mut resp = agent.post(&format!("{}/chat/completions", self.endpoint.trim_end_matches('/')))
                .send_json(&body).map_err(|e| crate::AtlasError::Invalid(format!("model server error: {e}")))?;
            let reader = std::io::BufReader::new(resp.body_mut().as_reader());
            let mut raw = String::new();
            let mut shown = 0usize;
            for line in reader.lines() {
                let line = line?;
                let Some(data) = line.strip_prefix("data: ") else { continue };
                if data.trim() == "[DONE]" { break; }
                let Ok(v) = serde_json::from_str::<serde_json::Value>(data) else { continue };
                if let Some(piece) = v["choices"][0]["delta"]["content"].as_str() {
                    raw.push_str(piece);
                    // Only the answer is shown; the model's private thinking is never sent to the screen.
                    let visible = visible_so_far(&raw);
                    if visible.len() > shown && visible.is_char_boundary(shown) {
                        on_text(&visible[shown..]);
                        shown = visible.len();
                    }
                }
            }
            let answer = final_part(&raw);
            if !answer.is_empty() { return Ok(answer); }
        }
        Err(crate::AtlasError::Invalid("the model returned an empty reply".into()))
    }
    fn plan(&self, prompt: &str) -> crate::Result<Plan> {
        let clean = prompt.trim();
        let title = title_from(clean);
        let sys = "You are the Planning Office of ATLAS, a private local AI organisation. Write a concise project brief in Markdown. \
Use exactly these level-2 headings in this order: ## Objective, ## Scope, ## Open questions. \
Do not add a title line, do not invent facts, and mark anything uncertain as a question.";
        let body = self.ask(serde_json::json!([{"role":"system","content":sys},{"role":"user","content":clean}]), 3000, "medium")?;
        let content = format!("# {title}\n\n{AUTHOR_PREFIX}{} (local model) for the Owner.\n\n{}\n", self.label, body);
        Ok(Plan { title: title.clone(), objective: clean.to_string(), criteria: brief_criteria(), project_slug: slugify(&title), file_name: "brief.md".into(), content })
    }
}

fn title_from(p: &str) -> String {
    let first = p.lines().next().unwrap_or("Untitled");
    let t: String = first.chars().take(60).collect();
    if t.is_empty() { "Untitled".into() } else { t }
}

/// Safe folder name: lowercase ASCII letters/digits and single hyphens only.
pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').chars().take(48).collect::<String>();
    if out.is_empty() { "untitled".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slug_is_safe() {
        assert_eq!(slugify("Create a brief: Vol. 3 Storage!"), "create-a-brief-vol-3-storage");
        assert_eq!(slugify("../../etc"), "etc");
        assert_eq!(slugify("***"), "untitled");
    }

    /// Raw replies seen from gpt-oss in the Owner's 8 Dec test.
    #[test]
    fn thinking_is_removed() {
        // Gemma 4 (ATLAS's eyes and the Council's Supervisor).
        assert_eq!(final_part("<|channel>thought <channel|>The text says \"ATLAS 42\"."), "The text says \"ATLAS 42\".");
        assert_eq!(final_part("<|channel>thought\nThe user wants colours.<channel|>Orange.<turn|>"), "Orange.");
        assert_eq!(final_part("<|channel>thought\nstill thinking"), "");
        let leak = "<|channel|>analysis<|message|>User wants photo. We can create.<|end|>Create a photo of a monkey and a tennis ball.";
        assert_eq!(final_part(leak), "Create a photo of a monkey and a tennis ball.");
        let empty = "<|channel|>analysis<|message|>User wants to create a photo. Allowed.<|end|>";
        assert_eq!(final_part(empty), "");
        let full = "<|channel|>analysis<|message|>Greet.<|end|><|start|>assistant<|channel|>final<|message|>Hello!<|return|>";
        assert_eq!(final_part(full), "Hello!");
        assert_eq!(final_part("<think>\nhmm\n</think>\n\nHi there"), "Hi there");
        assert_eq!(final_part("<think></think>Hi"), "Hi");
        assert_eq!(final_part("Plain answer, no thinking."), "Plain answer, no thinking.");
        assert_eq!(final_part("Use <b> tags and 3 < 4."), "Use <b> tags and 3 < 4.");
        // Still thinking: nothing to show yet.
        assert_eq!(final_part("<|channel|>analysis<|message|>User says hi"), "");
        assert_eq!(final_part("<thi"), "");
    }

    #[test]
    fn streaming_never_shows_thinking() {
        let raw = "<|channel|>analysis<|message|>Secret plan.<|end|><|start|>assistant<|channel|>final<|message|>Hi there, how can I help?<|return|>";
        let mut shown = String::new();
        let mut n = 0;
        for end in 1..=raw.len() {
            if !raw.is_char_boundary(end) { continue; }
            let v = visible_so_far(&raw[..end]);
            assert!(v.starts_with(&shown), "text on screen never changes once shown");
            assert!(!v.contains("Secret") && !v.contains("<|") && !v.contains("assistant"), "{v:?}");
            if v.len() > n { shown = v.clone(); n = v.len(); }
        }
        assert_eq!(shown, "Hi there, how can I help?");
    }
}

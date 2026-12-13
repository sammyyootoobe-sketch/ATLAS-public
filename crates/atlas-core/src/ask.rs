//! The one box (Owner, 8 Dec): the Owner messages the whole of ATLAS and ATLAS picks the office.
//! Three settings sit by the box: Thinking (how hard the model thinks), Quality (fast or best
//! pictures, clips and answers) and Security (Strict asks before every action; Standard is the
//! Owner's own rules, and nothing is ever looser than those).

use serde::{Deserialize, Serialize};

use crate::images::{self, Job};
use crate::model::{ModelProvider, ReplyOpts};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Thinking { Quick, #[default] Normal, Deep }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Quality { #[default] Fast, Best }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Security { Strict, #[default] Standard }

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct AskOpts {
    pub thinking: Thinking,
    pub quality: Quality,
    pub security: Security,
    /// "Redo with another office": this office answers instead of the one ATLAS would pick.
    pub office: Option<String>,
}

impl AskOpts {
    /// gpt-oss reasoning effort and answer length for a chat reply.
    pub fn reply(&self) -> ReplyOpts {
        let effort = match self.thinking { Thinking::Quick => "low", Thinking::Normal => "medium", Thinking::Deep => "high" };
        let max_tokens = match (self.thinking, self.quality) { (Thinking::Deep, _) => 8000, (_, Quality::Best) => 4000, _ => 2000 };
        ReplyOpts { effort, max_tokens }
    }
    pub fn best(&self) -> bool { self.quality == Quality::Best }
    pub fn strict(&self) -> bool { self.security == Security::Strict }
    /// The name a reply's time is learned under, for the progress bar's estimate.
    pub fn chat_kind(&self) -> &'static str {
        match self.thinking { Thinking::Quick => "chat-quick", Thinking::Normal => "chat-normal", Thinking::Deep => "chat-deep" }
    }
}

/// Where a message to the whole of ATLAS goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// A picture, an edit or a clip: Visual Design gets this text.
    Visual(String),
    /// "Create / Write / Draft …": the Planning workflow.
    Work,
    /// A text animation or motion graphic (made by Visual Design's animator).
    Motion,
    /// One office answers.
    Office(String),
    /// ATLAS itself answers (greetings, questions about ATLAS, nothing clearly fits).
    Atlas,
}

/// Rules that need no model: Visual Design's own commands, picture requests and document work.
pub fn route_by_rules(text: &str) -> Option<Route> {
    let t = text.trim();
    if !matches!(images::parse(t), Job::Draw(_)) { return Some(Route::Visual(t.to_string())); }
    if let Some(images::VideoAsk::New(what)) = images::video_request(t) { return Some(Route::Visual(format!("Video: {what}"))); }
    if crate::motion::motion_request(t) { return Some(Route::Motion); }
    if let Some(what) = images::picture_request(t) { return Some(Route::Visual(what)); }
    if crate::engine::is_work_request(t) { return Some(Route::Work); }
    None
}

/// The question the chat model answers when the rules don't decide.
pub fn router_prompt() -> String {
    let mut s = String::from("You decide which office of ATLAS, a private AI organisation, should answer the Owner's message. \
Reply with only the office id and nothing else. Reply atlas for greetings, small talk, questions about ATLAS itself, \
or when no office clearly fits.\n\nOffices:\n");
    for (id, name) in crate::org::OFFICES {
        let brief = crate::org::brief(id);
        let first = brief.split(". ").next().unwrap_or(brief).trim_end_matches('.');
        s.push_str(&format!("- {id}: {name}. {first}.\n"));
    }
    // 8 Dec test: "speed vs velocity for GCSE physics? One sentence." went to Communications because of
    // "one sentence". Choose by the subject, not by how the answer should look.
    s.push_str("\nChoose by what the message is about, not by how long or in what form the answer should be:\n\
- anything that mentions GCSE, school, a subject, homework, revision or exams, science questions included: education\n\
- code, programming and error messages: software\n\
- maths problems, puzzles, logic and weighing up decisions: reasoning\n\
- writing a message, email or post to send to someone: comms\n\
- Windows, drivers, the PC, files and settings: operations\n\
- facts about the world, history, science or current topics outside school work: research\n\
- making or changing a text animation, motion graphic, animated title, intro, pitch video or end card: motion\n\
  (if the message starts with \"(This chat's last result was an animation\", choose motion for any change to it)\n");
    s
}

/// Reads the model's answer: the first word, if it's an office id; anything else means ATLAS itself.
pub fn parse_route(answer: &str) -> Route {
    let a = crate::model::final_part(answer).to_lowercase();
    let word = a.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty()).unwrap_or("");
    if word == "motion" { return Route::Motion; }
    if crate::org::find(word).is_some() { Route::Office(word.to_string()) } else { Route::Atlas }
}

/// Picks where a message goes: the rules first, then a quick question to the chat model.
/// If the model can't be asked, ATLAS answers itself.
pub fn route(model: &dyn ModelProvider, text: &str) -> Route {
    if let Some(r) = route_by_rules(text) { return r; }
    model.quick_answer(&router_prompt(), text).map(|a| parse_route(&a)).unwrap_or(Route::Atlas)
}

/// First guesses for the progress bar, in seconds, before ATLAS has timed anything itself.
pub fn default_estimate(kind: &str) -> f64 {
    match kind {
        "route" => 1.5,
        "chat-quick" => 4.0,
        "chat-normal" => 8.0,
        "chat-deep" => 25.0,
        "picture-fast" => 15.0,
        "picture-best" => 40.0,
        "picture-fast-cold" => 75.0,
        "picture-best-cold" => 100.0,
        "work" => 30.0,
        // Attached picture or clip: load the eyes model (~15 s) and answer (~4 s, 8 Dec test).
        "look" => 25.0,
        // Animation: load Qwen3.8 (~15 s) and write the scenes (~1500 tokens at ~27 tok/s).
        "motion" => 75.0,
        _ => 10.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_send_pictures_and_documents_without_asking_the_model() {
        assert_eq!(route_by_rules("draw a fox"), Some(Route::Visual("a fox".into())));
        assert_eq!(route_by_rules("Edit: make it night"), Some(Route::Visual("Edit: make it night".into())));
        assert_eq!(route_by_rules("Animate: the fox runs"), Some(Route::Visual("Animate: the fox runs".into())));
        assert_eq!(route_by_rules("Create a project brief for Vol. 3"), Some(Route::Work));
        assert_eq!(route_by_rules("how do I revise for maths?"), None);
    }

    #[test]
    fn model_answers_are_read_safely() {
        assert_eq!(parse_route("education"), Route::Office("education".into()));
        assert_eq!(parse_route("  Software\n"), Route::Office("software".into()));
        assert_eq!(parse_route("<|channel|>analysis<|message|>Maths question.<|end|>education"), Route::Office("education".into()));
        assert_eq!(parse_route("atlas"), Route::Atlas);
        assert_eq!(parse_route("the hacking office"), Route::Atlas, "unknown ids never become an office");
        assert_eq!(parse_route(""), Route::Atlas);
        let p = router_prompt();
        assert!(p.contains("- education: Education Office.") && p.contains("- software:"));
    }

    /// For tuning the router against the real model: writes the prompt to ROUTER_PROMPT_OUT.
    #[test]
    #[ignore]
    fn dump_router_prompt() {
        std::fs::write(std::env::var("ROUTER_PROMPT_OUT").unwrap(), router_prompt()).unwrap();
    }

    #[test]
    fn settings_map_to_model_effort_and_length() {
        let o = AskOpts::default();
        assert_eq!((o.reply().effort, o.reply().max_tokens, o.strict(), o.best()), ("medium", 2000, false, false));
        let deep: AskOpts = serde_json::from_str(r#"{"thinking":"deep","quality":"best","security":"strict"}"#).unwrap();
        assert_eq!((deep.reply().effort, deep.reply().max_tokens, deep.strict(), deep.best()), ("high", 8000, true, true));
        let partial: AskOpts = serde_json::from_str(r#"{"thinking":"quick"}"#).unwrap();
        assert_eq!(partial.reply().effort, "low");
        assert_eq!(partial.security, Security::Standard, "missing settings fall back to the Owner's rules");
    }
}

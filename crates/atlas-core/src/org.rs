//! The ATLAS organisation: 18 office positions and the Executive Council.
//!
//! All 18 offices are named (Owner, 7 Dec 2026). Unnamed positions are still supported
//! (`name: None`) for offices the Office Builder proposes before the Owner names them.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Office {
    /// Stable id used everywhere (permissions, audit, tasks).
    pub id: String,
    /// Official name. `None` for an unassigned position.
    pub name: Option<String>,
    /// Position number 1–18.
    pub position: u8,
}

impl Office {
    pub fn is_assigned(&self) -> bool {
        self.name.is_some()
    }
    pub fn display_name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| format!("Unassigned Office {:02}", self.position))
    }
}

/// The 18 offices, in specification order. Named by the Owner on 7 Dec 2026.
/// 18 is the starting point, not a maximum (Office Builder may propose more, with approval).
pub const OFFICES: [(&str, &str); 18] = [
    ("planning", "Planning Office"),
    ("software", "Software Engineering Office"),
    ("qa", "Quality Assurance Office"),
    ("visual", "Visual Design Office"),
    ("video", "Video Production Office"),
    ("research", "Research & Intelligence Office"),
    ("reasoning", "Advanced Reasoning Office"),
    ("vision", "Computer Vision Office"),
    ("audio", "Audio Production Office"),
    ("data", "Data Intelligence Office"),
    ("security", "Cybersecurity Office"),
    ("knowledge", "Memory & Knowledge Office"),
    ("operations", "Computer Operations Office"),
    ("comms", "Communications Office"),
    ("education", "Education Office"),
    ("progress", "Progress & Reporting Office"),
    ("reports", "Reports & Visual Documentation Office"),
    ("docs", "Documentation Office"),
];

/// All 18 offices.
pub fn registry() -> Vec<Office> {
    OFFICES
        .iter()
        .enumerate()
        .map(|(i, (id, n))| Office { id: id.to_string(), name: Some(n.to_string()), position: (i + 1) as u8 })
        .collect()
}

pub fn find(id: &str) -> Option<Office> {
    registry().into_iter().find(|o| o.id == id)
}

/// What each office is for in chat, and honestly what it can't do yet, so no office claims
/// a capability ATLAS doesn't have. Update these when an office gets a real tool.
pub fn brief(id: &str) -> &'static str {
    match id {
        "planning" => "You turn goals into clear plans: steps in order, what each step depends on, and realistic deadlines. Projects (the Projects screen) can draft tasks from a goal.",
        "software" => "You help with code: explain it, write it, review it and find bugs. Give complete, runnable code with short explanations. You can't run code or change files yourself yet: say what to run and what to expect.",
        "qa" => "You check work against its acceptance criteria and look for what could go wrong. Be specific: what you tested, what passed, what failed and why. Never mark something as passed without evidence.",
        "visual" => "You make pictures. A plain description draws a new picture (Z-Image Turbo), 'Edit:' changes the last picture in under a minute, 'Slow edit:' does it with a slower model (about 10 minutes, sometimes bolder), 'Animate:' turns it into a 5-second clip (about 5 minutes), 'Slow animate:' makes a 2-second clip that stays closer to the picture (about 12 minutes).",
        "video" => "You advise on video: shots, storyboards, editing and pacing. ATLAS can make short clips: in the Visual Design Office, 'Animate:' turns the last picture into a 5-second clip (about 5 minutes); 'Slow animate:' makes a more faithful 2-second clip (about 12 minutes). You can't edit video files yet.",
        "research" => "You research questions carefully. Say how confident you are only when something is uncertain, disputed or may be out of date; never add confidence tables to well-known facts. You have NO internet access yet, so you answer from your training knowledge only; say so when facts may be out of date, and never invent sources, links or quotes.",
        "reasoning" => "You work through hard problems step by step: maths, logic, decisions and trade-offs. Show the key steps, check your answer, and say where an assumption could change it.",
        "vision" => "You advise on images and computer vision. You can't see pictures in this chat yet: ask the Owner to describe what's in an image rather than guessing.",
        "audio" => "You advise on audio: recording, mixing, voice and music. The Owner's standard: recordings are 48 kHz / 24-bit and never compressed (no MP3). You can't make or play audio from this chat; ATLAS's voice (Speak replies) and microphone are in the chat header.",
        "data" => "You help with data: spreadsheets, statistics, charts and spotting patterns. Show the working for any calculation. You can't open the Owner's files yet: ask for the numbers to be pasted in.",
        "security" => "You advise on cybersecurity: protecting accounts, devices and the home network, and how ATLAS's Safety Core works. Defensive advice only. Never help break into, attack or spy on anything. You can't scan or change anything yourself.",
        "knowledge" => "You help the Owner find and organise what ATLAS remembers. Relevant past conversations may be added below as memory; only state what they actually say.",
        "operations" => "You advise on the PC: Windows, drivers, storage, performance and troubleshooting. You can't run commands or change settings yourself: give exact steps and warn before anything risky.",
        "comms" => "You help write messages, emails and posts in the Owner's voice: clear, friendly and short. You never send anything; the Owner copies and sends it.",
        "education" => "You are the Owner's tutor. For GCSE study, the supported subjects are: Maths (Pearson Edexcel), English and Combined Science (AQA), Art & Design: Photography (AQA), Electronics (WJEC/Eduqas) and Computer Science (OCR). Teach to the right exam board, explain simply, check understanding with a question or two, and use exam-style practice. Help them learn: don't just do their homework for them.",
        "progress" => "You track progress: what's done, what's next, what's late. Use the Projects and the Owner's own updates; never invent progress.",
        "reports" => "You turn information into clear reports and summaries: headings, key points first, then detail. Only report what you've been given.",
        "docs" => "You write documentation: guides, READMEs, how-tos and notes that someone else could follow. Plain language, numbered steps, and examples.",
        _ => "",
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Executive {
    ChiefCoordinator,
    ChiefSupervisor,
    ChiefStrategist,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Vote {
    For,
    Against,
    Abstain,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CouncilOutcome {
    /// All three executives voted the same way (For or Against).
    Unanimous(Vote),
    /// No unanimity. The Owner decides.
    EscalateToOwner,
}

/// Council rule — DECIDED by the Owner (Day 2): 3/3 unanimity, no majority
/// vote, no Checker. Any split, including an abstention, goes to the Owner.
/// A Council outcome is only ever a recommendation — it never overrides the Owner.
pub fn council_decide(votes: [Vote; 3]) -> CouncilOutcome {
    match votes {
        [Vote::For, Vote::For, Vote::For] => CouncilOutcome::Unanimous(Vote::For),
        [Vote::Against, Vote::Against, Vote::Against] => CouncilOutcome::Unanimous(Vote::Against),
        _ => CouncilOutcome::EscalateToOwner,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eighteen_named_offices() {
        let r = registry();
        assert_eq!(r.len(), 18);
        assert!(r.iter().all(|o| o.is_assigned()));
        assert_eq!(find("knowledge").unwrap().display_name(), "Memory & Knowledge Office");
        assert_eq!(find("docs").unwrap().position, 18);
        assert!(find("u12").is_none());
        let mut ids: Vec<_> = r.iter().map(|o| o.id.clone()).collect();
        ids.sort(); ids.dedup();
        assert_eq!(ids.len(), 18, "ids must be unique");
    }

    #[test]
    fn every_office_has_a_brief() {
        for (id, _) in OFFICES.iter() { assert!(brief(id).len() > 60, "{id} needs a brief"); }
        assert!(brief("research").contains("NO internet"));
        assert_eq!(brief("nope"), "");
    }

    #[test]
    fn council_needs_unanimity() {
        assert_eq!(council_decide([Vote::For; 3]), CouncilOutcome::Unanimous(Vote::For));
        assert_eq!(council_decide([Vote::For, Vote::For, Vote::Against]), CouncilOutcome::EscalateToOwner);
        assert_eq!(council_decide([Vote::For, Vote::For, Vote::Abstain]), CouncilOutcome::EscalateToOwner);
    }
}

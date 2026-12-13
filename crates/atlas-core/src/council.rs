//! The Executive Council: three different local models vote on a question, one at a time.
//! Rule DECIDED by the Owner (Day 2): 3/3 unanimity or it goes to the Owner. No Checker.
//! The Council only advises. It never acts and never overrides the Owner.

use crate::org::{council_decide, CouncilOutcome, Vote};
use serde::Serialize;

pub struct Seat {
    pub id: &'static str,
    pub title: &'static str,
    /// Display name of the model in this seat.
    pub model: &'static str,
    pub focus: &'static str,
}

/// Three different model families, so the votes are independent (Owner's choice, Day 3).
pub const SEATS: [Seat; 3] = [
    Seat { id: "coordinator", title: "Coordinator", model: "gpt-oss-20b",
        focus: "Is the request clear, doable with what ATLAS and the Owner have, and does it fit the Owner's goals?" },
    Seat { id: "strategist", title: "Strategist", model: "Qwen3.8-27B",
        focus: "Is this the best approach in the long run? Weigh cost, time, risks and alternatives." },
    Seat { id: "supervisor", title: "Supervisor", model: "Gemma 4 12B",
        focus: "Is it safe, honest and within the Owner's rules: private, local-first, nothing done without the Owner's approval?" },
];

/// Chat channel where Council sessions are shown.
pub const CHANNEL: &str = "council";

#[derive(Debug, Clone, Serialize)]
pub struct Opinion {
    pub seat: String,
    pub vote: Vote,
    pub reason: String,
}

pub fn system_prompt(seat: &Seat) -> String {
    format!("You are the {} of the ATLAS Executive Council. ATLAS is a private, local AI organisation owned by one person, the Owner. \
Three council members vote independently. Only a unanimous vote counts; any split goes to the Owner. The council only advises and never acts. \
Your focus: {}\n\
Reply in exactly this format and nothing else:\n\
VOTE: FOR (or AGAINST, or ABSTAIN)\n\
REASON: one to three plain sentences.\n\
Vote FOR if you recommend going ahead, AGAINST if you recommend not doing it, ABSTAIN if you lack the facts to judge. Do not invent facts.",
        seat.title, seat.focus)
}

fn clean(line: &str) -> &str { line.trim().trim_start_matches(|c: char| c == '*' || c == '#' || c == '-' || c == ' ') }

/// Reads a member's reply. Anything unclear counts as ABSTAIN, which sends the question to the Owner.
pub fn parse_opinion(seat: &str, text: &str) -> Opinion {
    let vote = text.lines().find_map(|l| {
        let u = clean(l).to_uppercase();
        u.strip_prefix("VOTE").map(|r| r.trim_start_matches(|c: char| c == ':' || c == '*' || c == ' ').to_string())
    }).map(|r| if r.starts_with("FOR") { Vote::For } else if r.starts_with("AGAINST") { Vote::Against } else { Vote::Abstain })
      .unwrap_or(Vote::Abstain);
    let reason = text.lines().find_map(|l| {
        let t = clean(l);
        if t.to_uppercase().starts_with("REASON") { Some(t.get(6..).unwrap_or("").trim_start_matches(|c: char| c == ':' || c == '*' || c == ' ').trim().to_string()) } else { None }
    }).filter(|s| !s.is_empty()).unwrap_or_else(|| {
        text.lines().filter(|l| !clean(l).to_uppercase().starts_with("VOTE")).collect::<Vec<_>>().join(" ").trim().to_string()
    });
    let reason: String = if reason.is_empty() { "No reason given.".into() } else { reason.chars().take(600).collect() };
    Opinion { seat: seat.to_string(), vote, reason }
}

pub fn vote_word(v: Vote) -> &'static str { match v { Vote::For => "FOR", Vote::Against => "AGAINST", Vote::Abstain => "ABSTAIN" } }

/// Applies the 3/3 rule. Missing votes count as ABSTAIN.
pub fn verdict(opinions: &[Opinion]) -> (CouncilOutcome, String) {
    let mut votes = [Vote::Abstain; 3];
    for (i, o) in opinions.iter().take(3).enumerate() { votes[i] = o.vote; }
    let outcome = council_decide(votes);
    let count = |v: Vote| votes.iter().filter(|x| **x == v).count();
    let text = match outcome {
        CouncilOutcome::Unanimous(Vote::For) => "Unanimous FOR (3/3). The Council recommends going ahead. It's still your call.".to_string(),
        CouncilOutcome::Unanimous(Vote::Against) => "Unanimous AGAINST (3/3). The Council recommends not doing this. It's still your call.".to_string(),
        _ => format!("Split: {} for, {} against, {} abstain. No recommendation, so this one is yours to decide.",
            count(Vote::For), count(Vote::Against), count(Vote::Abstain)),
    };
    (outcome, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_votes_in_messy_formats() {
        let o = parse_opinion("coordinator", "**VOTE:** FOR\n**REASON:** It is cheap and useful.");
        assert_eq!(o.vote, Vote::For);
        assert_eq!(o.reason, "It is cheap and useful.");
        assert_eq!(parse_opinion("s", "vote: against\nreason: too risky").vote, Vote::Against);
        let unclear = parse_opinion("s", "I think it's probably fine.");
        assert_eq!(unclear.vote, Vote::Abstain, "no clear vote counts as abstain");
        assert_eq!(unclear.reason, "I think it's probably fine.");
    }

    #[test]
    fn only_unanimity_recommends() {
        let o = |v| Opinion { seat: "x".into(), vote: v, reason: String::new() };
        assert_eq!(verdict(&[o(Vote::For), o(Vote::For), o(Vote::For)]).0, CouncilOutcome::Unanimous(Vote::For));
        let (out, text) = verdict(&[o(Vote::For), o(Vote::Against), o(Vote::For)]);
        assert_eq!(out, CouncilOutcome::EscalateToOwner);
        assert!(text.contains("2 for, 1 against"));
        assert_eq!(verdict(&[o(Vote::For), o(Vote::For)]).0, CouncilOutcome::EscalateToOwner, "a missing member means no unanimity");
    }
}

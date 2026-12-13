//! The revision library (13 Dec): pieces of real past papers, mark schemes and examiner reports from the exam boards'
//! own websites, built by tools/library.py into D:\ATLAS\library\library.db. Lessons look up the closest pieces.

use crate::memory::{similarity, Embedder};
use crate::Result;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Piece { pub label: String, pub url: String, pub kind: String, pub text: String, pub score: f32 }

/// The closest pieces for a topic in one subject: at most `k`, at most 2 from any one paper, best first.
pub fn lookup(db: &std::path::Path, embedder: &Embedder, subject: &str, topic: &str, k: usize) -> Result<Vec<Piece>> {
    if !db.exists() { return Ok(vec![]); }
    let con = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let q = embedder.embed(&[format!("Instruct: Given a GCSE revision topic, retrieve past exam questions, mark scheme points and examiner comments about it\nQuery: {topic}")])?.remove(0);
    let mut st = con.prepare("SELECT label, url, kind, text, embedding, source FROM chunks WHERE subject = ?1")?;
    let mut all: Vec<(Piece, String)> = st.query_map([subject], |r| {
        let blob: Vec<u8> = r.get(4)?;
        let e: Vec<f32> = blob.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        Ok((Piece { label: r.get(0)?, url: r.get(1)?, kind: r.get(2)?, text: r.get(3)?, score: if e.len() == q.len() { similarity(&q, &e) } else { 0.0 } }, r.get::<_, String>(5)?))
    })?.filter_map(|x| x.ok()).collect();
    all.sort_by(|a, b| b.0.score.partial_cmp(&a.0.score).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Piece> = Vec::new();
    let mut per: std::collections::HashMap<String, usize> = Default::default();
    for (p, src) in all {
        if out.len() >= k || p.score < 0.30 { break; }
        let n = per.entry(src).or_default();
        if *n >= 2 { continue; }
        *n += 1; out.push(p);
    }
    Ok(out)
}

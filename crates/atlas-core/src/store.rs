//! SQLite storage, including the append-only, hash-chained audit trail.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::Result;

const SCHEMA: &str = r#"
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS tasks (
  id INTEGER PRIMARY KEY, title TEXT NOT NULL, objective TEXT NOT NULL,
  office TEXT NOT NULL, status TEXT NOT NULL, model TEXT NOT NULL,
  output_path TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS criteria (
  id INTEGER PRIMARY KEY, task_id INTEGER NOT NULL REFERENCES tasks(id),
  text TEXT NOT NULL, verified INTEGER NOT NULL DEFAULT 0, evidence TEXT, verified_by TEXT);
CREATE TABLE IF NOT EXISTS approvals (
  id INTEGER PRIMARY KEY, task_id INTEGER NOT NULL REFERENCES tasks(id),
  office TEXT NOT NULL, capability TEXT NOT NULL, summary TEXT NOT NULL, reason TEXT NOT NULL,
  state TEXT NOT NULL, created_at TEXT NOT NULL, decided_at TEXT);
CREATE TABLE IF NOT EXISTS messages (
  id INTEGER PRIMARY KEY, channel TEXT NOT NULL, author TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS audit (
  seq INTEGER PRIMARY KEY, ts TEXT NOT NULL, actor TEXT NOT NULL, action TEXT NOT NULL,
  detail TEXT NOT NULL, prev_hash TEXT NOT NULL, hash TEXT NOT NULL);
CREATE TRIGGER IF NOT EXISTS audit_no_update BEFORE UPDATE ON audit BEGIN SELECT RAISE(ABORT,'audit is append-only'); END;
CREATE TRIGGER IF NOT EXISTS audit_no_delete BEFORE DELETE ON audit BEGIN SELECT RAISE(ABORT,'audit is append-only'); END;
"#;

pub const GENESIS: &str = "ATLAS-GENESIS";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub seq: i64,
    pub ts: String,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub prev_hash: String,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Criterion {
    pub id: i64,
    pub text: String,
    pub verified: bool,
    pub evidence: Option<String>,
    pub verified_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub objective: String,
    pub office: String,
    pub status: String,
    pub model: String,
    pub output_path: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub criteria: Vec<Criterion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Approval {
    pub id: i64,
    pub task_id: i64,
    pub office: String,
    pub capability: String,
    pub summary: String,
    pub reason: String,
    pub state: String,
    pub created_at: String,
    pub decided_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: i64,
    pub channel: String,
    pub author: String,
    pub text: String,
    pub created_at: String,
}

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn chain_hash(prev: &str, seq: i64, ts: &str, actor: &str, action: &str, detail: &str) -> String {
    let mut h = Sha256::new();
    for part in [prev, &seq.to_string(), ts, actor, action, detail] {
        h.update(part.as_bytes());
        h.update([0x1f]); // unit separator so fields can't run together
    }
    hex::encode(h.finalize())
}

/// Recomputes every audit hash on any connection. Returns the first broken sequence number, if any.
pub fn verify_chain(conn: &Connection) -> Result<Option<i64>> {
    let mut st = conn.prepare("SELECT seq,ts,actor,action,detail,prev_hash,hash FROM audit ORDER BY seq ASC")?;

    let mut rows = st.query([])?;
    let mut prev = GENESIS.to_string();
    let mut expect_seq = 1i64;
    while let Some(r) = rows.next()? {
        let (seq, ts, actor, action, detail, p, h): (i64, String, String, String, String, String, String) =
        (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?);
        if seq != expect_seq || p != prev || chain_hash(&p, seq, &ts, &actor, &action, &detail) != h {
        return Ok(Some(seq));
        }
        prev = h;
        expect_seq += 1;
    }
    Ok(None)
}

pub struct Store {
    pub(crate) conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        Self::migrate(&conn)?;
        Ok(Self { conn })
    }

    #[cfg(test)]
    pub fn memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::migrate(&conn)?;
        Ok(Self { conn })
    }

    fn migrate(conn: &Connection) -> Result<()> {
        conn.execute_batch(SCHEMA)?;
        conn.execute_batch(crate::models::SCHEMA)?;
        conn.execute_batch(crate::eval::SCHEMA)?;
        conn.execute_batch(crate::projects::SCHEMA)?;
        conn.execute_batch(crate::memory::SCHEMA)?;
        Ok(())
    }

    // ---------- key/value ----------
    pub fn get_kv(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set_kv(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // ---------- audit ----------
    pub fn audit(&self, actor: &str, action: &str, detail: &str) -> Result<AuditEntry> {
        let last: Option<(i64, String)> = self
            .conn
            .query_row("SELECT seq, hash FROM audit ORDER BY seq DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let (seq, prev) = match last {
            Some((s, h)) => (s + 1, h),
            None => (1, GENESIS.to_string()),
        };
        let ts = now();
        let hash = chain_hash(&prev, seq, &ts, actor, action, detail);
        self.conn.execute(
            "INSERT INTO audit(seq,ts,actor,action,detail,prev_hash,hash) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![seq, ts, actor, action, detail, prev, hash],
        )?;
        Ok(AuditEntry { seq, ts, actor: actor.into(), action: action.into(), detail: detail.into(), prev_hash: prev, hash })
    }

    pub fn audit_tail(&self, limit: i64) -> Result<Vec<AuditEntry>> {
        let mut st = self.conn.prepare(
            "SELECT seq,ts,actor,action,detail,prev_hash,hash FROM audit ORDER BY seq DESC LIMIT ?1",
        )?;
        let rows = st.query_map([limit], |r| {
            Ok(AuditEntry { seq: r.get(0)?, ts: r.get(1)?, actor: r.get(2)?, action: r.get(3)?, detail: r.get(4)?, prev_hash: r.get(5)?, hash: r.get(6)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Recomputes every hash. Returns the first broken sequence number, if any.
    pub fn verify_audit(&self) -> Result<Option<i64>> { verify_chain(&self.conn) }

    // ---------- tasks ----------
    pub fn create_task(&self, title: &str, objective: &str, office: &str, model: &str, criteria: &[String]) -> Result<i64> {
        let ts = now();
        self.conn.execute(
            "INSERT INTO tasks(title,objective,office,status,model,created_at,updated_at) VALUES(?1,?2,?3,'planned',?4,?5,?5)",
            params![title, objective, office, model, ts],
        )?;
        let id = self.conn.last_insert_rowid();
        for c in criteria {
            self.conn.execute("INSERT INTO criteria(task_id,text) VALUES(?1,?2)", params![id, c])?;
        }
        Ok(id)
    }
    pub fn set_task_status(&self, id: i64, status: &str) -> Result<()> {
        self.conn.execute("UPDATE tasks SET status=?2, updated_at=?3 WHERE id=?1", params![id, status, now()])?;
        Ok(())
    }
    pub fn set_task_output(&self, id: i64, path: &str) -> Result<()> {
        self.conn.execute("UPDATE tasks SET output_path=?2, updated_at=?3 WHERE id=?1", params![id, path, now()])?;
        Ok(())
    }
    pub fn verify_criterion(&self, id: i64, evidence: &str, by: &str) -> Result<()> {
        self.conn.execute("UPDATE criteria SET verified=1, evidence=?2, verified_by=?3 WHERE id=?1", params![id, evidence, by])?;
        Ok(())
    }
    pub fn task(&self, id: i64) -> Result<Option<Task>> {
        Ok(self.tasks()?.into_iter().find(|t| t.id == id))
    }
    pub fn tasks(&self) -> Result<Vec<Task>> {
        let mut st = self.conn.prepare(
            "SELECT id,title,objective,office,status,model,output_path,created_at,updated_at FROM tasks ORDER BY id DESC",
        )?;
        let mut tasks: Vec<Task> = st
            .query_map([], |r| {
                Ok(Task {
                    id: r.get(0)?, title: r.get(1)?, objective: r.get(2)?, office: r.get(3)?, status: r.get(4)?,
                    model: r.get(5)?, output_path: r.get(6)?, created_at: r.get(7)?, updated_at: r.get(8)?, criteria: vec![],
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut cs = self.conn.prepare("SELECT id,text,verified,evidence,verified_by FROM criteria WHERE task_id=?1 ORDER BY id")?;
        for t in tasks.iter_mut() {
            t.criteria = cs
                .query_map([t.id], |r| {
                    Ok(Criterion { id: r.get(0)?, text: r.get(1)?, verified: r.get::<_, i64>(2)? == 1, evidence: r.get(3)?, verified_by: r.get(4)? })
                })?
                .collect::<std::result::Result<_, _>>()?;
        }
        Ok(tasks)
    }

    // ---------- approvals ----------
    pub fn create_approval(&self, task_id: i64, office: &str, capability_json: &str, summary: &str, reason: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO approvals(task_id,office,capability,summary,reason,state,created_at) VALUES(?1,?2,?3,?4,?5,'pending',?6)",
            params![task_id, office, capability_json, summary, reason, now()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn set_approval_state(&self, id: i64, state: &str) -> Result<()> {
        self.conn.execute("UPDATE approvals SET state=?2, decided_at=?3 WHERE id=?1", params![id, state, now()])?;
        Ok(())
    }
    pub fn approvals(&self) -> Result<Vec<Approval>> {
        let mut st = self.conn.prepare(
            "SELECT id,task_id,office,capability,summary,reason,state,created_at,decided_at FROM approvals ORDER BY (state='pending') DESC, id DESC",
        )?;
        let rows = st.query_map([], |r| {
            Ok(Approval { id: r.get(0)?, task_id: r.get(1)?, office: r.get(2)?, capability: r.get(3)?, summary: r.get(4)?, reason: r.get(5)?, state: r.get(6)?, created_at: r.get(7)?, decided_at: r.get(8)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
    pub fn approval(&self, id: i64) -> Result<Option<Approval>> {
        Ok(self.approvals()?.into_iter().find(|a| a.id == id))
    }

    // ---------- messages ----------
    pub fn add_message(&self, channel: &str, author: &str, text: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO messages(channel,author,text,created_at) VALUES(?1,?2,?3,?4)",
            params![channel, author, text, now()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn messages(&self, channel: &str) -> Result<Vec<Message>> {
        let mut st = self.conn.prepare("SELECT id,channel,author,text,created_at FROM messages WHERE channel=?1 ORDER BY id")?;
        let rows = st.query_map([channel], |r| {
            Ok(Message { id: r.get(0)?, channel: r.get(1)?, author: r.get(2)?, text: r.get(3)?, created_at: r.get(4)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Every chat whose channel is `base` or starts with "`base`~": (channel, first message from the Owner,
    /// last message time, message count), most recent first.
    pub fn chat_threads(&self, base: &str) -> Result<Vec<(String, String, String, i64)>> {
        let mut st = self.conn.prepare(
            "SELECT channel, COALESCE((SELECT text FROM messages f WHERE f.channel=m.channel AND f.author='owner' ORDER BY id LIMIT 1), ''),
                    MAX(created_at), COUNT(*) FROM messages m WHERE channel=?1 OR channel LIKE ?2 GROUP BY channel ORDER BY MAX(id) DESC")?;
        let rows = st.query_map(rusqlite::params![base, format!("{base}~%")], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Deletes one chat's messages and what memory learned from them. Returns how many messages went.
    pub fn delete_chat(&self, channel: &str) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM memory_chunks WHERE ref IN (SELECT 'msg:' || id FROM messages WHERE channel=?1)", [channel])?;
        let n = tx.execute("DELETE FROM messages WHERE channel=?1", [channel])?;
        tx.commit()?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_chain_verifies_and_is_append_only() {
        let s = Store::memory().unwrap();
        s.audit("owner", "test.one", "a").unwrap();
        s.audit("planning", "test.two", "b").unwrap();
        s.audit("qa", "test.three", "c").unwrap();
        assert_eq!(s.verify_audit().unwrap(), None);
        assert!(s.conn.execute("UPDATE audit SET detail='x' WHERE seq=2", []).is_err());
        assert!(s.conn.execute("DELETE FROM audit WHERE seq=2", []).is_err());
    }

    #[test]
    fn tampering_is_detected() {
        let s = Store::memory().unwrap();
        s.audit("owner", "a", "1").unwrap();
        s.audit("owner", "b", "2").unwrap();
        // Simulate someone bypassing the triggers.
        s.conn.execute_batch("DROP TRIGGER audit_no_update; UPDATE audit SET detail='forged' WHERE seq=1;").unwrap();
        assert_eq!(s.verify_audit().unwrap(), Some(1));
    }
}

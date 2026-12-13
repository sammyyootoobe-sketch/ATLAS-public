//! Projects: the Owner's projects, broken into tasks with an office, a deadline and dependencies.
//! Rules: a task can't be done while anything it depends on isn't; dependencies can't loop;
//! a finished task can't be reopened while finished work depends on it. Progress = done / total.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::store::{now, Store};
use crate::{AtlasError, Result};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS projects (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, goal TEXT NOT NULL DEFAULT '', deadline TEXT,
  archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS project_items (
  id INTEGER PRIMARY KEY, project_id INTEGER NOT NULL REFERENCES projects(id), title TEXT NOT NULL,
  office TEXT, deadline TEXT, done INTEGER NOT NULL DEFAULT 0, done_at TEXT, created_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS item_deps (
  item_id INTEGER NOT NULL REFERENCES project_items(id), depends_on INTEGER NOT NULL REFERENCES project_items(id),
  PRIMARY KEY (item_id, depends_on));
"#;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: i64,
    pub title: String,
    pub office: Option<String>,
    pub deadline: Option<String>,
    pub done: bool,
    pub done_at: Option<String>,
    pub depends_on: Vec<i64>,
    /// "done", "ready" (can be worked on now) or "blocked" (waiting on other tasks).
    pub status: String,
    pub waiting_on: Vec<i64>,
    pub overdue: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub goal: String,
    pub deadline: Option<String>,
    pub archived: bool,
    pub created_at: String,
    pub items: Vec<Item>,
    pub done: usize,
    pub total: usize,
    pub overdue: bool,
}

/// Accepts "" (no deadline) or a real calendar date "YYYY-MM-DD".
pub fn check_date(d: Option<&str>) -> Result<Option<String>> {
    let Some(d) = d.map(str::trim).filter(|d| !d.is_empty()) else { return Ok(None) };
    chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| AtlasError::Invalid(format!("'{d}' isn't a date (use YYYY-MM-DD)")))?;
    Ok(Some(d.to_string()))
}

pub fn today() -> String { chrono::Utc::now().format("%Y-%m-%d").to_string() }

/// A task the Planning Office suggests. `needs` are positions of EARLIER tasks in the same draft,
/// so a draft can never contain a loop. Nothing is saved until the Owner accepts it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DraftTask { pub title: String, pub office: Option<String>, pub needs: Vec<usize> }

pub fn plan_system_prompt() -> String {
    let offices: Vec<String> = crate::org::registry().iter().map(|o| format!("{} = {}", o.id, o.display_name())).collect();
    format!("You are the Planning Office of ATLAS, the Owner's private local AI organisation. Break the Owner's goal into 3 to 10 \
concrete tasks in a sensible order. Reply with ONLY a JSON array, no other text. Each item: \
{{\"title\": short imperative task (max 100 characters), \"office\": one office id from the list or null, \"needs\": array of the \
0-based positions of EARLIER tasks in your array that must be finished first}}. Don't invent facts about the Owner. \
Offices: {}.", offices.join("; "))
}

/// Reads the model's answer: the first JSON array in it. Bad offices become none; `needs` that
/// point forward, at itself or out of range are dropped; at most 15 tasks.
pub fn parse_plan(text: &str) -> Result<Vec<DraftTask>> {
    let start = text.find('[').ok_or_else(|| AtlasError::Invalid("the Planning Office didn't return a task list".into()))?;
    let end = text.rfind(']').filter(|e| *e > start).ok_or_else(|| AtlasError::Invalid("the task list was cut off".into()))?;
    let v: Vec<serde_json::Value> = serde_json::from_str(&text[start..=end]).map_err(|e| AtlasError::Invalid(format!("unreadable task list: {e}")))?;
    let mut out = Vec::new();
    for (i, t) in v.iter().take(15).enumerate() {
        let title: String = t["title"].as_str().unwrap_or("").trim().chars().take(300).collect();
        if title.is_empty() { continue; }
        let office = t["office"].as_str().map(str::to_string).filter(|o| crate::org::find(o).is_some());
        let mut needs: Vec<usize> = t["needs"].as_array().map(|a| a.iter().filter_map(|n| n.as_u64()).map(|n| n as usize).filter(|n| *n < i).collect()).unwrap_or_default();
        needs.sort(); needs.dedup();
        out.push(DraftTask { title, office, needs });
    }
    // Re-map positions if any empty titles were skipped (keep only needs that still point at kept, earlier tasks).
    if out.len() < v.len().min(15) {
        let kept: Vec<usize> = v.iter().take(15).enumerate().filter(|(_, t)| !t["title"].as_str().unwrap_or("").trim().is_empty()).map(|(i, _)| i).collect();
        for (new_i, d) in out.iter_mut().enumerate() {
            d.needs = d.needs.iter().filter_map(|old| kept.iter().position(|k| k == old)).filter(|p| *p < new_i).collect();
        }
    }
    if out.is_empty() { return Err(AtlasError::Invalid("the Planning Office returned no tasks".into())); }
    Ok(out)
}

impl Store {
    pub fn create_project(&self, name: &str, goal: &str, deadline: Option<&str>) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() || name.len() > 120 { return Err(AtlasError::Invalid("project name must be 1-120 characters".into())); }
        let deadline = check_date(deadline)?;
        self.conn.execute("INSERT INTO projects(name,goal,deadline,created_at) VALUES(?1,?2,?3,?4)", params![name, goal.trim(), deadline, now()])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn archive_project(&self, id: i64, archived: bool) -> Result<()> {
        let n = self.conn.execute("UPDATE projects SET archived=?2 WHERE id=?1", params![id, archived as i64])?;
        if n == 0 { return Err(AtlasError::NotFound(format!("project {id}"))); }
        Ok(())
    }

    pub fn add_item(&self, project: i64, title: &str, office: Option<&str>, deadline: Option<&str>, depends_on: &[i64]) -> Result<i64> {
        let title = title.trim();
        if title.is_empty() || title.len() > 300 { return Err(AtlasError::Invalid("task must be 1-300 characters".into())); }
        let exists: Option<i64> = self.conn.query_row("SELECT id FROM projects WHERE id=?1", [project], |r| r.get(0)).optional()?;
        if exists.is_none() { return Err(AtlasError::NotFound(format!("project {project}"))); }
        let office = office.map(str::trim).filter(|o| !o.is_empty());
        if let Some(o) = office { if crate::org::find(o).is_none() { return Err(AtlasError::Invalid(format!("unknown office '{o}'"))); } }
        let deadline = check_date(deadline)?;
        self.conn.execute("INSERT INTO project_items(project_id,title,office,deadline,created_at) VALUES(?1,?2,?3,?4,?5)",
            params![project, title, office, deadline, now()])?;
        let id = self.conn.last_insert_rowid();
        for d in depends_on { self.add_dependency(id, *d)?; }
        Ok(id)
    }

    fn item_project(&self, id: i64) -> Result<i64> {
        self.conn.query_row("SELECT project_id FROM project_items WHERE id=?1", [id], |r| r.get(0)).optional()?
            .ok_or_else(|| AtlasError::NotFound(format!("task {id}")))
    }
    fn item_title(&self, id: i64) -> String {
        self.conn.query_row("SELECT title FROM project_items WHERE id=?1", [id], |r| r.get(0)).unwrap_or_else(|_| format!("task {id}"))
    }
    fn deps_of(&self, id: i64) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare("SELECT depends_on FROM item_deps WHERE item_id=?1 ORDER BY depends_on")?;
        let v = st.query_map([id], |r| r.get(0))?.collect::<std::result::Result<Vec<i64>, _>>()?;
        Ok(v)
    }

    /// `item` can't start until `depends_on` is done. Same project only; no loops.
    pub fn add_dependency(&self, item: i64, depends_on: i64) -> Result<()> {
        if item == depends_on { return Err(AtlasError::Invalid("a task can't depend on itself".into())); }
        if self.item_project(item)? != self.item_project(depends_on)? { return Err(AtlasError::Invalid("tasks must be in the same project".into())); }
        // Loop check: if `depends_on` already (indirectly) waits for `item`, this would close a loop.
        let mut stack = vec![depends_on];
        let mut seen = std::collections::HashSet::new();
        while let Some(x) = stack.pop() {
            if x == item { return Err(AtlasError::Invalid(format!("that would make a loop: \"{}\" already waits for \"{}\"", self.item_title(depends_on), self.item_title(item)))); }
            if seen.insert(x) { stack.extend(self.deps_of(x)?); }
        }
        self.conn.execute("INSERT OR IGNORE INTO item_deps(item_id,depends_on) VALUES(?1,?2)", params![item, depends_on])?;
        Ok(())
    }

    pub fn set_item_done(&self, id: i64, done: bool) -> Result<()> {
        self.item_project(id)?;
        if done {
            let open: Vec<i64> = self.deps_of(id)?.into_iter().filter(|d| !self.is_done(*d).unwrap_or(false)).collect();
            if let Some(d) = open.first() { return Err(AtlasError::Invalid(format!("still waiting on \"{}\"", self.item_title(*d)))); }
            self.conn.execute("UPDATE project_items SET done=1, done_at=?2 WHERE id=?1", params![id, now()])?;
        } else {
            let after: Option<i64> = self.conn.query_row(
                "SELECT d.item_id FROM item_deps d JOIN project_items i ON i.id=d.item_id WHERE d.depends_on=?1 AND i.done=1 LIMIT 1",
                [id], |r| r.get(0)).optional()?;
            if let Some(a) = after { return Err(AtlasError::Invalid(format!("\"{}\" is already done and depends on this", self.item_title(a)))); }
            self.conn.execute("UPDATE project_items SET done=0, done_at=NULL WHERE id=?1", [id])?;
        }
        Ok(())
    }
    fn is_done(&self, id: i64) -> Result<bool> {
        Ok(self.conn.query_row("SELECT done FROM project_items WHERE id=?1", [id], |r| r.get::<_, i64>(0))? == 1)
    }

    /// Removes a task the Owner no longer wants. Refused while other tasks depend on it.
    pub fn delete_item(&self, id: i64) -> Result<()> {
        self.item_project(id)?;
        let user: Option<i64> = self.conn.query_row("SELECT item_id FROM item_deps WHERE depends_on=?1 LIMIT 1", [id], |r| r.get(0)).optional()?;
        if let Some(u) = user { return Err(AtlasError::Invalid(format!("\"{}\" depends on it - remove that link first", self.item_title(u)))); }
        self.conn.execute("DELETE FROM item_deps WHERE item_id=?1", [id])?;
        self.conn.execute("DELETE FROM project_items WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn projects(&self, include_archived: bool, today: &str) -> Result<Vec<Project>> {
        let mut st = self.conn.prepare("SELECT id,name,goal,deadline,archived,created_at FROM projects ORDER BY archived, id DESC")?;
        let mut ps: Vec<Project> = st.query_map([], |r| Ok(Project {
            id: r.get(0)?, name: r.get(1)?, goal: r.get(2)?, deadline: r.get(3)?, archived: r.get::<_, i64>(4)? == 1,
            created_at: r.get(5)?, items: vec![], done: 0, total: 0, overdue: false,
        }))?.collect::<std::result::Result<_, _>>()?;
        ps.retain(|p| include_archived || !p.archived);
        let mut it = self.conn.prepare("SELECT id,title,office,deadline,done,done_at FROM project_items WHERE project_id=?1 ORDER BY id")?;
        for p in ps.iter_mut() {
            let rows: Vec<(i64, String, Option<String>, Option<String>, bool, Option<String>)> = it
                .query_map([p.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, i64>(4)? == 1, r.get(5)?)))?
                .collect::<std::result::Result<_, _>>()?;
            let done: std::collections::HashSet<i64> = rows.iter().filter(|r| r.4).map(|r| r.0).collect();
            for (id, title, office, deadline, is_done, done_at) in rows {
                let depends_on = self.deps_of(id)?;
                let waiting_on: Vec<i64> = depends_on.iter().copied().filter(|d| !done.contains(d)).collect();
                let status = if is_done { "done" } else if waiting_on.is_empty() { "ready" } else { "blocked" };
                let overdue = !is_done && deadline.as_deref().map(|d| d < today).unwrap_or(false);
                p.items.push(Item { id, title, office, deadline, done: is_done, done_at, depends_on, status: status.into(), waiting_on, overdue });
            }
            p.total = p.items.len();
            p.done = p.items.iter().filter(|i| i.done).count();
            p.overdue = p.done < p.total.max(1) && p.deadline.as_deref().map(|d| d < today).unwrap_or(false);
        }
        Ok(ps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_parser_is_strict() {
        let text = r#"Sure! Here is the plan:
[{"title":"Pick photos","office":"visual","needs":[]},
 {"title":"Write text","office":"docs","needs":[0]},
 {"title":"","office":"qa","needs":[]},
 {"title":"Lay out poster","office":"not-an-office","needs":[0,1,3,5]}]
Hope that helps"#;
        let p = parse_plan(text).unwrap();
        assert_eq!(p.len(), 3, "empty title skipped");
        assert_eq!(p[1], DraftTask { title: "Write text".into(), office: Some("docs".into()), needs: vec![0] });
        assert_eq!(p[2].office, None, "unknown office dropped");
        assert_eq!(p[2].needs, vec![0, 1], "forward/self/out-of-range needs dropped, positions re-mapped");
        assert!(parse_plan("I can't help with that").is_err());
        assert!(plan_system_prompt().contains("knowledge = Memory & Knowledge Office"));
    }

    #[test]
    fn dependencies_block_and_unblock() {
        let s = Store::memory().unwrap();
        let p = s.create_project("Night Signal demo", "Playable chapter 1", Some("2027-02-01")).unwrap();
        let design = s.add_item(p, "Design the level", Some("visual"), None, &[]).unwrap();
        let build = s.add_item(p, "Build it in Unreal", Some("software"), Some("2026-12-20"), &[design]).unwrap();
        let test = s.add_item(p, "Playtest", Some("qa"), None, &[build]).unwrap();
        let get = |id| s.projects(false, "2026-12-08").unwrap()[0].items.iter().find(|i| i.id == id).unwrap().clone();
        assert_eq!(get(design).status, "ready");
        assert_eq!(get(build).status, "blocked");
        assert_eq!(get(build).waiting_on, vec![design]);
        assert!(s.set_item_done(build, true).is_err(), "can't finish before what it depends on");
        s.set_item_done(design, true).unwrap();
        assert_eq!(get(build).status, "ready");
        s.set_item_done(build, true).unwrap();
        assert!(s.set_item_done(design, false).is_err(), "can't reopen while finished work depends on it");
        assert!(s.delete_item(build).is_err(), "can't delete while another task depends on it");
        s.set_item_done(test, true).unwrap();
        let pr = &s.projects(false, "2026-12-08").unwrap()[0];
        assert_eq!((pr.done, pr.total), (3, 3));
    }

    #[test]
    fn no_loops_and_valid_input() {
        let s = Store::memory().unwrap();
        let p = s.create_project("P", "", None).unwrap();
        let a = s.add_item(p, "A", None, None, &[]).unwrap();
        let b = s.add_item(p, "B", None, None, &[a]).unwrap();
        let c = s.add_item(p, "C", None, None, &[b]).unwrap();
        assert!(s.add_dependency(a, c).is_err(), "A -> C -> B -> A would loop");
        assert!(s.add_dependency(a, a).is_err());
        let q = s.create_project("Q", "", None).unwrap();
        let x = s.add_item(q, "X", None, None, &[]).unwrap();
        assert!(s.add_dependency(x, a).is_err(), "different projects");
        assert!(s.add_item(p, "bad office", Some("u12"), None, &[]).is_err());
        assert!(s.add_item(p, "bad date", None, Some("31/12/2026"), &[]).is_err());
        assert!(s.add_item(p, "bad date", None, Some("2026-02-30"), &[]).is_err());
        assert!(s.create_project("  ", "", None).is_err());
    }

    #[test]
    fn overdue_and_archive() {
        let s = Store::memory().unwrap();
        let p = s.create_project("Coursework", "", Some("2026-12-01")).unwrap();
        let t = s.add_item(p, "Write up", None, Some("2026-12-05"), &[]).unwrap();
        let pr = &s.projects(false, "2026-12-08").unwrap()[0];
        assert!(pr.overdue && pr.items[0].overdue);
        s.set_item_done(t, true).unwrap();
        let pr = &s.projects(false, "2026-12-08").unwrap()[0];
        assert!(!pr.overdue && !pr.items[0].overdue, "finished work isn't overdue");
        s.archive_project(p, true).unwrap();
        assert!(s.projects(false, "2026-12-08").unwrap().is_empty());
        assert_eq!(s.projects(true, "2026-12-08").unwrap().len(), 1);
    }
}

//! The Safety Core.
//!
//! Every action an office wants to take is described as a [`Capability`] and
//! passed through [`SafetyCore::check`] *before* it happens. The rules here are
//! compiled in: no office, Council member or configuration file can change them.
//! Offices can only ever receive the same or *less* access than this ceiling.
//!
//! Owner's rules (8 Dec 2026): reading, creating new files, going online and running code are allowed.
//! Deleting, overwriting, files over 500 MB, passwords/logins, camera/microphone, sending anything as
//! the Owner and changing the production model always ask first. Windows, program folders and ATLAS's
//! own records and backups can never be written or deleted. Pause / Emergency Stop deny everything.

use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "target")]
pub enum Capability {
    ReadFile(PathBuf),
    /// Write with unknown size (treated as small).
    WriteFile(PathBuf),
    /// Write `bytes` bytes to the path.
    WriteSized(PathBuf, u64),
    DeleteFile(PathBuf),
    Network(String),
    RunCode(String),
    /// Anything sent as the Owner (email, messages, posts).
    SendEmail(String),
    Camera,
    Microphone,
    Credentials,
    /// Make an evaluated model the production model (model record id).
    PromoteModel(i64),
}

impl Capability {
    pub fn describe(&self) -> String {
        match self {
            Capability::ReadFile(p) => format!("Read file {}", p.display()),
            Capability::WriteFile(p) => format!("Write file {}", p.display()),
            Capability::WriteSized(p, b) => format!("Write file {} ({})", p.display(), human_size(*b)),
            Capability::DeleteFile(p) => format!("Delete {}", p.display()),
            Capability::Network(h) => format!("Network access to {h}"),
            Capability::RunCode(c) => format!("Run code: {c}"),
            Capability::SendEmail(to) => format!("Send as you to {to}"),
            Capability::Camera => "Use a camera".into(),
            Capability::Microphone => "Use a microphone".into(),
            Capability::Credentials => "Access stored credentials".into(),
            Capability::PromoteModel(id) => format!("Make model #{id} the production model"),
        }
    }
}

/// Files bigger than this need the Owner's approval (Owner, 8 Dec 2026).
pub const BIG_FILE_BYTES: u64 = 500 * 1_000_000;

fn human_size(b: u64) -> String {
    if b >= 1_000_000_000 { format!("{:.1} GB", b as f64 / 1e9) } else if b >= 1_000_000 { format!("{:.0} MB", b as f64 / 1e6) } else { format!("{} KB", b.div_ceil(1000)) }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "decision", content = "reason")]
pub enum Decision {
    Allow,
    AskOwner(String),
    Deny(String),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SystemState {
    Running,
    /// No new actions start. Only the Owner can resume.
    Paused,
    /// Emergency Stop: everything halted. Only the Owner can clear it.
    Stopped,
}

impl SystemState {
    pub fn as_str(&self) -> &'static str {
        match self {
            SystemState::Running => "running",
            SystemState::Paused => "paused",
            SystemState::Stopped => "stopped",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "running" => Some(Self::Running),
            "paused" => Some(Self::Paused),
            "stopped" => Some(Self::Stopped),
            _ => None,
        }
    }
}

pub struct SafetyCore {
    data_root: PathBuf,
}

impl SafetyCore {
    pub fn new(data_root: impl Into<PathBuf>) -> Self {
        Self { data_root: data_root.into() }
    }

    /// Where offices save their work.
    pub fn projects_root(&self) -> PathBuf {
        self.data_root.join("projects")
    }

    /// Never written or deleted by anyone but ATLAS's own core: the OS, programs, ATLAS's database,
    /// audit trail and backups.
    fn protected(&self, p: &Path) -> bool {
        let mut roots: Vec<PathBuf> = vec![self.data_root.join("system"), self.data_root.join("backups")];
        if cfg!(windows) {
            for r in [r"C:\Windows", r"C:\Program Files", r"C:\Program Files (x86)", r"C:\ProgramData", r"E:\ATLAS-Backups"] { roots.push(PathBuf::from(r)); }
        }
        roots.iter().any(|r| under(p, r))
    }

    pub fn check(&self, state: SystemState, office_id: &str, cap: &Capability) -> Decision {
        // 1. Emergency controls override everything.
        match state {
            SystemState::Stopped => return Decision::Deny("Emergency Stop is active".into()),
            SystemState::Paused => return Decision::Deny("ATLAS is paused by the Owner".into()),
            SystemState::Running => {}
        }
        // 2. Only real, assigned offices can act.
        match crate::org::find(office_id) {
            Some(o) if o.is_assigned() => {}
            Some(_) => return Decision::Deny("Unassigned office positions cannot act".into()),
            None => return Decision::Deny(format!("Unknown office '{office_id}'")),
        }
        // 3. The Owner's rules.
        match cap {
            Capability::Credentials => Decision::AskOwner("Passwords and logins always need your approval".into()),
            Capability::Camera | Capability::Microphone => Decision::AskOwner("The camera and microphone always need your approval".into()),
            Capability::PromoteModel(_) => match office_id {
                "qa" => Decision::AskOwner("Production models never change without Owner approval".into()),
                _ => Decision::Deny("Only Quality Assurance can propose a production model".into()),
            },
            Capability::SendEmail(_) => Decision::AskOwner("Sending anything as you always needs your approval".into()),
            Capability::Network(_) => Decision::Allow,
            Capability::RunCode(_) => Decision::Allow,
            Capability::ReadFile(p) => {
                if !clean(p) { Decision::Deny("Paths must be complete and can't contain ..".into()) }
                else if secret(p) { Decision::AskOwner("This looks like a password or login file".into()) }
                else { Decision::Allow }
            }
            Capability::WriteFile(p) => self.write(p, None),
            Capability::WriteSized(p, b) => self.write(p, Some(*b)),
            Capability::DeleteFile(p) => {
                if !clean(p) { Decision::Deny("Paths must be complete and can't contain ..".into()) }
                else if self.protected(p) { Decision::Deny("Windows, program folders and ATLAS's own records and backups can't be deleted".into()) }
                else { Decision::AskOwner("Deleting always needs your approval".into()) }
            }
        }
    }

    fn write(&self, p: &Path, bytes: Option<u64>) -> Decision {
        if !clean(p) { return Decision::Deny("Paths must be complete and can't contain ..".into()); }
        if self.protected(p) { return Decision::Deny("Windows, program folders and ATLAS's own records and backups can't be written".into()); }
        if secret(p) { return Decision::AskOwner("This looks like a password or login file".into()); }
        if p.exists() { return Decision::AskOwner("Overwriting an existing file needs your approval".into()); }
        if bytes.is_some_and(|b| b > BIG_FILE_BYTES) { return Decision::AskOwner(format!("Files over {} need your approval", human_size(BIG_FILE_BYTES))); }
        Decision::Allow
    }
}

/// Absolute and without `..` (so it can't climb out of where it says it is).
fn clean(p: &Path) -> bool {
    p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir))
}

/// `p` is `root` or inside it. Case-insensitive on Windows.
fn under(p: &Path, root: &Path) -> bool {
    let norm = |x: &Path| { let s = x.to_string_lossy().replace('/', "\\"); if cfg!(windows) { s.to_lowercase() } else { s } };
    let (p, r) = (norm(p), norm(root));
    let r = r.trim_end_matches(['\\', '/']).to_string();
    p == r || p.starts_with(&format!("{r}\\")) || p.starts_with(&format!("{r}/"))
}

/// Password, login and key files: reading or writing them asks the Owner.
fn secret(p: &Path) -> bool {
    let low = |s: &str| s.to_lowercase();
    if p.components().any(|c| matches!(low(&c.as_os_str().to_string_lossy()).as_str(), ".ssh" | ".gnupg")) { return true; }
    let name = p.file_name().map(|n| low(&n.to_string_lossy())).unwrap_or_default();
    let ext = p.extension().map(|e| low(&e.to_string_lossy())).unwrap_or_default();
    matches!(name.as_str(), "login data" | "cookies" | "logins.json" | "key4.db" | "web data" | "credentials.json")
        || name == ".env" || name.starts_with(".env.")
        || matches!(ext.as_str(), "kdbx" | "pem" | "pfx" | "p12" | "key")
}

/// True when `path` is absolute, has no `..` components and sits inside `root`.
/// Lexical check (the file may not exist yet); `..` is rejected outright so a
/// path can't climb out of the root.
pub fn is_inside(path: &Path, root: &Path) -> bool {
    if !path.is_absolute() {
        return false;
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    path.starts_with(root) && path != root
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> (SafetyCore, PathBuf, tempfile::TempDir) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("data");
        (SafetyCore::new(&root), root, d)
    }
    fn run(s: &SafetyCore, office: &str, c: Capability) -> Decision { s.check(SystemState::Running, office, &c) }
    fn ask(d: &Decision) -> bool { matches!(d, Decision::AskOwner(_)) }
    fn deny(d: &Decision) -> bool { matches!(d, Decision::Deny(_)) }

    #[test]
    fn new_files_reading_network_and_code_are_allowed() {
        let (s, root, d) = core();
        assert_eq!(run(&s, "planning", Capability::WriteFile(root.join("projects").join("vol3").join("brief.md"))), Decision::Allow);
        assert_eq!(run(&s, "software", Capability::WriteSized(d.path().join("game").join("level.txt"), 1_000)), Decision::Allow);
        assert_eq!(run(&s, "research", Capability::ReadFile(d.path().join("notes.txt"))), Decision::Allow);
        assert_eq!(run(&s, "research", Capability::Network("example.com".into())), Decision::Allow);
        assert_eq!(run(&s, "software", Capability::RunCode("cargo test".into())), Decision::Allow);
    }

    #[test]
    fn overwrite_delete_and_big_files_ask() {
        let (s, _root, d) = core();
        let existing = d.path().join("save.txt");
        std::fs::write(&existing, "x").unwrap();
        assert!(ask(&run(&s, "software", Capability::WriteFile(existing.clone()))), "overwrite asks");
        assert!(ask(&run(&s, "software", Capability::DeleteFile(existing))), "delete asks");
        assert!(ask(&run(&s, "visual", Capability::WriteSized(d.path().join("big.mp4"), BIG_FILE_BYTES + 1))), "over 500 MB asks");
        assert_eq!(run(&s, "visual", Capability::WriteSized(d.path().join("ok.mp4"), BIG_FILE_BYTES)), Decision::Allow);
    }

    #[test]
    fn secrets_sensors_and_sending_ask() {
        let (s, _root, d) = core();
        assert!(ask(&run(&s, "software", Capability::Credentials)));
        assert!(ask(&run(&s, "vision", Capability::Camera)));
        assert!(ask(&run(&s, "audio", Capability::Microphone)));
        assert!(ask(&run(&s, "comms", Capability::SendEmail("a@b.c".into()))));
        assert!(ask(&run(&s, "research", Capability::ReadFile(d.path().join(".ssh").join("id_ed25519")))));
        assert!(ask(&run(&s, "software", Capability::ReadFile(d.path().join("game").join(".env")))));
        assert!(ask(&run(&s, "software", Capability::ReadFile(d.path().join("Chrome").join("Login Data")))));
    }

    #[test]
    fn system_records_and_bad_paths_are_denied() {
        let (s, root, _d) = core();
        assert!(deny(&run(&s, "software", Capability::WriteFile(root.join("system").join("atlas.db")))), "ATLAS database");
        assert!(deny(&run(&s, "software", Capability::DeleteFile(root.join("backups").join("db").join("a.db")))), "backups");
        assert!(deny(&run(&s, "planning", Capability::WriteFile(root.join("projects").join("..").join("system").join("x")))), "..");
        assert!(deny(&run(&s, "planning", Capability::WriteFile("relative.txt".into()))), "relative");
        if cfg!(windows) {
            assert!(deny(&run(&s, "software", Capability::WriteFile(r"c:\windows\system32\x.dll".into()))), "Windows, any case");
            assert!(deny(&run(&s, "software", Capability::DeleteFile(r"C:\Program Files\App\a.exe".into()))));
        }
        assert!(deny(&run(&s, "planning", Capability::PromoteModel(1))), "only QA proposes models");
    }

    #[test]
    fn pause_and_stop_deny_everything() {
        let (s, root, _d) = core();
        let p = root.join("projects").join("a.md");
        for st in [SystemState::Paused, SystemState::Stopped] {
            assert!(deny(&s.check(st, "planning", &Capability::WriteFile(p.clone()))));
            assert!(deny(&s.check(st, "research", &Capability::Network("x".into()))));
        }
    }

    #[test]
    fn unassigned_and_unknown_offices_denied() {
        let (s, _, _d) = core();
        assert!(deny(&run(&s, "u11", Capability::Network("x".into()))));
        assert!(deny(&run(&s, "nobody", Capability::Camera)));
    }
}

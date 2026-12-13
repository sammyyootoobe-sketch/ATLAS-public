//! Backups of the ATLAS database (chats, memory, audit trail, projects, approvals).
//! A backup is a consistent copy made with SQLite's `VACUUM INTO` while ATLAS runs, then checked:
//! SQLite's integrity_check plus the audit trail's hash chain. One copy per backup folder
//! (D: and a second physical drive), so one failing drive doesn't lose everything.
//! Backups are never deleted automatically.

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::store::Store;
use crate::{AtlasError, Result};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo { pub name: String, pub folder: String, pub bytes: u64, pub modified_unix: u64 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BackupCheck { pub ok: bool, pub integrity: String, pub audit_entries: i64, pub audit_broken_at: Option<i64> }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Drive { pub mount: String, pub total_gb: f64, pub free_gb: f64 }

pub fn drives() -> Vec<Drive> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return vec![] };
    let mut v: Vec<Drive> = disks.iter().map(|d| Drive {
        mount: d.mount_point().display().to_string(),
        total_gb: d.total_space() as f64 / 1e9, free_gb: d.available_space() as f64 / 1e9,
    }).collect();
    v.sort_by(|a, b| a.mount.cmp(&b.mount));
    v.dedup_by(|a, b| a.mount == b.mount);
    v
}

fn is_backup_name(n: &str) -> bool {
    n.starts_with("atlas-") && n.ends_with(".db") && n.len() == "atlas-2026-12-08-091500.db".len()
}

pub fn list(folders: &[PathBuf]) -> Vec<BackupInfo> {
    let mut v = Vec::new();
    for f in folders {
        let Ok(rd) = std::fs::read_dir(f) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !is_backup_name(&name) { continue; }
            let Ok(md) = e.metadata() else { continue };
            let modified_unix = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            v.push(BackupInfo { name, folder: f.display().to_string(), bytes: md.len(), modified_unix });
        }
    }
    v.sort_by(|a, b| b.name.cmp(&a.name).then(a.folder.cmp(&b.folder)));
    v
}

/// Opens a backup read-only and checks it. Never changes the file.
pub fn check(path: &Path) -> Result<BackupCheck> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let audit_entries: i64 = conn.query_row("SELECT COUNT(*) FROM audit", [], |r| r.get(0))?;
    let audit_broken_at = crate::store::verify_chain(&conn)?;
    Ok(BackupCheck { ok: integrity == "ok" && audit_broken_at.is_none(), integrity, audit_entries, audit_broken_at })
}

impl Store {
    /// Writes a consistent copy of the live database to `path` (which must not exist yet).
    pub fn backup_into(&self, path: &Path) -> Result<()> {
        if path.exists() { return Err(AtlasError::Invalid(format!("{} already exists", path.display()))); }
        self.conn.execute("VACUUM INTO ?1", [path.to_string_lossy()])?;
        Ok(())
    }
}

/// Makes a verified backup in the first folder and copies it into the others.
/// Returns (where it went, its check). Fails if the first copy doesn't pass its check.
pub fn backup_now(store: &Store, folders: &[PathBuf]) -> Result<Vec<(BackupInfo, BackupCheck)>> {
    let first = folders.first().ok_or_else(|| AtlasError::Invalid("no backup folder".into()))?;
    let name = format!("atlas-{}.db", chrono::Utc::now().format("%Y-%m-%d-%H%M%S"));
    std::fs::create_dir_all(first)?;
    let tmp = first.join(format!("{name}.part"));
    let _ = std::fs::remove_file(&tmp); // a half-written leftover of ours from a crash
    store.backup_into(&tmp)?;
    let c = check(&tmp)?;
    if !c.ok { return Err(AtlasError::Invalid(format!("the new backup failed its check ({}, audit break at {:?}) - kept as {}", c.integrity, c.audit_broken_at, tmp.display()))); }
    let main = first.join(&name);
    std::fs::rename(&tmp, &main)?;
    let mut out = vec![(info(&main)?, c)];
    for f in &folders[1..] {
        let res = std::fs::create_dir_all(f).and_then(|_| std::fs::copy(&main, f.join(&name)).map(|_| ()));
        if res.is_ok() {
            let p = f.join(&name);
            let c2 = check(&p)?;
            out.push((info(&p)?, c2));
        }
    }
    Ok(out)
}

fn info(p: &Path) -> Result<BackupInfo> {
    let md = std::fs::metadata(p)?;
    Ok(BackupInfo {
        name: p.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        folder: p.parent().map(|x| x.display().to_string()).unwrap_or_default(),
        bytes: md.len(),
        modified_unix: md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0),
    })
}

/// What a file backup did.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct MirrorReport { pub files: u64, pub copied: u64, pub bytes_copied: u64, pub total_bytes: u64, pub failed: u64 }

/// Backs up a folder of the Owner's files (pictures, clips, projects, recordings) onto another drive:
/// every file that is missing there, a different size, or newer is copied (through a ".part" file, so a
/// crash never leaves a half-copied file looking finished). Nothing in `dest` is ever deleted, so a
/// file removed from ATLAS stays in the backup. Files are copied byte for byte (recordings stay uncompressed).
pub fn mirror(src: &Path, dest: &Path, skip_dirs: &[&str]) -> MirrorReport {
    let mut r = MirrorReport::default();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(src.join(&rel)) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let rel_e = rel.join(e.file_name());
            if ft.is_dir() { if !skip_dirs.contains(&e.file_name().to_string_lossy().as_ref()) { stack.push(rel_e); } continue; }
            if !ft.is_file() { continue; } // links are skipped
            let Ok(md) = e.metadata() else { r.failed += 1; continue };
            r.files += 1;
            r.total_bytes += md.len();
            let to = dest.join(&rel_e);
            let same = std::fs::metadata(&to).map(|d| d.len() == md.len() && d.modified().ok() >= md.modified().ok()).unwrap_or(false);
            if same { continue; }
            let part = to.with_file_name(format!("{}.part", to.file_name().unwrap_or_default().to_string_lossy()));
            let ok = to.parent().map(std::fs::create_dir_all).unwrap_or(Ok(()))
                .and_then(|_| std::fs::copy(e.path(), &part))
                .and_then(|_| std::fs::rename(&part, &to));
            match ok { Ok(()) => { r.copied += 1; r.bytes_copied += md.len(); } Err(_) => { let _ = std::fs::remove_file(&part); r.failed += 1; } }
        }
    }
    r
}

/// Seconds since the newest backup in any folder (None if there are none).
pub fn newest_age_secs(folders: &[PathBuf]) -> Option<u64> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    list(folders).iter().map(|b| b.modified_unix).max().map(|t| now.saturating_sub(t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_is_consistent_verified_and_mirrored() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(&dir.path().join("system").join("atlas.db")).unwrap();
        s.audit("owner", "a", "1").unwrap();
        s.add_message("atlas", "owner", "hello").unwrap();
        let p = s.create_project("Backup me", "", None).unwrap();
        s.add_item(p, "task", None, None, &[]).unwrap();
        let folders = vec![dir.path().join("bk1"), dir.path().join("bk2")];
        let out = backup_now(&s, &folders).unwrap();
        assert_eq!(out.len(), 2, "copy in both folders");
        assert!(out.iter().all(|(_, c)| c.ok && c.integrity == "ok" && c.audit_entries == 1));
        assert_eq!(list(&folders).len(), 2);
        assert!(newest_age_secs(&folders).unwrap() < 60);
        // The copy really contains the data.
        let b = Connection::open(folders[0].join(&out[0].0.name)).unwrap();
        let n: i64 = b.query_row("SELECT COUNT(*) FROM project_items", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn mirror_copies_new_and_changed_files_and_never_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let (src, dest) = (dir.path().join("media"), dir.path().join("backup"));
        std::fs::create_dir_all(src.join("images/atlas")).unwrap();
        std::fs::write(src.join("images/atlas/a.png"), b"picture one").unwrap();
        std::fs::write(src.join("song.wav"), vec![7u8; 5000]).unwrap();
        std::fs::create_dir_all(src.join("images/incognito")).unwrap();
        std::fs::write(src.join("images/incognito/secret.png"), b"never backed up").unwrap();
        let r = mirror(&src, &dest, &["incognito"]);
        assert!(!dest.join("images/incognito").exists(), "incognito pictures are never backed up");
        assert_eq!((r.files, r.copied, r.failed), (2, 2, 0));
        assert_eq!(std::fs::read(dest.join("song.wav")).unwrap(), vec![7u8; 5000], "byte for byte");
        // Second run: nothing new, nothing copied.
        assert_eq!(mirror(&src, &dest, &["incognito"]).copied, 0);
        // A changed file is copied again; a deleted one stays in the backup.
        std::fs::write(src.join("images/atlas/a.png"), b"picture one, edited").unwrap();
        std::fs::remove_file(src.join("song.wav")).unwrap();
        let r = mirror(&src, &dest, &["incognito"]);
        assert_eq!((r.files, r.copied), (1, 1));
        assert_eq!(std::fs::read(dest.join("images/atlas/a.png")).unwrap(), b"picture one, edited");
        assert!(dest.join("song.wav").exists());
        assert!(!std::fs::read_dir(dest.join("images/atlas")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
    }

    #[test]
    fn tampered_backup_fails_its_check() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(&dir.path().join("atlas.db")).unwrap();
        s.audit("owner", "a", "1").unwrap();
        s.audit("owner", "b", "2").unwrap();
        let f = vec![dir.path().join("bk")];
        let (bi, _) = backup_now(&s, &f).unwrap().remove(0);
        let path = f[0].join(&bi.name);
        let c = Connection::open(&path).unwrap();
        c.execute_batch("DROP TRIGGER audit_no_update; UPDATE audit SET detail='forged' WHERE seq=1;").unwrap();
        drop(c);
        let r = check(&path).unwrap();
        assert!(!r.ok && r.audit_broken_at == Some(1));
        assert!(list(&[dir.path().join("nothing")]).is_empty());
    }
}

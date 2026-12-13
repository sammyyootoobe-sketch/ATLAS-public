//! Model Intelligence: the model registry, hardware probe and the Model
//! Resource Manager (HOT / WARM / COLD / FROZEN).
//!
//! No runtime, model or quantisation is assumed. A model is anything that
//! serves the widely used OpenAI-compatible chat API on THIS computer
//! (llama.cpp server, LM Studio, vLLM, Ollama and others all can). ATLAS
//! refuses endpoints that are not on localhost — local-first is enforced.
//!
//! HONEST LIMIT (Day 2): the resource state is the *declared* state that ATLAS
//! plans around and enforces a VRAM budget for. Actually loading/unloading
//! weights is runtime-specific and arrives with the first chosen runtime.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::store::{now, Store};
use crate::{AtlasError, Result};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS models (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, endpoint TEXT NOT NULL, model_id TEXT NOT NULL,
  size_gb REAL NOT NULL, vram_gb REAL NOT NULL, context TEXT NOT NULL, license TEXT NOT NULL,
  provenance TEXT NOT NULL, state TEXT NOT NULL DEFAULT 'COLD', role TEXT NOT NULL DEFAULT 'candidate',
  added_at TEXT NOT NULL);
"#;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ResourceState {
    /// Weights in GPU VRAM — instant.
    HOT,
    /// Weights in system RAM — seconds to promote.
    WARM,
    /// On the NVMe drive, loaded on demand.
    COLD,
    /// Only configuration and memory kept; weights must be fetched again.
    FROZEN,
}
impl ResourceState {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s { "HOT" => Self::HOT, "WARM" => Self::WARM, "COLD" => Self::COLD, "FROZEN" => Self::FROZEN, _ => return None })
    }
    pub fn as_str(&self) -> &'static str {
        match self { Self::HOT => "HOT", Self::WARM => "WARM", Self::COLD => "COLD", Self::FROZEN => "FROZEN" }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSpec {
    pub name: String,
    /// Base URL of an OpenAI-compatible API, e.g. http://127.0.0.1:8080/v1
    pub endpoint: String,
    /// The model name the server expects in requests.
    pub model_id: String,
    pub size_gb: f64,
    pub vram_gb: f64,
    pub context: String,
    pub license: String,
    pub provenance: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelRecord {
    pub id: i64,
    #[serde(flatten)]
    pub spec: ModelSpec,
    pub state: ResourceState,
    pub role: String,
    pub added_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hardware {
    pub gpu_name: Option<String>,
    pub vram_total_mb: Option<u64>,
    pub vram_used_mb: Option<u64>,
    pub ram_total_mb: u64,
    pub ram_available_mb: u64,
    /// VRAM the Resource Manager may plan HOT models into (total minus a
    /// reserve for Windows, the desktop and games).
    pub vram_budget_mb: Option<u64>,
}

/// VRAM kept free for Windows and the display.
pub const VRAM_RESERVE_MB: u64 = 1536;

pub fn probe_hardware() -> Hardware {
    let (ram_total_mb, ram_available_mb) = match sysinfo::System::new() {
        Ok(mut sys) => {
            sys.refresh_memory();
            (sys.total_memory() / 1_048_576, sys.available_memory() / 1_048_576)
        }
        Err(_) => (0, 0),
    };
    let (gpu_name, vram_total_mb, vram_used_mb) = nvidia_smi().unwrap_or((None, None, None));
    Hardware {
        gpu_name,
        vram_total_mb,
        vram_used_mb,
        ram_total_mb,
        ram_available_mb,
        vram_budget_mb: vram_total_mb.map(|t| t.saturating_sub(VRAM_RESERVE_MB)),
    }
}

fn nvidia_smi() -> Option<(Option<String>, Option<u64>, Option<u64>)> {
    let mut cmd = std::process::Command::new("nvidia-smi");
    cmd.args(["--query-gpu=name,memory.total,memory.used", "--format=csv,noheader,nounits"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let line = String::from_utf8_lossy(&out.stdout).lines().next()?.to_string();
    let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
    Some((parts.first().map(|s| s.to_string()), parts.get(1).and_then(|s| s.parse().ok()), parts.get(2).and_then(|s| s.parse().ok())))
}

/// Local-first rule: only http(s) endpoints on this machine.
pub fn validate_endpoint(endpoint: &str) -> Result<()> {
    let rest = endpoint
        .strip_prefix("http://")
        .or_else(|| endpoint.strip_prefix("https://"))
        .ok_or_else(|| AtlasError::Invalid("endpoint must start with http:// or https://".into()))?;
    let authority = rest.split('/').next().unwrap_or("");
    if authority.contains('@') {
        return Err(AtlasError::Invalid("endpoint must not contain credentials".into()));
    }
    let host = if let Some(v6) = authority.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    match host.to_ascii_lowercase().as_str() {
        "127.0.0.1" | "localhost" | "::1" => Ok(()),
        _ => Err(AtlasError::Invalid(format!("'{host}' is not this computer — ATLAS models must run locally"))),
    }
}

impl Store {
    pub fn add_model(&self, s: &ModelSpec) -> Result<i64> {
        validate_endpoint(&s.endpoint)?;
        if s.name.trim().is_empty() || s.model_id.trim().is_empty() {
            return Err(AtlasError::Invalid("name and model id are required".into()));
        }
        if !(s.vram_gb.is_finite() && s.vram_gb >= 0.0 && s.size_gb.is_finite() && s.size_gb >= 0.0) {
            return Err(AtlasError::Invalid("sizes must be positive numbers".into()));
        }
        self.conn.execute(
            "INSERT INTO models(name,endpoint,model_id,size_gb,vram_gb,context,license,provenance,added_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![s.name.trim(), s.endpoint.trim().trim_end_matches('/'), s.model_id.trim(), s.size_gb, s.vram_gb, s.context, s.license, s.provenance, now()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn models(&self) -> Result<Vec<ModelRecord>> {
        let mut st = self.conn.prepare(
            "SELECT id,name,endpoint,model_id,size_gb,vram_gb,context,license,provenance,state,role,added_at FROM models ORDER BY role='production' DESC, id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(ModelRecord {
                id: r.get(0)?,
                spec: ModelSpec { name: r.get(1)?, endpoint: r.get(2)?, model_id: r.get(3)?, size_gb: r.get(4)?, vram_gb: r.get(5)?, context: r.get(6)?, license: r.get(7)?, provenance: r.get(8)? },
                state: ResourceState::parse(&r.get::<_, String>(9)?).unwrap_or(ResourceState::COLD),
                role: r.get(10)?,
                added_at: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn model(&self, id: i64) -> Result<ModelRecord> {
        self.models()?.into_iter().find(|m| m.id == id).ok_or_else(|| AtlasError::NotFound(format!("model {id}")))
    }

    pub(crate) fn set_model_state_raw(&self, id: i64, st: ResourceState) -> Result<()> {
        self.conn.execute("UPDATE models SET state=?2 WHERE id=?1", params![id, st.as_str()])?;
        Ok(())
    }

    /// Makes `id` the single production model; any previous one becomes a
    /// candidate again (kept, so rollback is one step).
    pub(crate) fn promote_model_raw(&self, id: i64) -> Result<Option<i64>> {
        let prev: Option<i64> = self.conn.query_row("SELECT id FROM models WHERE role='production'", [], |r| r.get(0)).optional()?;
        self.conn.execute("UPDATE models SET role='candidate' WHERE role='production'", [])?;
        self.conn.execute("UPDATE models SET role='production' WHERE id=?1", [id])?;
        Ok(prev)
    }
}

/// Model Resource Manager rule: the HOT set must fit the VRAM budget.
/// Returns the planned HOT total in MB.
pub fn check_hot_budget(models: &[ModelRecord], changing: i64, new: ResourceState, budget_mb: Option<u64>) -> Result<u64> {
    let hot_mb: u64 = models
        .iter()
        .filter(|m| if m.id == changing { new == ResourceState::HOT } else { m.state == ResourceState::HOT })
        .map(|m| (m.spec.vram_gb * 1024.0).round() as u64)
        .sum();
    match budget_mb {
        Some(b) if hot_mb > b => Err(AtlasError::Invalid(format!(
            "HOT models would need {:.1} GB of VRAM but the budget is {:.1} GB — move another model to WARM first",
            hot_mb as f64 / 1024.0,
            b as f64 / 1024.0
        ))),
        None if new == ResourceState::HOT => Err(AtlasError::Invalid("no NVIDIA GPU detected, so nothing can be HOT".into())),
        _ => Ok(hot_mb),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_local_endpoints() {
        for ok in ["http://127.0.0.1:8080/v1", "http://localhost:1234/v1", "http://[::1]:8080/v1"] {
            assert!(validate_endpoint(ok).is_ok(), "{ok}");
        }
        for bad in ["http://192.168.1.5:8080/v1", "https://api.example.com/v1", "http://127.0.0.1.evil.com/v1", "http://user@localhost/v1", "ftp://localhost", "localhost:8080"] {
            assert!(validate_endpoint(bad).is_err(), "{bad}");
        }
    }

    fn rec(id: i64, vram: f64, st: ResourceState) -> ModelRecord {
        ModelRecord {
            id,
            spec: ModelSpec { name: format!("m{id}"), endpoint: "http://127.0.0.1/v1".into(), model_id: "x".into(), size_gb: vram, vram_gb: vram, context: "8k".into(), license: "?".into(), provenance: "?".into() },
            state: st,
            role: "candidate".into(),
            added_at: String::new(),
        }
    }

    #[test]
    fn hot_budget_enforced() {
        let ms = vec![rec(1, 9.0, ResourceState::HOT), rec(2, 6.0, ResourceState::COLD)];
        let budget = Some(16311 - VRAM_RESERVE_MB); // RTX 5060 Ti 16 GB
        assert!(check_hot_budget(&ms, 2, ResourceState::HOT, budget).is_err());
        assert!(check_hot_budget(&ms, 2, ResourceState::WARM, budget).is_ok());
        assert!(check_hot_budget(&ms, 1, ResourceState::WARM, None).is_ok());
        assert!(check_hot_budget(&ms, 2, ResourceState::HOT, None).is_err());
    }
}

//! ATLAS core — Autonomous Technology & Learning System.
//! "One System. Many Intelligences."
//!
//! This crate has no UI and no Tauri dependency so it can be tested on its own.

pub mod ask;
pub mod backup;
pub mod council;
pub mod engine;
pub mod eval;
pub mod images;
pub mod lessons;
pub mod library;
pub mod memory;
pub mod model;
pub mod models;
pub mod motion;
pub mod org;
pub mod projects;
pub mod safety;
pub mod store;
pub mod web;

pub use engine::{Engine, Overview, SubmitOutcome};
pub use safety::SystemState;

#[derive(Debug, thiserror::Error)]
pub enum AtlasError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("data error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, AtlasError>;

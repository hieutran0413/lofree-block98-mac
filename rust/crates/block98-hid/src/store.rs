use std::fs;
use std::path::PathBuf;

use block98_protocol::Block98Config;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("failed to resolve config directory")]
    NoConfigDir,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub fn default_config_path() -> Result<PathBuf, StoreError> {
    let home = std::env::var_os("HOME").ok_or(StoreError::NoConfigDir)?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("LofreeBlock98Studio")
        .join("config.json"))
}

pub fn load_config_from(path: &PathBuf) -> Result<Block98Config, StoreError> {
    if !path.exists() {
        return Ok(Block98Config::default());
    }
    let raw = fs::read_to_string(path)?;
    let cfg: Block98Config = serde_json::from_str(&raw)?;
    Ok(cfg)
}

pub fn save_config_to(path: &PathBuf, cfg: &Block98Config) -> Result<(), StoreError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let body = serde_json::to_string_pretty(cfg)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, body)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

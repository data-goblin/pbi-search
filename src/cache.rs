use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A single document entry in a source manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub title: String,
    pub description: String,
    pub url: String,
    pub fetch_url: Option<String>,
    pub source_id: String,
    pub section: Option<String>,
    pub path: Option<String>,
    pub tags: Vec<String>,
    pub last_modified: Option<DateTime<Utc>>,
}

/// The manifest for one source.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub source_id: String,
    pub synced_at: DateTime<Utc>,
    pub entries: Vec<ManifestEntry>,
}

impl Manifest {
    pub fn new(source_id: &str, entries: Vec<ManifestEntry>) -> Self {
        Self {
            source_id: source_id.to_string(),
            synced_at: Utc::now(),
            entries,
        }
    }
}

/// Configuration loaded from config.json.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    pub github_token: Option<String>,
    pub te_blog_local_path: Option<String>,
    #[serde(default = "default_http_timeout")]
    pub http_timeout_secs: u64,
    #[serde(default = "default_max_results")]
    pub max_results: usize,
    #[serde(default = "default_stale_days")]
    pub stale_after_days: u64,
    #[serde(default)]
    pub source_stale_overrides: std::collections::HashMap<String, u64>,
    #[serde(default = "default_ms_learn_filter_paths")]
    pub ms_learn_filter_paths: Vec<String>,
    #[serde(default = "default_sources")]
    pub default_sources: Vec<String>,
}

fn default_http_timeout() -> u64 {
    30
}

fn default_max_results() -> usize {
    10
}

fn default_stale_days() -> u64 {
    7
}

fn default_ms_learn_filter_paths() -> Vec<String> {
    vec![
        "/power-bi/".into(),
        "/fabric/".into(),
        "/analysis-services/".into(),
    ]
}

fn default_sources() -> Vec<String> {
    vec![
        "te-docs".into(),
        "ms-learn".into(),
        "dax-guide".into(),
        "te-blog".into(),
    ]
}

pub fn config_dir() -> PathBuf {
    if let Ok(val) = std::env::var("PBI_SEARCH_CONFIG_DIR") {
        return PathBuf::from(val);
    }
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pbi-search")
}

fn manifests_dir() -> PathBuf {
    config_dir().join("manifests")
}

fn manifest_path(source_id: &str) -> PathBuf {
    manifests_dir().join(format!("{source_id}.json"))
}

pub fn load_config() -> Config {
    let path = config_dir().join("config.json");
    // Use serde_json::from_str("{}") as the fallback so that serde's field-level
    // #[serde(default = "...")] functions are respected instead of Rust's Default (all-zeros).
    let text = std::fs::read_to_string(&path).unwrap_or_else(|_| "{}".to_string());
    serde_json::from_str(&text).unwrap_or_else(|_| serde_json::from_str("{}").unwrap())
}

pub fn read_manifest(source_id: &str) -> Option<Manifest> {
    let path = manifest_path(source_id);
    let text = std::fs::read_to_string(&path).ok()?;
    match serde_json::from_str::<Manifest>(&text) {
        Ok(m) => Some(m),
        Err(_) => {
            eprintln!("[warn] {source_id}: manifest is corrupt, treating as missing");
            None
        }
    }
}

pub fn write_manifest(manifest: &Manifest) -> Result<()> {
    let dir = manifests_dir();
    std::fs::create_dir_all(&dir)?;
    let path = manifest_path(&manifest.source_id);
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(manifest)?;
    std::fs::write(&tmp, &text)
        .with_context(|| format!("writing temp manifest {}", tmp.display()))?;
    std::fs::rename(&tmp, &path)
        .with_context(|| format!("renaming manifest to {}", path.display()))?;
    Ok(())
}

pub fn manifest_exists(source_id: &str) -> bool {
    manifest_path(source_id).exists()
}

pub fn is_stale(manifest: &Manifest, stale_after_days: u64) -> bool {
    let age = Utc::now().signed_duration_since(manifest.synced_at);
    age.num_days() >= stale_after_days as i64
}

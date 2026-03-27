use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use crate::html::extract_meta_description;
use anyhow::Result;
use async_trait::async_trait;
use std::sync::Arc;
use thiserror::Error;

pub mod data_goblins;
pub mod dax_guide;
pub mod ms_learn;
pub mod sqlbi;
pub mod te_blog;
pub mod te_docs;

#[derive(Debug, Error)]
#[allow(dead_code)]
pub enum DocsError {
    #[error("network error for source '{source_id}': {message}")]
    Network { source_id: String, message: String },
    #[error("parse error for source '{source_id}': {message}")]
    Parse { source_id: String, message: String },
    #[error("source '{source_id}' is not available: {message}")]
    Unavailable { source_id: String, message: String },
}

#[async_trait]
pub trait Source: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;

    /// Whether this source skips local manifest and always fetches live.
    fn is_remote_only(&self) -> bool {
        false
    }

    /// Build (or refresh) the manifest for this source.
    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError>;

    /// Fetch full content for a URL as markdown.
    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError>;
}

/// Returns all registered sources.
pub fn all_sources() -> Vec<Box<dyn Source>> {
    vec![
        Box::new(te_docs::TeDocsSource::new()),
        Box::new(ms_learn::MsLearnSource::new()),
        Box::new(dax_guide::DaxGuideSource::new()),
        Box::new(te_blog::TeBlogSource::new()),
        Box::new(sqlbi::SqlbiSource::new()),
        Box::new(data_goblins::DataGoblinsSource::new()),
    ]
}

/// Finds a source by ID.
pub fn find_source(id: &str) -> Option<Box<dyn Source>> {
    all_sources().into_iter().find(|s| s.id() == id)
}

/// Fetch `<meta name="description">` for each entry by reading only the first 8KB
/// of each page. Runs up to 50 concurrent requests. Entries that fail are silently
/// left with an empty description.
pub async fn enrich_descriptions(entries: &mut [ManifestEntry], client: &Arc<HttpClient>) {
    use tokio::task::JoinSet;

    const CONCURRENCY: usize = 50;
    const HEAD_BYTES: usize = 8192;

    let mut set: JoinSet<(usize, String)> = JoinSet::new();
    let mut idx = 0;

    loop {
        while set.len() < CONCURRENCY && idx < entries.len() {
            let url = entries[idx]
                .fetch_url
                .clone()
                .unwrap_or_else(|| entries[idx].url.clone());
            let client = Arc::clone(client);
            let i = idx;
            set.spawn(async move {
                let desc = client
                    .get_head_text(&url, HEAD_BYTES)
                    .await
                    .map(|html| extract_meta_description(&html))
                    .unwrap_or_default();
                (i, desc)
            });
            idx += 1;
        }
        if set.is_empty() {
            break;
        }
        if let Some(Ok((i, desc))) = set.join_next().await {
            if !desc.is_empty() {
                entries[i].description = desc;
            }
        }
    }
}

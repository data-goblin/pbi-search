use anyhow::Result;
use async_trait::async_trait;
use std::sync::Arc;
use thiserror::Error;
use crate::cache::Manifest;
use crate::client::HttpClient;

pub mod te_docs;
pub mod te_blog;
pub mod dax_guide;
pub mod sqlbi;
pub mod data_goblins;
pub mod ms_learn;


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
    fn is_remote_only(&self) -> bool { false }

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

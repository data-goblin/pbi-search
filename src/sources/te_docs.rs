use async_trait::async_trait;
use std::sync::Arc;
use crate::cache::Manifest;
use crate::client::HttpClient;
use super::{DocsError, Source};


pub struct TeDocsSource;

impl TeDocsSource {
    pub fn new() -> Self { Self }
}


#[async_trait]
impl Source for TeDocsSource {
    fn id(&self) -> &str { "te-docs" }

    fn display_name(&self) -> &str { "Tabular Editor Docs" }

    async fn sync(&self, _client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        Err(DocsError::Unavailable {
            source_id: self.id().into(),
            message: "not yet implemented".into(),
        })
    }

    async fn fetch(&self, _url: &str, _client: Arc<HttpClient>) -> Result<String, DocsError> {
        Err(DocsError::Unavailable {
            source_id: self.id().into(),
            message: "not yet implemented".into(),
        })
    }
}

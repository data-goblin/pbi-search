use async_trait::async_trait;
use std::sync::Arc;
use crate::cache::Manifest;
use crate::client::HttpClient;
use super::{DocsError, Source};


pub struct DataGoblinsSource;

impl DataGoblinsSource {
    pub fn new() -> Self { Self }
}


#[async_trait]
impl Source for DataGoblinsSource {
    fn id(&self) -> &str { "data-goblins" }

    fn display_name(&self) -> &str { "Data Goblins" }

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

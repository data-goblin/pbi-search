use async_trait::async_trait;
use std::sync::Arc;
use crate::cache::Manifest;
use crate::client::HttpClient;
use super::{DocsError, Source};


pub struct SqlbiSource;

impl SqlbiSource {
    pub fn new() -> Self { Self }
}


#[async_trait]
impl Source for SqlbiSource {
    fn id(&self) -> &str { "sqlbi" }

    fn display_name(&self) -> &str { "SQLBI" }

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

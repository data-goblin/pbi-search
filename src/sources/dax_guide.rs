use super::{DocsError, Source};
use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use crate::html::page_to_markdown;
use anyhow::Result;
use async_trait::async_trait;
use std::sync::Arc;

const SITEMAP_URL: &str = "https://dax.guide/wp-sitemap-posts-post-1.xml";

pub struct DaxGuideSource;

impl DaxGuideSource {
    pub fn new() -> Self {
        Self
    }
}

impl Default for DaxGuideSource {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Source for DaxGuideSource {
    fn id(&self) -> &str {
        "dax-guide"
    }

    fn display_name(&self) -> &str {
        "DAX.guide"
    }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        let xml = client
            .get_text(SITEMAP_URL)
            .await
            .map_err(|e| DocsError::Network {
                source_id: self.id().into(),
                message: e.to_string(),
            })?;
        let entries: Vec<ManifestEntry> = parse_sitemap_urls(&xml)
            .into_iter()
            .map(|url| entry_from_url(&url, self.id()))
            .collect();
        Ok(Manifest::new(self.id(), entries))
    }

    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError> {
        let html = client.get_text(url).await.map_err(|e| DocsError::Network {
            source_id: self.id().into(),
            message: e.to_string(),
        })?;
        Ok(page_to_markdown(&html, self.id()))
    }
}

fn parse_sitemap_urls(xml: &str) -> Vec<String> {
    // Split on <loc> tag to handle both newline-separated and inline XML
    xml.split("<loc>")
        .skip(1) // first element is before any <loc>
        .filter_map(|chunk| {
            let end = chunk.find("</loc>")?;
            let url = chunk[..end].trim().to_string();
            if url.is_empty() {
                None
            } else {
                Some(url)
            }
        })
        .filter(|url| url.starts_with("https://dax.guide/") && !url.ends_with("dax.guide/"))
        .collect()
}

/// Build a manifest entry from a dax.guide URL without fetching the page.
/// Function name is derived from the URL slug (e.g. /calculate/ → CALCULATE).
fn entry_from_url(url: &str, source_id: &str) -> ManifestEntry {
    let name = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("unknown")
        .to_uppercase();

    ManifestEntry {
        title: name,
        description: String::new(),
        url: url.to_string(),
        fetch_url: Some(url.to_string()),
        source_id: source_id.to_string(),
        section: Some("DAX Functions".to_string()),
        path: None,
        tags: vec!["dax".to_string(), "function".to_string()],
        last_modified: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_sitemap_urls_extracts_locs() {
        let xml = r#"<?xml version="1.0"?>
<urlset>
  <url><loc>https://dax.guide/calculate/</loc></url>
  <url><loc>https://dax.guide/sumx/</loc></url>
</urlset>"#;
        let urls = parse_sitemap_urls(xml);
        assert_eq!(urls.len(), 2);
        assert!(urls.contains(&"https://dax.guide/calculate/".to_string()));
        assert!(urls.contains(&"https://dax.guide/sumx/".to_string()));
    }

    #[test]
    fn test_parse_sitemap_urls_filters_root() {
        let xml = r#"<?xml version="1.0"?>
<urlset>
  <url><loc>https://dax.guide/</loc></url>
</urlset>"#;
        let urls = parse_sitemap_urls(xml);
        assert_eq!(urls.len(), 0);
    }

    #[test]
    fn test_function_name_from_url() {
        let url = "https://dax.guide/calculate/";
        let name = url
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("unknown")
            .to_uppercase();
        assert_eq!(name, "CALCULATE");
    }
}

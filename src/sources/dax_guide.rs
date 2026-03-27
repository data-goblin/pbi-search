use anyhow::Result;
use async_trait::async_trait;
use std::sync::Arc;
use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use crate::html::page_to_markdown;
use super::{DocsError, Source};


const SITEMAP_URL: &str = "https://dax.guide/wp-sitemap-posts-post-1.xml";
const MAX_CONCURRENT: usize = 10;


pub struct DaxGuideSource;

impl DaxGuideSource {
    pub fn new() -> Self { Self }
}

impl Default for DaxGuideSource {
    fn default() -> Self { Self::new() }
}


#[async_trait]
impl Source for DaxGuideSource {
    fn id(&self) -> &str { "dax-guide" }

    fn display_name(&self) -> &str { "DAX.guide" }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        let xml = client.get_text(SITEMAP_URL).await
            .map_err(|e| DocsError::Network { source_id: self.id().into(), message: e.to_string() })?;
        let urls = parse_sitemap_urls(&xml);
        let entries = enrich_entries(urls, &client, self.id()).await?;
        Ok(Manifest::new(self.id(), entries))
    }

    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError> {
        let html = client.get_text(url).await
            .map_err(|e| DocsError::Network { source_id: self.id().into(), message: e.to_string() })?;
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
            if url.is_empty() { None } else { Some(url) }
        })
        .filter(|url| url.starts_with("https://dax.guide/") && !url.ends_with("dax.guide/"))
        .collect()
}


async fn enrich_entries(
    urls: Vec<String>,
    client: &Arc<HttpClient>,
    source_id: &str,
) -> Result<Vec<ManifestEntry>, DocsError> {
    use tokio::task::JoinSet;

    let mut entries = Vec::new();
    let mut set: JoinSet<Result<ManifestEntry, DocsError>> = JoinSet::new();
    let mut url_iter = urls.into_iter();

    loop {
        // Fill up to MAX_CONCURRENT concurrent tasks
        while set.len() < MAX_CONCURRENT {
            match url_iter.next() {
                Some(url) => {
                    let client = Arc::clone(client);
                    let src_id = source_id.to_string();
                    set.spawn(async move {
                        fetch_entry(&url, &client, &src_id).await
                    });
                }
                None => break,
            }
        }
        if set.is_empty() { break; }
        match set.join_next().await {
            Some(Ok(Ok(entry))) => entries.push(entry),
            Some(Ok(Err(_))) => {}  // skip failed entries silently
            Some(Err(_)) => {}      // task panic, skip
            None => break,
        }
    }
    Ok(entries)
}


async fn fetch_entry(url: &str, client: &HttpClient, source_id: &str) -> Result<ManifestEntry, DocsError> {
    let name = url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("unknown")
        .to_uppercase();

    let html = client.get_text(url).await
        .map_err(|e| DocsError::Network { source_id: source_id.into(), message: e.to_string() })?;

    let markdown = page_to_markdown(&html, "dax-guide");
    let description: String = markdown.lines()
        .find(|l| !l.starts_with('#') && !l.trim().is_empty())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect();

    Ok(ManifestEntry {
        title: name,
        description,
        url: url.to_string(),
        fetch_url: Some(url.to_string()),
        source_id: source_id.to_string(),
        section: Some("DAX Functions".to_string()),
        path: None,
        tags: vec!["dax".to_string(), "function".to_string()],
        last_modified: None,
    })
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
        let name = url.trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("unknown")
            .to_uppercase();
        assert_eq!(name, "CALCULATE");
    }
}

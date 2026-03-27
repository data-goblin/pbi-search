use anyhow::Result;
use async_trait::async_trait;
use scraper::{Html, Selector};
use std::sync::Arc;
use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use crate::html::page_to_markdown;
use super::{DocsError, Source};


//region Variables

const SITEMAP_INDEX_URL: &str = "https://www.sqlbi.com/sitemap.xml";
// Include articles (technical) and whitepapers; skip personal blogposts
const CONTENT_SITEMAPS: &[&str] = &[
    "wp-sitemap-posts-post-1.xml",       // 350+ technical articles at /articles/
    "wp-sitemap-posts-whitepaper-1.xml", // ~16 whitepapers
];

//endregion


//region Structs

pub struct SqlbiSource;

impl SqlbiSource {
    pub fn new() -> Self { Self }
}

impl Default for SqlbiSource {
    fn default() -> Self { Self::new() }
}

//endregion


//region Source impl

#[async_trait]
impl Source for SqlbiSource {
    fn id(&self) -> &str { "sqlbi" }

    fn display_name(&self) -> &str { "SQLBI" }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        // Step 1: fetch sitemap index
        let index_xml = client.get_text(SITEMAP_INDEX_URL).await
            .map_err(|e| DocsError::Network { source_id: self.id().into(), message: e.to_string() })?;

        // Step 2: collect URLs from all relevant content sitemaps
        let all_sitemap_urls = parse_locs(&index_xml);
        let mut article_urls: Vec<String> = Vec::new();

        for suffix in CONTENT_SITEMAPS {
            if let Some(sitemap_url) = all_sitemap_urls.iter().find(|u| u.contains(suffix)) {
                if let Ok(xml) = client.get_text(sitemap_url).await {
                    let urls: Vec<String> = parse_locs(&xml)
                        .into_iter()
                        .filter(|u| u.contains("/articles/") || u.contains("/whitepapers/"))
                        .collect();
                    article_urls.extend(urls);
                }
            }
        }

        // Step 3: fetch metadata for each article concurrently (bounded at 8)
        let entries = fetch_article_metadata(article_urls, &client, self.id()).await;

        Ok(Manifest::new(self.id(), entries))
    }

    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError> {
        let html = client.get_text(url).await
            .map_err(|e| DocsError::Network { source_id: self.id().into(), message: e.to_string() })?;
        Ok(page_to_markdown(&html, self.id()))
    }
}

//endregion


//region Functions

/// Parse `<loc>` values from sitemap XML lines.
///
/// Iterates each line, strips whitespace, and extracts the string between
/// `<loc>` and `</loc>` tags. Returns only lines that match exactly that
/// pattern; all other content (e.g. `<lastmod>`) is ignored.
fn parse_locs(xml: &str) -> Vec<String> {
    xml.split("<loc>")
        .skip(1)
        .filter_map(|chunk| {
            let end = chunk.find("</loc>")?;
            let url = chunk[..end].trim().to_string();
            if url.is_empty() { None } else { Some(url) }
        })
        .collect()
}


/// Fetch metadata for a list of article URLs with bounded concurrency (8).
///
/// Spawns tokio tasks up to 8 at a time and collects ManifestEntry values
/// for all URLs that succeed. Failures are silently skipped.
async fn fetch_article_metadata(urls: Vec<String>, client: &Arc<HttpClient>, source_id: &str) -> Vec<ManifestEntry> {
    use tokio::task::JoinSet;

    let mut set: JoinSet<Option<ManifestEntry>> = JoinSet::new();
    let mut url_iter = urls.into_iter();
    let mut entries = Vec::new();

    loop {
        // Fill the pool up to 8 concurrent tasks
        while set.len() < 8 {
            match url_iter.next() {
                Some(url) => {
                    let client = Arc::clone(client);
                    let src = source_id.to_string();
                    set.spawn(async move {
                        fetch_single_metadata(&url, &client, &src).await.ok()
                    });
                }
                None => break,
            }
        }

        if set.is_empty() { break; }

        if let Some(Ok(Some(entry))) = set.join_next().await {
            entries.push(entry);
        }
    }

    entries
}


/// Fetch and parse title + description metadata for a single article URL.
///
/// Fetches the page HTML, extracts `<title>` (stripping " - SQLBI" / " | SQLBI"
/// suffixes) and `<meta name="description">` content. Returns an error if the
/// HTTP request fails or if the HTML cannot be parsed into a useful entry.
async fn fetch_single_metadata(url: &str, client: &HttpClient, source_id: &str) -> Result<ManifestEntry> {
    let html = client.get_text(url).await?;
    let doc = Html::parse_document(&html);

    let title = doc.select(&Selector::parse("title").unwrap())
        .next()
        .map(|el| el.text().collect::<String>())
        .unwrap_or_default()
        .trim()
        .trim_end_matches(" - SQLBI")
        .trim_end_matches(" | SQLBI")
        .to_string();

    let description: String = doc
        .select(&Selector::parse("meta[name='description']").unwrap())
        .next()
        .and_then(|el| el.value().attr("content"))
        .unwrap_or_default()
        .chars()
        .take(300)
        .collect();

    Ok(ManifestEntry {
        title,
        description,
        url: url.to_string(),
        fetch_url: Some(url.to_string()),
        source_id: source_id.to_string(),
        section: Some("Articles".to_string()),
        path: None,
        tags: vec!["dax".to_string(), "power-bi".to_string()],
        last_modified: None,
    })
}

//endregion


//region Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_locs_basic() {
        let xml = "<loc>https://www.sqlbi.com/a/</loc>\n<loc>https://www.sqlbi.com/b/</loc>";
        let locs = parse_locs(xml);
        assert_eq!(locs.len(), 2);
        assert_eq!(locs[0], "https://www.sqlbi.com/a/");
        assert_eq!(locs[1], "https://www.sqlbi.com/b/");
    }

    #[test]
    fn test_parse_locs_filters_noise() {
        let xml = "\
            <url>\n\
            <loc>https://www.sqlbi.com/articles/foo/</loc>\n\
            <lastmod>2024-01-01</lastmod>\n\
            </url>";
        let locs = parse_locs(xml);
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0], "https://www.sqlbi.com/articles/foo/");
    }

    #[test]
    fn test_parse_locs_finds_article_sitemap() {
        let xml = "\
            <loc>https://www.sqlbi.com/wp-sitemap-posts-page-1.xml</loc>\n\
            <loc>https://www.sqlbi.com/wp-sitemap-posts-post-1.xml</loc>\n\
            <loc>https://www.sqlbi.com/wp-sitemap-taxonomies-1.xml</loc>";
        let locs = parse_locs(xml);
        let found = locs.into_iter().find(|u| u.contains("wp-sitemap-posts-post-1.xml"));
        assert!(found.is_some(), "should find article sitemap URL");
        assert_eq!(found.unwrap(), "https://www.sqlbi.com/wp-sitemap-posts-post-1.xml");
    }

    #[test]
    fn test_title_strip() {
        let raw = "DAX Guide to Power BI - SQLBI";
        let stripped = raw.trim_end_matches(" - SQLBI").trim_end_matches(" | SQLBI").to_string();
        assert_eq!(stripped, "DAX Guide to Power BI");
    }
}

//endregion

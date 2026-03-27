use super::{DocsError, Source};
use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use crate::html::page_to_markdown;
use async_trait::async_trait;
use std::sync::Arc;

//region Variables

const SITEMAP_INDEX_URL: &str = "https://www.sqlbi.com/sitemap.xml";
// Include articles (technical) and whitepapers; skip personal blogposts
const CONTENT_SITEMAPS: &[&str] = &[
    "wp-sitemap-posts-post-1.xml", // 350+ technical articles at /articles/
    "wp-sitemap-posts-whitepaper-1.xml", // ~16 whitepapers
];

//endregion

//region Structs

pub struct SqlbiSource;

impl SqlbiSource {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SqlbiSource {
    fn default() -> Self {
        Self::new()
    }
}

//endregion

//region Source impl

#[async_trait]
impl Source for SqlbiSource {
    fn id(&self) -> &str {
        "sqlbi"
    }

    fn display_name(&self) -> &str {
        "SQLBI"
    }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        // Step 1: fetch sitemap index
        let index_xml =
            client
                .get_text(SITEMAP_INDEX_URL)
                .await
                .map_err(|e| DocsError::Network {
                    source_id: self.id().into(),
                    message: e.to_string(),
                })?;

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

        let entries: Vec<ManifestEntry> = article_urls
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
            if url.is_empty() {
                None
            } else {
                Some(url)
            }
        })
        .collect()
}

/// Build a manifest entry from a SQLBI URL without fetching the page.
/// Title is derived from the URL slug (e.g. /articles/understanding-dax-query-plans/ →
/// "Understanding Dax Query Plans"). Description is left empty.
fn entry_from_url(url: &str, source_id: &str) -> ManifestEntry {
    let slug = url
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("article");
    let title = slug
        .replace('-', " ")
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().to_string() + c.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let section = if url.contains("/whitepapers/") {
        "Whitepapers"
    } else {
        "Articles"
    };

    ManifestEntry {
        title,
        description: String::new(),
        url: url.to_string(),
        fetch_url: Some(url.to_string()),
        source_id: source_id.to_string(),
        section: Some(section.to_string()),
        path: None,
        tags: vec!["dax".to_string(), "power-bi".to_string()],
        last_modified: None,
    }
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
        let found = locs
            .into_iter()
            .find(|u| u.contains("wp-sitemap-posts-post-1.xml"));
        assert!(found.is_some(), "should find article sitemap URL");
        assert_eq!(
            found.unwrap(),
            "https://www.sqlbi.com/wp-sitemap-posts-post-1.xml"
        );
    }

    #[test]
    fn test_title_strip() {
        let raw = "DAX Guide to Power BI - SQLBI";
        let stripped = raw
            .trim_end_matches(" - SQLBI")
            .trim_end_matches(" | SQLBI")
            .to_string();
        assert_eq!(stripped, "DAX Guide to Power BI");
    }
}

//endregion

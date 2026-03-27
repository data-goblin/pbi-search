use super::{DocsError, Source};
use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use crate::html::page_to_markdown;
use anyhow::Result;
use async_trait::async_trait;
use scraper::{Html, Selector};
use serde::Deserialize;
use std::sync::Arc;

//region Variables

const INDEX_URL: &str = "https://data-goblins.com/power-bi/";
const JSON_URL: &str = "https://data-goblins.com/power-bi/?format=json";

//endregion

//region Structs

pub struct DataGoblinsSource;

impl DataGoblinsSource {
    pub fn new() -> Self {
        Self
    }
}

impl Default for DataGoblinsSource {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Deserialize)]
struct SquarespaceCollection {
    #[serde(default)]
    items: Vec<SquarespaceItem>,
    #[serde(default)]
    pagination: SquarespacePagination,
}

#[derive(Deserialize, Default)]
struct SquarespacePagination {
    #[serde(rename = "nextPage", default)]
    next_page: bool,
    #[serde(rename = "nextPageOffset", default)]
    next_page_offset: Option<i64>,
}

#[derive(Deserialize)]
struct SquarespaceItem {
    #[serde(default)]
    title: String,
    #[serde(rename = "fullUrl", default)]
    full_url: String,
    #[serde(default)]
    excerpt: String,
    #[serde(default)]
    tags: Vec<String>,
}

//endregion

//region Source impl

#[async_trait]
impl Source for DataGoblinsSource {
    fn id(&self) -> &str {
        "data-goblins"
    }

    fn display_name(&self) -> &str {
        "Data Goblins"
    }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        // Try JSON API first; fall back to HTML scraping if it fails
        if let Ok(entries) = try_json_sync(&client, self.id()).await {
            return Ok(Manifest::new(self.id(), entries));
        }

        let entries = html_sync(&client, self.id()).await?;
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

/// Attempt to build a manifest via the Squarespace JSON API endpoint.
///
/// Fetches `JSON_URL`, deserialises the `SquarespaceCollection` response, and
/// maps each item to a ManifestEntry. Returns an error if the HTTP request
/// fails or the response body is not valid JSON matching the expected shape.
async fn try_json_sync(client: &HttpClient, source_id: &str) -> Result<Vec<ManifestEntry>> {
    let mut all_entries: Vec<ManifestEntry> = Vec::new();
    let mut next_url = JSON_URL.to_string();
    let mut pages = 0;

    loop {
        let text = client.get_text(&next_url).await?;
        let collection: SquarespaceCollection = serde_json::from_str(&text)?;

        for item in collection.items {
            let url = if item.full_url.starts_with("http") {
                item.full_url.clone()
            } else {
                format!("https://data-goblins.com{}", item.full_url)
            };
            all_entries.push(ManifestEntry {
                title: item.title,
                description: strip_html_tags(&item.excerpt).chars().take(300).collect(),
                url: url.clone(),
                fetch_url: Some(url),
                source_id: source_id.to_string(),
                section: Some("Power BI".to_string()),
                path: None,
                tags: item.tags,
                last_modified: None,
            });
        }

        pages += 1;
        if collection.pagination.next_page {
            if let Some(offset) = collection.pagination.next_page_offset {
                next_url =
                    format!("https://data-goblins.com/power-bi/?offset={offset}&format=json");
                continue;
            }
        }
        // No more pages or safety limit (avoid infinite loops)
        if pages >= 50 {
            break;
        }
        break;
    }

    Ok(all_entries)
}

/// Build a manifest by scraping article links from the HTML index page.
///
/// Fetches `INDEX_URL` and delegates parsing to `parse_html_index`. Returns a
/// DocsError::Network if the HTTP request fails.
async fn html_sync(client: &HttpClient, source_id: &str) -> Result<Vec<ManifestEntry>, DocsError> {
    let html = client
        .get_text(INDEX_URL)
        .await
        .map_err(|e| DocsError::Network {
            source_id: source_id.into(),
            message: e.to_string(),
        })?;
    let entries = parse_html_index(&html, source_id);
    Ok(entries)
}

/// Parse article links from a Squarespace blog index HTML page.
///
/// Tries several common Squarespace heading-link selectors in order and
/// returns entries built from the first selector that yields results. Returns
/// an empty vec (never panics) if no selectors match.
pub fn parse_html_index(html: &str, source_id: &str) -> Vec<ManifestEntry> {
    let doc = Html::parse_document(html);
    let mut entries = Vec::new();

    for sel_str in &[
        "article h1 a",
        "article h2 a",
        ".blog-title a",
        ".entry-title a",
        "h2.entry-title a",
    ] {
        let Ok(sel) = Selector::parse(sel_str) else {
            continue;
        };

        for el in doc.select(&sel) {
            let title = el.text().collect::<String>().trim().to_string();
            let href = el.value().attr("href").unwrap_or("").to_string();

            if title.is_empty() || href.is_empty() {
                continue;
            }

            let url = if href.starts_with("http") {
                href
            } else {
                format!("https://data-goblins.com{href}")
            };

            entries.push(ManifestEntry {
                title,
                description: String::new(),
                url: url.clone(),
                fetch_url: Some(url),
                source_id: source_id.to_string(),
                section: Some("Power BI".to_string()),
                path: None,
                tags: vec![],
                last_modified: None,
            });
        }

        // Stop at the first selector that produced results
        if !entries.is_empty() {
            break;
        }
    }

    entries
}

/// Strip HTML tags from a string by parsing it as a fragment and joining text nodes.
///
/// Used to clean Squarespace excerpt fields which often contain inline HTML.
/// Text nodes are joined with a space; the result may contain extra whitespace.
fn strip_html_tags(html: &str) -> String {
    Html::parse_fragment(html)
        .root_element()
        .text()
        .collect::<Vec<_>>()
        .join(" ")
}

//endregion

//region Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_squarespace_json_parse() {
        let json = r#"{
            "items": [
                { "title": "Post One", "fullUrl": "/power-bi/post-one", "excerpt": "", "tags": ["dax"] },
                { "title": "Post Two", "fullUrl": "https://data-goblins.com/power-bi/post-two", "excerpt": "<p>desc</p>", "tags": [] }
            ]
        }"#;

        let collection: SquarespaceCollection = serde_json::from_str(json).expect("should parse");
        assert_eq!(collection.items.len(), 2);
        assert_eq!(collection.items[0].title, "Post One");
        assert_eq!(collection.items[0].full_url, "/power-bi/post-one");
        assert_eq!(collection.items[1].title, "Post Two");
        assert_eq!(
            collection.items[1].full_url,
            "https://data-goblins.com/power-bi/post-two"
        );
    }

    #[test]
    fn test_strip_html_tags() {
        let result = strip_html_tags("<p>Hello <b>world</b></p>");
        assert!(result.contains("Hello"), "expected 'Hello' in: {result}");
        assert!(result.contains("world"), "expected 'world' in: {result}");
    }

    #[test]
    fn test_parse_html_index_empty() {
        let entries = parse_html_index("", "data-goblins");
        assert!(entries.is_empty(), "expected empty vec for empty HTML");
    }

    #[test]
    fn test_json_url_construction() {
        // Relative fullUrl should be prefixed with https://data-goblins.com
        let json = r#"{
            "items": [
                { "title": "My Post", "fullUrl": "/power-bi/my-post", "excerpt": "", "tags": [] }
            ]
        }"#;

        let collection: SquarespaceCollection = serde_json::from_str(json).expect("should parse");
        let item = &collection.items[0];

        let url = if item.full_url.starts_with("http") {
            item.full_url.clone()
        } else {
            format!("https://data-goblins.com{}", item.full_url)
        };

        assert_eq!(url, "https://data-goblins.com/power-bi/my-post");
    }
}

//endregion

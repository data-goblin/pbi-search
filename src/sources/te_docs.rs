use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use std::sync::Arc;
use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use super::{DocsError, Source};


const RAW_BASE: &str = "https://raw.githubusercontent.com/TabularEditor/TabularEditorDocs/main/content";
const DOCS_BASE: &str = "https://docs.tabulareditor.com";


#[derive(Deserialize)]
struct TocEntry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    href: String,
}


pub struct TeDocsSource;

impl TeDocsSource {
    pub fn new() -> Self { Self }
}

impl Default for TeDocsSource {
    fn default() -> Self { Self::new() }
}


#[async_trait]
impl Source for TeDocsSource {
    fn id(&self) -> &str { "te-docs" }

    fn display_name(&self) -> &str { "Tabular Editor Docs" }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        let root_toc_url = format!("{RAW_BASE}/toc.yml");
        let root_yaml = client.get_text(&root_toc_url).await
            .map_err(|e| DocsError::Network { source_id: self.id().into(), message: e.to_string() })?;

        let root_entries: Vec<TocEntry> = serde_yaml::from_str(&root_yaml)
            .map_err(|e| DocsError::Parse { source_id: self.id().into(), message: e.to_string() })?;

        let mut all_entries = Vec::new();

        for entry in &root_entries {
            if !entry.href.ends_with("toc.yml") { continue; }
            let dir = entry.href.trim_end_matches("/toc.yml");
            let section = entry.name.clone();
            let sub_toc_url = format!("{RAW_BASE}/{}", entry.href);

            let sub_yaml = match client.get_text(&sub_toc_url).await {
                Ok(y) => y,
                Err(_) => continue,
            };

            let sub_entries: Vec<TocEntry> = match serde_yaml::from_str(&sub_yaml) {
                Ok(e) => e,
                Err(_) => continue,
            };

            for sub in &sub_entries {
                if sub.href.is_empty() || !sub.href.ends_with(".md") { continue; }
                let slug = sub.href.trim_end_matches(".md");
                let path = format!("{dir}/{slug}");
                let fetch_url = format!("{RAW_BASE}/{dir}/{}", sub.href);
                let display_url = format!("{DOCS_BASE}/{path}");

                all_entries.push(ManifestEntry {
                    title: sub.name.clone(),
                    description: String::new(),
                    url: display_url,
                    fetch_url: Some(fetch_url),
                    source_id: self.id().to_string(),
                    section: Some(section.clone()),
                    path: Some(path),
                    tags: vec![],
                    last_modified: None,
                });
            }
        }

        Ok(Manifest::new(self.id(), all_entries))
    }

    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError> {
        let fetch_url = resolve_fetch_url(url);
        client.get_text(&fetch_url).await
            .map_err(|e| DocsError::Network { source_id: self.id().into(), message: e.to_string() })
    }
}


/// Convert a display URL, bare path, or GitHub blob URL to a raw GitHub URL.
///
/// Handles four cases:
/// 1. Already a raw.githubusercontent.com URL — returned as-is.
/// 2. A github.com blob URL — converted to raw.githubusercontent.com.
/// 3. A docs.tabulareditor.com display URL — mapped to raw GitHub content.
/// 4. A bare relative path (no scheme) — treated as content-relative path.
fn resolve_fetch_url(url: &str) -> String {
    if url.contains("raw.githubusercontent.com") {
        return url.to_string();
    }
    if url.contains("github.com") && url.contains("/blob/") {
        return url
            .replace("github.com", "raw.githubusercontent.com")
            .replace("/blob/", "/");
    }
    if url.starts_with("https://docs.tabulareditor.com/") {
        let path = url.trim_start_matches("https://docs.tabulareditor.com/");
        return format!("{RAW_BASE}/{path}.md");
    }
    if !url.starts_with("http") {
        return format!("{RAW_BASE}/{url}.md");
    }
    url.to_string()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_fetch_url_bare_path() {
        let result = resolve_fetch_url("features/creating-measures");
        assert!(result.contains("raw.githubusercontent.com"), "expected raw GitHub URL, got: {result}");
        assert!(result.contains("features/creating-measures.md"), "expected .md path, got: {result}");
    }

    #[test]
    fn test_resolve_fetch_url_display_url() {
        let result = resolve_fetch_url("https://docs.tabulareditor.com/features/creating-measures");
        assert!(result.contains("raw.githubusercontent.com"), "expected raw GitHub URL, got: {result}");
        assert!(result.contains("features/creating-measures.md"), "expected .md path, got: {result}");
    }

    #[test]
    fn test_resolve_fetch_url_github_blob() {
        let input = "https://github.com/TabularEditor/TabularEditorDocs/blob/main/content/features/x.md";
        let result = resolve_fetch_url(input);
        assert!(result.contains("raw.githubusercontent.com"), "expected raw URL, got: {result}");
        assert!(!result.contains("/blob/"), "expected /blob/ removed, got: {result}");
    }

    #[test]
    fn test_resolve_fetch_url_already_raw() {
        let raw = "https://raw.githubusercontent.com/TabularEditor/TabularEditorDocs/main/content/features/x.md";
        let result = resolve_fetch_url(raw);
        assert_eq!(result, raw);
    }

    #[test]
    fn test_parse_toc_entries() {
        let yaml = "- name: Foo\n  href: foo.md\n- name: Bar\n  href: bar.md";
        let entries: Vec<TocEntry> = serde_yaml::from_str(yaml).expect("should parse");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "Foo");
        assert_eq!(entries[0].href, "foo.md");
        assert_eq!(entries[1].name, "Bar");
        assert_eq!(entries[1].href, "bar.md");
    }
}

use super::{DocsError, Source};
use crate::cache::{load_config, Manifest, ManifestEntry};
use crate::client::HttpClient;
use anyhow::Result;
use async_trait::async_trait;
use serde::Deserialize;
use std::sync::Arc;

const RAW_BASE: &str =
    "https://raw.githubusercontent.com/TabularEditor/TabularEditorDocs/main/content";
const DOCS_BASE: &str = "https://docs.tabulareditor.com";
const TREE_API: &str =
    "https://api.github.com/repos/TabularEditor/TabularEditorDocs/git/trees/main?recursive=1";
const ROOT_TOC: &str =
    "https://raw.githubusercontent.com/TabularEditor/TabularEditorDocs/main/content/toc.yml";

#[derive(Deserialize)]
struct TocEntry {
    #[serde(default)]
    name: String,
    #[serde(default)]
    href: String,
}

#[derive(Deserialize)]
struct GitTree {
    tree: Vec<GitTreeItem>,
}

#[derive(Deserialize)]
struct GitTreeItem {
    path: String,
    #[serde(rename = "type")]
    kind: String,
}

pub struct TeDocsSource;

impl TeDocsSource {
    pub fn new() -> Self {
        Self
    }
}

impl Default for TeDocsSource {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Source for TeDocsSource {
    fn id(&self) -> &str {
        "te-docs"
    }

    fn display_name(&self) -> &str {
        "Tabular Editor Docs"
    }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        let config = load_config();
        let token = config.github_token.as_deref();

        // Fetch root toc.yml to build section name → directory mapping
        let root_yaml_raw = client
            .get_text(ROOT_TOC)
            .await
            .map_err(|e| DocsError::Network {
                source_id: self.id().into(),
                message: format!("{e:#}"),
            })?;
        // Strip UTF-8 BOM if present
        let root_yaml = root_yaml_raw.trim_start_matches('\u{feff}');
        let root_entries: Vec<TocEntry> =
            serde_yaml::from_str(root_yaml).map_err(|e| DocsError::Parse {
                source_id: self.id().into(),
                message: e.to_string(),
            })?;

        // Map directory prefix → section name (e.g. "getting-started/" → "Getting started")
        let section_map: std::collections::HashMap<String, String> = root_entries
            .iter()
            .filter(|e| !e.href.is_empty() && e.href.ends_with('/'))
            .map(|e| (e.href.trim_end_matches('/').to_string(), e.name.clone()))
            .collect();

        // Fetch full repo tree recursively
        let tree_json = client
            .get_text_with_token(TREE_API, token)
            .await
            .map_err(|e| DocsError::Network {
                source_id: self.id().into(),
                message: format!("{e:#}"),
            })?;
        let tree: GitTree = serde_json::from_str(&tree_json).map_err(|e| DocsError::Parse {
            source_id: self.id().into(),
            message: e.to_string(),
        })?;

        let entries: Vec<ManifestEntry> = tree
            .tree
            .iter()
            .filter(|item| {
                item.kind == "blob"
                    && item.path.starts_with("content/")
                    && item.path.ends_with(".md")
                    && !item.path.ends_with("toc.md")
                    && !item.path.contains("_apiSource")
            })
            .map(|item| {
                // item.path = "content/features/creating-measures.md"
                let rel = item.path.trim_start_matches("content/"); // "features/creating-measures.md"
                let slug = rel.trim_end_matches(".md"); // "features/creating-measures"
                let dir = slug.split('/').next().unwrap_or(""); // "features"
                let section = section_map.get(dir).cloned().unwrap_or_default();
                let fetch_url = format!("{RAW_BASE}/{rel}");
                let display_url = format!("{DOCS_BASE}/{slug}");
                let title = slug
                    .split('/')
                    .next_back()
                    .unwrap_or(slug)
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

                ManifestEntry {
                    title,
                    description: String::new(),
                    url: display_url,
                    fetch_url: Some(fetch_url),
                    source_id: self.id().to_string(),
                    section: if section.is_empty() {
                        None
                    } else {
                        Some(section)
                    },
                    path: Some(slug.to_string()),
                    tags: vec![],
                    last_modified: None,
                }
            })
            .collect();

        Ok(Manifest::new(self.id(), entries))
    }

    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError> {
        let fetch_url = resolve_fetch_url(url);
        client
            .get_text(&fetch_url)
            .await
            .map_err(|e| DocsError::Network {
                source_id: self.id().into(),
                message: e.to_string(),
            })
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
        assert!(
            result.contains("raw.githubusercontent.com"),
            "expected raw GitHub URL, got: {result}"
        );
        assert!(
            result.contains("features/creating-measures.md"),
            "expected .md path, got: {result}"
        );
    }

    #[test]
    fn test_resolve_fetch_url_display_url() {
        let result = resolve_fetch_url("https://docs.tabulareditor.com/features/creating-measures");
        assert!(
            result.contains("raw.githubusercontent.com"),
            "expected raw GitHub URL, got: {result}"
        );
        assert!(
            result.contains("features/creating-measures.md"),
            "expected .md path, got: {result}"
        );
    }

    #[test]
    fn test_resolve_fetch_url_github_blob() {
        let input =
            "https://github.com/TabularEditor/TabularEditorDocs/blob/main/content/features/x.md";
        let result = resolve_fetch_url(input);
        assert!(
            result.contains("raw.githubusercontent.com"),
            "expected raw URL, got: {result}"
        );
        assert!(
            !result.contains("/blob/"),
            "expected /blob/ removed, got: {result}"
        );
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

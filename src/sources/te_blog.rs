use super::{DocsError, Source};
use crate::cache::{load_config, Manifest, ManifestEntry};
use crate::client::HttpClient;
use crate::html::page_to_markdown;
use anyhow::Result;
use async_trait::async_trait;
use std::sync::Arc;

const SITEMAP_URL: &str = "https://tabulareditor.com/sitemap.xml";
const BLOG_BASE: &str = "https://tabulareditor.com";

pub struct TeBlogSource;

impl TeBlogSource {
    pub fn new() -> Self {
        Self
    }
}

impl Default for TeBlogSource {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Source for TeBlogSource {
    fn id(&self) -> &str {
        "te-blog"
    }

    fn display_name(&self) -> &str {
        "Tabular Editor Blog"
    }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        let config = load_config();

        // Mode 1: local markdown files
        if let Some(local_path) = &config.te_blog_local_path {
            let path = std::path::Path::new(local_path);
            if path.exists() {
                let entries = read_local_markdown(path, self.id());
                return Ok(Manifest::new(self.id(), entries));
            }
        }

        // Mode 2: remote sitemap
        let xml = client
            .get_text(SITEMAP_URL)
            .await
            .map_err(|e| DocsError::Network {
                source_id: self.id().into(),
                message: e.to_string(),
            })?;

        let urls: Vec<String> = xml
            .split("<loc>")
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
            .filter(|u| u.contains("/blog/") || is_blog_post_url(u))
            .collect();

        let entries = urls
            .into_iter()
            .map(|url| {
                let title = url
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or("Post")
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
                    url: url.clone(),
                    fetch_url: Some(url),
                    source_id: self.id().to_string(),
                    section: Some("Blog".to_string()),
                    path: None,
                    tags: vec![],
                    last_modified: None,
                }
            })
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

/// Returns true if the URL matches a dated blog post path: /YYYY/MM/DD/slug or /YYYY/slug.
fn is_blog_post_url(url: &str) -> bool {
    let path = url.trim_start_matches("https://tabulareditor.com");
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    parts
        .first()
        .map(|y| y.len() == 4 && y.chars().all(|c| c.is_ascii_digit()))
        .unwrap_or(false)
}

fn read_local_markdown(dir: &std::path::Path, source_id: &str) -> Vec<ManifestEntry> {
    let mut entries = Vec::new();
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return entries;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        if let Some(manifest_entry) = parse_frontmatter(&text, source_id) {
            entries.push(manifest_entry);
        }
    }
    entries
}

/// Parse YAML frontmatter from a markdown file into a ManifestEntry.
///
/// Expects frontmatter delimited by `---` at the start of the file.
/// Returns None if frontmatter is missing or the title field is absent/empty.
fn parse_frontmatter(text: &str, source_id: &str) -> Option<ManifestEntry> {
    let text = text.trim_start_matches('\u{feff}'); // strip BOM
    if !text.starts_with("---") {
        return None;
    }
    let end = text[3..].find("---")? + 3;
    let yaml_str = &text[3..end];

    #[derive(serde::Deserialize, Default)]
    struct Fm {
        #[serde(default)]
        title: String,
        #[serde(default)]
        slug: String,
        #[serde(default)]
        author: String,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        meta_description: String,
        #[serde(default)]
        status: String,
    }

    let fm: Fm = serde_yaml::from_str(yaml_str).ok()?;
    if fm.title.is_empty() {
        return None;
    }

    // suppress unused field warning — author and status are parsed for forward-compat
    let _ = &fm.author;
    let _ = &fm.status;

    let url = if fm.slug.is_empty() {
        String::new()
    } else {
        format!("{BLOG_BASE}/blog/{}", fm.slug)
    };

    Some(ManifestEntry {
        title: fm.title,
        description: fm.meta_description,
        url: url.clone(),
        fetch_url: Some(url),
        source_id: source_id.to_string(),
        section: Some("Blog".to_string()),
        path: if fm.slug.is_empty() {
            None
        } else {
            Some(fm.slug)
        },
        tags: fm.tags,
        last_modified: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_FM: &str = r#"---
id: "TEMPLATE"
title: "Article Title"
slug: "article-title"
author: "kurt.buhler@tabulareditor.com"
tags: [Power BI, Fabric]
status: wip
meta_description: "A great article"
publish_date: ""
---

# Article Title

Body content here.
"#;

    #[test]
    fn test_parse_frontmatter_complete() {
        let entry = parse_frontmatter(FULL_FM, "te-blog").expect("should parse");
        assert_eq!(entry.title, "Article Title");
        assert_eq!(entry.description, "A great article");
        assert_eq!(entry.path, Some("article-title".to_string()));
        assert_eq!(entry.url, "https://tabulareditor.com/blog/article-title");
        assert_eq!(entry.tags, vec!["Power BI", "Fabric"]);
        assert_eq!(entry.section, Some("Blog".to_string()));
    }

    #[test]
    fn test_parse_frontmatter_missing_title() {
        let fm = "---\nslug: some-post\nauthor: foo@bar.com\n---\n";
        let result = parse_frontmatter(fm, "te-blog");
        assert!(result.is_none(), "expected None when title is absent");
    }

    #[test]
    fn test_parse_frontmatter_no_yaml() {
        let plain = "# Just a heading\n\nSome paragraph text.\n";
        let result = parse_frontmatter(plain, "te-blog");
        assert!(result.is_none(), "expected None for plain markdown");
    }

    #[test]
    fn test_is_blog_post_url_year_pattern() {
        assert!(is_blog_post_url(
            "https://tabulareditor.com/2024/01/15/my-post"
        ));
    }

    #[test]
    fn test_is_blog_post_url_docs_page() {
        assert!(!is_blog_post_url("https://tabulareditor.com/docs/features"));
    }

    #[test]
    fn test_read_local_markdown_with_tempdir() {
        use std::io::Write;
        let dir = tempfile::tempdir().expect("tempdir");
        let file_path = dir.path().join("test-post.md");
        let mut f = std::fs::File::create(&file_path).expect("create file");
        write!(f, "---\ntitle: \"My Test Post\"\nslug: my-test-post\nmeta_description: \"desc\"\ntags: [DAX]\n---\n\nBody.\n")
            .expect("write");

        let entries = read_local_markdown(dir.path(), "te-blog");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "My Test Post");
        assert_eq!(entries[0].path, Some("my-test-post".to_string()));
    }
}

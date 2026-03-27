use anyhow::Result;
use std::sync::Arc;

use crate::cache::load_config;
use crate::cli::FetchArgs;
use crate::client::HttpClient;
use crate::markdown::{extract_section, truncate_chars};
use crate::sources::find_source;


pub async fn run(args: FetchArgs) -> Result<i32> {
    let config = load_config();
    let client = Arc::new(HttpClient::new(config.http_timeout_secs)?);

    let (source_id, fetch_url) = detect_source_and_url(&args.url_or_path);

    let source = match find_source(&source_id) {
        Some(s) => s,
        None => {
            eprintln!(
                "Error: could not detect source for '{}'\n\
                 Supported URL patterns: docs.tabulareditor.com, dax.guide, sqlbi.com,\n\
                 data-goblins.com, learn.microsoft.com, tabulareditor.com/blog, github.com\n\
                 Example: te-docs fetch https://dax.guide/calculate/",
                args.url_or_path
            );
            return Ok(1);
        }
    };

    let mut content = match source.fetch(&fetch_url, client).await {
        Ok(c) => c,
        Err(e) => {
            if args.json {
                let err = serde_json::json!({ "error": e.to_string(), "url": fetch_url });
                println!("{}", serde_json::to_string_pretty(&err)?);
            } else {
                eprintln!("Error: {e}");
            }
            return Ok(1);
        }
    };

    // Section extraction
    if let Some(heading) = &args.section {
        content = extract_section(&content, heading).unwrap_or_else(|| {
            eprintln!(
                "[warn] section '{}' not found, returning full content",
                heading
            );
            content.clone()
        });
    }

    // Truncation
    let (content, truncated) = if let Some(max) = args.max_chars {
        truncate_chars(&content, max)
    } else {
        (content, false)
    };

    if args.json {
        let output = serde_json::json!({
            "url": fetch_url,
            "source": source_id,
            "content": content,
            "truncated": truncated,
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        print!("{content}");
        if truncated {
            eprintln!("\n[truncated]");
        }
    }

    Ok(0)
}


/// Detect which source to use and normalise the URL.
///
/// Inspects the input string for known domain patterns and returns the
/// appropriate (source_id, resolved_url) pair. GitHub blob URLs are
/// rewritten to raw.githubusercontent.com. Bare paths (no http prefix)
/// are routed to te-docs.
fn detect_source_and_url(input: &str) -> (String, String) {
    // GitHub blob URL -> raw
    if input.contains("github.com") && input.contains("/blob/") {
        let raw = input
            .replace("github.com", "raw.githubusercontent.com")
            .replace("/blob/", "/");
        return ("te-docs".into(), raw);
    }
    if input.contains("raw.githubusercontent.com") || input.contains("docs.tabulareditor.com") {
        return ("te-docs".into(), input.to_string());
    }
    if input.contains("blog.tabulareditor.com") || input.contains("tabulareditor.com/blog") {
        return ("te-blog".into(), input.to_string());
    }
    if input.contains("dax.guide") {
        return ("dax-guide".into(), input.to_string());
    }
    if input.contains("sqlbi.com") {
        return ("sqlbi".into(), input.to_string());
    }
    if input.contains("data-goblins.com") {
        return ("data-goblins".into(), input.to_string());
    }
    if input.contains("learn.microsoft.com") {
        return ("ms-learn".into(), input.to_string());
    }
    // Bare path: route to te-docs
    if !input.starts_with("http") {
        return ("te-docs".into(), input.to_string());
    }
    // Unknown URL -- fallback to te-blog
    ("te-blog".into(), input.to_string())
}

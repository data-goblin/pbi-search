use anyhow::Result;
use scraper::{Html, Selector};

/// CSS selectors to extract main content per source.
///
/// Tried in order; the first selector that matches an element wins.
/// Falls back to the raw HTML if none match.
pub fn content_selectors(source_id: &str) -> Vec<&'static str> {
    match source_id {
        // Confirmed via fixture inspection of actual live pages
        "dax-guide" => vec!["div.entry-content", "article", "main"],
        "sqlbi" => vec!["div.entry-content", "div.post-content", "article", "main"],
        "data-goblins" => vec![
            "div.sqs-html-content",
            "div.sqs-block-content",
            "div.entry-content",
            "article",
            "main",
        ],
        "te-blog" => vec![
            "div.main-content",
            "div.blog-post__body",
            "div.hs-blog-post",
            "article",
            "main",
        ],
        _ => vec!["article", "main", "div.content", "body"],
    }
}

/// Extract the first matching content node's inner HTML from a page.
///
/// Tries each selector from `content_selectors` in order. Returns the inner
/// HTML of the first matching element, or the original HTML string if none match.
pub fn extract_content_html(html: &str, source_id: &str) -> String {
    let document = Html::parse_document(html);
    for sel_str in content_selectors(source_id) {
        if let Ok(sel) = Selector::parse(sel_str) {
            if let Some(el) = document.select(&sel).next() {
                return el.inner_html();
            }
        }
    }
    html.to_string()
}

/// Convert an HTML fragment to markdown via htmd.
///
/// Falls back to stripping all tags and joining text nodes if htmd fails.
pub fn html_to_markdown(html_fragment: &str) -> String {
    htmd::convert(html_fragment).unwrap_or_else(|_| {
        Html::parse_fragment(html_fragment)
            .root_element()
            .text()
            .collect::<Vec<_>>()
            .join(" ")
    })
}

/// Full pipeline: extract main content from a full page HTML, then convert to markdown.
///
/// Combines `extract_content_html` and `html_to_markdown`. Returns a non-empty
/// string even when no known selector matches (falls back to converting the whole page).
pub fn page_to_markdown(html: &str, source_id: &str) -> String {
    let content = extract_content_html(html, source_id);
    html_to_markdown(&content)
}

/// Extract the `<meta name="description">` content from a partial HTML head.
pub fn extract_meta_description(html: &str) -> String {
    let doc = Html::parse_document(html);
    let Ok(sel) = Selector::parse("meta[name='description']") else {
        return String::new();
    };
    doc.select(&sel)
        .next()
        .and_then(|el| el.value().attr("content"))
        .map(|s| s.chars().take(300).collect())
        .unwrap_or_default()
}

/// Extract using a specific CSS selector and convert to markdown.
///
/// Returns an error if `selector` is not valid CSS. Falls back to converting
/// the whole HTML string if the selector matches nothing.
#[allow(dead_code)]
pub fn extract_and_convert(html: &str, selector: &str) -> Result<String> {
    let document = Html::parse_document(html);
    let sel = Selector::parse(selector).map_err(|e| anyhow::anyhow!("invalid selector: {e:?}"))?;
    let content_html = document
        .select(&sel)
        .next()
        .map(|el| el.inner_html())
        .unwrap_or_else(|| html.to_string());
    Ok(html_to_markdown(&content_html))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_finds_article_tag() {
        let html = "<html><body><article>Hello <b>world</b></article></body></html>";
        let result = extract_content_html(html, "sqlbi");
        assert!(
            result.contains("Hello"),
            "expected inner HTML of article, got: {result}"
        );
        assert!(
            result.contains("<b>world</b>"),
            "expected bold tag preserved, got: {result}"
        );
    }

    #[test]
    fn html_to_markdown_converts_bold() {
        let result = html_to_markdown("<b>hello</b>");
        assert!(
            result.contains("hello"),
            "expected 'hello' in output, got: {result}"
        );
    }

    #[test]
    fn page_to_markdown_fallback() {
        let html = "<html><body><p>some content with no known selectors</p></body></html>";
        let result = page_to_markdown(html, "unknown-source");
        assert!(!result.is_empty(), "expected non-empty fallback output");
        assert!(
            result.contains("some content"),
            "expected text content in fallback, got: {result}"
        );
    }

    #[test]
    fn extract_and_convert_with_selector() {
        let html = r#"<html><body><div class="content"><p>hi</p></div></body></html>"#;
        let result = extract_and_convert(html, "div.content").expect("should not error");
        assert!(
            result.contains("hi"),
            "expected 'hi' in output, got: {result}"
        );
    }

    // #region Fixture-based pipeline tests against real fetched HTML

    fn load_fixture(name: &str) -> String {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("fixture not found: {}", path.display()))
    }

    fn assert_clean_markdown(result: &str, source: &str) {
        assert!(!result.is_empty(), "{source}: output is empty");
        assert!(
            !result.contains("<div"),
            "{source}: output contains raw <div> tags"
        );
        assert!(
            !result.contains("<script"),
            "{source}: output contains <script> tags"
        );
        assert!(
            !result.contains("<nav"),
            "{source}: output contains <nav> tags"
        );
        assert!(
            !result.contains("<footer"),
            "{source}: output contains <footer> tags"
        );
        assert!(
            !result.contains("class="),
            "{source}: output contains class= attributes"
        );
    }

    #[test]
    fn sqlbi_fixture_converts_to_clean_markdown() {
        let html = load_fixture("sqlbi_article.html");
        let result = page_to_markdown(&html, "sqlbi");
        assert_clean_markdown(&result, "sqlbi");
        // This is a DAX query plans article — should contain DAX-related content
        let lower = result.to_lowercase();
        assert!(
            lower.contains("dax") || lower.contains("query") || lower.contains("measure"),
            "sqlbi: expected DAX/query content, got first 200 chars: {}",
            &result[..result.len().min(200)]
        );
    }

    #[test]
    fn data_goblins_fixture_converts_to_clean_markdown() {
        let html = load_fixture("data_goblins_index.html");
        let result = page_to_markdown(&html, "data-goblins");
        assert_clean_markdown(&result, "data-goblins");
        assert!(
            result.len() > 50,
            "data-goblins: expected substantial content, got: {}",
            &result[..result.len().min(200)]
        );
    }

    #[test]
    fn te_blog_fixture_converts_to_clean_markdown() {
        let html = load_fixture("te_blog_index.html");
        let result = page_to_markdown(&html, "te-blog");
        assert_clean_markdown(&result, "te-blog");
        assert!(
            result.len() > 50,
            "te-blog: expected substantial content, got: {}",
            &result[..result.len().min(200)]
        );
    }

    // #endregion
}

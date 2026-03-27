use anyhow::Result;


/// Extract main content from HTML using a CSS selector, then convert to markdown.
///
/// Parses the provided HTML, selects the first element matching `selector`,
/// and converts its inner HTML to markdown using htmd. Falls back to converting
/// the full HTML if the selector matches nothing. Returns an error if the
/// selector string is invalid.
pub fn extract_and_convert(html: &str, selector: &str) -> Result<String> {
    use scraper::{Html, Selector};
    let document = Html::parse_document(html);
    let sel = Selector::parse(selector).map_err(|e| anyhow::anyhow!("invalid selector: {e:?}"))?;
    let content_html = document.select(&sel)
        .next()
        .map(|el| el.inner_html())
        .unwrap_or_else(|| html.to_string());
    Ok(htmd::convert(&content_html).unwrap_or_else(|_| content_html))
}

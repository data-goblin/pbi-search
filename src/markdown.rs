/// Extract a section from markdown by heading text.
///
/// Finds the first heading whose trimmed text (with leading `#` chars stripped)
/// matches `heading` (case-insensitive), then returns that heading and all
/// lines up to but not including the next heading at the same or higher level
/// (i.e. same or fewer `#` characters). Returns `None` if no matching heading found.
pub fn extract_section(markdown: &str, heading: &str) -> Option<String> {
    let heading_lower = heading.to_lowercase();
    let lines: Vec<&str> = markdown.lines().collect();
    let start = lines.iter().position(|l| {
        let stripped = l.trim_start_matches('#').trim();
        stripped.to_lowercase() == heading_lower
    })?;
    let level = lines[start].chars().take_while(|c| *c == '#').count();
    let end = lines[start + 1..]
        .iter()
        .position(|l| {
            let count = l.chars().take_while(|c| *c == '#').count();
            count > 0 && count <= level
        })
        .map(|i| start + 1 + i)
        .unwrap_or(lines.len());
    Some(lines[start..end].join("\n"))
}

/// Truncate to N Unicode scalar values.
///
/// Returns `(truncated_string, was_truncated)`. If `s` contains fewer than or
/// equal to `max` chars, returns `(s.to_string(), false)`. Truncation operates
/// on char boundaries so multibyte sequences are never split.
pub fn truncate_chars(s: &str, max: usize) -> (String, bool) {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max {
        (s.to_string(), false)
    } else {
        (chars[..max].iter().collect(), true)
    }
}

/// Find a window of approximately `window` chars around the first occurrence of any query term.
///
/// Searches for the earliest occurrence of any term (case-insensitive). Returns
/// a substring of `window` characters roughly centred on that position. Prepends
/// "…" (U+2026) if the window does not start at the beginning of the text.
/// Falls back to the start of the text if no term is found.
pub fn excerpt_window(text: &str, terms: &[String], window: usize) -> String {
    let text_lower = text.to_lowercase();
    let chars: Vec<char> = text.chars().collect();

    // Find earliest byte offset of any term, then convert to char index.
    let char_pos = terms
        .iter()
        .filter_map(|t| text_lower.find(t.as_str()))
        .min()
        .map(|byte_pos| text[..byte_pos].chars().count())
        .unwrap_or(0);

    let start = char_pos.saturating_sub(window / 4);
    let end = (start + window).min(chars.len());
    let start = start.min(end);

    let excerpt: String = chars[start..end].iter().collect();
    if start > 0 {
        format!("\u{2026}{excerpt}")
    } else {
        excerpt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_section_finds_h2() {
        let md = "## Foo\nfoo content\n## Bar\nbar content";
        let result = extract_section(md, "Foo").expect("should find Foo section");
        assert!(
            result.contains("foo content"),
            "expected foo content, got: {result}"
        );
        assert!(
            !result.contains("bar"),
            "should not include Bar section content"
        );
    }

    #[test]
    fn test_extract_section_case_insensitive() {
        let md = "## FOO\nsome text\n## Other\nother text";
        let result = extract_section(md, "foo").expect("should find FOO with lowercase query");
        assert!(
            result.contains("some text"),
            "expected section body, got: {result}"
        );
    }

    #[test]
    fn test_extract_section_missing() {
        let md = "## Foo\nfoo content\n## Bar\nbar content";
        let result = extract_section(md, "Baz");
        assert!(result.is_none(), "expected None for missing section");
    }

    #[test]
    fn test_truncate_chars_short() {
        let (s, truncated) = truncate_chars("hello", 10);
        assert_eq!(s, "hello");
        assert!(!truncated);
    }

    #[test]
    fn test_truncate_chars_long() {
        let (s, truncated) = truncate_chars("hello world", 5);
        assert_eq!(s, "hello");
        assert!(truncated);
    }

    #[test]
    fn test_truncate_chars_unicode() {
        let (s, truncated) = truncate_chars("héllo", 3);
        assert_eq!(s, "hél");
        assert!(truncated);
    }

    #[test]
    fn test_excerpt_window_finds_term() {
        let text = "The quick brown fox jumps over the lazy dog";
        let terms = vec!["fox".to_string()];
        let result = excerpt_window(text, &terms, 20);
        assert!(
            result.contains("fox"),
            "expected 'fox' in excerpt, got: {result}"
        );
    }

    #[test]
    fn test_excerpt_window_prepends_ellipsis() {
        let text = "aaaaabbbbbcccccdddddeeeee the term is here and more text follows";
        let terms = vec!["term".to_string()];
        let result = excerpt_window(text, &terms, 20);
        assert!(
            result.starts_with('\u{2026}'),
            "expected ellipsis prefix, got: {result}"
        );
    }
}

/// Extract a section from markdown by heading text.
///
/// Finds the first heading whose trimmed text (with leading `#` chars stripped)
/// matches `heading` (case-insensitive), then returns that heading and all
/// lines up to but not including the next heading at the same or higher level.
/// Returns `None` if no matching heading is found.
pub fn extract_section(markdown: &str, heading: &str) -> Option<String> {
    let heading_lower = heading.to_lowercase();
    let lines: Vec<&str> = markdown.lines().collect();
    let start = lines.iter().position(|l| {
        let stripped = l.trim_start_matches('#').trim();
        stripped.to_lowercase() == heading_lower
    })?;
    let level = lines[start].chars().take_while(|c| *c == '#').count();
    let end = lines[start + 1..].iter().position(|l| {
        let count = l.chars().take_while(|c| *c == '#').count();
        count > 0 && count <= level
    }).map(|i| start + 1 + i).unwrap_or(lines.len());
    Some(lines[start..end].join("\n"))
}


/// Truncate to N Unicode scalar values.
///
/// Returns a tuple of (truncated_string, was_truncated). If `s` contains fewer
/// than or equal to `max` chars, returns (s.to_string(), false).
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
/// Searches for the earliest occurrence of any term (case-insensitive), then returns
/// a substring of `window` characters centred roughly on that position. Prepends
/// an ellipsis if the window does not start at the beginning of the text.
pub fn excerpt_window(text: &str, terms: &[String], window: usize) -> String {
    let text_lower = text.to_lowercase();
    let pos = terms.iter()
        .filter_map(|t| text_lower.find(t.as_str()))
        .min()
        .unwrap_or(0);
    let start = pos.saturating_sub(window / 4);
    let chars: Vec<char> = text.chars().collect();
    let end = (start + window).min(chars.len());
    let start = start.min(end);
    let excerpt: String = chars[start..end].iter().collect();
    if start > 0 { format!("...{excerpt}") } else { excerpt }
}

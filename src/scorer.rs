use crate::cache::ManifestEntry;
use crate::synonyms::{expand_query, split_pascal_case};

/// A scored search result.
#[derive(Debug, Clone)]
pub struct ScoredEntry {
    pub entry: ManifestEntry,
    pub score: f64,
    pub normalised_score: f64,
}

static STOP_WORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "in", "on", "at", "to", "for", "of", "with", "by",
    "from", "is", "are", "was", "were", "be", "been", "has", "have", "had", "do", "does", "did",
    "will", "would", "could", "should", "may", "might", "it", "its", "this", "that", "these",
    "those", "i", "you", "he", "she", "we", "they", "what", "which", "who", "how", "when", "where",
    "not", "no", "all", "as", "if", "so",
];

/// Tokenise text into lowercase alphanum tokens, filtering stop words and single chars.
///
/// Splits on any non-alphanumeric character, lowercases each token, and removes
/// empty tokens, single-character tokens, and tokens that are stop words.
pub fn tokenise(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() > 1 && !STOP_WORDS.contains(t))
        .map(String::from)
        .collect()
}

/// Score a single entry against a list of pre-tokenised query terms.
///
/// Scoring weights:
/// - Exact phrase match in title: +4.0
/// - Per-term exact title word match: +2.0
/// - Per-term PascalCase-decomposed title match: +1.5
/// - Per-term description word match (BM25-style, k1=5 approx): +1.0 * (matches * 5) / (len + 5)
/// - Per-term stemmed description match (same normalisation): +0.5 * (matches * 5) / (len + 5)
/// - Per-term tag substring match: +1.5
pub fn score_entry(entry: &ManifestEntry, query_terms: &[String]) -> f64 {
    if query_terms.is_empty() {
        return 0.0;
    }
    let title_lower = entry.title.to_lowercase();
    let desc_tokens = tokenise(&entry.description);
    let title_tokens = tokenise(&entry.title);
    let desc_len = (desc_tokens.len() as f64).max(1.0);

    // Decompose PascalCase tokens in title for broader matching
    let title_pascal_parts: Vec<String> = title_tokens
        .iter()
        .flat_map(|t| split_pascal_case(t))
        .collect();

    let stemmer = rust_stemmers::Stemmer::create(rust_stemmers::Algorithm::English);
    let desc_stems: Vec<String> = desc_tokens
        .iter()
        .map(|t| stemmer.stem(t).to_string())
        .collect();

    let mut score = 0.0;
    let query_phrase = query_terms.join(" ");

    // Exact phrase in title
    if title_lower.contains(&query_phrase) {
        score += 4.0;
    }

    for term in query_terms {
        // Title word match
        if title_tokens.iter().any(|t| t == term) {
            score += 2.0;
        }

        // PascalCase-decomposed title match (e.g., "SummarizeColumns" matches "summarize")
        if title_pascal_parts.iter().any(|t| t == term) {
            score += 1.5;
        }

        // Description word match -- BM25-style length normalisation (k1 approximation = 5)
        let desc_matches = desc_tokens
            .iter()
            .filter(|t| t.as_str() == term.as_str())
            .count() as f64;
        score += (desc_matches * 5.0) / (desc_len + 5.0);

        // Stemmed description match
        let stemmed_term = stemmer.stem(term).to_string();
        let stem_matches = desc_stems
            .iter()
            .filter(|s| s.as_str() == stemmed_term.as_str())
            .count() as f64;
        score += (stem_matches * 5.0) / (desc_len + 5.0) * 0.5;

        // Tag match
        for tag in &entry.tags {
            if tag.to_lowercase().contains(term.as_str()) {
                score += 1.5;
            }
        }
    }

    score
}

/// Score all entries against query, normalise per source, return top N sorted by normalised score.
///
/// Query terms are expanded with synonyms and PascalCase decomposition before scoring.
/// Entries with score == 0.0 are excluded. Per-source normalisation divides each
/// entry's raw score by the max raw score within that source (only when max > 0),
/// so inter-source results are compared on a 0-1 scale per source.
pub fn search(entries: &[ManifestEntry], query: &str, limit: usize) -> Vec<ScoredEntry> {
    let raw_terms = tokenise(query);
    if raw_terms.is_empty() {
        return vec![];
    }
    let terms = expand_query(&raw_terms);

    let mut scored: Vec<ScoredEntry> = entries
        .iter()
        .map(|e| {
            let s = score_entry(e, &terms);
            ScoredEntry {
                entry: e.clone(),
                score: s,
                normalised_score: 0.0,
            }
        })
        .filter(|s| s.score > 0.0)
        .collect();

    // Per-source normalisation — only for sources with at least one positive score
    let sources: std::collections::HashSet<String> =
        scored.iter().map(|s| s.entry.source_id.clone()).collect();

    for source_id in &sources {
        let max = scored
            .iter()
            .filter(|s| &s.entry.source_id == source_id)
            .map(|s| s.score)
            .fold(0.0_f64, f64::max);
        if max > 0.0 {
            for s in scored
                .iter_mut()
                .filter(|s| &s.entry.source_id == source_id)
            {
                s.normalised_score = s.score / max;
            }
        }
    }

    scored.sort_by(|a, b| {
        b.normalised_score
            .partial_cmp(&a.normalised_score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(limit);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn make_entry(title: &str, description: &str, tags: &[&str]) -> ManifestEntry {
        ManifestEntry {
            title: title.to_string(),
            description: description.to_string(),
            url: "https://example.com".to_string(),
            fetch_url: None,
            source_id: "test".to_string(),
            section: None,
            path: None,
            tags: tags.iter().map(|s| s.to_string()).collect(),
            last_modified: Some(Utc::now()),
        }
    }

    #[test]
    fn test_tokenise_removes_stop_words() {
        let result = tokenise("the quick brown fox");
        assert!(
            !result.contains(&"the".to_string()),
            "stop word 'the' should be removed"
        );
        assert!(result.contains(&"quick".to_string()));
        assert!(result.contains(&"brown".to_string()));
        assert!(result.contains(&"fox".to_string()));
    }

    #[test]
    fn test_tokenise_lowercases() {
        let result = tokenise("CALCULATE");
        assert_eq!(result, vec!["calculate".to_string()]);
    }

    #[test]
    fn test_score_entry_title_exact_phrase() {
        let entry = make_entry(
            "Creating Measures in DAX",
            "learn how to create measures",
            &[],
        );
        let terms = tokenise("creating measures");
        let score = score_entry(&entry, &terms);
        assert!(score > 0.0, "expected positive score, got {score}");
    }

    #[test]
    fn test_score_entry_zero_for_no_match() {
        let entry = make_entry(
            "Filter Context Basics",
            "understanding filter context in power bi",
            &[],
        );
        let terms = tokenise("xyzzy");
        let score = score_entry(&entry, &terms);
        assert_eq!(score, 0.0, "expected zero score for unrelated query");
    }

    #[test]
    fn test_search_ranks_title_match_higher_than_desc() {
        // Entry with query term in title
        let title_entry = ManifestEntry {
            title: "CALCULATE Function".to_string(),
            description: "an overview of various functions".to_string(),
            url: "https://example.com/1".to_string(),
            fetch_url: None,
            source_id: "src".to_string(),
            section: None,
            path: None,
            tags: vec![],
            last_modified: None,
        };
        // Entry with query term only in a long description
        let desc_entry = ManifestEntry {
            title: "Working with Data Models".to_string(),
            description: "calculate is mentioned here among many other topics about power bi data modelling techniques and relationships and measures and columns and tables and filters and contexts and aggregations".to_string(),
            url: "https://example.com/2".to_string(),
            fetch_url: None,
            source_id: "src".to_string(),
            section: None,
            path: None,
            tags: vec![],
            last_modified: None,
        };

        let entries = vec![title_entry, desc_entry];
        let results = search(&entries, "calculate", 10);

        assert_eq!(results.len(), 2, "expected 2 results");
        // The first result (highest score) should be the title match
        assert_eq!(
            results[0].entry.title, "CALCULATE Function",
            "title match should rank first, got: {}",
            results[0].entry.title
        );
    }

    #[test]
    fn test_search_limit() {
        let entries: Vec<ManifestEntry> = (0..5)
            .map(|i| ManifestEntry {
                title: format!("CALCULATE example {i}"),
                description: "calculate things".to_string(),
                url: format!("https://example.com/{i}"),
                fetch_url: None,
                source_id: "src".to_string(),
                section: None,
                path: None,
                tags: vec![],
                last_modified: None,
            })
            .collect();

        let results = search(&entries, "calculate", 3);
        assert_eq!(results.len(), 3, "expected exactly 3 results with limit=3");
    }

    #[test]
    fn test_search_empty_query() {
        let entry = make_entry("Some Title", "some description", &[]);
        let results = search(&[entry], "", 10);
        assert!(results.is_empty(), "empty query should return no results");
    }
}

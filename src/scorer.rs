use crate::cache::ManifestEntry;


/// A scored search result.
#[derive(Debug, Clone)]
pub struct ScoredEntry {
    pub entry: ManifestEntry,
    pub score: f64,
    pub normalised_score: f64,
}


static STOP_WORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "in", "on", "at", "to", "for",
    "of", "with", "by", "from", "is", "are", "was", "were", "be", "been",
    "has", "have", "had", "do", "does", "did", "will", "would", "could",
    "should", "may", "might", "it", "its", "this", "that", "these", "those",
    "i", "you", "he", "she", "we", "they", "what", "which", "who", "how",
    "when", "where", "not", "no", "all", "as", "if", "so",
];


/// Tokenise text into lowercase alphanum tokens, filtering stop words.
pub fn tokenise(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty() && !STOP_WORDS.contains(t))
        .map(String::from)
        .collect()
}


/// Score a single entry against a list of pre-tokenised query terms.
///
/// Scoring weights:
/// - Exact phrase match in title: +4.0
/// - Per-term exact title word match: +2.0
/// - Per-term description word match (length-normalised): +1.0
/// - Per-term stemmed description match (length-normalised): +0.5
/// - Per-term tag substring match: +1.5
pub fn score_entry(entry: &ManifestEntry, query_terms: &[String]) -> f64 {
    if query_terms.is_empty() { return 0.0; }
    let title_lower = entry.title.to_lowercase();
    let desc_tokens = tokenise(&entry.description);
    let title_tokens = tokenise(&entry.title);
    let desc_len = (desc_tokens.len() as f64).max(1.0);

    let stemmer = rust_stemmers::Stemmer::create(rust_stemmers::Algorithm::English);
    let desc_stems: Vec<String> = desc_tokens.iter().map(|t| stemmer.stem(t).to_string()).collect();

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
        // Description word match (BM25-style length normalisation)
        let desc_matches = desc_tokens.iter().filter(|t| t.as_str() == term.as_str()).count() as f64;
        score += desc_matches / desc_len * 1.0;
        // Stemmed description match
        let stemmed_term = stemmer.stem(term).to_string();
        let stem_matches = desc_stems.iter().filter(|s| s.as_str() == stemmed_term.as_str()).count() as f64;
        score += stem_matches / desc_len * 0.5;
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
/// Entries with score == 0.0 are excluded. Per-source normalisation divides each
/// entry's raw score by the max raw score within that source, so inter-source
/// results are compared on a 0–1 scale per source rather than by raw value.
pub fn search(entries: &[ManifestEntry], query: &str, limit: usize) -> Vec<ScoredEntry> {
    let terms = tokenise(query);
    if terms.is_empty() { return vec![]; }

    let mut scored: Vec<ScoredEntry> = entries.iter()
        .map(|e| {
            let s = score_entry(e, &terms);
            ScoredEntry { entry: e.clone(), score: s, normalised_score: 0.0 }
        })
        .filter(|s| s.score > 0.0)
        .collect();

    // Per-source normalisation
    let sources: std::collections::HashSet<String> = scored.iter().map(|s| s.entry.source_id.clone()).collect();
    for source_id in &sources {
        let max = scored.iter()
            .filter(|s| &s.entry.source_id == source_id)
            .map(|s| s.score)
            .fold(0.0_f64, f64::max);
        if max > 0.0 {
            for s in scored.iter_mut().filter(|s| &s.entry.source_id == source_id) {
                s.normalised_score = s.score / max;
            }
        }
    }

    scored.sort_by(|a, b| b.normalised_score.partial_cmp(&a.normalised_score).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(limit);
    scored
}

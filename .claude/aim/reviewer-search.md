## reviewer-search — Search Algorithm Review

**Agent:** reviewer-search | **Date:** 2026-03-27

### BLOCKER 1 — Cross-source score normalisation
Scorer is raw term-frequency bag-of-words with no IDF and no length normalisation. With heterogeneous sources (dax.guide ~250 entries vs sqlbi ~1000+), larger manifests dominate results. A 200-word sqlbi description mentioning query terms 3x outscores a precise dax.guide title match.
Fix: per-source score normalisation (divide by max score in that source's results) before merging. Consider hand-rolled BM25 (~30 lines) instead of weighted sum.

### BLOCKER 2 — dax.guide manifest content insufficient
Manifest stores one index-page sentence per function. Queries by intent ("function that removes filters from column") or syntax pattern get zero useful matches. Function name + description don't contain parameter names or signatures.
Fix: enrich manifest at sync time by fetching each function page, store first body paragraph + parameter names (~125KB total for ~250 functions, acceptable).

### NOTABLE — Excerpt fetch latency
5 concurrent full-page fetches (80-200KB HTML) to extract 300 chars adds 1-3s to every search. Make excerpt fetch opt-in or only with --json. Add per-fetch timeout with fallback to manifest description.

### MINOR
- Stop words: 50-word hardcoded list, 5 lines, meaningfully improves natural-language queries
- rust-stemmers (pure Rust Snowball, tiny): worth adding for description/tag tokens; NOT for title tokens (DAX names like FILTERS must not stem)
- Excerpt window of 300 chars marginal for code-heavy docs; 500 more practical

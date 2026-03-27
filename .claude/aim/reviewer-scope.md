## reviewer-scope — Scope & Completeness Review

**Agent:** reviewer-scope | **Date:** 2026-03-27

### Scope
Six sources is too many for v1 as written. SQLBI and data-goblins have unverified scraping paths; they're treated as equivalent effort to GitHub/MCP sources, which they are not.

Recommended tiering:
- v1 must-have: te-docs, ms-learn, dax-guide (reliable, structured)
- v1 best-effort: te-blog local mode only
- Defer to v1.1: sqlbi, data-goblins (unverified third-party scraping = maintenance liability)

### Phase ordering
ms-learn should be first (no manifest, just HTTP POST + parse). Starting with te_docs (GitHub API + YAML) is higher risk.
Walking skeleton: one source + one command end-to-end before all sources are implemented. Currently commands come after all 6 sources (Phase 4 after Phase 3 completes).
Integration tests belong in Phase 3 per source, not Phase 5.

### Missing critical unknowns (not in §10 open questions)
- MS Learn MCP endpoint stability: internal vs public/versioned?
- ToS for dax.guide / SQLBI scraping: small commercial publishers
- GitHub unauth rate limits: 60 req/hr; toc.yml sync may be multiple requests
- First-run UX: no manifests on fresh install — auto-sync? error? prompt?
- Windows support: explicit in/out decision needed

### Dual-persona gaps (agent usability)
- Exit codes: partial failure returns exit 0 with stderr warning; agents can't detect
- Structured JSON errors: errors should also be JSON when --json is passed
- manifest_age_days in JSON response for agent-side staleness detection
- --max-results flag: hardcoded 10 limits agent token budget control
- te-docs sources command: no programmatic enumeration of valid source IDs
- Human output grouped by source; agent output is score-ranked. Tension: human output should also be score-ranked, not source-grouped.

### Missing v1 items
- te-docs sources command (also flagged by reviewer-ux)
- First-run UX design
- Exit code specification
- JSON error format
- --limit/--offset on search
- Clap after_help usage examples (not auto-generated)
- Installation/distribution plan (cargo install? prebuilt binaries? GitHub releases?)

### Over-engineering
- Weighted TF-IDF scoring for <500 entries is unnecessary v1. Start with simple substring matching, weights are magic numbers needing calibration.
- Live excerpt fetching on every search adds latency. Default to manifest-only (instant). Add --excerpts flag for full content snippets.

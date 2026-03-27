## reviewer-cache — Manifest Design & Caching Review

**Agent:** reviewer-cache | **Date:** 2026-03-27

### HIGH — Blocks implementation
1. Schema inconsistency: `path` and `uid` appear in §3.2 te-docs entry description but are absent from the canonical §4.2 manifest schema. `path` is required for `te-docs fetch features/creating-measures` to work. Fix before any code is written.

### MEDIUM
2. ~/.config is wrong on macOS and Windows. dirs::config_dir() returns ~/Library/Application Support on macOS, %APPDATA% on Windows. Every reference to ~/.config/te-docs/ should say "platform config dir via dirs::config_dir()".

3. Missing `last_modified`/`content_hash` in manifest entries. Without these, incremental sync for te-blog local mode is impossible to retrofit cleanly. Cheap to add now.

4. `source_id` missing from individual entries (only on envelope). When merging across sources, entries lose provenance. Any intermediate sort/merge step is blind to source.

5. Staleness threshold should be configurable per-source. dax-guide changes rarely; sqlbi/te-blog publish weekly. Hardcoding 7 days everywhere means unnecessary syncs or missed updates. Per-source overrides + global default.

6. GitHub token missing from config schema. Unauthenticated rate limit is 60 req/hr. sync hitting API for toc.yml + per-file metadata will hit this in regular use. Add `github_token` to config schema.

### LOW
7. Config schema underspecified overall: http_timeout_secs, max_results, default_sources, ms_learn_filter_paths are obvious candidates not mentioned.
8. Concurrent sync write safety: two sync processes race on same file = corruption. Write-to-temp-then-rename.
9. `url` vs `display_url` naming confusing. Better: `fetch_url` (nullable, defaults to url) and `url`.

### What's correct
JSON over SQLite is correct at ~1,400-2,500 total entries. Full re-sync is correct — don't add incremental complexity (except cheap mtime check for local te-blog mode).

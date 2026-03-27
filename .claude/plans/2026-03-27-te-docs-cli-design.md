# te-docs-cli Design & Implementation Plan

**Date:** 2026-03-27
**Status:** Revised after 10-agent review
**Language:** Rust (2021 edition)
**Binary name:** `te-docs`
**Scope:** CLI tool only — not an MCP server

---

## 1. Purpose

A Rust CLI that lets humans and AI agents search and fetch documentation from the Power BI / tabular modeling ecosystem across multiple sources: Tabular Editor docs, the TE blog, DAX.guide, SQLBI, Data Goblins, and Microsoft Learn (Power BI + Fabric sections).

Modelled after the [MicrosoftDocs/mcp CLI](https://github.com/MicrosoftDocs/mcp/tree/main/cli) in UX and design philosophy:
- Thin client, live content fetch
- Light local manifest cache (JSON, not a DB)
- `--json` flag for agent-friendly output
- Simple, predictable commands

---

## 2. Commands

```
te-docs search <query> [--source <id>]... [--json] [--excerpts] [--limit <n>]
te-docs fetch <url-or-path> [--section <heading>] [--max-chars <n>] [--json]
te-docs sync [--source <id>]...
te-docs sources [--json]
```

### 2.1 `search`

- Searches all sources by default
- `--source` is a repeatable flag (ArgAction::Append): `--source te-docs --source sqlbi`
- Queries local manifest for each source; returns up to 10 results (configurable via `--limit`)
- By default returns title + URL + manifest description (fast, no network beyond first sync)
- `--excerpts`: additionally fetches a 500-char content window from each top result (adds latency)
- `--json` outputs `{ "results": [...], "warnings": [...] }` — never a bare array
- Results are score-ranked across all sources (not grouped by source)

### 2.2 `fetch`

- Takes a URL or te-docs bare path (e.g. `features/creating-measures`)
- Auto-detects source from URL pattern (see §3)
- Normalises GitHub blob URLs to raw.githubusercontent.com before fetching
- Returns full content as markdown
- `--section <heading>`: extracts single markdown section by heading text
- `--max-chars <n>`: truncates to N Unicode scalar values (not bytes)
- `--json`: outputs `{ "url": "...", "source": "...", "content": "...", "truncated": true|false }`

### 2.3 `sync`

- Refreshes manifest cache for specified sources (all by default)
- Manifests stored at `{config_dir}/te-docs/manifests/<source-id>.json`
- Idempotent, concurrent across sources
- On first run with no manifests: auto-syncs before executing the command (prints "First run — syncing sources…")
- For `--json` mode with no manifests: structured error + non-zero exit instead of auto-sync

### 2.4 `sources`

- Lists all available source IDs, display names, sync status, entry count
- `--json` outputs `[{ "id": "te-docs", "name": "...", "synced_at": "...", "entry_count": 42, "stale": false, "remote_only": false }]`

---

## 3. Sources

| ID | Name | Manifest strategy | Fetch strategy |
|----|------|-------------------|----------------|
| `te-docs` | Tabular Editor Docs | GitHub raw: root `toc.yml` + recursive sub-dir `toc.yml` files (~10-30 requests) | GitHub raw content URL (already markdown, no conversion) |
| `te-blog` | Tabular Editor Blog | Local `te-blog-content/` frontmatter OR tabulareditor.com/sitemap.xml | Fetch URL, scraper extract → htmd |
| `dax-guide` | DAX.guide | `https://dax.guide/wp-sitemap-posts-post-1.xml` (1,053 entries); enrich with first-paragraph + param names per function page at sync time | Fetch function page, scraper extract → htmd |
| `sqlbi` | SQLBI | `sqlbi.com/sitemap.xml` index → `wp-sitemap-posts-post-1.xml` (~477 articles); fetch `<title>`/`<meta description>` per entry during sync | Fetch article page, scraper extract → htmd |
| `data-goblins` | Data Goblins | `data-goblins.com/power-bi/?format=json` (Squarespace JSON endpoint); fall back to paginated HTML (`?offset=<ms>`) if JSON unavailable | Fetch post page, scraper extract → htmd |
| `ms-learn` | Microsoft Learn | No local manifest — calls `https://learn.microsoft.com/api/mcp` live | MS Learn MCP `microsoft_docs_fetch` tool |

### Source tiering for v1

- **v1 must-have:** `te-docs`, `ms-learn`, `dax-guide`
- **v1 include if feasible:** `te-blog` (local mode, fallback to sitemap)
- **v1.1 (deferred):** `sqlbi`, `data-goblins` — unverified third-party scraping is a maintenance liability; implement after validating scraping paths

### 3.1 ms-learn detail

Calls the public MS Learn MCP HTTP endpoint over JSON-RPC 2.0:
- Tool names: `microsoft_docs_search`, `microsoft_docs_fetch`, `microsoft_code_sample_search`
- POST to `https://learn.microsoft.com/api/mcp`
- Responses arrive as SSE (`event: message\ndata: {...}`); must strip `data:` prefix before deserialising
- Use `reqwest::Client` with the `cookies` feature — endpoint sets load-balancer stickiness cookies (`ASLBSA`); carry them through the session
- Post-filter results to URLs containing `/power-bi/` or `/fabric/`; if < 3 results pass, retry with query + " power bi"
- Session initialisation: send MCP `initialize` before first tool call

### 3.2 te-docs detail

- Root toc.yml is only 9 entries (top-level nav); must recursively fetch per-directory toc.yml files
- Raw content: `https://raw.githubusercontent.com/TabularEditor/TabularEditorDocs/main/content/<path>.md`
- No auth needed; add `github_token` to config for users who need higher rate limits (60 req/hr unauth)
- Files are already markdown — no HTML conversion needed

### 3.3 HTML extraction pipeline

For all web sources, the pipeline is: scraper selects main content node (CSS selector per source) → htmd converts that fragment to markdown. Never pass full page body to htmd. Each source defines its own content selector (e.g. `article.post-content`, `main`, `.entry-content`).

---

## 4. Architecture

Single Rust crate.

```
te-docs-cli/
├── Cargo.toml                  # [[bin]] name = "te-docs"
└── src/
    ├── main.rs                 # Entry point, exit code propagation
    ├── cli.rs                  # Clap command/arg definitions
    ├── cmd/
    │   ├── mod.rs
    │   ├── search.rs
    │   ├── fetch.rs
    │   ├── sync.rs
    │   └── sources.rs
    ├── sources/
    │   ├── mod.rs              # Source trait + registry Vec<Box<dyn Source>>
    │   ├── te_docs.rs
    │   ├── te_blog.rs
    │   ├── dax_guide.rs
    │   ├── sqlbi.rs
    │   ├── data_goblins.rs
    │   └── ms_learn.rs
    ├── client.rs               # HttpClient wrapper (timeout, cookies, user-agent)
    ├── cache.rs                # Manifest read/write, config dir, atomic writes
    ├── html.rs                 # scraper content extraction + htmd conversion
    ├── markdown.rs             # Section extraction, truncation (Unicode-safe), excerpt window
    └── scorer.rs               # Query tokenisation, BM25-style scoring, cross-source normalisation
```

### 4.1 Source trait

```rust
#[async_trait]
pub trait Source: Send + Sync {
    fn id(&self) -> &str;
    fn display_name(&self) -> &str;
    fn is_remote_only(&self) -> bool { false }

    async fn sync(&self, client: Arc<HttpClient>) -> Result<Manifest, DocsError>;
    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError>;
}
```

- Uses `async-trait = "0.1"` (AFIT breaks dyn object safety)
- `HttpClient` passed as `Arc<HttpClient>` (reqwest::Client is internally Arc, cheap to clone)
- `DocsError` typed enum (thiserror) so partial failures can be pattern-matched in commands
- Sources registry in `sources/mod.rs`: `fn all_sources() -> Vec<Box<dyn Source>>`

### 4.2 Manifest format

```json
{
  "source_id": "te-docs",
  "synced_at": "2026-03-27T12:00:00Z",
  "entries": [
    {
      "title": "Creating Measures",
      "description": "How to create and manage measures in Tabular Editor",
      "url": "https://docs.tabulareditor.com/features/creating-measures",
      "fetch_url": "https://raw.githubusercontent.com/TabularEditor/TabularEditorDocs/main/content/features/creating-measures.md",
      "source_id": "te-docs",
      "section": "Features",
      "path": "features/creating-measures",
      "tags": [],
      "last_modified": "2024-01-15T00:00:00Z"
    }
  ]
}
```

Notes:
- `fetch_url` is the raw URL used for content retrieval (differs from `url` for te-docs GitHub source)
- `source_id` on each entry (not just envelope) for safe cross-source merging
- `last_modified` for incremental sync in local te-blog mode
- `path` required for te-docs bare-path routing in `fetch`

### 4.3 Search result format (JSON)

```json
{
  "results": [
    {
      "source": "te-docs",
      "source_name": "Tabular Editor Docs",
      "title": "Creating Measures",
      "url": "https://docs.tabulareditor.com/features/creating-measures",
      "section": "Features",
      "excerpt": "Measures are DAX expressions that...",
      "_score": 0.92
    }
  ],
  "warnings": ["sqlbi: manifest is 9 days old — run 'te-docs sync --source sqlbi'"]
}
```

- `_score` prefixed with `_` to mark it as advisory/unstable
- `warnings` array captures partial failures, staleness notices (visible to agents without stderr parsing)
- `truncated` field on fetch response

### 4.4 Scoring (scorer.rs)

1. Tokenise query: lowercase, strip punctuation, remove stop words (~50 common words)
2. For each manifest entry, compute weighted score with per-field BM25-style length normalisation:
   - Title exact phrase match: 4.0 × boost
   - Title word match: 2.0 per term
   - Description word match: 1.0 per term (normalised by description length)
   - Tag match: 1.5 per term
3. Normalise scores within each source (divide by max in that source's results) before cross-source merge
4. Return top N by normalised score
5. Stemming: apply Snowball stemmer (`rust-stemmers`) to description tokens only; NOT to title tokens (DAX function names must match exactly)

Excerpt fetch (only with `--excerpts`): concurrent fetch via `tokio::task::JoinSet` with 5s per-item timeout; on failure, fall back to manifest description. Never fail search because excerpt fetch failed.

---

## 5. Dependencies

```toml
[dependencies]
clap = { version = "4", features = ["derive"] }
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.12", features = ["json", "cookies", "rustls-tls"], default-features = false }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serde_yaml = "0.9"          # TabularEditorDocs toc.yml parsing
async-trait = "0.1"         # async Source trait with dyn dispatch
thiserror = "1"             # typed DocsError enum for partial failure handling
anyhow = "1"                # top-level error handling in main/commands
htmd = "0.1"                # HTML fragment → markdown (fed scraper output, not raw page)
scraper = "0.21"            # HTML content extraction (per-source CSS selectors)
dirs = "5"                  # platform config dir (~/Library/Application Support on macOS)
chrono = { version = "0.4", features = ["serde"] }
indicatif = "0.17"          # sync progress bars
termcolor = "1"             # coloured output (respects NO_COLOR)
rust-stemmers = "1"         # Snowball stemmer for description tokens

[dev-dependencies]
wiremock = "0.6"            # mock HTTP server for source tests
assert_cmd = "2"            # CLI integration tests
tempfile = "3"              # temp config dirs in tests
```

---

## 6. Config & Cache

- Config dir: `dirs::config_dir()` + `te-docs/` (platform-correct: `~/Library/Application Support/te-docs/` on macOS)
- Env override: `TE_DOCS_CONFIG_DIR` overrides the above (test isolation + power users)
- Manifests: `{config_dir}/manifests/<source-id>.json`
- Config file: `{config_dir}/config.json`

```json
{
  "github_token": "ghp_...",
  "te_blog_local_path": "/path/to/te-blog-content/articles",
  "http_timeout_secs": 10,
  "max_results": 10,
  "stale_after_days": 7,
  "source_stale_overrides": { "dax-guide": 30, "te-blog": 3 },
  "ms_learn_filter_paths": ["/power-bi/", "/fabric/", "/analysis-services/"],
  "default_sources": ["te-docs", "ms-learn", "dax-guide", "te-blog"]
}
```

Manifest writes: atomic (write to `.tmp` file, then `rename`). Corrupted manifest (parse failure) treated as missing — warn and continue.

---

## 7. Error handling

- HTTP timeouts: 10s default (connect: 5s, request: 10s) via `reqwest::ClientBuilder`
- Partial failure: collect `DocsError` per source, include in `warnings` array, continue with successful sources
- Exit codes: 0 = success (even if some sources warn), 1 = complete failure, 2 = usage error
- For `--json` mode: all errors serialised as JSON — no prose to stdout
- First-run (no manifests): auto-sync in non-JSON mode; structured error + exit 1 in JSON mode
- Manifest corruption: warn + treat as missing, do not error out

---

## 8. Output

**Human-readable:**
```
3 results for "calculated columns performance"

  te-docs      Creating Calculated Columns
               https://docs.tabulareditor.com/features/calc-columns
               Calculated columns are evaluated at refresh time...

  sqlbi        Calculated Columns vs Measures in DAX
               https://www.sqlbi.com/articles/calculated-columns-vs-measures/
               The main difference between a calculated column...

  ...

  [warn] te-blog: manifest is 9 days old — run 'te-docs sync --source te-blog'
```

- Score-ranked across sources (not grouped)
- Source ID column padded to fixed width (13 chars — length of `data-goblins`)
- Blank line between results
- Warnings at bottom

---

## 9. Implementation Plan

### Phase 1 — Skeleton & infrastructure

1. `cargo new te-docs-cli`, `Cargo.toml` with `[[bin]] name = "te-docs"`, all deps
2. `cli.rs` — all commands, flags, arg types via clap derive
3. `main.rs` — dispatch, exit code propagation (`process::exit`)
4. `client.rs` — `HttpClient` wrapper: timeout, cookies, user-agent, Arc-wrapped reqwest::Client
5. `cache.rs` — config dir resolution (TE_DOCS_CONFIG_DIR override), manifest read/write (atomic), corruption handling
6. `sources/mod.rs` — `Source` trait (async-trait), `DocsError` enum (thiserror), registry function
7. Dev-dep setup: wiremock, assert_cmd, tempfile; `TE_DOCS_CONFIG_DIR` wired for test isolation

### Phase 2 — Core utilities

8. `html.rs` — per-source content selector map, scraper extraction, htmd conversion
9. `markdown.rs` — section extraction by heading, Unicode-safe truncation, excerpt window (500 chars)
10. `scorer.rs` — tokeniser (stop words, lowercase), Snowball stemming (description only), BM25-style scoring, per-source normalisation

### Phase 3 — Sources (implement + test each before moving to next)

11. `ms_learn.rs` — MCP JSON-RPC POST, SSE response parsing, cookie session, post-filter to power-bi/fabric paths, retry query if < 3 results
12. `dax_guide.rs` — sitemap XML parse, per-function page enrichment at sync time, function page fetch
13. `te_docs.rs` — recursive toc.yml fetch (GitHub raw), frontmatter parse (serde_yaml), raw markdown fetch
14. `te_blog.rs` — local markdown frontmatter reader (primary), tabulareditor.com/sitemap.xml fallback
15. `sqlbi.rs` — sitemap index → article sitemap, title/description fetch per entry, article page fetch *(v1.1 candidate)*
16. `data_goblins.rs` — Squarespace JSON probe, paginated HTML fallback, post fetch *(v1.1 candidate)*

Each source: write wiremock-based tests with fixture HTML/JSON before moving to next.

### Phase 4 — Commands

17. `cmd/sources.rs` — list sources, sync status, entry count, stale flag
18. `cmd/sync.rs` — concurrent sync via JoinSet, indicatif progress, partial failure handling
19. `cmd/search.rs` — manifest load, scoring, optional excerpt fetch (JoinSet + timeout), output formatting
20. `cmd/fetch.rs` — URL pattern detection (including blob→raw normalisation), bare path routing, section/truncate
21. First-run auto-sync logic in search/sync entry points

### Phase 5 — Polish & distribution

22. `#[command(after_help = "...")]` usage examples on all commands
23. Staleness warnings (source-specific, with exact fix command)
24. README: install instructions, command examples, config reference
25. GitHub Actions CI: build + test on `x86_64-apple-darwin`, `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu`; binary release artifacts on tag push
26. `cargo publish` setup (crates.io)

---

## 10. Open questions (resolved)

| # | Question | Decision |
|---|----------|----------|
| 1 | SQLBI sitemap structure | Sitemap index with sub-sitemaps; implement in v1.1 after verifying |
| 2 | Data Goblins pagination | Probe Squarespace `?format=json` first; implement in v1.1 |
| 3 | te-blog path auto-detect | Walk CWD upward for `te-blog-content/`; fallback to config; fallback to remote sitemap |
| 4 | MS Learn post-filtering | Client-side filter to /power-bi/ /fabric/ /analysis-services/; retry with " power bi" if <3 results |
| 5 | MS Learn endpoint stability | Public, powers VS Code extension — stable enough; add to README as external dep |

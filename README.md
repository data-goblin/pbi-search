# te-docs-cli

A Rust CLI for searching and fetching Power BI / tabular modeling documentation across six sources. Designed for terminal use and agent integration.

## Installation

### Via cargo

```
cargo install te-docs-cli
```

### Prebuilt binaries

Prebuilt binaries for macOS (x86_64, aarch64), Linux (x86_64 GNU, x86_64 musl) are built on tagged releases — coming soon.

---

## Quick start

```bash
# Sync the local manifest cache (required before searching)
te-docs sync

# Search across all default sources
te-docs search "calculated columns"

# Restrict to specific sources
te-docs search "CALCULATE" --source dax-guide --source te-docs

# Fetch a document as markdown
te-docs fetch features/creating-measures
te-docs fetch https://dax.guide/calculate/

# List all sources and their sync status
te-docs sources
```

---

## Sources

| ID | Name | Content | Access |
|---|---|---|---|
| `te-docs` | Tabular Editor Docs | GitHub markdown (TabularEditorDocs repo) | Public, no auth |
| `ms-learn` | Microsoft Learn | Power BI, Fabric, Analysis Services sections | Live MCP, no auth |
| `dax-guide` | DAX.guide | ~1000 DAX function reference pages | Public sitemap |
| `te-blog` | Tabular Editor Blog | Blog posts | Local path or sitemap |
| `sqlbi` | SQLBI | ~50 articles | Public sitemap |
| `data-goblins` | Data Goblins | Power BI posts | Squarespace JSON/HTML |

`ms-learn` is remote-only — it is queried live on every search and cannot be synced.

---

## Commands

| Command | Description |
|---|---|
| `search <query>` | Search across all (or selected) sources |
| `fetch <url-or-path>` | Fetch a document as markdown |
| `sync` | Refresh the local manifest cache |
| `sources` | List sources with sync status and entry counts |

### search

```
te-docs search "row context" [--source <ID>]... [--limit N] [--excerpts] [--json] [--quiet]
```

| Flag | Default | Description |
|---|---|---|
| `--source` | all defaults | Restrict results; repeatable |
| `--limit` | 10 | Max results returned |
| `--excerpts` | off | Fetch a 500-char excerpt per result (adds latency) |
| `--json` | off | Output JSON envelope |
| `--quiet` | off | Suppress progress output |

### fetch

```
te-docs fetch <url-or-path> [--section <heading>] [--max-chars N] [--json]
```

Accepts a bare te-docs path (`features/creating-measures`), or any `https://` URL from a supported source.

### sync

```
te-docs sync [--source <ID>]...
```

Omit `--source` to sync all syncable sources. Idempotent — safe to re-run.

### sources

```
te-docs sources [--json]
```

---

## Configuration

Config file location: `~/.config/te-docs/config.json` (Linux/macOS) or the platform equivalent via the `dirs` crate. Override with `TE_DOCS_CONFIG_DIR`.

All fields are optional. Defaults shown below.

```json
{
  "github_token": null,
  "te_blog_local_path": null,
  "http_timeout_secs": 10,
  "stale_after_days": 7,
  "source_stale_overrides": {},
  "default_sources": ["te-docs", "ms-learn", "dax-guide", "te-blog"],
  "ms_learn_filter_paths": ["/power-bi/", "/fabric/", "/analysis-services/"]
}
```

| Field | Description |
|---|---|
| `github_token` | GitHub PAT for higher rate limits when syncing te-docs |
| `te_blog_local_path` | Absolute path to a local clone of the TE blog markdown files |
| `http_timeout_secs` | Per-request HTTP timeout |
| `stale_after_days` | Days before a manifest is considered stale and triggers a re-sync warning |
| `source_stale_overrides` | Per-source overrides, e.g. `{"dax-guide": 14}` |
| `default_sources` | Sources searched when no `--source` flag is given |
| `ms_learn_filter_paths` | URL path prefixes used to filter ms-learn results |

---

## Agent / pipeline use

All commands accept `--json`. The search response envelope:

```json
{
  "results": [
    {
      "title": "...",
      "url": "...",
      "source_id": "...",
      "score": 1.4,
      "excerpt": "..."
    }
  ],
  "warnings": []
}
```

Exit codes: `0` = success, `1` = error. Use `--quiet` to suppress progress spinners in pipelines.

```bash
te-docs search "DAX measures" --json | jq '.results[0].url'
```

---

## Live integration tests

Live tests hit real network endpoints and are excluded from CI by default:

```bash
cargo test --features live_tests --test live
```

In CI, live tests run only on `workflow_dispatch` or `schedule` triggers.

---

## External dependencies

- `ms-learn` uses `https://learn.microsoft.com/api/mcp` — the public Microsoft Learn MCP endpoint (the same one used by the VS Code Copilot extension). No authentication required.

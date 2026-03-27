## reviewer-rust-arch — Rust Architecture Review

**Agent:** reviewer-rust-arch | **Date:** 2026-03-27

---

### Summary verdict

No hard blockers that would prevent the project, but two genuine issues will cause real pain if not resolved before coding starts: the async/sync trait mismatch and a missing YAML dep. Everything else is quality or ordering concerns.

---

### 1. Single crate vs workspace (§4)

Fine as-is. Six source modules plus three cmd modules is well within manageable range. One implicit omission: `sources/mod.rs` will need a registry function returning `Vec<Box<dyn Source>>` — must exist for command dispatch but isn't stated.

---

### 2. Source trait — BLOCKER (§4.1)

```rust
fn sync(&self, client: &HttpClient) -> Result<Manifest>;
fn fetch(&self, url: &str, client: &HttpClient) -> Result<String>;
```

Synchronous signatures on a trait whose implementations all do network I/O via `reqwest` (async). Irreconcilable with the `tokio::join!` / `futures::join_all` concurrent fetching in §4.4.

Fix: add `async-trait = "0.1"` and annotate:

```rust
#[async_trait]
pub trait Source: Send + Sync {
    async fn sync(&self, client: &HttpClient) -> Result<Manifest>;
    async fn fetch(&self, url: &str, client: &HttpClient) -> Result<String>;
}
```

AFIT (Rust 1.75+ native async-in-traits) breaks `dyn Source` object safety without workarounds. `async-trait` is the pragmatic choice.

Second: `HttpClient` passed by `&` reference. `tokio::spawn` requires `'static` bounds — can't pass `&HttpClient`. Must be `Arc<HttpClient>` or `HttpClient: Clone`. `reqwest::Client` is already an `Arc` internally. Pass by value (clone at call site) or use `Arc<HttpClient>` throughout.

---

### 3. Dependencies (§5)

**`htmd = "0.1"` — should fix before phase 3.** Barely maintained, known issues with nested HTML. Already have `scraper = "0.21"`. Use scraper to select article body and write a minimal markdown serialiser (~150 lines). Removes `htmd` and gives control over output quality.

**Missing: YAML dep — genuine omission.** §3.2 says "Read `content/toc.yml`" but no YAML parser in §5. Add `serde_yaml = "0.9"` or `yaml-rust2`. Hard requirement for te_docs source.

**`futures = "0.3"` for `join_all`.** `tokio::task::JoinSet` (stable since tokio 1.21) is more idiomatic and gives better per-task error handling. Consider dropping `futures` dep.

**`colored` / `termcolor` listed in phase 5 but absent from §5.** Decide now.

---

### 4. Search scoring (§4.4)

**Score normalisation is absent.** Five description word matches (5 × 1.0 = 5.0) beats an exact title match (3.0). Either cap per-field contributions or normalise by document length.

**No stemming.** "calculating" won't match "calculated columns". Minimum viable: lowercase + strip common suffixes. ~20 lines, meaningfully improves recall.

---

### 5. Rust-specific pitfalls

- `is_remote_only()` boolean: code smell, will scatter `if` guards through sync command. Better as a source variant enum or separate trait.
- `dirs = "5"` API: use `dirs::config_dir()`, not outdated examples.

---

### 6. Phase ordering (§9)

Recommended source order (lowest to highest risk): `ms_learn` → `dax_guide` → `te_docs` → `te_blog` → `sqlbi` → `data_goblins`

- `ms_learn` is simplest (two HTTP POSTs, no manifest)
- `te_docs` has YAML complexity, should come after plumbing is proven
- `sqlbi` and `data_goblins` are scraping unknowns — do last

Implement search command alongside first source, not after all 6 sources exist.

Integration tests in phase 5 is too late — write alongside each source in phase 3.

---

### Issues by severity

```
BLOCKERS
  - Source trait: sync signatures in async codebase — add async-trait
  - Missing YAML dep for toc.yml

SHOULD FIX BEFORE CODING
  - HttpClient must be Arc<T> or Clone for tokio::spawn
  - Replace htmd with scraper-based extraction
  - Score normalisation

NICE TO HAVE
  - Reorder phase 3 by risk
  - Move per-source tests into phase 3
  - Basic stemming in search tokeniser
  - Use JoinSet instead of join_all
  - Close open questions Q1 and Q3 with concrete decisions
```

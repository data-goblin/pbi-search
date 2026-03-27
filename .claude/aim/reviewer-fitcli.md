## reviewer-fitcli — fit-cli Comparison & Rust Patterns Review

**Agent:** reviewer-fitcli | **Date:** 2026-03-27

### High priority

1. src/search.rs naming collision. Rust will be confused by src/search.rs (scorer) and src/cmd/search.rs (command). Rename to src/scorer.rs.

2. No typed error enum. The partial-failure promise ("if 2 of 6 sources fail, return the other 4") is architecturally impossible with anyhow-only errors. fit-cli pairs anyhow with thiserror for typed FitError. Need DocsError enum to pattern-match source failures. Add `thiserror = "1"` to deps.

3. --json bare array breaks agents on partial failure. fit-cli writes progress to stderr only. Plan should use { "results": [...], "errors": [...] } envelope.

4. Missing [[bin]] block in Cargo.toml. Without it, binary name inferred from package name = `te-docs-cli` not `te-docs`.

### Medium

- indicatif missing from deps — needed for sync progress display (fit-cli uses it).
- No TE_DOCS_CONFIG_DIR env override for test isolation (fit-cli uses FIT_DATA_DIR pattern).
- No dev-deps block: wiremock, assert_cmd, tempfile — all used by fit-cli for integration tests.

### Single-crate is correct
fit-cli's 11-crate workspace exists because providers are feature-flagged with independent auth flows. te-docs sources are uniform stateless HTTP fetchers sharing the same trait — no workspace overhead justified.

### What to adopt from fit-cli
- thiserror for typed errors alongside anyhow
- env var for config dir override (test isolation + power users)
- indicatif for progress
- assert_cmd + tempfile in dev-deps from the start

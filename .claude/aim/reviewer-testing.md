## reviewer-testing — Testing Strategy Review

**Agent:** reviewer-testing | **Date:** 2026-03-27

### CRITICAL — Fix before writing source code

1. HttpClient is a concrete type with no injection seam. Source trait takes &HttpClient — can't substitute mock without (a) HttpClient trait/generic or (b) localhost mock HTTP server. Neither mentioned in plan. Affects every source's sync() and fetch() tests.

2. cache.rs will read/write to platform config dir in tests — no mechanism to inject temp dir. Tests pollute real manifests, interfere in CI. Needs config_dir: &Path parameter + `tempfile` dev-dep.

3. ms_learn.rs has zero testable surface. Makes live HTTP calls with no local state, no fixture JSON, no pure-function decomposition of request/response. Functionally untestable without redesign.

### HIGH

Phase 5 is too late for test infrastructure. wiremock/httpmock + tests/fixtures/ should be set up in Phase 2 alongside HttpClient wrapper. First 4 phases otherwise produce untested code.

HTML conversion needs fixture-based tests per source. Real HTML from each site has nav bars, sidebars, code blocks. htmd will fail on some without scraper extraction first. tests/fixtures/ with one captured HTML sample per source should exist before any source is called complete.

### MEDIUM

- Scoring tests should assert ordering not float values. Magic weights (3.0, 2.0, 1.5, 1.0) will break tests on any tuning. Use named constants; test that title matches rank above description matches.
- cmd/*.rs is untestable as designed — writes directly to stdout, reads hardcoded config path. Need writer: &mut dyn Write injection.
- Partial-failure contract needs explicit test: mock returning 500 for 2 of 6 sources, assert remaining 4 results returned.

### E2E / live tests in CI
Do NOT run live source tests in CI. SQLBI and data-goblins HTML can change any time; a site outage fails CI on unrelated commits. Instead: manual `cargo test --features live_tests` suite, excluded from CI.

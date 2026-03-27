## reviewer-ux — CLI UX & Agent Usability Review

**Agent:** reviewer-ux | **Date:** 2026-03-27

### HIGH — Genuine gaps
1. Missing `te-docs sources` command. No introspection of available source IDs, sync status, entry counts. Agents constructing --source flags must hardcode IDs. Trivial to add.
2. No auto-sync on first run. All 6 sources missing = 6 prompts + no results. Auto-sync when zero manifests exist. For --json mode: structured error + non-zero exit instead of prompts.
3. `fetch` JSON missing `truncated: bool` field. Agent has no way to know --max-chars cut the content.
4. Warnings not in JSON envelope. Partial failures only on stderr, which agents don't capture. Add `"warnings": []` to JSON output.

### MEDIUM
5. Comma-sep --source is fragile for agents constructing arg lists. Use repeatable flags: --source te-docs --source sqlbi (ArgAction::Append in clap).
6. Search results missing `section` field in JSON. Agents need it to call `fetch --section` on a result.
7. Blob vs raw GitHub URL: users copy blob URLs from GitHub UI, they return HTML. Normalise github.com/.../blob/main/... to raw.githubusercontent.com/...
8. Bare path ambiguity: `te-docs fetch CALCULATE` — routes to te-docs (wrong) or dax-guide (correct)? Need defined resolution order.

### LOW
9. Use termcolor not colored — respects NO_COLOR env var (important for agent/CI use).
10. Add --quiet flag for agents that want only JSON without progress noise.
11. --max-chars: document whether chars = Unicode scalars or bytes. Truncating at byte boundaries panics in Rust.
12. Stale warning should be source-specific with exact fix command, not generic.
13. htmd crate unmaintained (last release 2021).

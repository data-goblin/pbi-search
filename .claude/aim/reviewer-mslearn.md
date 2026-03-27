## reviewer-mslearn — MS Learn MCP Integration Review

**Agent:** reviewer-mslearn | **Date:** 2026-03-27

### BLOCKER 1 — Wrong tool names
Plan references docsSearch, docsFetch, codeSearch. Actual live tool names:
- microsoft_docs_search
- microsoft_docs_fetch
- microsoft_code_sample_search
Calling docsSearch returns error -32602 "Unknown tool". Breaks on first run.

### BLOCKER 2 — SSE response framing, not plain JSON
Endpoint requires Accept: application/json, text/event-stream. Without it: 406 Not Acceptable.
Responses arrive as SSE:
  event: message
  data: {"result": {...}, "jsonrpc": "2.0", "id": 1}
Must strip "data:" prefix before deserializing. Plan treats this as plain JSON-RPC. It isn't.

### HIGH — Session/cookie state not addressed
Endpoint sets load-balancer stickiness cookies (ASLBSA, ASLBSACORS) on first response. Without carrying these, requests may land on different backends and fail inconsistently. Fix: use reqwest::Client with cookies feature, send initialize call first, carry cookies through session.

### MEDIUM — Post-filter too narrow
microsoft_docs_search has no filter parameter — schema is {query: string} only. Post-filtering is the only option. Filtering for /power-bi/ and /fabric/ only misses relevant /dax/, /analysis-services/, /training/ results. After filtering, "row level security" may go from 10 raw results to 4. Fallback: if <3 results pass path filter, re-query with "power bi" appended.

### LOW
- robots.txt: /api/mcp not disallowed. Public infrastructure. No ToS concern.
- code-search out of scope: microsoft_code_sample_search returns Azure/SDK code snippets, not DAX/M. Fine to omit v1.
- Degradation UX: when MS Learn unavailable, write [ms-learn: unavailable — reason] to stderr.

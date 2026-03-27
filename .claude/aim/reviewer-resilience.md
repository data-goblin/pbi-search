## reviewer-resilience — Error Handling & Resilience Review

**Agent:** reviewer-resilience | **Date:** 2026-03-27

### CRITICAL
1. HTTP timeouts entirely absent — reqwest has no default. Will hang indefinitely. Fix: ClientBuilder::timeout(10s) + connect_timeout.

### HIGH
2. Partial failure JSON: bare array, no failed_sources field. Agents can't detect skipped sources. Fix: { "results": [...], "failed_sources": [...] }
3. Manifest corruption: no atomic write (.tmp + rename), no recovery path for corrupt JSON from killed sync.
4. MS Learn session state vs stateless Source trait: reference CLI uses stateful sessions with reconnect on 401/404. Trait takes &HttpClient with no state — design conflict.

### MEDIUM
5. First-run: config dir not auto-created, behaviour before any sync is vague.
6. Concurrent excerpt degradation: join_all + ? aborts all if one fails. Define behaviour for partial excerpt fetch failure.
7. No retry logic — even one retry on 5xx would prevent spurious failures.
8. Exit codes undefined — binary exits 0 even on failure; agents can't detect failures.

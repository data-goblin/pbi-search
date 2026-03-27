## reviewer-scraping — Source Scraping Feasibility Review

**Agent:** reviewer-scraping | **Date:** 2026-03-27

### dax.guide — CHANGE NEEDED
Homepage has parseable A-Z function list, but better: https://dax.guide/wp-sitemap-posts-post-1.xml lists 1,053 function URLs cleanly. Use sitemap instead of homepage scrape.
Function pages are static HTML but have noise (cookie banners, GTM, reCAPTCHA iframes). htmd on raw page body = garbage. Must extract main content container first via scraper.

### sqlbi.com — VIABLE but needs sub-sitemap traversal
sqlbi.com/sitemap.xml exists but is a sitemap INDEX with 15 child sitemaps. Must parse index, then fetch wp-sitemap-posts-post-1.xml (477 articles at /articles/[slug]/). Blog sitemap has 1000+ personal posts from 2004 — out of scope.
Sitemaps only give URL + lastmod, NOT titles/descriptions. Getting metadata requires fetching each article's <title>/<meta description> during sync.

### data-goblins.com/power-bi/ — WORKABLE but pagination is a blocker
Squarespace-hosted, parseable article listings. BUT uses "Load More" pagination via ?offset=<unix_ms_timestamp> — single fetch gets ~20 articles. Plan makes no mention of this.
Alternative: Squarespace often exposes ?format=json on collection URLs. Probe this before building HTML pagination crawler.

### MS Learn MCP — GENUINE BLOCKER (corroborates reviewer-mslearn)
POST JSON-RPC endpoint. Must send proper MCP tools/call body. May return SSE streaming responses. Post-filtering to /power-bi/ or /fabric/ from 10-result window can yield 0 results. Prototype before wiring into source trait.

### TabularEditorDocs toc.yml — VIABLE but shallower than assumed
content/toc.yml is only 9 entries — top-level nav to directories. Each directory has its own toc.yml (DocFX convention). Full manifest requires recursive fetch of ~10-30 sub-directory toc.yml files from GitHub raw. Not a blocker, but plan implies single file.
Content files are already markdown — htmd NOT needed for te-docs fetch.

### te-blog — Works but redirect
blog.tabulareditor.com permanently redirects to tabulareditor.com. Sitemap at https://tabulareditor.com/sitemap.xml (~35 blog post URLs). HTTP client must follow redirects. HubSpot pages have heavy .hs- wrapper markup — scraper content extraction required before htmd.

### htmd fitness
htmd v0.1 has no selector support — converts whatever HTML is passed. For ALL web sources, pipeline must be: scraper extracts main content node → htmd converts fragment. Full-page body conversion will include nav, footers, ads. Plan lists both crates but doesn't specify this pipeline. This is a design gap.

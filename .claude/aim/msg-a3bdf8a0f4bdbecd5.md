TO: a3bdf8a0f4bdbecd5
FROM: orchestrator
DATE: 2026-03-27

IMPORTANT ADDITION before you commit: The te_blog source needs fixture-based HTML conversion tests. After implementing the sources, fetch a real blog post page from https://tabulareditor.com/blog/ or a known post URL, save the HTML as tests/fixtures/te_blog_post.html, and write a test that calls page_to_markdown(html, 'te-blog') on it — assert the result is non-empty, doesn't contain raw HTML tags like '<div', '<script', and contains some recognisable text content. This verifies the scraper selector and htmd pipeline work on real HubSpot HTML. The tests/fixtures/ directory should be created if it doesn't exist. Do this BEFORE committing.

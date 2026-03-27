// Live integration tests — hit real source URLs and verify content extraction.
//
// Run with: cargo test --features live_tests --test live
// NOT run in CI (feature-gated).
//
// Each test fetches a known-stable URL via the same pipeline as production,
// asserts the markdown output is clean (no raw HTML tags), and checks for
// key content words that should be present on the real page.
//
// If a test breaks because a page moved, update the URL — not the assertion logic.

#![cfg(feature = "live_tests")]

use std::sync::Arc;
use te_docs_cli::client::HttpClient;
use te_docs_cli::sources::ms_learn::MsLearnSource;
use te_docs_cli::sources::Source;

fn client() -> Arc<HttpClient> {
    Arc::new(HttpClient::new(15).expect("failed to build HttpClient"))
}

fn assert_clean(result: &str, label: &str) {
    assert!(!result.is_empty(), "{label}: output is empty");
    assert!(!result.contains("<div"), "{label}: contains <div tags");
    assert!(
        !result.contains("<script"),
        "{label}: contains <script tags"
    );
    assert!(!result.contains("<nav"), "{label}: contains <nav tags");
    assert!(
        !result.contains("<footer"),
        "{label}: contains <footer tags"
    );
}

// --- te-docs: raw GitHub markdown ---

#[tokio::test]
async fn live_te_docs_fetch_raw_markdown() {
    use te_docs_cli::sources::te_docs::TeDocsSource;
    let source = TeDocsSource::new();
    let url = "https://docs.tabulareditor.com/features/creating-measures";
    let result = source
        .fetch(url, client())
        .await
        .expect("te-docs fetch should succeed");
    assert_clean(&result, "te-docs");
    assert!(result.contains('#'), "te-docs: expected markdown headings");
}

// --- dax-guide: function reference page ---

#[tokio::test]
async fn live_dax_guide_fetch_calculate() {
    use te_docs_cli::sources::dax_guide::DaxGuideSource;
    let source = DaxGuideSource::new();
    let url = "https://dax.guide/calculate/";
    let result = source
        .fetch(url, client())
        .await
        .expect("dax-guide fetch should succeed");
    assert_clean(&result, "dax-guide");
    assert!(
        result.to_lowercase().contains("calculate"),
        "dax-guide: expected 'calculate' in content"
    );
}

// --- sqlbi: article page ---

#[tokio::test]
async fn live_sqlbi_fetch_article() {
    use te_docs_cli::sources::sqlbi::SqlbiSource;
    let source = SqlbiSource::new();
    let url = "https://www.sqlbi.com/articles/understanding-dax-query-plans/";
    let result = source
        .fetch(url, client())
        .await
        .expect("sqlbi fetch should succeed");
    assert_clean(&result, "sqlbi");
    let lower = result.to_lowercase();
    assert!(
        lower.contains("dax") || lower.contains("query"),
        "sqlbi: expected DAX/query content, first 300 chars: {}",
        &result[..result.len().min(300)]
    );
}

// --- data-goblins: power-bi index ---

#[tokio::test]
async fn live_data_goblins_fetch() {
    use te_docs_cli::sources::data_goblins::DataGoblinsSource;
    let source = DataGoblinsSource::new();
    let url = "https://data-goblins.com/power-bi/";
    let result = source
        .fetch(url, client())
        .await
        .expect("data-goblins fetch should succeed");
    assert_clean(&result, "data-goblins");
    assert!(
        result.len() > 50,
        "data-goblins: expected substantial content"
    );
}

// --- te-blog: blog index ---

#[tokio::test]
async fn live_te_blog_fetch() {
    use te_docs_cli::sources::te_blog::TeBlogSource;
    let source = TeBlogSource::new();
    let url = "https://tabulareditor.com/blog/";
    let result = source
        .fetch(url, client())
        .await
        .expect("te-blog fetch should succeed");
    assert_clean(&result, "te-blog");
    assert!(result.len() > 50, "te-blog: expected content");
}

// --- ms-learn: live search filtered to power-bi/fabric ---

#[tokio::test]
async fn live_ms_learn_search_power_bi() {
    let source = MsLearnSource::new();
    let results = source
        .search("calculated column vs measure", &client())
        .await
        .expect("ms-learn search should succeed");
    assert!(
        !results.is_empty(),
        "ms-learn: expected at least one result"
    );
    for r in &results {
        assert!(
            r.url.contains("/power-bi/")
                || r.url.contains("/fabric/")
                || r.url.contains("/analysis-services/"),
            "ms-learn: result URL not in target paths: {}",
            r.url
        );
    }
}

// --- ms-learn: fetch a specific page ---

#[tokio::test]
async fn live_ms_learn_fetch_page() {
    let source = MsLearnSource::new();
    let url =
        "https://learn.microsoft.com/en-us/power-bi/transform-model/desktop-calculated-columns";
    let result = source
        .fetch(url, client())
        .await
        .expect("ms-learn fetch should succeed");
    assert!(!result.is_empty(), "ms-learn: fetch returned empty content");
    let lower = result.to_lowercase();
    assert!(
        lower.contains("column") || lower.contains("power bi"),
        "ms-learn: expected Power BI content, first 300 chars: {}",
        &result[..result.len().min(300)]
    );
}

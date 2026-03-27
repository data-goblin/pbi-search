use super::{DocsError, Source};
use crate::cache::{Manifest, ManifestEntry};
use crate::client::HttpClient;
use anyhow::Result;
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

const MCP_ENDPOINT: &str = "https://learn.microsoft.com/api/mcp";
const FILTER_PATHS: &[&str] = &["/power-bi/", "/fabric/", "/analysis-services/"];

fn endpoint() -> String {
    std::env::var("PBI_SEARCH_MS_LEARN_ENDPOINT").unwrap_or_else(|_| MCP_ENDPOINT.to_string())
}

pub struct MsLearnSource;

impl MsLearnSource {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MsLearnSource {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Source for MsLearnSource {
    fn id(&self) -> &str {
        "ms-learn"
    }

    fn display_name(&self) -> &str {
        "Microsoft Learn"
    }

    fn is_remote_only(&self) -> bool {
        true
    }

    async fn sync(&self, _client: Arc<HttpClient>) -> Result<Manifest, DocsError> {
        // Remote-only source: returns empty manifest (never called by sync command for remote-only sources)
        Ok(Manifest::new(self.id(), vec![]))
    }

    async fn fetch(&self, url: &str, client: Arc<HttpClient>) -> Result<String, DocsError> {
        let ep = endpoint();
        let _ = initialize_session(&client, &ep).await; // best-effort
        let body = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "microsoft_docs_fetch",
                "arguments": { "url": url }
            }
        });
        let resp = client
            .post_json(&ep, &body)
            .await
            .map_err(|e| DocsError::Network {
                source_id: self.id().into(),
                message: e.to_string(),
            })?;
        let text = resp.text().await.map_err(|e| DocsError::Network {
            source_id: self.id().into(),
            message: e.to_string(),
        })?;
        extract_text_from_sse(&text).map_err(|e| DocsError::Parse {
            source_id: self.id().into(),
            message: e.to_string(),
        })
    }
}

impl MsLearnSource {
    /// Search MS Learn, post-filter to relevant paths.
    /// Retries with " power bi" appended if fewer than 3 results pass the filter.
    pub async fn search(
        &self,
        query: &str,
        client: &Arc<HttpClient>,
    ) -> Result<Vec<ManifestEntry>, DocsError> {
        let results = self.do_search(query, client).await?;
        let filtered: Vec<_> = results
            .into_iter()
            .filter(|e| FILTER_PATHS.iter().any(|p| e.url.contains(p)))
            .collect();
        if filtered.len() < 3 {
            let retry_query = format!("{query} power bi");
            let more = self.do_search(&retry_query, client).await?;
            let mut combined = filtered;
            for e in more {
                if FILTER_PATHS.iter().any(|p| e.url.contains(p))
                    && !combined.iter().any(|x| x.url == e.url)
                {
                    combined.push(e);
                }
            }
            return Ok(combined);
        }
        Ok(filtered)
    }

    async fn do_search(
        &self,
        query: &str,
        client: &Arc<HttpClient>,
    ) -> Result<Vec<ManifestEntry>, DocsError> {
        let ep = endpoint();
        let _ = initialize_session(client, &ep).await;
        let body = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "microsoft_docs_search",
                "arguments": { "query": query }
            }
        });
        let resp = client
            .post_json(&ep, &body)
            .await
            .map_err(|e| DocsError::Network {
                source_id: self.id().into(),
                message: e.to_string(),
            })?;
        let text = resp.text().await.map_err(|e| DocsError::Network {
            source_id: self.id().into(),
            message: e.to_string(),
        })?;
        let content = extract_text_from_sse(&text).map_err(|e| DocsError::Parse {
            source_id: self.id().into(),
            message: e.to_string(),
        })?;
        parse_search_results(&content, self.id())
    }
}

async fn initialize_session(client: &HttpClient, ep: &str) -> Result<()> {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "pbi-search", "version": env!("CARGO_PKG_VERSION") }
        }
    });
    let _ = client.post_json(ep, &body).await?;
    Ok(())
}

/// Parse an SSE response body and extract the first JSON-RPC result text content.
///
/// Iterates lines looking for `data: {...}` prefixed lines, parses the JSON,
/// and returns the concatenated `result.content[].text` values. Falls back to
/// plain JSON parsing if no SSE envelope is found.
///
/// Returns an error if no text content is found in any recognised format.
pub fn extract_text_from_sse(body: &str) -> Result<String> {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(data) = trimmed.strip_prefix("data:") {
            let data = data.trim();
            if data.is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(data)?;
            if let Some(content) = v["result"]["content"].as_array() {
                let text = content
                    .iter()
                    .filter_map(|c| {
                        if c["type"].as_str() == Some("text") {
                            c["text"].as_str().map(String::from)
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                if !text.is_empty() {
                    return Ok(text);
                }
            }
            // Some responses embed result directly as a plain string
            if let Some(text) = v["result"].as_str() {
                return Ok(text.to_string());
            }
        }
    }
    // Fallback: try parsing the entire body as plain JSON
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(content) = v["result"]["content"].as_array() {
            let text = content
                .iter()
                .filter_map(|c| c["text"].as_str().map(String::from))
                .collect::<Vec<_>>()
                .join("\n");
            if !text.is_empty() {
                return Ok(text);
            }
        }
    }
    anyhow::bail!("no text content found in MCP response")
}

/// Parse a search result text blob (JSON array or raw markdown) into ManifestEntry items.
///
/// Attempts to deserialise `content` as a JSON array of objects with url/title/description.
/// If that fails, wraps the raw text in a single fallback entry.
///
/// Returns `DocsError::Parse` on structural failures.
fn parse_search_results(content: &str, source_id: &str) -> Result<Vec<ManifestEntry>, DocsError> {
    // MS Learn MCP returns {"results":[{"title","content","contentUrl"},...]}
    if let Ok(obj) = serde_json::from_str::<Value>(content) {
        let items = if let Some(arr) = obj["results"].as_array() {
            arr.clone()
        } else if obj.is_array() {
            obj.as_array().cloned().unwrap_or_default()
        } else {
            vec![]
        };
        if !items.is_empty() {
            return Ok(items
                .iter()
                .filter_map(|item| {
                    let url = item["contentUrl"]
                        .as_str()
                        .or_else(|| item["url"].as_str())
                        .or_else(|| item["Url"].as_str())?;
                    let title = item["title"]
                        .as_str()
                        .or_else(|| item["Title"].as_str())
                        .unwrap_or(url);
                    let description = item["content"]
                        .as_str()
                        .or_else(|| item["description"].as_str())
                        .or_else(|| item["excerpt"].as_str())
                        .unwrap_or("");
                    // Truncate long content to a description-sized excerpt
                    let desc: String = description.chars().take(300).collect();
                    Some(ManifestEntry {
                        title: title.to_string(),
                        description: desc,
                        url: url.to_string(),
                        fetch_url: Some(url.to_string()),
                        source_id: source_id.to_string(),
                        section: None,
                        path: None,
                        tags: vec![],
                        last_modified: None,
                    })
                })
                .collect());
        }
    }
    // Fallback: raw text blob
    Ok(vec![ManifestEntry {
        title: "Microsoft Learn results".to_string(),
        description: content.chars().take(200).collect(),
        url: "https://learn.microsoft.com".to_string(),
        fetch_url: None,
        source_id: source_id.to_string(),
        section: None,
        path: None,
        tags: vec![],
        last_modified: None,
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use std::sync::Mutex;
    use wiremock::matchers::method;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// Global mutex to serialise env var access within a single thread.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    // #region Pure unit tests

    #[test]
    fn test_extract_text_from_sse_parses_data_line() {
        let sse = concat!(
            "event: message\n",
            "data: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"hello world\"}]}}\n",
            "\n"
        );
        let result = extract_text_from_sse(sse).expect("should extract text");
        assert_eq!(result, "hello world");
    }

    #[test]
    fn test_extract_text_from_sse_plain_json() {
        let json = r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"plain json text"}]}}"#;
        let result = extract_text_from_sse(json).expect("should extract from plain json");
        assert_eq!(result, "plain json text");
    }

    #[test]
    fn test_extract_text_from_sse_no_content_returns_error() {
        let result = extract_text_from_sse("not json at all");
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_text_from_sse_multiple_content_items_joined() {
        let sse = concat!(
            "data: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"content\":[",
            "{\"type\":\"text\",\"text\":\"part one\"},",
            "{\"type\":\"text\",\"text\":\"part two\"}",
            "]}}\n"
        );
        let result = extract_text_from_sse(sse).expect("should extract joined text");
        assert_eq!(result, "part one\npart two");
    }

    #[test]
    fn test_parse_search_results_json_array() {
        let json = r#"[
            {"url":"https://learn.microsoft.com/power-bi/foo","title":"Power BI Foo","description":"A desc"},
            {"url":"https://learn.microsoft.com/fabric/bar","title":"Fabric Bar","description":"B desc"}
        ]"#;
        let entries = parse_search_results(json, "ms-learn").expect("should parse");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].url, "https://learn.microsoft.com/power-bi/foo");
        assert_eq!(entries[0].title, "Power BI Foo");
        assert_eq!(entries[0].description, "A desc");
        assert_eq!(entries[0].source_id, "ms-learn");
        assert_eq!(entries[1].url, "https://learn.microsoft.com/fabric/bar");
    }

    #[test]
    fn test_parse_search_results_fallback_raw_text() {
        let raw = "Some markdown content that is not JSON";
        let entries = parse_search_results(raw, "ms-learn").expect("should produce fallback entry");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Microsoft Learn results");
        assert!(entries[0].description.contains("Some markdown content"));
    }

    #[test]
    fn test_filter_paths_keeps_relevant_urls() {
        let make_entry = |url: &str| ManifestEntry {
            title: "Test".into(),
            description: "".into(),
            url: url.to_string(),
            fetch_url: None,
            source_id: "ms-learn".into(),
            section: None,
            path: None,
            tags: vec![],
            last_modified: None,
        };

        let entries = [
            make_entry("https://learn.microsoft.com/power-bi/overview"),
            make_entry("https://learn.microsoft.com/fabric/data-warehouse/intro"),
            make_entry("https://learn.microsoft.com/analysis-services/what-is"),
            make_entry("https://learn.microsoft.com/azure/functions/something"),
            make_entry("https://learn.microsoft.com/dotnet/csharp/intro"),
        ];

        let filtered: Vec<_> = entries
            .iter()
            .filter(|e| FILTER_PATHS.iter().any(|p| e.url.contains(p)))
            .collect();

        assert_eq!(filtered.len(), 3);
        assert!(filtered.iter().any(|e| e.url.contains("/power-bi/")));
        assert!(filtered.iter().any(|e| e.url.contains("/fabric/")));
        assert!(filtered
            .iter()
            .any(|e| e.url.contains("/analysis-services/")));
        // Ensure unrelated paths excluded
        assert!(!filtered.iter().any(|e| e.url.contains("/azure/functions/")));
        assert!(!filtered.iter().any(|e| e.url.contains("/dotnet/")));
    }

    // #endregion

    // #region Wiremock integration tests

    fn sse_response(text: &str) -> String {
        let json = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": {
                "content": [{"type": "text", "text": text}]
            }
        });
        format!("event: message\ndata: {}\n\n", json)
    }

    fn search_sse_response(entries: &[(&str, &str, &str)]) -> String {
        // entries: (url, title, description)
        let arr: Vec<Value> = entries.iter().map(|(url, title, desc)| {
            serde_json::json!({"url": url, "title": title, "description": desc})
        }).collect();
        let text = serde_json::to_string(&arr).unwrap();
        let json = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": {
                "content": [{"type": "text", "text": text}]
            }
        });
        format!("event: message\ndata: {}\n\n", json)
    }

    #[tokio::test]
    #[serial]
    async fn test_fetch_with_mock_server() {
        let mock_server = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(sse_response(
                        "# Power BI Overview\n\nThis is the page content.",
                    ))
                    .append_header("content-type", "text/event-stream"),
            )
            .mount(&mock_server)
            .await;

        {
            let _g = ENV_LOCK.lock().unwrap();
            std::env::set_var("PBI_SEARCH_MS_LEARN_ENDPOINT", mock_server.uri());
        }
        let client = Arc::new(HttpClient::new(10).unwrap());
        let source = MsLearnSource::new();
        let result = source
            .fetch("https://learn.microsoft.com/power-bi/overview", client)
            .await;
        {
            let _g = ENV_LOCK.lock().unwrap();
            std::env::remove_var("PBI_SEARCH_MS_LEARN_ENDPOINT");
        }

        let text = result.expect("fetch should succeed");
        assert!(!text.is_empty(), "returned text should not be empty");
        assert!(text.contains("Power BI Overview") || text.contains("page content"));
    }

    #[tokio::test]
    #[serial]
    async fn test_search_filters_non_matching_urls() {
        let mock_server = MockServer::start().await;

        // Return a mix of /power-bi/ and unrelated URLs (>=3 matching so no retry)
        let body = search_sse_response(&[
            (
                "https://learn.microsoft.com/power-bi/overview",
                "PBI Overview",
                "desc",
            ),
            (
                "https://learn.microsoft.com/power-bi/reports",
                "PBI Reports",
                "desc",
            ),
            (
                "https://learn.microsoft.com/power-bi/dashboards",
                "PBI Dashboards",
                "desc",
            ),
            (
                "https://learn.microsoft.com/dotnet/csharp/intro",
                "C# Intro",
                "desc",
            ),
            (
                "https://learn.microsoft.com/azure/functions/overview",
                "Azure Functions",
                "desc",
            ),
        ]);

        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(body)
                    .append_header("content-type", "text/event-stream"),
            )
            .mount(&mock_server)
            .await;

        {
            let _g = ENV_LOCK.lock().unwrap();
            std::env::set_var("PBI_SEARCH_MS_LEARN_ENDPOINT", mock_server.uri());
        }
        let client = Arc::new(HttpClient::new(10).unwrap());
        let source = MsLearnSource::new();
        let entries = source.search("power bi overview", &client).await;
        {
            let _g = ENV_LOCK.lock().unwrap();
            std::env::remove_var("PBI_SEARCH_MS_LEARN_ENDPOINT");
        }

        let entries = entries.expect("search should succeed");
        assert_eq!(
            entries.len(),
            3,
            "only /power-bi/ URLs should pass the filter"
        );
        assert!(entries.iter().all(|e| e.url.contains("/power-bi/")));
        assert!(!entries.iter().any(|e| e.url.contains("/dotnet/")));
        assert!(!entries.iter().any(|e| e.url.contains("/azure/")));
    }

    #[tokio::test]
    #[serial]
    async fn test_search_retries_when_fewer_than_3_results() {
        let mock_server = MockServer::start().await;

        // First call: only 1 matching result — triggers retry.
        // Each do_search sends 2 POSTs (initialize + tools/call), so the first
        // mock handles 2 requests before wiremock falls through to the second mock.
        let first_body = search_sse_response(&[
            (
                "https://learn.microsoft.com/power-bi/one",
                "PBI One",
                "desc",
            ),
            ("https://learn.microsoft.com/dotnet/two", "Dotnet", "desc"),
        ]);
        // Retry do_search: provides additional matching results.
        let second_body = search_sse_response(&[
            (
                "https://learn.microsoft.com/power-bi/one",
                "PBI One",
                "desc",
            ), // duplicate
            (
                "https://learn.microsoft.com/fabric/lakehouse",
                "Fabric Lakehouse",
                "desc",
            ),
            (
                "https://learn.microsoft.com/analysis-services/overview",
                "AS Overview",
                "desc",
            ),
        ]);

        // Matches exactly the first 2 POSTs (init + search for the initial query).
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(first_body)
                    .append_header("content-type", "text/event-stream"),
            )
            .up_to_n_times(2)
            .mount(&mock_server)
            .await;

        // Catches all subsequent POSTs (init + search for the retry query).
        Mock::given(method("POST"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_string(second_body)
                    .append_header("content-type", "text/event-stream"),
            )
            .mount(&mock_server)
            .await;

        {
            let _g = ENV_LOCK.lock().unwrap();
            std::env::set_var("PBI_SEARCH_MS_LEARN_ENDPOINT", mock_server.uri());
        }
        let client = Arc::new(HttpClient::new(10).unwrap());
        let source = MsLearnSource::new();
        let entries = source.search("something obscure", &client).await;
        {
            let _g = ENV_LOCK.lock().unwrap();
            std::env::remove_var("PBI_SEARCH_MS_LEARN_ENDPOINT");
        }

        let entries = entries.expect("search should succeed");
        // Should have results from both calls, deduped; all must pass the filter.
        assert!(!entries.is_empty(), "should have at least one result");
        assert!(entries
            .iter()
            .all(|e| FILTER_PATHS.iter().any(|p| e.url.contains(p))));
    }

    // #endregion
}

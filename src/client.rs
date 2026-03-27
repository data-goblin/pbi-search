use anyhow::Result;
use reqwest::{Client, ClientBuilder, Response};
use std::time::Duration;

pub struct HttpClient {
    inner: Client,
}

impl HttpClient {
    pub fn new(timeout_secs: u64) -> Result<Self> {
        let inner = ClientBuilder::new()
            .timeout(Duration::from_secs(timeout_secs))
            .cookie_store(true)
            .user_agent(concat!("pbi-search/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { inner })
    }

    #[allow(dead_code)]
    pub async fn get(&self, url: &str) -> Result<Response> {
        Ok(self.inner.get(url).send().await?)
    }

    pub async fn get_text(&self, url: &str) -> Result<String> {
        Ok(self.inner.get(url).send().await?.text().await?)
    }

    /// Fetch only the first `max_bytes` of a response, stopping early at `</head>`.
    /// Used to extract `<meta name="description">` without downloading full pages.
    pub async fn get_head_text(&self, url: &str, max_bytes: usize) -> Result<String> {
        let mut response = self.inner.get(url).send().await?;
        let mut body: Vec<u8> = Vec::with_capacity(max_bytes.min(8192));
        while let Some(chunk) = response.chunk().await? {
            body.extend_from_slice(&chunk);
            if body.len() >= max_bytes {
                break;
            }
            // Stop as soon as we've passed </head> — meta tags won't appear after this
            if body.windows(7).any(|w| w == b"</head>") {
                break;
            }
        }
        Ok(String::from_utf8_lossy(&body).into_owned())
    }

    pub async fn get_text_with_token(&self, url: &str, token: Option<&str>) -> Result<String> {
        let mut req = self.inner.get(url);
        if let Some(t) = token {
            req = req.header("Authorization", format!("Bearer {t}"));
        }
        req = req
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        Ok(req.send().await?.text().await?)
    }

    pub async fn post_json(&self, url: &str, body: &serde_json::Value) -> Result<Response> {
        Ok(self
            .inner
            .post(url)
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .json(body)
            .send()
            .await?)
    }
}

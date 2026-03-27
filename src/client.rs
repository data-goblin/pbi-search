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
            .connect_timeout(Duration::from_secs(5))
            .cookie_store(true)
            .user_agent(concat!("te-docs-cli/", env!("CARGO_PKG_VERSION")))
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

    pub async fn post_json(&self, url: &str, body: &serde_json::Value) -> Result<Response> {
        Ok(self.inner
            .post(url)
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .json(body)
            .send()
            .await?)
    }
}

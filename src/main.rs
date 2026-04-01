mod cache;
mod cli;
mod client;
mod cmd;
mod html;
mod markdown;
mod scorer;
mod sources;
mod synonyms;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    let code = run().await.unwrap_or_else(|e| {
        eprintln!("Error: {e}");
        1
    });
    if code != 0 {
        std::process::exit(code);
    }
}

async fn run() -> Result<i32> {
    let config = cache::load_config();
    // Create the HTTP client once before dispatching to commands.
    // Note: load_config() must correctly populate http_timeout_secs (non-zero) or connections
    // will time out immediately. The fix is in load_config() using serde defaults via "{}".
    let client = Arc::new(client::HttpClient::new(config.http_timeout_secs)?);

    let cli = Cli::parse();
    match cli.command {
        Commands::Search(args) => cmd::search::run(args, client).await,
        Commands::Fetch(args) => cmd::fetch::run(args, client).await,
        Commands::Sync(args) => cmd::sync::run(args, client).await,
        Commands::Sources(args) => cmd::sources::run(args, client).await,
    }
}

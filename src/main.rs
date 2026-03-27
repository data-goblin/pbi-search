mod cli;
mod cmd;
mod client;
mod cache;
mod sources;
mod html;
mod markdown;
mod scorer;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};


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
    let cli = Cli::parse();
    match cli.command {
        Commands::Search(args) => cmd::search::run(args).await,
        Commands::Fetch(args) => cmd::fetch::run(args).await,
        Commands::Sync(args) => cmd::sync::run(args).await,
        Commands::Sources(args) => cmd::sources::run(args).await,
    }
}

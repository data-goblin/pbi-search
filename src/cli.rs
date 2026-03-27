use clap::{Parser, Subcommand, Args};


#[derive(Parser)]
#[command(name = "te-docs", about = "Search and fetch Power BI / tabular modeling documentation")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}


#[derive(Subcommand)]
pub enum Commands {
    Search(SearchArgs),
    Fetch(FetchArgs),
    Sync(SyncArgs),
    Sources(SourcesArgs),
}


#[derive(Args)]
pub struct SearchArgs {
    pub query: String,
    #[arg(long, action = clap::ArgAction::Append, value_name = "ID")]
    pub source: Vec<String>,
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub excerpts: bool,
    #[arg(long, default_value = "10")]
    pub limit: usize,
}


#[derive(Args)]
pub struct FetchArgs {
    pub url_or_path: String,
    #[arg(long, value_name = "HEADING")]
    pub section: Option<String>,
    #[arg(long, value_name = "N")]
    pub max_chars: Option<usize>,
    #[arg(long)]
    pub json: bool,
}


#[derive(Args)]
pub struct SyncArgs {
    #[arg(long, action = clap::ArgAction::Append, value_name = "ID")]
    pub source: Vec<String>,
}


#[derive(Args)]
pub struct SourcesArgs {
    #[arg(long)]
    pub json: bool,
}

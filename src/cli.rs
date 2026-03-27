use clap::{Args, Parser, Subcommand};

#[allow(dead_code)]
pub const SOURCE_IDS: &[&str] = &[
    "te-docs",
    "ms-learn",
    "dax-guide",
    "te-blog",
    "sqlbi",
    "data-goblins",
];

#[derive(Parser)]
#[command(
    name = "pbi-search",
    version,
    about = "Search and fetch Power BI / tabular modeling documentation",
    after_help = "\
SOURCES
  te-docs       Tabular Editor documentation (GitHub)
  ms-learn      Microsoft Learn — Power BI and Fabric sections (live)
  dax-guide     DAX.guide function reference
  te-blog       Tabular Editor blog
  sqlbi         SQLBI articles
  data-goblins  Data Goblins Power BI posts

EXAMPLES
  pbi-search search \"calculated columns\"
  pbi-search search \"row context\" --source te-docs --source dax-guide --json
  pbi-search fetch features/creating-measures
  pbi-search fetch https://dax.guide/calculate/
  pbi-search sync
  pbi-search sync --source te-docs --source dax-guide
  pbi-search sources --json"
)]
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
#[command(
    about = "Search across all sources (or a subset) and return ranked results",
    after_help = "\
EXAMPLES
  pbi-search search \"calculated columns\"
  pbi-search search \"CALCULATE filter context\" --source dax-guide
  pbi-search search \"row level security\" --source ms-learn --source te-docs --json
  pbi-search search \"measures\" --limit 5 --excerpts
  pbi-search search \"DAX\" --json | jq '.[\"results\"][0][\"url\"]'"
)]
pub struct SearchArgs {
    /// Search query
    pub query: String,

    /// Restrict to a specific source (repeatable: --source te-docs --source dax-guide).
    /// Valid IDs: te-docs, ms-learn, dax-guide, te-blog, sqlbi, data-goblins
    #[arg(long, action = clap::ArgAction::Append, value_name = "SOURCE_ID")]
    pub source: Vec<String>,

    /// Output JSON: { "results": [...], "warnings": [...] }
    #[arg(long)]
    pub json: bool,

    /// Fetch a 500-char content excerpt for each result (adds network latency)
    #[arg(long)]
    pub excerpts: bool,

    /// Maximum number of results to return
    #[arg(long, default_value = "10", value_name = "N")]
    pub limit: usize,

    /// Suppress progress output (useful in pipelines and agent contexts)
    #[arg(long)]
    pub quiet: bool,
}

#[derive(Args)]
#[command(
    about = "Fetch a document or blog post as markdown",
    after_help = "\
ARGUMENTS
  <URL-OR-PATH>
    - te-docs bare path:  features/creating-measures
    - Any https:// URL from a supported source

EXAMPLES
  pbi-search fetch features/creating-measures
  pbi-search fetch https://dax.guide/calculate/
  pbi-search fetch https://www.sqlbi.com/articles/understanding-dax-query-plans/
  pbi-search fetch https://learn.microsoft.com/en-us/power-bi/transform-model/desktop-calculated-columns
  pbi-search fetch features/creating-measures --section \"Creating a measure\"
  pbi-search fetch https://dax.guide/calculate/ --max-chars 2000 --json"
)]
pub struct FetchArgs {
    /// URL or te-docs bare path (e.g. features/creating-measures)
    pub url_or_path: String,

    /// Extract only the section matching this heading text
    #[arg(long, value_name = "HEADING")]
    pub section: Option<String>,

    /// Truncate output to N Unicode characters
    #[arg(long, value_name = "N")]
    pub max_chars: Option<usize>,

    /// Output JSON: { "url": "...", "source": "...", "content": "...", "truncated": bool }
    #[arg(long)]
    pub json: bool,
}

#[derive(Args)]
#[command(
    about = "Sync (refresh) the local manifest cache for one or more sources",
    after_help = "\
EXAMPLES
  pbi-search sync                                  # sync all sources
  pbi-search sync --source te-docs                 # sync only te-docs
  pbi-search sync --source te-docs --source dax-guide

NOTES
  ms-learn is remote-only and cannot be synced (it is queried live on each search).
  Syncing is idempotent — safe to run repeatedly.
  --descriptions fetches meta descriptions for dax-guide and sqlbi entries (slow: ~4min)."
)]
pub struct SyncArgs {
    /// Sync only this source (repeatable). Omit to sync all.
    /// Valid IDs: te-docs, dax-guide, te-blog, sqlbi, data-goblins
    #[arg(long, action = clap::ArgAction::Append, value_name = "SOURCE_ID")]
    pub source: Vec<String>,

    /// Also fetch meta descriptions for dax-guide and sqlbi (improves conceptual search quality).
    /// Slow: makes one HTTP request per entry (~850 requests total). Use once, then cached.
    #[arg(long)]
    pub descriptions: bool,
}

#[derive(Args)]
#[command(
    about = "List all available sources with sync status and entry counts",
    after_help = "\
EXAMPLES
  pbi-search sources
  pbi-search sources --json
  pbi-search sources --json | jq '.[] | select(.stale) | .id'"
)]
pub struct SourcesArgs {
    /// Output JSON array of source objects
    #[arg(long)]
    pub json: bool,
}

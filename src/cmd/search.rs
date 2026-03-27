use anyhow::Result;
use std::io::Write;
use std::sync::Arc;
use termcolor::{Color, ColorChoice, ColorSpec, StandardStream, WriteColor};

use crate::cache::{is_stale, load_config, manifest_exists, read_manifest, ManifestEntry};
use crate::cli::SearchArgs;
use crate::client::HttpClient;
use crate::markdown::excerpt_window;
use crate::scorer::{search, tokenise, ScoredEntry};
use crate::sources::ms_learn::MsLearnSource;
use crate::sources::{all_sources, DocsError};

pub async fn run(args: SearchArgs, client: Arc<HttpClient>) -> Result<i32> {
    let config = load_config();

    // Determine which sources to search
    let source_ids: Vec<String> = if args.source.is_empty() {
        config.default_sources.clone()
    } else {
        args.source.clone()
    };

    let all = all_sources();
    let mut all_entries: Vec<ManifestEntry> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let stale_days = config.stale_after_days;

    // Check if we need to auto-sync (no manifests at all, non-JSON mode)
    let non_remote_ids: Vec<String> = source_ids
        .iter()
        .filter(|id| {
            all.iter()
                .find(|s| s.id() == id.as_str())
                .map(|s| !s.is_remote_only())
                .unwrap_or(false)
        })
        .cloned()
        .collect();

    let has_any_manifest = non_remote_ids.iter().any(|id| manifest_exists(id));

    if !has_any_manifest && !non_remote_ids.is_empty() {
        if args.json {
            let err = serde_json::json!({
                "error": "No manifests found. Run 'pbi-search sync' first.",
                "results": [],
                "warnings": []
            });
            println!("{}", serde_json::to_string_pretty(&err)?);
            return Ok(1);
        }
        if !args.quiet {
            eprintln!("First run — syncing sources...");
        }
        crate::cmd::sync::run(
            crate::cli::SyncArgs {
                source: non_remote_ids.clone(),
                descriptions: false,
            },
            Arc::clone(&client),
        )
        .await?;
    }

    // Load manifests and collect entries
    for id in &source_ids {
        let source = match all.iter().find(|s| s.id() == id.as_str()) {
            Some(s) => s,
            None => {
                warnings.push(format!(
                    "{id}: unknown source ID. Valid IDs: te-docs, ms-learn, dax-guide, te-blog, sqlbi, data-goblins\n\
                     Example: pbi-search search \"measures\" --source te-docs"
                ));
                continue;
            }
        };

        if source.is_remote_only() {
            let ms = MsLearnSource::new();
            match ms.search(&args.query, &client).await {
                Ok(entries) => all_entries.extend(entries),
                Err(DocsError::Network { source_id, message }) => {
                    warnings.push(format!("{source_id}: network error -- {message}"));
                }
                Err(e) => warnings.push(format!("{id}: {e}")),
            }
            continue;
        }

        let manifest = match read_manifest(id) {
            Some(m) => m,
            None => {
                warnings.push(format!(
                    "{id}: manifest not found -- run 'pbi-search sync --source {id}'"
                ));
                continue;
            }
        };

        // Staleness warning
        let source_stale_days = config
            .source_stale_overrides
            .get(id)
            .copied()
            .unwrap_or(stale_days);
        if is_stale(&manifest, source_stale_days) {
            let age = chrono::Utc::now()
                .signed_duration_since(manifest.synced_at)
                .num_days();
            warnings.push(format!(
                "{id}: manifest is {age} days old -- run 'pbi-search sync --source {id}'"
            ));
        }

        all_entries.extend(manifest.entries);
    }

    // Score and rank
    let limit = args.limit;
    let scored = search(&all_entries, &args.query, limit);

    if scored.is_empty() && !args.json {
        eprintln!("No results for \"{}\"", args.query);
        return Ok(0);
    }

    // Optionally fetch excerpts
    let mut results_with_excerpts: Vec<(ScoredEntry, Option<String>)> =
        scored.into_iter().map(|s| (s, None)).collect();

    if args.excerpts {
        use tokio::task::JoinSet;
        let terms = tokenise(&args.query);
        let mut set: JoinSet<(usize, Option<String>)> = JoinSet::new();

        for (i, (entry, _)) in results_with_excerpts.iter().enumerate() {
            let fetch_url = entry
                .entry
                .fetch_url
                .clone()
                .unwrap_or_else(|| entry.entry.url.clone());
            let client = Arc::clone(&client);
            let terms = terms.clone();
            set.spawn(async move {
                let result = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    client.get_text(&fetch_url),
                )
                .await;
                let excerpt = match result {
                    Ok(Ok(text)) => Some(excerpt_window(&text, &terms, 500)),
                    _ => None,
                };
                (i, excerpt)
            });
        }

        while let Some(Ok((i, excerpt))) = set.join_next().await {
            if i < results_with_excerpts.len() {
                results_with_excerpts[i].1 = excerpt;
            }
        }
    }

    if args.json {
        let items: Vec<serde_json::Value> = results_with_excerpts
            .iter()
            .map(|(s, excerpt)| {
                let desc = excerpt
                    .as_deref()
                    .or(if s.entry.description.is_empty() {
                        None
                    } else {
                        Some(s.entry.description.as_str())
                    })
                    .unwrap_or("");
                let source_name = all_sources()
                    .iter()
                    .find(|src| src.id() == s.entry.source_id)
                    .map(|src| src.display_name().to_string())
                    .unwrap_or_else(|| s.entry.source_id.clone());
                serde_json::json!({
                    "source": s.entry.source_id,
                    "source_name": source_name,
                    "title": s.entry.title,
                    "url": s.entry.url,
                    "section": s.entry.section,
                    "excerpt": desc,
                    "_score": s.normalised_score,
                })
            })
            .collect();
        let output = serde_json::json!({ "results": items, "warnings": warnings });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        print_human_results(&results_with_excerpts, &args.query, &warnings)?;
    }

    Ok(0)
}

fn print_human_results(
    results: &[(ScoredEntry, Option<String>)],
    query: &str,
    warnings: &[String],
) -> Result<()> {
    let mut stdout = StandardStream::stdout(ColorChoice::Auto);
    writeln!(stdout, "\n{} results for \"{}\"\n", results.len(), query)?;

    for (scored, excerpt) in results {
        // Source label (padded to 14)
        stdout.set_color(ColorSpec::new().set_fg(Some(Color::Cyan)).set_bold(true))?;
        write!(stdout, "  {:14}", scored.entry.source_id)?;
        stdout.reset()?;

        // Title
        stdout.set_color(ColorSpec::new().set_bold(true))?;
        writeln!(stdout, "{}", scored.entry.title)?;
        stdout.reset()?;

        // URL (blue)
        stdout.set_color(ColorSpec::new().set_fg(Some(Color::Blue)))?;
        writeln!(stdout, "  {:14}{}", "", scored.entry.url)?;
        stdout.reset()?;

        // Excerpt or description
        let desc = excerpt
            .as_deref()
            .or(if scored.entry.description.is_empty() {
                None
            } else {
                Some(scored.entry.description.as_str())
            });
        if let Some(d) = desc {
            let short: String = d.chars().take(120).collect();
            writeln!(stdout, "  {:14}{}", "", short)?;
        }
        writeln!(stdout)?;
    }

    for warn in warnings {
        stdout.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)))?;
        writeln!(stdout, "  [warn] {warn}")?;
        stdout.reset()?;
    }

    Ok(())
}

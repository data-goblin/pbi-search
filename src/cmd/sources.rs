use anyhow::Result;
use std::io::Write;
use termcolor::{Color, ColorChoice, ColorSpec, StandardStream, WriteColor};

use crate::cache::{is_stale, load_config, read_manifest};
use crate::cli::SourcesArgs;
use crate::sources::all_sources;


pub async fn run(args: SourcesArgs, _client: std::sync::Arc<crate::client::HttpClient>) -> Result<i32> {
    let config = load_config();
    let sources = all_sources();

    if args.json {
        let items: Vec<serde_json::Value> = sources
            .iter()
            .map(|s| {
                let manifest = read_manifest(s.id());
                let synced_at = manifest.as_ref().map(|m| m.synced_at.to_rfc3339());
                let entry_count = manifest.as_ref().map(|m| m.entries.len()).unwrap_or(0);
                let stale = manifest
                    .as_ref()
                    .map(|m| {
                        let days = config
                            .source_stale_overrides
                            .get(s.id())
                            .copied()
                            .unwrap_or(config.stale_after_days);
                        is_stale(m, days)
                    })
                    .unwrap_or(false);
                serde_json::json!({
                    "id": s.id(),
                    "name": s.display_name(),
                    "synced_at": synced_at,
                    "entry_count": entry_count,
                    "stale": stale,
                    "remote_only": s.is_remote_only(),
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&items)?);
        return Ok(0);
    }

    // Human-readable table
    let mut stdout = StandardStream::stdout(ColorChoice::Auto);
    writeln!(stdout)?;

    for s in &sources {
        let manifest = read_manifest(s.id());
        let stale_days = config
            .source_stale_overrides
            .get(s.id())
            .copied()
            .unwrap_or(config.stale_after_days);

        // Source ID column (padded to 14 chars)
        stdout.set_color(ColorSpec::new().set_fg(Some(Color::Cyan)).set_bold(true))?;
        write!(stdout, "  {:14}", s.id())?;
        stdout.reset()?;

        write!(stdout, "{:22}", s.display_name())?;

        match &manifest {
            None if s.is_remote_only() => {
                stdout.set_color(ColorSpec::new().set_fg(Some(Color::Green)))?;
                write!(stdout, "live (no manifest)")?;
            }
            None => {
                stdout.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)))?;
                write!(stdout, "not synced")?;
            }
            Some(m) => {
                let stale = is_stale(m, stale_days);
                let age_days = chrono::Utc::now()
                    .signed_duration_since(m.synced_at)
                    .num_days();
                if stale {
                    stdout.set_color(
                        ColorSpec::new()
                            .set_fg(Some(Color::Yellow))
                            .set_bold(true),
                    )?;
                    write!(stdout, "synced {} days ago  [STALE]", age_days)?;
                } else {
                    stdout.set_color(ColorSpec::new().set_fg(Some(Color::Green)))?;
                    write!(
                        stdout,
                        "synced {} days ago  ({} entries)",
                        age_days,
                        m.entries.len()
                    )?;
                }
            }
        }
        stdout.reset()?;
        writeln!(stdout)?;
    }

    writeln!(stdout)?;
    Ok(0)
}

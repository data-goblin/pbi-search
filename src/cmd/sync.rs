use anyhow::Result;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::sync::Arc;

use crate::cache::{load_config, write_manifest};
use crate::cli::SyncArgs;
use crate::client::HttpClient;
use crate::sources::all_sources;


pub async fn run(args: SyncArgs) -> Result<i32> {
    let config = load_config();
    let all = all_sources();

    let sources: Vec<_> = if args.source.is_empty() {
        all.into_iter().filter(|s| !s.is_remote_only()).collect()
    } else {
        all.into_iter()
            .filter(|s| args.source.contains(&s.id().to_string()))
            .filter(|s| !s.is_remote_only())
            .collect()
    };

    if sources.is_empty() {
        eprintln!(
            "No syncable sources selected (remote-only sources like ms-learn have no manifest)."
        );
        return Ok(0);
    }

    let client = Arc::new(HttpClient::new(config.http_timeout_secs)?);
    let mp = MultiProgress::new();
    let mut handles = Vec::new();

    for source in sources {
        let pb = mp.add(ProgressBar::new_spinner());
        pb.set_style(
            ProgressStyle::default_spinner()
                .template("{spinner:.cyan} {msg}")
                .unwrap(),
        );
        pb.set_message(format!("Syncing {}...", source.display_name()));
        pb.enable_steady_tick(std::time::Duration::from_millis(100));

        let client = Arc::clone(&client);
        handles.push(tokio::spawn(async move {
            let id = source.id().to_string();
            let name = source.display_name().to_string();
            match source.sync(client).await {
                Ok(manifest) => {
                    let count = manifest.entries.len();
                    match write_manifest(&manifest) {
                        Ok(()) => {
                            pb.finish_with_message(format!("+ {} -- {} entries", name, count));
                            (id, Ok(count))
                        }
                        Err(e) => {
                            pb.finish_with_message(format!("x {} -- write failed: {e}", name));
                            (id, Err(e.to_string()))
                        }
                    }
                }
                Err(e) => {
                    pb.finish_with_message(format!("x {} -- {e}", name));
                    (id, Err(e.to_string()))
                }
            }
        }));
    }

    let mut any_failed = false;
    for handle in handles {
        let (id, result) = handle.await?;
        if let Err(e) = result {
            eprintln!("[warn] {id}: {e}");
            any_failed = true;
        }
    }

    Ok(if any_failed { 1 } else { 0 })
}

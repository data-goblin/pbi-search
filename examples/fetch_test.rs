use te_docs_cli::cache::{load_config, config_dir};

fn main() {
    let config = load_config();
    println!("config_dir: {:?}", config_dir());
    println!("http_timeout_secs: {}", config.http_timeout_secs);
    println!("max_results: {}", config.max_results);
    println!("stale_after_days: {}", config.stale_after_days);
}

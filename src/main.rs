mod bluesky;
mod client;
mod graph;
mod user_explorer;

use clap::Parser;
use client::RateLimitedClient;
use tracing_subscriber::EnvFilter;
use std::sync::Arc;

#[derive(Parser)]
struct Args {
    handle: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE)
        .init();

    let args = Args::parse();
    let client = Arc::new(RateLimitedClient::new());
    let explorer = user_explorer::UserExplorer::new(client);

    let dids = explorer.explore(&args.handle).await?;
    println!("found {} dids", dids.len());

    Ok(())
}

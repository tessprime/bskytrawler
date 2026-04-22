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
    #[arg(long, default_value = "state.json")]
    state: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_span_events(tracing_subscriber::fmt::format::FmtSpan::CLOSE)
        .init();

    let args = Args::parse();
    let client = Arc::new(RateLimitedClient::new());
    let explorer = user_explorer::UserExplorer::new(client);

    let nodes = explorer.explore(&args.handle, &args.state).await?;
    println!("found {} nodes", nodes.len());

    Ok(())
}

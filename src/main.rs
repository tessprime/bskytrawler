mod client;
mod graph;

use clap::Parser;
use client::RateLimitedClient;
use tracing_subscriber::EnvFilter;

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
    let client = RateLimitedClient::new();

    // Step 1: resolve handle -> DID
    println!("resolving handle {}...", args.handle);
    let did = client.get(format!(
        "https://bsky.social/xrpc/com.atproto.identity.resolveHandle?handle={}",
        args.handle
    ))
        .await?
        .error_for_status()?
        .json::<serde_json::Value>().await?["did"]
        .as_str()
        .ok_or("missing did in response")?
        .to_owned();

    println!("did: {did}");

    // Step 2: fetch DID document -> PDS endpoint
    println!("fetching DID document...");
    let did_doc = client.get(format!("https://plc.directory/{did}"))
        .await?
        .error_for_status()?
        .json::<serde_json::Value>().await?;

    let pds = did_doc["service"]
        .as_array()
        .ok_or("missing service array in DID document")?
        .iter()
        .find(|s| s["type"] == "AtprotoPersonalDataServer")
        .ok_or("no AtprotoPersonalDataServer in DID document")?["serviceEndpoint"]
        .as_str()
        .ok_or("missing serviceEndpoint")?
        .to_owned();

    println!("pds: {pds}");

    // Step 3: paginate through listRecords for follows
    println!("fetching follows...");
    let mut follows: Vec<String> = Vec::new();
    let mut cursor: Option<String> = None;

    loop {
        let mut url = format!(
            "{pds}/xrpc/com.atproto.repo.listRecords?repo={did}&collection=app.bsky.graph.follow&limit=100"
        );
        if let Some(c) = &cursor {
            url.push_str(&format!("&cursor={c}"));
        }

        let page = client.get(url)
            .await?
            .error_for_status()?
            .json::<serde_json::Value>().await?;

        if let Some(records) = page["records"].as_array() {
            for record in records {
                if let Some(did) = record["value"]["subject"].as_str() {
                    follows.push(did.to_owned());
                }
            }
        }

        cursor = page["cursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }

    println!("found {} follows", follows.len());

    Ok(())
}

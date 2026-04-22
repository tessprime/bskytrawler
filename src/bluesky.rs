use crate::client::RateLimitedClient;

pub async fn resolve_handle(client: &RateLimitedClient, handle: &str) -> Result<String, Box<dyn std::error::Error>> {
    let response = client.get(format!(
        "https://bsky.social/xrpc/com.atproto.identity.resolveHandle?handle={handle}"
    )).await?
        .error_for_status()?
        .json::<serde_json::Value>().await?;

    response["did"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "missing did in response".into())
}

pub async fn resolve_pds(client: &RateLimitedClient, did: &str) -> Result<String, Box<dyn std::error::Error>> {
    let did_doc = client.get(format!("https://plc.directory/{did}"))
        .await?
        .error_for_status()?
        .json::<serde_json::Value>().await?;

    did_doc["service"]
        .as_array()
        .ok_or("missing service array in DID document")?
        .iter()
        .find(|s| s["type"] == "AtprotoPersonalDataServer")
        .ok_or("no AtprotoPersonalDataServer in DID document")?["serviceEndpoint"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "missing serviceEndpoint".into())
}

pub async fn get_follows(client: &RateLimitedClient, did: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let pds = resolve_pds(client, did).await?;
    let mut follows = Vec::new();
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
                if let Some(subject) = record["value"]["subject"].as_str() {
                    follows.push(subject.to_owned());
                }
            }
        }

        cursor = page["cursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }

    Ok(follows)
}

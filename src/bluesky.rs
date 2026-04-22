use crate::client::RateLimitedClient;
use std::collections::HashSet;

type Error = Box<dyn std::error::Error + Send + Sync>;

pub async fn resolve_handle(client: &RateLimitedClient, handle: &str) -> Result<String, Error> {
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

pub async fn resolve_pds(client: &RateLimitedClient, did: &str) -> Result<String, Error> {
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

pub async fn get_follows(client: &RateLimitedClient, pds: &str, did: &str) -> Result<HashSet<String>, Error> {
    let mut follows = HashSet::new();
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
                    follows.insert(subject.to_owned());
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

pub async fn get_interactions(client: &RateLimitedClient, pds: &str, did: &str) -> Result<HashSet<String>, Error> {
    let url = format!(
        "{pds}/xrpc/com.atproto.repo.listRecords?repo={did}&collection=app.bsky.feed.post&limit=100"
    );

    let page = client.get(url)
        .await?
        .error_for_status()?
        .json::<serde_json::Value>().await?;

    let mut interactions = HashSet::new();

    if let Some(records) = page["records"].as_array() {
        for record in records {
            let value = &record["value"];

            // Replies
            if let Some(uri) = value["reply"]["parent"]["uri"].as_str() {
                if let Some(did) = did_from_at_uri(uri) {
                    interactions.insert(did.to_owned());
                }
            }

            // Mentions via facets
            if let Some(facets) = value["facets"].as_array() {
                for facet in facets {
                    if let Some(features) = facet["features"].as_array() {
                        for feature in features {
                            if feature["$type"] == "app.bsky.richtext.facet#mention" {
                                if let Some(did) = feature["did"].as_str() {
                                    interactions.insert(did.to_owned());
                                }
                            }
                        }
                    }
                }
            }

            // Quote posts
            if value["embed"]["$type"] == "app.bsky.embed.record" {
                if let Some(uri) = value["embed"]["record"]["uri"].as_str() {
                    if let Some(did) = did_from_at_uri(uri) {
                        interactions.insert(did.to_owned());
                    }
                }
            }
        }
    }

    Ok(interactions)
}

fn did_from_at_uri(uri: &str) -> Option<&str> {
    uri.split('/').nth(2)
}

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::watch;
use tracing::Instrument;

struct DomainState {
    last_fetched: Option<u64>,
    remaining: Option<u64>,
    exhausted_tx: watch::Sender<bool>,
}

pub struct RateLimitedClient {
    client: reqwest::Client,
    domains: Mutex<HashMap<String, DomainState>>,
}

impl RateLimitedClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            domains: Mutex::new(HashMap::new()),
        }
    }

    pub async fn get(&self, url: impl AsRef<str>) -> Result<reqwest::Response, reqwest::Error> {
        let url = url.as_ref();

        // Wait if this domain is currently exhausted
        let rx = self.receiver_for(url);
        if let Some(mut rx) = rx {
            rx.wait_for(|exhausted| !exhausted).await.ok();
        }

        let response = self.client.get(url)
            .send()
            .instrument(tracing::info_span!("http.get", url = %url, status = tracing::field::Empty))
            .await?;

        tracing::Span::current().record("status", response.status().as_u16());

        if let Some(secs) = self.update_state(url, &response) {
            let should_sleep = {
                let domains = self.domains.lock().unwrap();
                if let Some(state) = domains.get(&extract_host(url).unwrap_or_default()) {
                    state.exhausted_tx.send_if_modified(|v| {
                        if !*v { *v = true; true } else { false }
                    })
                } else {
                    false
                }
            };

            if should_sleep {
                println!("rate limit low, sleeping {secs}s...");
                tokio::time::sleep(Duration::from_secs(secs)).await;
                let domains = self.domains.lock().unwrap();
                if let Some(state) = domains.get(&extract_host(url).unwrap_or_default()) {
                    let _ = state.exhausted_tx.send(false);
                }
            }
        }

        Ok(response)
    }

    fn receiver_for(&self, url: &str) -> Option<watch::Receiver<bool>> {
        let host = extract_host(url)?;
        let domains = self.domains.lock().unwrap();
        domains.get(&host).map(|s| s.exhausted_tx.subscribe())
    }

    fn update_state(&self, url: &str, response: &reqwest::Response) -> Option<u64> {
        let host = extract_host(url)?;

        let last_fetched = response.headers().get("date")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| httpdate::parse_http_date(s).ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());

        let remaining = parse_header(response, "ratelimit-remaining");
        let reset = parse_header(response, "ratelimit-reset");

        let mut domains = self.domains.lock().unwrap();
        // Can't replace the DomainState wholesale without losing the exhausted_tx channel
        let state = domains.entry(host).or_insert_with(|| {
            let (exhausted_tx, _) = watch::channel(false);
            DomainState { last_fetched: None, remaining: None, exhausted_tx }
        });

        state.last_fetched = last_fetched;
        state.remaining = remaining;

        if state.remaining.map_or(false, |r| r < 100) {
            if let (Some(reset), Some(fetched)) = (reset, state.last_fetched) {
                if reset > fetched {
                    return Some(reset - fetched);
                }
            }
        }

        None
    }
}

fn extract_host(url: &str) -> Option<String> {
    url::Url::parse(url).ok()?.host_str().map(str::to_owned)
}

fn parse_header(response: &reqwest::Response, name: &str) -> Option<u64> {
    response.headers()
        .get(name)?
        .to_str().ok()?
        .parse().ok()
}

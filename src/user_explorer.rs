use crate::bluesky;
use crate::client::RateLimitedClient;
use crate::graph::{Explorer, dfs};
use std::sync::Arc;

pub struct UserExplorer {
    client: Arc<RateLimitedClient>,
}

impl UserExplorer {
    pub fn new(client: Arc<RateLimitedClient>) -> Self {
        Self { client }
    }

    pub async fn explore(&self, handle: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let did = bluesky::resolve_handle(&self.client, handle).await?;

        let client = self.client.clone();
        let mut explorer = Explorer::new(dfs);
        explorer.explore(did, move |did| {
            let client = client.clone();
            async move { bluesky::get_follows(&client, &did).await }
        }).await?;

        Ok(explorer.known_nodes().iter().cloned().collect())
    }
}

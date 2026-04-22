use crate::bluesky;
use crate::client::RateLimitedClient;
use crate::graph::{Explorer, ExplorerState, dfs};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

type Error = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserNode {
    pub did: String,
    pub interaction_follows: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub struct ExplorationState {
    pub explorer: ExplorerState<String>,
    pub nodes: HashMap<String, UserNode>,
}

pub struct UserExplorer {
    client: Arc<RateLimitedClient>,
}

impl UserExplorer {
    pub fn new(client: Arc<RateLimitedClient>) -> Self {
        Self { client }
    }

    pub async fn explore(&self, handle: &str, state_path: &str) -> Result<HashMap<String, UserNode>, Error> {
        let (mut explorer, nodes) = if Path::new(state_path).exists() {
            println!("resuming from {state_path}...");
            let json = tokio::fs::read_to_string(state_path).await?;
            let state: ExplorationState = serde_json::from_str(&json)?;
            let explorer = Explorer::from_state(state.explorer, dfs);
            (explorer, Arc::new(Mutex::new(state.nodes)))
        } else {
            let did = bluesky::resolve_handle(&self.client, handle).await?;
            let mut explorer = Explorer::new(dfs);
            explorer.init(did);
            (explorer, Arc::new(Mutex::new(HashMap::new())))
        };

        let client = self.client.clone();
        let nodes_ref = nodes.clone();

        let expand = move |did: String| {
            let client = client.clone();
            let nodes_ref = nodes_ref.clone();
            async move {
                let pds = bluesky::resolve_pds(&client, &did).await?;
                let follows = bluesky::get_follows(&client, &pds, &did).await?;
                let interactions = bluesky::get_interactions(&client, &pds, &did).await?;

                let interaction_follows: Vec<String> = follows.intersection(&interactions)
                    .cloned()
                    .collect();

                nodes_ref.lock().unwrap().insert(did.clone(), UserNode {
                    did: did.clone(),
                    interaction_follows: interaction_follows.clone(),
                });

                Ok::<Vec<String>, Error>(interaction_follows)
            }
        };

        tokio::select! {
            result = explorer.resume(expand) => result?,
            _ = tokio::signal::ctrl_c() => {
                println!("\ninterrupted, saving state...");
            }
        }

        let nodes_data = match Arc::try_unwrap(nodes) {
            Ok(mutex) => mutex.into_inner().unwrap(),
            Err(arc) => arc.lock().unwrap().clone(),
        };

        let state = ExplorationState {
            explorer: explorer.state(),
            nodes: nodes_data.clone(),
        };
        tokio::fs::write(state_path, serde_json::to_string_pretty(&state)?).await?;
        println!("state saved to {state_path}");

        Ok(nodes_data)
    }
}

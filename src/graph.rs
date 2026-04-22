use std::collections::{HashSet, VecDeque};
use std::future::Future;

pub type Frontier = VecDeque<String>;

pub fn bfs(frontier: &mut Frontier, neighbors: Vec<String>) {
    frontier.extend(neighbors);
}

pub fn dfs(frontier: &mut Frontier, neighbors: Vec<String>) {
    for neighbor in neighbors.into_iter().rev() {
        frontier.push_front(neighbor);
    }
}

pub struct Explorer {
    visited: HashSet<String>,
    frontier: Frontier,
    strategy: fn(&mut Frontier, Vec<String>),
}

impl Explorer {
    pub fn new(strategy: fn(&mut Frontier, Vec<String>)) -> Self {
        Self {
            visited: HashSet::new(),
            frontier: VecDeque::new(),
            strategy,
        }
    }

    pub async fn explore<E, Fut, Err>(
        &mut self,
        start: String,
        mut expand: E,
    ) -> Result<(), Err>
    where
        E: FnMut(String) -> Fut,
        Fut: Future<Output = Result<Vec<String>, Err>>,
    {
        self.frontier.push_back(start);

        while let Some(node) = self.frontier.pop_front() {
            if !self.visited.insert(node.clone()) {
                continue;
            }

            let neighbors = expand(node).await?;
            let unvisited = neighbors.into_iter()
                .filter(|n| !self.visited.contains(n))
                .collect();
            (self.strategy)(&mut self.frontier, unvisited);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    // Test graph: A -> [B, C], B -> [D, E], C -> [F]
    fn make_graph() -> HashMap<&'static str, Vec<&'static str>> {
        HashMap::from([
            ("A", vec!["B", "C"]),
            ("B", vec!["D", "E"]),
            ("C", vec!["F"]),
            ("D", vec![]),
            ("E", vec![]),
            ("F", vec![]),
        ])
    }

    async fn expand(graph: &HashMap<&'static str, Vec<&'static str>>, node: String) -> Result<Vec<String>, ()> {
        let neighbors = graph.get(node.as_str())
            .map(|ns| ns.iter().map(|s| s.to_string()).collect())
            .unwrap_or_default();
        Ok(neighbors)
    }

    #[tokio::test]
    async fn test_bfs_order() {
        let graph = make_graph();
        let mut visited = Vec::new();
        let mut explorer = Explorer::new(bfs);
        explorer.explore("A".to_string(), |node| {
            visited.push(node.clone());
            expand(&graph, node)
        }).await.unwrap();

        assert_eq!(visited, vec!["A", "B", "C", "D", "E", "F"]);
    }

    #[tokio::test]
    async fn test_dfs_order() {
        let graph = make_graph();
        let mut visited = Vec::new();
        let mut explorer = Explorer::new(dfs);
        explorer.explore("A".to_string(), |node| {
            visited.push(node.clone());
            expand(&graph, node)
        }).await.unwrap();

        assert_eq!(visited, vec!["A", "B", "D", "E", "C", "F"]);
    }

    #[tokio::test]
    async fn test_no_duplicate_visits() {
        // Graph with a cycle: A -> [B, C], B -> [A]
        let graph = HashMap::from([
            ("A", vec!["B", "C"]),
            ("B", vec!["A"]),
            ("C", vec![]),
        ]);
        let mut visit_count = HashMap::new();
        let mut explorer = Explorer::new(bfs);
        explorer.explore("A".to_string(), |node| {
            *visit_count.entry(node.clone()).or_insert(0) += 1;
            expand(&graph, node)
        }).await.unwrap();

        assert!(visit_count.values().all(|&c| c == 1));
    }
}

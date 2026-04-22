use std::collections::{HashSet, VecDeque};
use std::future::Future;
use std::hash::Hash;

pub type Frontier<T> = VecDeque<T>;

pub fn bfs<T>(frontier: &mut Frontier<T>, neighbors: Vec<T>) {
    frontier.extend(neighbors);
}

pub fn dfs<T>(frontier: &mut Frontier<T>, neighbors: Vec<T>) {
    for neighbor in neighbors.into_iter().rev() {
        frontier.push_front(neighbor);
    }
}

pub struct Explorer<T> {
    known_nodes: HashSet<T>,
    explored: HashSet<T>,
    frontier: Frontier<T>,
    strategy: fn(&mut Frontier<T>, Vec<T>),
}

impl<T: Eq + Hash + Clone> Explorer<T> {
    pub fn new(strategy: fn(&mut Frontier<T>, Vec<T>)) -> Self {
        Self {
            known_nodes: HashSet::new(),
            explored: HashSet::new(),
            frontier: VecDeque::new(),
            strategy,
        }
    }

    pub fn known_nodes(&self) -> &HashSet<T> {
        &self.known_nodes
    }

    pub fn explored(&self) -> &HashSet<T> {
        &self.explored
    }

    pub fn frontier_len(&self) -> usize {
        self.frontier.len()
    }

    pub async fn explore<E, Fut, Err>(
        &mut self,
        start: T,
        mut expand: E,
    ) -> Result<(), Err>
    where
        E: FnMut(T) -> Fut,
        Fut: Future<Output = Result<Vec<T>, Err>>,
    {
        self.known_nodes.insert(start.clone());
        self.frontier.push_back(start);

        while let Some(node) = self.frontier.pop_front() {
            let neighbors = expand(node.clone()).await?;
            self.explored.insert(node);
            let unknown_nodes: Vec<T> = neighbors.into_iter()
                .filter(|n| self.known_nodes.insert(n.clone()))
                .collect();
            (self.strategy)(&mut self.frontier, unknown_nodes);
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
        let mut order = Vec::new();
        let mut explorer = Explorer::new(bfs);
        explorer.explore("A".to_string(), |node| {
            order.push(node.clone());
            expand(&graph, node)
        }).await.unwrap();

        assert_eq!(order, vec!["A", "B", "C", "D", "E", "F"]);
    }

    #[tokio::test]
    async fn test_dfs_order() {
        let graph = make_graph();
        let mut order = Vec::new();
        let mut explorer = Explorer::new(dfs);
        explorer.explore("A".to_string(), |node| {
            order.push(node.clone());
            expand(&graph, node)
        }).await.unwrap();

        assert_eq!(order, vec!["A", "B", "D", "E", "C", "F"]);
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

    #[tokio::test]
    async fn test_explored_vs_known() {
        let graph = make_graph();
        let mut explorer = Explorer::new(bfs);
        explorer.explore("A".to_string(), |node| expand(&graph, node)).await.unwrap();

        // All nodes should be known and explored
        assert_eq!(explorer.known_nodes().len(), 6);
        assert_eq!(explorer.explored().len(), 6);
    }
}

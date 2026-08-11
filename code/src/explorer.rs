


use std::collections::{HashMap, HashSet, VecDeque};

fn bfs(g: &Graph, start: u32) {
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([start]);
    seen.insert(start);
    while let Some(n) = queue.pop_front() {
        for &neighbor in g.neighbors(n) {
            if seen.insert(neighbor) {        // insert returns false if already seen
                queue.push_back(neighbor);
            }
        }
    }
}


fn diffuse(g: &Graph, start: &[u32], rounds: usize, decay: f32) -> HashMap<u32, f32> {
    let mut active: HashMap<u32, f32> = start.iter().map(|&n| (n, 1.0)).collect();
    for _ in 0..rounds {
        let mut inflow: HashMap<u32, f32> = HashMap::new();
        for (&n, &charge) in &active {
            let (neighbors, weights) = g.links(n);
            let total: f32 = weights.iter().sum::<f32>().max(1.0);
            for (&v, &w) in neighbors.iter().zip(weights) {
                *inflow.entry(v).or_default() += charge * (w / total) * decay;
            }
        }
        for (v, gained) in inflow {
            *active.entry(v).or_default() += gained;
        }
    }
    active
}

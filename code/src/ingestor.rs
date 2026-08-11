pub struct Ingestor {
    pub edges: Vec<Vec<(u32, u32, f32)>>,
}

impl Ingestor {
    pub fn new() -> Self {
        Ingestor {
            edges: Vec::new(),
        }
    }

    pub fn ingest(&mut self, source: u32, target: u32, role: u32, weight: f32) {
        if self.edges.len() <= source as usize {
            self.edges.resize(source as usize + 1, Vec::new());
        }
        self.edges[source as usize].push((target, role, weight));
    }

    pub fn read_one(&self, symbol_id: usize) -> Option<&Vec<(u32, u32, f32)>> {
        self.edges.get(symbol_id)
    }

}
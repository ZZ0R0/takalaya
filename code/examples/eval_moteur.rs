//! A7 — l'évaluation du moteur, mesurable et reproductible : `cargo run --release --example eval_moteur`.
//! Le même générateur synthétique (PRNG déterministe, paramètres fixés ici) à trois tailles :
//! coût de construction, latence de lecture (à froid puis à chaud), arêtes réellement examinées sous budget,
//! taille de sortie. Les mesures sont imprimées ; c'est elles qu'on note dans ROADMAP/SUIVI.md, avec le SHA.
use std::time::Instant;
use takalaya::walk::{step_budgeted, Budget, Cursors, Frontier, Operation};
use takalaya::{Families, Takalaya};

const FAMILIES: Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };
const SIZES: [(usize, usize); 3] = [(500, 5_000), (5_000, 50_000), (20_000, 200_000)];

struct Deterministic(u64);
impl Deterministic {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn corpus(seed: u64, node_count: usize, edge_count: usize) -> Takalaya {
    let mut takalaya = Takalaya::new("fr", FAMILIES);
    let mut generator = Deterministic(seed);
    for index in 0..node_count {
        takalaya.intern(&format!("notion_{index}")).unwrap();
    }
    let assoc = takalaya.vocabulary_id("assoc").unwrap();
    for _ in 0..edge_count {
        let (left, right) = (1 + (generator.next() as usize % node_count), 1 + (generator.next() as usize % node_count));
        if left != right {
            takalaya.accumulate(left as u32, assoc, right as u32, 1).unwrap();
        }
    }
    takalaya
}

fn main() {
    let cursors = Cursors { width: 10, max_depth: 2, threshold: 0.0 };
    for &(node_count, edge_count) in &SIZES {
        // construction
        let started = Instant::now();
        let takalaya = corpus(0x5EED, node_count, edge_count);
        let construction = started.elapsed();
        // lecture à froid (première passe) puis à chaud (seconde passe, caches pleins)
        let probe: Vec<u32> = (1..=(node_count.min(1_000) as u32)).collect();
        let started = Instant::now();
        let mut sink = 0.0f32;
        for &node_id in &probe {
            sink += takalaya.closests(node_id).first().map(|(_, score)| *score).unwrap_or(0.0);
        }
        let cold = started.elapsed();
        let started = Instant::now();
        for &node_id in &probe {
            sink += takalaya.closests(node_id).first().map(|(_, score)| *score).unwrap_or(0.0);
        }
        let hot = started.elapsed();
        // arêtes réellement examinées sur un parcours borné (budget visible)
        let report = step_budgeted(takalaya.memory(), &Frontier::start(1), &Operation::Closest(10), &cursors, Budget { max_edges: 100 });
        // taille de sortie
        let sortie = takalaya.to_text().len();
        std::hint::black_box(sink);
        println!(
            "notions {node_count:>6} · arêtes {edge_count:>7} — construction {construction:?} · closests à froid {cold:?} · à chaud {hot:?} · arêtes examinées (budget 100) {} · to_text {sortie} octets",
            report.edges_examined
        );
    }
}
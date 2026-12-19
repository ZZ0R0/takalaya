//! A7 — l'évaluation du moteur : fixture `consommateur_rust_sur_corpus_fixe` (cas témoin du lot).
//! Un consommateur externe, sur un corpus artificiel FIXE (PRNG déterministe, mêmes paramètres à chaque run) :
//! il mesure la construction, la latence de lecture, les arêtes réellement examinées et la taille de sortie —
//! et vérifie qu'une lecture ne change ni les comptes ni les ids (atelier A7, pas 1).
use takalaya::walk::{step, step_budgeted, Budget, Cursors, Frontier, Operation};
use takalaya::{Families, Takalaya};

const FAMILIES: Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };

/// Le PRNG du corpus : xorshift64, amorcé à une constante — le corpus est le MÊME à chaque processus.
struct Corpus(u64);
impl Corpus {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }
}

/// Le corpus artificiel : `node_count` notions reliées par `edge_count` co-occurrences, ensemencé à `seed`.
fn build_corpus(seed: u64, node_count: usize, edge_count: usize) -> Takalaya {
    let mut takalaya = Takalaya::new("fr", FAMILIES);
    let mut random = Corpus(seed);
    for index in 0..node_count {
        takalaya.intern(&format!("mot_{index}")).unwrap();
    }
    let assoc = takalaya.vocabulary_id("assoc").unwrap();
    for _ in 0..edge_count {
        // les ids des notions vont de 1 à node_count (l'id 0 n'existe pas, D52.1)
        let (left, right) = (1 + random.below(node_count), 1 + random.below(node_count));
        if left != right {
            takalaya.accumulate(left as u32, assoc, right as u32, 1).unwrap();
        }
    }
    takalaya
}

/// Le fixture du lot : même corpus, deux constructions → mêmes lectures ; lectures sans effet ; mesures reproductibles.
#[test]
fn consommateur_rust_sur_corpus_fixe() {
    // 1. le corpus fixe, construit deux fois : les lectures concordent (déterminisme du moteur)
    let (first, second) = (build_corpus(0x5EED, 500, 5_000), build_corpus(0x5EED, 500, 5_000));
    assert_eq!(first.notion_count(), second.notion_count());
    for node_id in 1..=500u32 {
        assert_eq!(first.weight_all(node_id, node_id.wrapping_add(1)), second.weight_all(node_id, node_id.wrapping_add(1)));
    }

    // 2. atelier A7 pas 1 : une requête de lecture laisse les comptes et les ids INCHANGÉS
    let takalaya = build_corpus(0x5EED, 500, 5_000);
    let ids_before = takalaya.ids_clone().allocated();
    let weight_before = takalaya.weight_all(1, 2);
    let closests_before = takalaya.closests(1);
    let cursors = Cursors { width: 5, max_depth: 2, threshold: 0.0 };
    let frontier = step(takalaya.memory(), &Frontier::start(1), &Operation::Closest(3), &cursors);
    let budget = step_budgeted(takalaya.memory(), &Frontier::start(1), &Operation::Closest(3), &cursors, Budget { max_edges: 10_000 });
    assert_eq!(takalaya.ids_clone().allocated(), ids_before, "lire ne consomme pas d'id");
    assert_eq!(takalaya.weight_all(1, 2), weight_before, "lire ne change pas les comptes");
    assert_eq!(takalaya.closests(1), closests_before);
    assert!(!frontier.partials.is_empty());
    assert!(budget.edges_examined > 0, "le budget compte les arêtes réellement examinées");

    // 3. les mesures du consommateur, sur le corpus fixe : construction, latence de lecture, taille de sortie
    let started = std::time::Instant::now();
    let measured = build_corpus(0x5EED, 2_000, 40_000);
    let construction = started.elapsed();
    let started = std::time::Instant::now();
    for node_id in 1..=1_000u32 {
        std::hint::black_box(measured.closests(node_id));
    }
    let lecture = started.elapsed();
    let sortie = measured.to_text().len();
    println!("A7 — corpus 2 000 notions / 40 000 arêtes : construction {construction:?}, 1 000 closests {lecture:?}, to_text {sortie} octets");
    assert!(sortie > 0);
}
//! Étape 9, T9.1–T9.5 : le voisinage JSON, la trace JSON, la Snapshot déterministe.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/nature.rs"]
mod nature;
use nature::Nature;
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
#[path = "common/scope.rs"]
mod portee;
use portee::Portee;
#[path = "common/export.rs"]
mod export;
use export::Export;
use takalaya::walk::{step, Cursors, Frontier, Operation};
use takalaya::Takalaya;

fn braces_balanced(s: &str) -> bool { let (mut a, mut b) = (0i32, 0i32); for c in s.chars() { match c { '{' => a += 1, '}' => a -= 1, '[' => b += 1, ']' => b -= 1, _ => {} } if a < 0 || b < 0 { return false; } } a == 0 && b == 0 }

fn perf_base() -> Takalaya {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..5_000).map(|i| format!("n{i}")).collect();
    for i in 0..5_000usize { for j in 1..=20usize { let k = (i * 7919 + j * 104_729) % 5_000; if k != i { t.assoc_s(&names[i], &names[k], ((i + j) % 97) as u32 + 1).unwrap(); } } }
    t
}

/// T9.1 — le voisinage à 2 sauts, borné à 500 nœuds : chaque arête relie deux nœuds présents, JSON parsable.
#[test]
fn t9_01_neighborhood_bounded() {
    let t = perf_base();
    let g = t.neighborhood_s("n42", 2, 500);
    assert!(g.nodes.len() <= 500 && g.nodes.len() > 20);
    let ids: std::collections::HashSet<u32> = g.nodes.iter().map(|(id, _)| *id).collect();
    assert!(g.edges.iter().all(|(s, _, t, _)| ids.contains(s) && ids.contains(t)));
    let j = t.to_json(&g);
    assert!(braces_balanced(&j) && j.starts_with("{\"nodes\":[") && j.contains("\"role\":\"assoc\""));
}

/// T9.2 — k = 0 : le seul nœud de départ, aucune arête.
#[test]
fn t9_02_k_zero() {
    let t = perf_base();
    let g = t.neighborhood_s("n42", 0, 500);
    assert_eq!(g.nodes.len(), 1);
    assert!(g.edges.is_empty());
    assert!(t.neighborhood_s("inconnu", 2, 500).nodes.is_empty());
}

/// T9.3 — la trace du déroulé lynx : ordre, motif, score.
#[test]
fn t9_03_trace_json() {
    let mut t = Takalaya::new("fr", FAMILIES);
    for (s, o, w) in [("lynx", "fur", 4), ("lynx", "claw", 2), ("cat", "fur", 5), ("cat", "claw", 3)] { t.assoc_s(s, o, w).unwrap(); }
    for _ in 0..6 { t.event_s("hunt", &[("agent", "cat"), ("patient", "mouse")]).unwrap(); }
    let (lynx, hunt, agent) = (t.id("lynx").unwrap(), t.id("hunt").unwrap(), t.vocabulary_id("agent").unwrap());
    let c = Cursors { width: 2, max_depth: 3, threshold: 0.0 };
    let f = step(t.memory(), &step(t.memory(), &Frontier::start(lynx), &Operation::Closest(2), &c), &Operation::Follow(Some(agent)), &c);
    let j = t.trace_to_json(&f, hunt);
    assert!(j.contains("\"order\":1,\"id\":") && j.contains("\"name\":\"lynx\"") && j.contains("\"name\":\"cat\"") && j.contains("\"name\":\"hunt\""), "{j}");
    assert!(j.contains("\"motif\":[\"≈\",\"agent\"]"), "{j}");
    assert!(j.contains("\"score\":") && braces_balanced(&j));
}

/// T9.4 — deux exports de la même base, dans deux PROCESSUS, sont identiques octet à octet.
#[test]
fn t9_04_snapshot_is_deterministic_across_processes() {
    let dir = std::env::temp_dir().join("takalaya_t9_04"); std::fs::create_dir_all(&dir).unwrap();
    let mine = dir.join(format!("snap_{}.rkyv", std::process::id()));
    let mut t = perf_base();
    t.event_s("build", &[("agent", "n5"), ("patient", "n36")]).unwrap();
    t.export_snapshot(&mine).unwrap();
    let bytes = std::fs::read(&mine).unwrap();
    // l'export d'un autre processus, s'il existe, doit être identique ; sinon on le laisse en référence
    let reference = dir.join("reference.rkyv");
    if reference.exists() { assert_eq!(std::fs::read(&reference).unwrap(), bytes, "deux processus, deux fichiers différents"); }
    else { std::fs::write(&reference, &bytes).unwrap(); }
    // et dans ce processus, deux exports sont identiques
    let again = dir.join("again.rkyv"); t.export_snapshot(&again).unwrap();
    assert_eq!(std::fs::read(&again).unwrap(), bytes);
    std::fs::remove_file(&mine).ok(); std::fs::remove_file(&again).ok();
}

/// T9.5 — import(export(base)) ≡ base sur les lectures (les ids peuvent changer, pas les réponses).
#[test]
fn t9_05_snapshot_roundtrip() {
    let mut t = perf_base();
    let e = t.event_s("build", &[("agent", "n5"), ("patient", "n36")]).unwrap();
    t.event_s("build", &[("agent", "n5"), ("patient", "n36")]).unwrap();
    t.accumulate_s("n7", "is_a", "n8", 3).unwrap();
    let q = t.quantity_s("kg", "20", None).unwrap(); t.accumulate_q_s("n9", "weight", q, 1).unwrap();
    let p = std::env::temp_dir().join("takalaya_t9_05.rkyv");
    t.export_snapshot(&p).unwrap();
    let back = Takalaya::import_snapshot(&p).unwrap();
    for i in (0..5_000).step_by(101) { let (s, k) = (format!("n{i}"), format!("n{}", (i * 7919 + 3 * 104_729) % 5_000)); assert_eq!(back.weight_all_s(&s, &k), t.weight_all_s(&s, &k), "{s}→{k}"); }
    assert_eq!(back.weight_s("n7", "is_a", "n8"), Some(3));
    let e2 = back.find_s("build", &[("agent", "n5"), ("patient", "n36")]).unwrap();
    assert_eq!(back.compound_count(e2), t.compound_count(e));
    assert!(back.is_s("build", "verbe"));
    assert_eq!(back.mean_quantity_s("n9", "weight"), Some((20.0, "kg")));
    assert_eq!(back.notion_count(), t.notion_count());
    std::fs::remove_file(&p).ok();
}

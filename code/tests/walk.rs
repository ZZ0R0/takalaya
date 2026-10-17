//! Étape 5, T5.1–T5.16 : les primitives du raisonneur — step, trace, motifs, compare, plan, fill.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
#[path = "common/scope.rs"]
mod portee;
use portee::Portee;
#[path = "common/walk.rs"]
mod parcours;
use parcours::Parcours;
use std::time::Instant;
use takalaya::reserved::{ASSOC, IS_A, SIMILAIRE};
use takalaya::walk::{compare, fill, plan, proximity, step, trace, trace_roles, Cursors, Frontier, Operation, Ordering3, Verdict};
use takalaya::Takalaya;

fn c(width: usize, max_depth: u32, threshold: f32) -> Cursors { Cursors { width, max_depth, threshold } }

/// T5.1 — le cas chiffré de 3.5.3.2 : seuil 5 → science (8) reste, physique (3) tombe.
#[test]
fn t5_01_follow_with_threshold() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.assoc_s("math", "science", 8).unwrap();
    t.assoc_s("math", "physique", 3).unwrap();
    let f = step(t.memory(), &Frontier::start(t.id("math").unwrap()), &Operation::Follow(None), &c(10, 3, 5.0));
    assert_eq!(f.partials.len(), 1);
    assert_eq!(f.partials[0].node, t.id("science").unwrap());
    assert!((f.partials[0].score - 8.0).abs() < 1e-6);            // le premier pas rend le poids (score ∞ au départ)
    assert_eq!(f.partials[0].motif, vec![ASSOC]);
}

/// T5.2 — la série : a →2→ b →4→ c → c à 1,333.
#[test]
fn t5_02_series() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.assoc_s("a", "b", 2).unwrap();
    t.assoc_s("b", "c", 4).unwrap();
    let f1 = step(t.memory(), &Frontier::start(t.id("a").unwrap()), &Operation::Follow(None), &c(10, 3, 0.0));
    let f2 = step(t.memory(), &f1, &Operation::Follow(None), &c(10, 3, 0.0));
    let cc = f2.partials.iter().find(|p| p.node == t.id("c").unwrap()).unwrap();
    assert!((cc.score - 1.0 / (1.0 / 2.0 + 1.0 / 4.0)).abs() < 1e-5);
    assert_eq!(cc.depth, 2);
}

/// T5.3 — le parallèle : a→b→d (1,333) et a→c→d (0,75) → d à 2,083 (T1.8 rejoué en deux pas).
#[test]
fn t5_03_parallel_sums() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.assoc_s("a", "b", 2).unwrap(); t.assoc_s("b", "d", 4).unwrap();
    t.assoc_s("a", "c", 3).unwrap(); t.assoc_s("c", "d", 1).unwrap();
    let f1 = step(t.memory(), &Frontier::start(t.id("a").unwrap()), &Operation::Follow(None), &c(10, 3, 0.0));
    let f2 = step(t.memory(), &f1, &Operation::Follow(None), &c(10, 3, 0.0));
    let d = f2.partials.iter().find(|p| p.node == t.id("d").unwrap()).unwrap();
    assert!((d.score - (4.0 / 3.0 + 0.75)).abs() < 1e-5);
}

/// T5.4 — les curseurs : profondeur 1 → plus rien au second pas ; largeur 1 → un seul partiel.
#[test]
fn t5_04_cursors() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.assoc_s("a", "b", 2).unwrap(); t.assoc_s("a", "c", 3).unwrap(); t.assoc_s("b", "d", 4).unwrap();
    let a = t.id("a").unwrap();
    let f1 = step(t.memory(), &Frontier::start(a), &Operation::Follow(None), &c(10, 1, 0.0));
    assert_eq!(f1.partials.len(), 2);
    let f2 = step(t.memory(), &f1, &Operation::Follow(None), &c(10, 1, 0.0));
    assert!(f2.partials.is_empty());
    let f1 = step(t.memory(), &Frontier::start(a), &Operation::Follow(None), &c(1, 3, 0.0));
    assert_eq!(f1.partials.len(), 1);
    assert_eq!(f1.partials[0].node, t.id("c").unwrap());     // le meilleur (3) d'abord
}

fn lynx_base() -> Takalaya {
    let mut t = Takalaya::new("fr", FAMILIES);
    for (s, o, w) in [("lynx", "forest", 3), ("lynx", "prey", 2), ("lynx", "fur", 4), ("lynx", "claw", 2),
                      ("cat", "fur", 5), ("cat", "claw", 3), ("cat", "mouse", 4),
                      ("wolf", "forest", 4), ("wolf", "prey", 5), ("wolf", "pack", 3)] {
        t.assoc_s(s, o, w).unwrap();
    }
    t.event_s("hunt", &[("agent", "cat"), ("patient", "mouse")]).unwrap();           // cat →agent→ hunt (projection)
    for _ in 0..5 { t.event_s("hunt", &[("agent", "cat"), ("patient", "mouse")]).unwrap(); }
    t.event_s("hunt", &[("agent", "wolf"), ("patient", "deer")]).unwrap();
    for _ in 0..4 { t.event_s("hunt", &[("agent", "wolf"), ("patient", "deer")]).unwrap(); }
    t
}

/// T5.5 — Closest(2) depuis lynx → cat et wolf, motif [≈].
#[test]
fn t5_05_closest_operation() {
    let t = lynx_base();
    let f = step(t.memory(), &Frontier::start(t.id("lynx").unwrap()), &Operation::Closest(2), &c(10, 3, 0.0));
    let nodes: Vec<u32> = f.partials.iter().map(|p| p.node).collect();
    assert!(nodes.contains(&t.id("cat").unwrap()) && nodes.contains(&t.id("wolf").unwrap()));
    assert!(f.partials.iter().all(|p| p.motif == vec![SIMILAIRE]));
    assert_eq!(f.partials[0].node, t.id("cat").unwrap());     // fur 2,22 + claw 1,2 > forest 1,71 + prey 1,43
}

/// T5.6 — le déroulé de 3.5.11.5 : Closest(2) puis Follow(agent) → hunt, motif [≈, agent].
#[test]
fn t5_06_lynx_hunts() {
    let t = lynx_base();
    let f1 = step(t.memory(), &Frontier::start(t.id("lynx").unwrap()), &Operation::Closest(2), &c(2, 3, 0.0));
    let agent = t.vocabulary_id("agent").unwrap();
    let f2 = step(t.memory(), &f1, &Operation::Follow(Some(agent)), &c(2, 3, 0.0));
    let hunt = t.id("hunt").unwrap();
    let p = f2.partials.iter().find(|p| p.node == hunt).expect("hunt atteint");
    assert_eq!(p.motif, vec![SIMILAIRE, agent]);
    assert!(p.score > 0.0);
}

/// T5.7 — un pas Follow(None), largeur 8, sur la base de T1.18 : < 5 ms.
#[test]
#[ignore]
fn t5_07_perf_step() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..100_000).map(|i| format!("n{i}")).collect();
    for i in 0..100_000usize { for j in 1..=20usize { let k = (i * 7919 + j * 104_729) % 100_000; let k = if k == i { (k + 1) % 100_000 } else { k };
        t.assoc_s(&names[i], &names[k], ((i + j) % 97) as u32 + 1).unwrap(); } }
    let start = Frontier::start(t.id("n12345").unwrap());
    let tt = Instant::now();
    let f = step(t.memory(), &start, &Operation::Follow(None), &c(8, 3, 0.0));
    let d = tt.elapsed();
    println!("T5.7 step : {:?} → {} partiels", d, f.partials.len());
    assert!(d.as_millis() < 5);
}

/// T5.8 — la trace remonte les parents ; avec les rôles.
#[test]
fn t5_08_trace() {
    let t = lynx_base();
    let (lynx, cat, hunt, agent) = (t.id("lynx").unwrap(), t.id("cat").unwrap(), t.id("hunt").unwrap(), t.vocabulary_id("agent").unwrap());
    let f1 = step(t.memory(), &Frontier::start(lynx), &Operation::Closest(2), &c(2, 3, 0.0));
    let f2 = step(t.memory(), &f1, &Operation::Follow(Some(agent)), &c(2, 3, 0.0));
    assert_eq!(trace(&f2, hunt), vec![lynx, cat, hunt]);
    assert_eq!(trace_roles(t.memory(), &f2, hunt), vec![(lynx, SIMILAIRE, cat), (cat, agent, hunt)]);
}

/// T5.9 — la proximité à une région.
#[test]
fn t5_09_proximity() {
    let mut t = Takalaya::new("fr", FAMILIES);
    for (s, o, w) in [("paris", "capital", 5), ("paris", "france", 6), ("paris", "seine", 2), ("lyon", "france", 3), ("lyon", "rhone", 2), ("guitar", "string", 4)] {
        t.assoc_s(s, o, w).unwrap();
    }
    let m = t.memory();
    let paris = t.id("paris").unwrap();
    let near = proximity(m, paris, &[t.id("capital").unwrap(), t.id("france").unwrap()]);
    let far = proximity(m, paris, &[t.id("guitar").unwrap()]);
    assert!(near > far && far == 0.0);
}

/// T5.10 — la table des motifs change le classement : [≈, agent] à 0,8 bat [assoc, assoc, agent] à 0,15.
#[test]
fn t5_10_motifs_reorder() {
    let mut t = lynx_base();
    t.assoc_s("lynx", "forest", 27).unwrap();                    // forest 30
    t.assoc_s("forest", "hunter", 30).unwrap();
    t.accumulate_s("hunter", "agent", "hunt", 30).unwrap();      // le chemin brut : 30, 30, 30 → 10 ; le chemin ≈ : ~4,5
    let (lynx, hunt, agent) = (t.id("lynx").unwrap(), t.id("hunt").unwrap(), t.vocabulary_id("agent").unwrap());
    let raw = |t: &Takalaya| -> (f32, f32) {
        let m = t.memory();
        let fa = step(m, &step(m, &step(m, &Frontier::start(lynx), &Operation::Follow(None), &c(50, 5, 0.0)), &Operation::Follow(None), &c(50, 5, 0.0)), &Operation::Follow(Some(agent)), &c(50, 5, 0.0));
        let fb = step(m, &step(m, &Frontier::start(lynx), &Operation::Closest(2), &c(50, 5, 0.0)), &Operation::Follow(Some(agent)), &c(50, 5, 0.0));
        (fa.partials.iter().find(|p| p.node == hunt).map(|p| p.score).unwrap_or(0.0), fb.partials.iter().find(|p| p.node == hunt).map(|p| p.score).unwrap_or(0.0))
    };
    let (a0, b0) = raw(&t);
    assert!(a0 > b0, "bruts : {a0} > {b0}");
    t.set_motif_s(&["≈", "agent"], 0.8).unwrap();
    t.set_motif_s(&["assoc", "assoc", "agent"], 0.15).unwrap();
    let (a1, b1) = raw(&t);
    assert!(b1 > a1, "motifs : {b1} > {a1}");
}

/// T5.11 — un motif inconnu vaut 1,0 et n'est pas dans la table ; 1,0 retire.
#[test]
fn t5_11_motif_defaults() {
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.memory().motif_confidence(&[ASSOC, IS_A], None), 1.0);
    t.set_motif_s(&["assoc", "is_a"], 0.5).unwrap();
    assert_eq!(t.motifs_s().len(), 1);
    t.set_motif_s(&["assoc", "is_a"], 1.0).unwrap();
    assert!(t.motifs_s().is_empty());
}

/// T5.12 — persistance et texte de la table.
#[test]
fn t5_12_motifs_persist() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.set_motif_s(&["≈", "agent"], 0.8).unwrap();
    t.set_motif_for_s(&["is_a", "kind"], "manger", 0.9).unwrap();
    assert!(t.to_text().contains("motifs:\n"));
    let p = std::env::temp_dir().join("takalaya_t5_12.rkyv");
    t.save(&p).unwrap();
    let back = Takalaya::load(&p).unwrap();
    assert_eq!(back.motifs_s().len(), 2);
    assert_eq!(back.memory().motif_confidence(&[SIMILAIRE, back.vocabulary_id("agent").unwrap()], None), 0.8);
    std::fs::remove_file(&p).ok();
}

/// T5.13 — compare par les quantités : lynx 20 kg < cheetah 50 kg.
#[test]
fn t5_13_compare_quantities() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let q20 = t.quantity_s("kg", "20", None).unwrap();
    let q50 = t.quantity_s("kg", "50", None).unwrap();
    t.accumulate_q_s("lynx", "weight", q20, 1).unwrap();
    t.accumulate_q_s("cheetah", "weight", q50, 1).unwrap();
    let (m, w) = (t.memory(), t.vocabulary_id("weight").unwrap());
    assert_eq!(compare(m, t.id("lynx").unwrap(), t.id("cheetah").unwrap(), w, 3), Ordering3::Less);
    assert_eq!(compare(m, t.id("cheetah").unwrap(), t.id("lynx").unwrap(), w, 3), Ordering3::Greater);
}

/// T5.14 — compare par un composé de comparaison, via is_a et ≈ ; sans lui : Unknown.
#[test]
fn t5_14_compare_by_order_path() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.accumulate_s("claw", "is_a", "blade", 3).unwrap();
    t.link_derived_s("blade", "≈", "knife", 0.7).unwrap();
    let (gun, claw, leth) = (t.id("gun").unwrap_or(0), 0, 0); let _ = (gun, claw, leth);
    t.assoc_s("gun", "weapon", 1).unwrap(); t.assoc_s("lethality", "danger", 1).unwrap();
    let (m, gun, claw, leth) = (t.memory(), t.id("gun").unwrap(), t.id("claw").unwrap(), t.id("lethality").unwrap());
    assert_eq!(compare(m, gun, claw, leth, 3), Ordering3::Unknown);
    t.compound_s("compare", &[("supérieur", "gun"), ("inférieur", "knife"), ("axe", "lethality")], 1).unwrap();
    let m = t.memory();
    assert_eq!(compare(m, gun, claw, leth, 3), Ordering3::Greater);
    assert_eq!(compare(m, claw, gun, leth, 3), Ordering3::Less);
}

/// T5.15 — le plan « moyenne CSV » (3.6.1) : l'arbre attendu ; un cycle ne boucle pas.
#[test]
fn t5_15_plan_tree() {
    let mut t = Takalaya::new("fr", FAMILIES);
    for (a, r, b, w) in [("mean_col", "requires", "read_rows", 5), ("mean_col", "requires", "sum", 4), ("mean_col", "requires", "divide", 3),
                         ("read_rows", "sequence", "open", 3), ("read_rows", "sequence", "read_line", 2), ("read_rows", "sequence", "parse_field", 1),
                         ("sum", "sequence", "add", 2), ("divide", "requires", "count", 1),
                         ("open", "requires", "mean_col", 1)] {                              // ← un cycle
        t.accumulate_s(a, r, b, w).unwrap();
    }
    let roles = [t.vocabulary_id("requires").unwrap(), t.vocabulary_id("sequence").unwrap()];
    let tree = plan(t.memory(), t.id("mean_col").unwrap(), &roles, 4);
    assert_eq!(tree.children.len(), 3);
    assert_eq!(tree.children[0].node, t.id("read_rows").unwrap());          // par compte décroissant
    assert_eq!(tree.children[0].children.len(), 3);
    assert_eq!(tree.children[0].children[0].node, t.id("open").unwrap());
    assert!(tree.children[0].children[0].children.is_empty());                    // le cycle open → mean_col est coupé
    assert_eq!(tree.children[2].children[0].node, t.id("count").unwrap());
}

/// T5.16 — combler un trou (REALISATION §5) : « le renard mange-t-il la souris ? »
#[test]
fn t5_16_fill_a_hole() {
    let mut t = Takalaya::new("fr", FAMILIES);
    for _ in 0..340 { t.event_s("manger", &[("agent", "chat"), ("patient", "souris")]).unwrap(); }
    for _ in 0..80 { t.event_s("manger", &[("agent", "renard"), ("patient", "lapin")]).unwrap(); }
    for _ in 0..25 { t.event_s("manger", &[("agent", "carnivore"), ("patient", "rongeur")]).unwrap(); }   // « les carnivores mangent des rongeurs », lu
    for (a, b, w) in [("chat", "félin", 900), ("félin", "carnivore", 300), ("renard", "canidé", 400), ("canidé", "carnivore", 280), ("souris", "rongeur", 200)] {
        t.accumulate_s(a, "is_a", b, w).unwrap();
    }
    for (a, b, w) in [("chat", "chasse", 50), ("renard", "chasse", 40), ("chat", "nuit", 30), ("renard", "nuit", 20), ("chat", "poil", 60), ("renard", "poil", 50)] {
        t.assoc_s(a, b, w).unwrap();
    }
    let q = t.question_s("manger", &[("agent", "renard"), ("patient", "souris")]).unwrap();
    let a = fill(t.memory(), &q, &c(10, 3, 0.0));
    assert_eq!(a.verdict, Verdict::Yes, "{a:?}");
    assert!(a.paths.len() >= 2, "latéral ET montée : {a:?}");
    // le négatif direct coupe
    for _ in 0..800 { t.event_s("manger", &[("agent", "renard"), ("patient", "souris"), ("polarité", "non")]).unwrap(); }
    let a = fill(t.memory(), &q, &c(10, 3, 0.0));
    assert_eq!(a.verdict, Verdict::No, "{a:?}");
    // une question sans rien : Unknown
    let q2 = t.question_s("manger", &[("agent", "poil"), ("patient", "nuit")]).unwrap();
    assert_eq!(fill(t.memory(), &q2, &c(10, 3, 0.0)).verdict, Verdict::Unknown);
}

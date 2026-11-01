//! Étape 8, T8.1–T8.11 et T8.14 : les calques, le pli, la consolidation (hash-consing compris).
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
use std::sync::Arc;
use takalaya::layer::{consolidate, consolidate_into_base, set_conflicts, freeze, Fold, Layer, Read, View};
use takalaya::memory::{Layout, Skeleton};
use takalaya::reserved::{DANS, KIND, OCTET, REGLE};

/// La disposition des calques de test : les familles du remplisseur, et le rôle de tête du vocabulaire.
const TEST_LAYOUT: Layout = Layout { families: FAMILIES, kind: KIND, anchor: DANS, occurrence: OCTET, rule: REGLE };
/// Le rôle `assoc` de ces bases : D84 ne le réserve plus ; chaque base de ce fichier le crée en premier (`role("assoc")`), il reçoit
/// le premier id libre d'une base neuve, 40 (D87).
const ASSOC: u32 = 40;
use takalaya::Takalaya;

fn base() -> (Takalaya, u32, u32, u32, u32) {
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.role("assoc").unwrap(), ASSOC);
    t.assoc_s("guitare", "corde", 12_400).unwrap();
    t.assoc_s("luthier", "bois", 1).unwrap();
    t.assoc_s("micro", "son", 1).unwrap();
    let (g, c, l, m) = (t.id("guitare").unwrap(), t.id("corde").unwrap(), t.id("luthier").unwrap(), t.id("micro").unwrap());
    (t, g, c, l, m)
}

/// T8.1 — le cas chiffré de SPEC 5.11.3.
#[test]
fn t8_01_fold() {
    let (t, g, c, l, m) = base();
    let mut v = View::new(Arc::new(t.into_memory()));
    v.accumulate(g, ASSOC, c, 3).unwrap(); v.accumulate(g, ASSOC, l, 2).unwrap(); v.commit();     // v1
    v.replace(g, ASSOC, l, 0).unwrap(); v.commit();                                                 // v2
    v.accumulate(g, ASSOC, m, 1).unwrap();                                                          // v3 ouvert
    assert_eq!(v.weight(g, ASSOC, c), Some(12_403));
    assert_eq!(v.weight(g, ASSOC, l), Some(0));
    assert_eq!(v.weight(g, ASSOC, m), Some(1));
    assert_eq!(v.frozen.len(), 2);
}

/// T8.2 — rembobiner : jeter l'ouvert ; la base n'a jamais bougé.
#[test]
fn t8_02_rewind() {
    let (t, g, c, _, m) = base();
    let base = Arc::new(t.into_memory());
    let mut v = View::new(base.clone());
    v.accumulate(g, ASSOC, m, 1).unwrap();
    assert_eq!(v.weight(g, ASSOC, m), Some(1));
    v.rewind();
    assert_eq!(v.weight(g, ASSOC, m), None);
    assert_eq!(base.weight(g, FAMILIES.stats, ASSOC, c), Some(12_400));
    assert_eq!(base.weight(g, FAMILIES.stats, ASSOC, m), None);
}

/// T8.3 — le masque : un sets cache le dessous, pas les adds posés au-dessus.
#[test]
fn t8_03_mask_only_below() {
    let (t, g, _, l, _) = base();
    let mut v = View::new(Arc::new(t.into_memory()));
    v.accumulate(g, ASSOC, l, 2).unwrap(); v.commit();
    v.replace(g, ASSOC, l, 0).unwrap(); v.commit();
    v.accumulate(g, ASSOC, l, 5).unwrap();
    assert_eq!(v.weight(g, ASSOC, l), Some(5));
}

/// T8.4 — deux calques ouverts sur la même base ne se voient pas.
#[test]
fn t8_04_two_contexts() {
    let (t, g, _, _, m) = base();
    let base = Arc::new(t.into_memory());
    let mut a = View::new(base.clone());
    let b = View::new(base.clone());
    a.accumulate(g, ASSOC, m, 1).unwrap();
    assert_eq!(a.weight(g, ASSOC, m), Some(1));
    assert_eq!(b.weight(g, ASSOC, m), None);
}

/// T8.5 — closests sur la vue : un voisin commun apporté par un calque compte.
#[test]
fn t8_05_closests_through_layers() {
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.role("assoc").unwrap(), ASSOC);
    t.assoc_s("math", "science", 2).unwrap(); t.assoc_s("math", "calcul", 3).unwrap();
    t.assoc_s("physique", "science", 4).unwrap();
    let (math, physique, calcul) = (t.id("math").unwrap(), t.id("physique").unwrap(), t.id("calcul").unwrap());
    let mut v = View::new(Arc::new(t.into_memory()));
    let before = v.closests(math);
    assert!((before[0].1 - 4.0 / 3.0).abs() < 1e-5);                       // science seule
    v.accumulate(physique, ASSOC, calcul, 1).unwrap();                       // le calque apporte calcul
    let after = v.closests(math);
    assert!((after[0].1 - (4.0 / 3.0 + 0.75)).abs() < 1e-5);
    let _ = physique;
}

/// T8.6 — le gel est définitif : `freeze` consomme — voir le doc-test `compile_fail` de layer.rs.
#[test]
fn t8_06_freeze_consumes() {
    let l = Layer::new(TEST_LAYOUT);
    let frozen: Arc<Layer> = freeze(l);
    assert!(frozen.is_empty());
    // `l.adds.link(...)` ici ne compile pas : `l` a été déplacé dans `freeze`.
}

/// T8.7 — le prix du pli : une vue à 3 étages lit en moins de 3× la lecture simple (release).
#[test]
#[ignore]
fn t8_07_fold_cost() {
    use std::time::Instant;
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.role("assoc").unwrap(), ASSOC);
    let names: Vec<String> = (0..20_000).map(|i| format!("n{i}")).collect();
    for i in 0..20_000usize { for j in 1..=20usize { let k = (i * 7 + j * 13) % 20_000; if k != i { t.assoc_s(&names[i], &names[k], 1).unwrap(); } } }
    let ids: Vec<u32> = (0..20_000).map(|i| t.id(&names[i]).unwrap()).collect();
    let base = Arc::new(t.into_memory());
    let tt = Instant::now(); let mut s = 0u64;
    for i in 0..20_000 { s += base.weight(ids[i], FAMILIES.stats, ASSOC, ids[(i * 7 + 13) % 20_000]).unwrap_or(0) as u64; }
    let simple = tt.elapsed();
    let mut v = View::new(base.clone());
    for k in 0..3 { for i in (k..20_000).step_by(997) { v.accumulate(ids[i], ASSOC, ids[(i + 1) % 20_000], 1).unwrap(); } v.commit(); }
    let tt = Instant::now(); let mut s2 = 0u64;
    for i in 0..20_000 { s2 += v.weight(ids[i], ASSOC, ids[(i * 7 + 13) % 20_000]).unwrap_or(0) as u64; }
    let folded = tt.elapsed();
    println!("T8.7 simple {simple:?} ; pli à 3 étages {folded:?}");
    assert!(s2 >= s);
    assert!(folded < simple * 3 + std::time::Duration::from_millis(5));
}

/// T8.8 — consolider [v1, v2] ≡ la vue [v1, v2] sur des lectures tirées (dont des masques).
#[test]
fn t8_08_consolidate_equals_view() {
    let (t, g, c, l, m) = base();
    let base = Arc::new(t.into_memory());
    let mut v = View::new(base.clone());
    v.accumulate(g, ASSOC, c, 3).unwrap(); v.accumulate(g, ASSOC, l, 2).unwrap(); v.commit();
    v.replace(g, ASSOC, l, 0).unwrap(); v.accumulate(g, ASSOC, m, 7).unwrap(); v.commit();
    let one = consolidate(base.layout(), &v.frozen).unwrap();
    let mut w = View::new(base.clone());
    w.frozen.push(freeze(one));
    for (s, t) in [(g, c), (g, l), (g, m), (l, g)] { assert_eq!(w.weight(s, ASSOC, t), v.weight(s, ASSOC, t), "{s}→{t}"); }
}

/// T8.9 — un composé dit en calque, versé dans la base → fusionné au squelette existant.
#[test]
fn t8_09_compound_merges_into_base() {
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.role("assoc").unwrap(), ASSOC);
    let e = t.event_s("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
    let sk = t.skeleton_of(e).unwrap();
    let ids = t.ids_clone();
    let base = Arc::new(t.into_memory());
    let mut v = View::new(base.clone());
    let (id, created) = v.compound(&ids, sk, 1).unwrap();
    assert_eq!((id, created), (e, false));                                 // trouvé dans la base : rappel
    assert_eq!(v.compound_count(e), Some(2));
    v.commit();
    let (nb, alias) = consolidate_into_base(&base, &v.frozen).unwrap();
    assert!(alias.is_empty());
    assert_eq!(nb.compound_count(e), Some(2));
    assert_eq!(base.compound_count(e), Some(1));                            // la base n'a pas bougé
}

/// T8.10 — pendant une consolidation lente, un lecteur lit l'ancienne base ; après bascule, la neuve.
#[test]
fn t8_10_readers_never_wait() {
    use std::sync::RwLock;
    let (t, g, c, _, m) = base();
    let current: Arc<RwLock<Arc<takalaya::memory::Memory>>> = Arc::new(RwLock::new(Arc::new(t.into_memory())));
    let mut v = View::new(current.read().unwrap().clone());
    v.accumulate(g, ASSOC, m, 1).unwrap(); v.commit();
    let old = current.read().unwrap().clone();
    let reader = { let cur = current.clone(); std::thread::spawn(move || { let b = cur.read().unwrap().clone(); b.weight(g, FAMILIES.stats, ASSOC, c) }) };
    let (nb, _) = consolidate_into_base(&old, &v.frozen).unwrap();          // construit À CÔTÉ
    assert_eq!(reader.join().unwrap(), Some(12_400));
    *current.write().unwrap() = Arc::new(nb);                                // bascule atomique
    assert_eq!(current.read().unwrap().weight(g, FAMILIES.stats, ASSOC, m), Some(1));
    assert_eq!(old.weight(g, FAMILIES.stats, ASSOC, m), None);                               // l'ancienne reste lisible pour qui la tient
}

/// T8.11 — conflit de sets entre frères : l'ordre décide, et consolidate signale.
#[test]
fn t8_11_set_conflicts_are_reported() {
    let (t, g, _, l, _) = base();
    let base = Arc::new(t.into_memory());
    let mut a = View::new(base.clone()); a.replace(g, ASSOC, l, 5).unwrap(); a.commit();
    let mut b = View::new(base.clone()); b.replace(g, ASSOC, l, 9).unwrap(); b.commit();
    let siblings = vec![a.frozen[0].clone(), b.frozen[0].clone()];
    let conflicts = set_conflicts(&siblings);
    assert_eq!(conflicts.len(), 1);
    let one = consolidate(base.layout(), &siblings).unwrap();
    let mut w = View::new(base.clone()); w.frozen.push(freeze(one));
    assert_eq!(w.weight(g, ASSOC, l), Some(9));                              // le dernier de la liste gagne
}

/// T8.14 — le hash-consing à la consolidation : deux calques créent le même composé → un id.
#[test]
fn t8_14_hash_consing_at_consolidation() {
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.role("assoc").unwrap(), ASSOC);
    t.accumulate_s("cat", "agent", "eat", 0).unwrap(); t.accumulate_s("mouse", "patient", "eat", 0).unwrap();
    let (eat, cat, mouse, agent, patient) = (t.id("eat").unwrap(), t.id("cat").unwrap(), t.id("mouse").unwrap(), t.vocabulary_id("agent").unwrap(), t.vocabulary_id("patient").unwrap());
    let ids = t.ids_clone();
    let base = Arc::new(t.into_memory());
    let sk = Skeleton::canonical(&TEST_LAYOUT, eat, &[(agent, cat), (patient, mouse)]);
    let mut a = View::new(base.clone()); let (ia, _) = a.compound(&ids, sk.clone(), 1).unwrap(); a.commit();
    let mut b = View::new(base.clone()); let (ib, _) = b.compound(&ids, sk.clone(), 1).unwrap(); b.commit();
    assert_ne!(ia, ib);                                                      // deux contextes, deux ids provisoires
    let (nb, alias) = consolidate_into_base(&base, &[a.frozen[0].clone(), b.frozen[0].clone()]).unwrap();
    assert_eq!(alias.get(&ib), Some(&ia));
    assert_eq!(nb.find(&sk), Some(ia));
    assert_eq!(nb.compound_count(ia), Some(2));
    assert!(nb.occurrences(mouse, patient) == vec![ia]);
    assert_eq!(nb.weight(cat, FAMILIES.stats, agent, eat), Some(2));                         // la projection des deux
    let _ = KIND;
}

/// T8.26 — D96 : le pli par fusion de tableaux triés rend, pour chaque nœud, exactement l'ancien pli (l'union de toutes les clés de la
/// pile, triée, chaque clé pliée par `fold_out`, gardée si son compte est positif ou si elle est une structure), sortant et entrant ; et
/// les lectures du trait `Read` à travers la vue (`head`, `parts`, `occurrences`, `links_typed`, `closests`, `sources_of_family`,
/// `matching`) égalent celles de la base consolidée. La pile : trois calques (ajouts, un masque à 0, un remplacement, un composé né dans
/// un calque, une arête dérivée) sur une base à moyeu.
#[test]
fn t8_26_sorted_merge_fold_equals_reference() {
    use takalaya::memory::Key;
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..200).map(|i| format!("n{i}")).collect();
    for i in 0..3_000usize {
        let verb = if i % 2 == 0 { "direct".to_string() } else { format!("v{}", i % 17) };
        let (agent, patient) = (&names[(i * i) % 200], &names[(i * 7 + 1) % 200]);
        if agent != patient { t.event_s(&verb, &[("agent", agent), ("patient", patient)]).unwrap(); }
        if i % 3 == 0 { t.assoc_s(agent, patient, 1 + (i % 5) as u32).ok(); }
    }
    let (assoc, agent, direct) = (t.vocabulary_id("assoc").unwrap(), t.vocabulary_id("agent").unwrap(), t.id("direct").unwrap());
    let ids: Vec<u32> = names.iter().map(|name| t.id(name).unwrap()).collect();
    let ids_space = t.ids_clone();
    let base = Arc::new(t.into_memory());
    let mut v = View::new(base.clone());
    for i in 0..60 { v.accumulate(ids[i], assoc, ids[(i * 3 + 1) % 200], 2).unwrap(); }
    v.accumulate(ids[3], agent, direct, 5).unwrap();
    v.commit();
    for i in 0..40 { v.replace(ids[i * 2], assoc, ids[(i * 5 + 3) % 200], 0).unwrap(); }
    v.replace(ids[4], agent, direct, 0).unwrap();
    let mut skeleton = Skeleton(vec![Key::new(FAMILIES.structure, KIND, direct), Key::new(FAMILIES.structure, agent, ids[9])]);
    skeleton.0.sort_unstable();
    let (born, _) = v.compound(&ids_space, skeleton, 1).unwrap();
    v.commit();
    for i in 0..30 { v.replace(ids[i], assoc, ids[(i * 3 + 1) % 200], 7).unwrap(); }
    v.link_derived(ids[1], assoc, ids[2], 900).unwrap();
    v.commit();
    let consolidated = consolidate_into_base(&base, &v.frozen).unwrap().0;
    let fold = Fold::new(&*base, &v.frozen, None);
    let structure = FAMILIES.structure;
    let (stats, derived) = (FAMILIES.stats, FAMILIES.derived);
    for node_id in 1..=born {
        let out_ref = reference_with(&fold, node_id, true, structure);
        let in_ref = reference_with(&fold, node_id, false, structure);
        assert_eq!(fold.merged_out(node_id), out_ref, "sortant {node_id}");
        assert_eq!(fold.merged_in(node_id), in_ref, "entrant {node_id}");
        // les lectures du trait, calculées comme avant D96 : la table entière pliée, puis filtrée
        assert_eq!(fold.head(node_id), out_ref.iter().find(|(k, _)| k.family_role() == (structure, KIND)).map(|(k, _)| k.node), "head {node_id}");
        assert_eq!(fold.parts(node_id), out_ref.iter().filter(|(k, _)| k.family() == structure && k.role() != KIND).map(|(k, _)| (k.role(), k.node)).collect::<Vec<_>>());
        assert_eq!(fold.occurrences(node_id, agent), in_ref.iter().filter(|(k, _)| k.family_role() == (structure, agent)).map(|(k, _)| k.node).collect::<Vec<_>>());
        assert_eq!(fold.links_typed(node_id), out_ref.iter().filter(|(k, _)| k.family() == stats).map(|(k, c)| (k.role(), k.node, *c)).collect::<Vec<_>>());
        assert_eq!(fold.derived(node_id, assoc), out_ref.iter().filter(|(k, _)| k.family_role() == (derived, assoc)).map(|(k, c)| (k.node, *c)).collect::<Vec<_>>());
        assert_eq!(fold.sources_of_family(node_id, stats, assoc), in_ref.iter().filter(|(k, _)| k.family_role() == (stats, assoc)).map(|(k, _)| k.node).collect::<Vec<_>>());
        let mut scores: std::collections::HashMap<u32, f32> = std::collections::HashMap::new();
        for (key_sv, w_sv) in out_ref.iter().filter(|(k, w)| k.family() == stats && *w > 0) {
            for (key_cv, w_cv) in reference_with(&fold, key_sv.node, false, structure) {
                if key_cv.family_role() != key_sv.family_role() || key_cv.node == node_id || w_cv == 0 { continue; }
                *scores.entry(key_cv.node).or_insert(0.0) += 1.0 / (1.0 / *w_sv as f32 + 1.0 / w_cv as f32);
            }
        }
        let mut expected: Vec<(u32, f32)> = scores.into_iter().collect();
        expected.sort_by(takalaya::memory::by_score_then_id);
        assert_eq!(fold.closests(node_id), expected, "closests {node_id}");
    }
    let constraints = [(structure, KIND, direct), (structure, agent, ids[9])];
    assert_eq!(fold.matching(&constraints, &[]), Read::matching(&consolidated, &constraints, &[]));
    assert!(fold.matching(&constraints, &[]).contains(&born));
}

/// reference_with — l'ancien pli (avant D96) d'un nœud : l'union de toutes les clés de la pile, triée, pliée clé par clé.
fn reference_with(fold: &Fold, node_id: u32, outgoing: bool, structure: u8) -> Vec<(takalaya::memory::Key, u32)> {
    let mut keys: Vec<takalaya::memory::Key> = Vec::new();
    let tables: Vec<&takalaya::memory::Memory> = fold.layers.iter().flat_map(|layer| [&layer.adds, &layer.sets]).chain(std::iter::once(fold.base)).collect();
    for memory in tables {
        if outgoing { if let Some(a) = memory.out(node_id) { keys.extend(a.iter().map(|(k, _)| *k)); } }
        else if let Some(a) = memory.r#in(node_id) { keys.extend(a.iter().map(|(k, _)| *k)); }
    }
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter_map(|key| {
            let count = if outgoing { fold.fold_out(node_id, key)? } else { fold.fold_out(key.node, key.with_node(node_id))? };
            (count > 0 || key.family() == structure).then_some((key, count))
        })
        .collect()
}

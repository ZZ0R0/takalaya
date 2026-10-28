//! Les tests unitaires de Memory (le fichier EST le module `tests`). Ici memory/ ne connaît aucun nom :
//! les familles et les rôles sont des NUMÉROS choisis par le test — c'est le point de D54.
use super::*;

const KIND: NodeId = 1;
const DANS: NodeId = 56;
const OCTET: NodeId = 69;
const RULE: NodeId = 18;
const EST: NodeId = 4;
const ASSOC: NodeId = 2;
/// Les familles de ce test : ses numéros à lui (D58), comme une base que Cortex remplirait.
const FAMILIES: Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };
const TEST_LAYOUT: Layout = Layout { families: FAMILIES, kind: KIND, anchor: DANS, occurrence: OCTET, rule: RULE };

/// Une mémoire où les nœuds 1..=n existent (le test décide de leur sens).
fn base(node_count: NodeId) -> Memory {
    let mut m = Memory::new(TEST_LAYOUT);
    for node_id in 1..=node_count {
        m.touch(node_id);
    }
    m
}

#[test]
fn adj_slices_and_promotes() {
    let mut adjacency: Adj<Edge> = Adj::default();
    let entries = PROMOTE_AT as u32 + 12;
    for index in 0..entries {
        adjacency.entry(Key::new(FAMILIES.stats, 5, 10_000 - index)).count = index;
    }
    assert!(matches!(adjacency, Adj::Large(_)));
    assert_eq!(adjacency.get(Key::new(FAMILIES.stats, 5, 9_995)).map(|edge| edge.count), Some(5));
    assert_eq!(adjacency.slice(Key::famrole(FAMILIES.stats, 5)).count(), entries as usize);
    assert_eq!(adjacency.slice(Key::famrole(FAMILIES.stats, 6)).count(), 0);
    adjacency.entry(Key::new(FAMILIES.nature, EST, 22));
    assert_eq!(adjacency.family(FAMILIES.nature).count(), 1);
    adjacency.freeze();
    assert!(matches!(adjacency, Adj::Small(_)));
    let target_node_ids: Vec<u32> = adjacency.slice(Key::famrole(FAMILIES.stats, 5)).map(|(key, _)| key.node).collect();
    assert!(target_node_ids.windows(2).all(|pair| pair[0] < pair[1]));
}

/// T12.1 adj_large_matches_a_tree — À quoi ça sert (D128) : la disposition en morceaux (`Chunked`) rend exactement ce qu'un arbre ordonné
/// rendrait, sur toutes les lectures et toutes les écritures d'une table, à travers des milliers de coupes de morceaux.
/// Exemple : 60 000 écritures pseudo-aléatoires (générateur congruentiel à graine fixe) : ajouts en fin de table (les ids neufs),
/// ajouts en fin de tranche, clés au milieu, comptes ajoutés à une clé existante, retraits ; toutes les 997 écritures, la table entière,
/// des tranches, des familles et des plages sont comparées à un `BTreeMap` tenu à côté ; à la fin, le gel (`freeze`) aussi.
/// Ce qu'elle fait : les mêmes opérations sur `Adj` et sur l'arbre ; `get`, `iter`, `slice`, `family`, `famrole_range`, `len` égaux.
#[test]
fn adj_large_matches_a_tree() {
    use std::collections::BTreeMap;
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move |bound: u64| -> u64 {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % bound
    };
    let mut adjacency: Adj<Count> = Adj::default();
    let mut tree: BTreeMap<Key, Count> = BTreeMap::new();
    let mut newest: NodeId = 1_000;
    let compare = |adjacency: &Adj<Count>, tree: &BTreeMap<Key, Count>, probe: u64| {
        let entries: Vec<(Key, Count)> = adjacency.iter().map(|(key, count)| (*key, *count)).collect();
        let expected: Vec<(Key, Count)> = tree.iter().map(|(key, count)| (*key, *count)).collect();
        assert_eq!(entries, expected);
        assert_eq!(adjacency.len(), tree.len());
        for family in 0..4u8 {
            let got: Vec<Key> = adjacency.family(family).map(|(key, _)| *key).collect();
            let want: Vec<Key> = tree.range(Key::new(family, 0, 0)..=Key::new(family, NodeId::MAX, NodeId::MAX)).map(|(key, _)| *key).collect();
            assert_eq!(got, want);
            for role in 0..6u32 {
                let got: Vec<Key> = adjacency.slice(Key::famrole(family, role)).map(|(key, _)| *key).collect();
                let want: Vec<Key> = tree.range(Key::new(family, role, 0)..=Key::new(family, role, NodeId::MAX)).map(|(key, _)| *key).collect();
                assert_eq!(got, want);
                let high = (family.saturating_add((probe % 2) as u8), role + (probe % 3) as u32);
                let got: Vec<Key> = adjacency.famrole_range((family, role), high).map(|(key, _)| *key).collect();
                let want: Vec<Key> = if (family, role) <= high {
                    tree.range(Key::new(family, role, 0)..=Key::new(high.0, high.1, NodeId::MAX)).map(|(key, _)| *key).collect()
                } else {
                    Vec::new()
                };
                assert_eq!(got, want);
            }
        }
    };
    for step in 0..60_000u64 {
        let family = next(4) as u8;
        let role = next(6) as u32;
        let key = match next(10) {
            0..=3 => {
                newest += 1;
                Key::new(family, role, newest) // la fin d'une tranche : un id neuf
            }
            4 => Key::new(3, 5, newest + 1_000_000 + step as u32), // la fin de la table
            _ => Key::new(family, role, next(2_000) as u32 + 1),  // une clé au milieu, souvent déjà là
        };
        if next(13) == 0 {
            let removed_key = Key::new(family, role, next(2_000) as u32 + 1);
            assert_eq!(adjacency.remove(removed_key), tree.remove(&removed_key));
        } else {
            *adjacency.entry(key) += 1;
            *tree.entry(key).or_default() += 1;
        }
        assert_eq!(adjacency.get(key), tree.get(&key));
        if step % 997 == 0 {
            compare(&adjacency, &tree, step);
        }
    }
    assert!(matches!(adjacency, Adj::Large(_)));
    compare(&adjacency, &tree, 1);
    adjacency.freeze();
    assert!(matches!(adjacency, Adj::Small(_)));
    compare(&adjacency, &tree, 2);
    // un tableau gelé de 20 000 entrées et plus se recoupe en morceaux à la première clé neuve
    *adjacency.entry(Key::new(0, 0, 0)) += 1;
    *tree.entry(Key::new(0, 0, 0)).or_default() += 1;
    compare(&adjacency, &tree, 3);
    for (key, _) in tree.clone() {
        assert_eq!(adjacency.remove(key), tree.remove(&key));
    }
    assert!(adjacency.is_empty());
    assert_eq!(adjacency.iter().count(), 0);
    *adjacency.entry(Key::new(1, 1, 1)) += 1;
    assert_eq!(adjacency.get(Key::new(1, 1, 1)), Some(&1));
}

#[test]
fn set_writes_both_directions_and_validates() {
    let mut m = base(40);
    assert_eq!(m.set(35, FAMILIES.stats, ASSOC, 35, 1), Err(MemoryError::Reflexive));
    assert_eq!(m.set(35, FAMILIES.stats, ASSOC, 999, 1), Err(MemoryError::NENode));
    m.set(35, FAMILIES.stats, ASSOC, 36, 2).unwrap();
    m.set(35, FAMILIES.stats, ASSOC, 36, 5).unwrap();
    assert_eq!(m.weight(35, FAMILIES.stats, ASSOC, 36), Some(5));
    assert_eq!(m.r#in(36).unwrap().get(Key::new(FAMILIES.stats, ASSOC, 35)).copied(), Some(5)); // le miroir : le compte seul (D57)
}

#[test]
fn link_adds_up_and_roles_are_slices() {
    let mut m = base(40);
    m.link(35, FAMILIES.stats, 31, 34, 1).unwrap(); // 31 = un rôle « agent » touché
    m.link(35, FAMILIES.stats, 32, 34, 2).unwrap(); // 32 = un rôle « patient » touché
    assert_eq!(m.weight(35, FAMILIES.stats, 31, 34), Some(1));
    assert_eq!(m.weight_all(35, FAMILIES.stats, 34), Some(3));
    assert_eq!(m.weight(34, FAMILIES.stats, 31, 35), None); // dirigé
    assert_eq!(m.links(35, FAMILIES.stats, 31), vec![(34, 1)]);
    assert_eq!(m.global_links_count(FAMILIES.stats), 2);
}

#[test]
fn margin_and_z_alpha_follow_the_stats_family_only() {
    let mut m = base(40);
    m.link(35, FAMILIES.stats, 31, 34, 1).unwrap();
    m.link(35, FAMILIES.stats, 32, 34, 2).unwrap();
    assert_eq!((m.margin(35), m.margin(34), m.margin(31)), (3, 3, 0)); // un rôle n'est ni source ni cible
    m.set(35, FAMILIES.stats, 31, 34, 5).unwrap();
    assert_eq!(m.margin(35), 7);
    m.link(35, FAMILIES.nature, EST, 22, 1).unwrap();                           // une autre famille : la marge ne bouge pas (D57)
    assert_eq!((m.margin(35), m.margin(22)), (7, 0));
    assert!((m.z_alpha() - m.z_alpha_recount()).abs() < 1e-9);
    assert_eq!(m.weight(35, FAMILIES.nature, EST, 22), Some(1));                // l'arête, elle, est bien là
    assert_eq!(m.pmi(35, 31, 34), Some(0.0));                          // le PMI, c'est la famille statistique
    m.global_pmi_update();
    assert!(m.pmi(35, 31, 34).unwrap() >= 0.0);
}

#[test]
fn closest_is_harmonic() {
    let mut m = base(40); // 35=math 36=science 37=calcul 38=physique
    m.link(35, FAMILIES.stats, ASSOC, 36, 2).unwrap();
    m.link(35, FAMILIES.stats, ASSOC, 37, 3).unwrap();
    m.link(38, FAMILIES.stats, ASSOC, 36, 4).unwrap();
    m.link(38, FAMILIES.stats, ASSOC, 37, 1).unwrap();
    let close = m.closests(35);
    assert_eq!(close.len(), 1);
    assert_eq!(close[0].0, 38);
    assert!((close[0].1 - (4.0 / 3.0 + 0.75)).abs() < 1e-5);
}

#[test]
fn skeleton_is_order_independent() {
    let first_skeleton = Skeleton::canonical(&TEST_LAYOUT, 34, &[(32, 36), (31, 35)]);
    let second_skeleton = Skeleton::canonical(&TEST_LAYOUT, 34, &[(31, 35), (32, 36)]);
    assert_eq!(first_skeleton, second_skeleton);
    assert_eq!(first_skeleton.fingerprint(), second_skeleton.fingerprint());
    assert_ne!(first_skeleton.fingerprint(), Skeleton::canonical(&TEST_LAYOUT, 34, &[(31, 36), (32, 35)]).fingerprint());
    assert_eq!(first_skeleton.0[0], Key::new(FAMILIES.structure, KIND, 34)); // kind = 1 : le plus petit rôle, donc premier
    assert_eq!(first_skeleton.head(&TEST_LAYOUT), Some(34));
}

#[test]
fn compound_projects_on_head_chain() {
    let mut m = base(41); // 31=agent 32=patient 33=attribut 34=build 35=army 36=dam 37=united_states
    m.insert_compound(40, Skeleton::canonical(&TEST_LAYOUT, 35, &[(33, 37)]), 1).unwrap(); // army{attribut: united_states}
    m.insert_compound(41, Skeleton::canonical(&TEST_LAYOUT, 34, &[(31, 40), (32, 36)]), 1).unwrap(); // build{agent: 40, patient: dam}
    assert_eq!(m.weight(40, FAMILIES.stats, 31, 34), Some(1)); // le groupe est agent de build (la projection écrit dans la famille comptée)
    assert_eq!(m.weight(35, FAMILIES.stats, 31, 34), Some(1)); // ET army, sa tête
    assert_eq!(m.weight(37, FAMILIES.stats, 31, 34), None); // pas le modificateur
    assert!(m.occurrences(36, 32).contains(&41)); // dam apparaît en patient dans 41
    assert!(m.is_compound(41) && m.head(41) == Some(34));
    assert_eq!(m.compound_count(41), Some(1));
    assert_eq!(m.find(&Skeleton::canonical(&TEST_LAYOUT, 34, &[(32, 36), (31, 40)])), Some(41));
    m.bump(41, 2).unwrap();
    assert_eq!(m.compound_count(41), Some(3));
    assert_eq!(m.weight(35, FAMILIES.stats, 31, 34), Some(3));
    assert!(m.is_top_level(41) && !m.is_top_level(40));
    assert_eq!(m.matching(&[(FAMILIES.structure, 31, 35)], &[]), vec![41]); // « army agent » trouve 41 via le groupe
}


#[test]
fn nesting_is_read_from_in_structure() {
    let mut m = base(41); // 31=warm 32=earth 33=believe 34=scientists 36=agent 37=patient
    m.insert_compound(40, Skeleton::canonical(&TEST_LAYOUT, 31, &[(36, 32)]), 1).unwrap();
    m.insert_compound(41, Skeleton::canonical(&TEST_LAYOUT, 33, &[(36, 34), (37, 40)]), 1).unwrap();
    assert!(!m.is_top_level(40) && m.is_top_level(41));
    assert_eq!((m.depth(40), m.depth(41), m.depth(32)), (Some(1), Some(0), None));
}

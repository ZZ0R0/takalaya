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
    for index in 0..20u32 {
        adjacency.entry(Key::new(FAMILIES.stats, 5, 100 - index)).count = index;
    }
    assert!(matches!(adjacency, Adj::Large(_)));
    assert_eq!(adjacency.get(Key::new(FAMILIES.stats, 5, 95)).map(|edge| edge.count), Some(5));
    assert_eq!(adjacency.slice(Key::famrole(FAMILIES.stats, 5)).count(), 20);
    assert_eq!(adjacency.slice(Key::famrole(FAMILIES.stats, 6)).count(), 0);
    adjacency.entry(Key::new(FAMILIES.nature, EST, 22));
    assert_eq!(adjacency.family(FAMILIES.nature).count(), 1);
    adjacency.freeze();
    assert!(matches!(adjacency, Adj::Small(_)));
    let target_node_ids: Vec<u32> = adjacency.slice(Key::famrole(FAMILIES.stats, 5)).map(|(key, _)| key.node).collect();
    assert!(target_node_ids.windows(2).all(|pair| pair[0] < pair[1]));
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

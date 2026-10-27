//! Étape 11 (takalaya V3, `../V3.md`, `../roadmap/11-calques-imbriques.md`) : T11.1 à T11.19.
//! Les tests jouent Cortex : ils résolvent leurs chaînes, puis appellent l'API par ids (D56).
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use rkyv::rancor;
use takalaya::memory::{ArchivedMemory, Key, Layout, Memory, Skeleton};
use takalaya::reserved::KIND;

/// La disposition des mémoires de ce fichier : les familles du remplisseur, le rôle de tête du vocabulaire.
const TEST_LAYOUT: Layout = Layout { families: FAMILIES, kind: KIND };

/// Le rôle de T11.1 : un id au-delà de 2²⁴ = 16 777 216, que l'ancienne clé (`famrole = famille << 24 | rôle`) ne savait pas ranger.
const BIG_ROLE: u32 = 20_000_000;

// ═══════════════════════════════ pas 1 — F6, la clé élargie (D61) ═══════════════════════════════

/// T11.1 — un rôle d'id 20 000 000 : écrire, relire, composer, retrouver, sauver, rouvrir par mmap.
/// Une mémoire CREUSE (`Memory::sparse`) : une base dense de 20 M nœuds coûterait 1,4 Go pour un test.
#[test]
fn t11_01_role_beyond_2_pow_24() {
    let (chat, souris, manger) = (57, 58, 59);
    let mut memory = Memory::sparse(TEST_LAYOUT);
    for node_id in [KIND, chat, souris, manger, BIG_ROLE] {
        memory.touch(node_id);
    }
    // une arête comptée de rôle 20 000 000
    memory.link(chat, FAMILIES.stats, BIG_ROLE, souris, 3).unwrap();
    assert_eq!(memory.weight(chat, FAMILIES.stats, BIG_ROLE, souris), Some(3));
    assert_eq!(memory.links(chat, FAMILIES.stats, BIG_ROLE), vec![(souris, 3)]);
    assert_eq!(memory.sources(souris, FAMILIES.stats, BIG_ROLE), vec![chat]);
    // la famille n'est pas écrasée : rien dans la famille 2, rien sous le rôle 20 000 000 & 0xFF_FFFF (l'ancienne lecture)
    assert_eq!(memory.links_typed(chat, FAMILIES.nature), vec![]);
    assert_eq!(memory.links(chat, FAMILIES.stats, BIG_ROLE & 0x00FF_FFFF), vec![]);
    // un composé dont une partie a ce rôle : hash-consé, retrouvé, apparié
    let compound_node_id = 60;
    memory.touch(compound_node_id);
    let skeleton = Skeleton::canonical(&TEST_LAYOUT, manger, &[(BIG_ROLE, chat)]);
    memory.insert_compound(compound_node_id, skeleton.clone(), 1).unwrap();
    assert_eq!(memory.find(&skeleton), Some(compound_node_id));
    assert_eq!(memory.parts(compound_node_id), vec![(BIG_ROLE, chat)]);
    assert_eq!(memory.matching(&[(FAMILIES.structure, BIG_ROLE, chat)], &[]), vec![compound_node_id]);
    assert_eq!(memory.weight(chat, FAMILIES.stats, BIG_ROLE, manger), Some(1)); // la projection
    // sauver, rouvrir par mmap : la mémoire archivée lit les mêmes valeurs, sans rien reconstruire
    let bytes = rkyv::to_bytes::<rancor::Error>(&memory).unwrap();
    let path = std::env::temp_dir().join("takalaya_t11_01.rkyv");
    std::fs::write(&path, &bytes).unwrap();
    let file = std::fs::File::open(&path).unwrap();
    let mapping = unsafe { memmap2::Mmap::map(&file) }.unwrap();
    let archived = rkyv::access::<ArchivedMemory, rancor::Error>(&mapping[..]).unwrap();
    assert_eq!(archived.weight(chat, FAMILIES.stats, BIG_ROLE, souris), Some(3));
    assert_eq!(archived.links(chat, FAMILIES.stats, BIG_ROLE), vec![(souris, 3), (manger, 1)]); // la projection compte aussi
    assert_eq!(archived.sources(souris, FAMILIES.stats, BIG_ROLE), vec![chat]);
    assert_eq!(archived.find(&skeleton), Some(compound_node_id));
    assert_eq!(archived.parts(compound_node_id), vec![(BIG_ROLE, chat)]);
    assert_eq!(archived.matching(&[(FAMILIES.structure, BIG_ROLE, chat)], &[]), vec![compound_node_id]);
    // et la mémoire désérialisée, de même
    let back = rkyv::from_bytes::<Memory, rancor::Error>(&bytes).unwrap();
    assert_eq!(back.weight(chat, FAMILIES.stats, BIG_ROLE, souris), Some(3));
    assert_eq!(back.find(&skeleton), Some(compound_node_id));
    drop(mapping);
    std::fs::remove_file(&path).ok();
}

/// T11.2 — le tri de la clé élargie : (famille, rôle, cible). Les tranches d'un rôle bas et d'un rôle au-delà de 2²⁴ sont
/// contiguës et disjointes ; une famille ne mélange aucune arête d'une autre ; dans une table promue (plus de 8 arêtes) comme
/// dans une petite.
#[test]
fn t11_02_key_order_and_slices() {
    assert!(Key::new(1, 59, 999) < Key::new(1, BIG_ROLE, 2));
    assert!(Key::new(1, BIG_ROLE, 999) < Key::new(2, 1, 1));
    assert_eq!(Key::new(1, BIG_ROLE, 57).family_role(), (1, BIG_ROLE));
    assert_eq!(Key::famrole(1, BIG_ROLE), (1, BIG_ROLE));
    assert_eq!(Key::new(1, BIG_ROLE, 57).with_node(60), Key::new(1, BIG_ROLE, 60));
    for edge_count in [4u32, 20] {
        let mut memory = Memory::sparse(TEST_LAYOUT);
        let source = 100;
        memory.touch(source);
        for role in [59, BIG_ROLE, 3] {
            memory.touch(role);
        }
        for index in 0..edge_count {
            let target = 200 + index;
            memory.touch(target);
            memory.link(source, FAMILIES.stats, if index % 2 == 0 { 59 } else { BIG_ROLE }, target, 1 + index).unwrap();
            memory.link(source, FAMILIES.nature, 3, target, 1).unwrap();
        }
        let low: Vec<u32> = memory.links(source, FAMILIES.stats, 59).into_iter().map(|(target, _)| target).collect();
        let high: Vec<u32> = memory.links(source, FAMILIES.stats, BIG_ROLE).into_iter().map(|(target, _)| target).collect();
        assert_eq!(low.len() + high.len(), edge_count as usize);
        assert!(low.iter().all(|target| (target - 200) % 2 == 0) && high.iter().all(|target| (target - 200) % 2 == 1));
        assert!(low.windows(2).all(|pair| pair[0] < pair[1]) && high.windows(2).all(|pair| pair[0] < pair[1]));
        let typed = memory.links_typed(source, FAMILIES.stats);
        assert_eq!(typed.len(), edge_count as usize);
        assert!(typed.iter().all(|&(role, _, _)| role == 59 || role == BIG_ROLE));
        assert_eq!(memory.links_typed(source, FAMILIES.nature).len(), edge_count as usize);
        assert_eq!(memory.out_count(source, FAMILIES.stats), (1..=edge_count).sum::<u32>());
    }
}

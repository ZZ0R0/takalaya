//! Étape 11 (takalaya V3, `../V3.md`, `../roadmap/11-calques-imbriques.md`) : T11.1 à T11.19.
//! Les tests jouent Cortex : ils résolvent leurs chaînes, puis appellent l'API par ids (D56).
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use rkyv::rancor;
use takalaya::memory::{ArchivedMemory, Key, Layout, Memory, MemoryError, Skeleton};
use takalaya::reserved::{CALQUE, DANS, KIND};
use takalaya::{NodeId, Takalaya, TakalayaError};

/// La disposition des mémoires de ce fichier : les familles du remplisseur, le rôle de tête du vocabulaire, le rôle d'ancrage (D64).
const TEST_LAYOUT: Layout = Layout { families: FAMILIES, kind: KIND, anchor: DANS };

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

// ═══════════════════════════════ pas 2 — F1 le calque est un nœud, F8 les références (D63, D64, D71) ═══════════════════════════════

/// Le projet de Cortex, en calques : `poc` → `ingestion/dates.py` → `est_date`, `autre` ; `ingestion/vers_takalaya.py` →
/// `ecrire_operation`. Les types sont des notions ordinaires (les schémas viennent au pas 4).
struct Projet {
    t: Takalaya,
    poc: NodeId,
    dates: NodeId,
    est_date: NodeId,
    autre: NodeId,
    vers: NodeId,
    ecrire: NodeId,
    python_fichier: NodeId,
    python_fonction: NodeId,
    variable: NodeId,
}

fn projet() -> Projet {
    let mut t = Takalaya::new("en", FAMILIES);
    let (projet_type, python_fichier, python_fonction, variable) =
        (t.intern("projet").unwrap(), t.intern("python_fichier").unwrap(), t.intern("python_fonction").unwrap(), t.intern("variable").unwrap());
    let poc = t.create_calque(None, projet_type, "poc").unwrap();
    let dates = t.create_calque(Some(poc), python_fichier, "ingestion/dates.py").unwrap();
    let est_date = t.create_calque(Some(dates), python_fonction, "est_date").unwrap();
    let autre = t.create_calque(Some(dates), python_fonction, "autre").unwrap();
    let vers = t.create_calque(Some(poc), python_fichier, "ingestion/vers_takalaya.py").unwrap();
    let ecrire = t.create_calque(Some(vers), python_fonction, "ecrire_operation").unwrap();
    Projet { t, poc, dates, est_date, autre, vers, ecrire, python_fichier, python_fonction, variable }
}

/// T11.3 — projet → fichier → fonction : le parent, le chemin, les membres filtrés par type, la nature `calque`, le nom.
#[test]
fn t11_03_calque_tree() {
    let mut p = projet();
    let forme = p.t.intern("FORME_DATE_node").unwrap();
    p.t.put_in(forme, p.dates, Some(p.variable)).unwrap();
    assert_eq!(p.t.calque_parent(p.est_date), Some(p.dates));
    assert_eq!(p.t.calque_parent(p.dates), Some(p.poc));
    assert_eq!(p.t.calque_parent(p.poc), None);                                    // une racine : la base n'est pas un nœud
    assert_eq!(p.t.calque_path(p.est_date), vec![p.est_date, p.dates, p.poc]);
    assert_eq!(p.t.calque_path(p.poc), vec![p.poc]);
    assert_eq!(p.t.calque_members(p.dates, Some(p.python_fonction)), vec![p.est_date, p.autre]);
    assert_eq!(p.t.calque_members(p.dates, None), vec![p.est_date, p.autre, forme]);
    assert_eq!(p.t.calque_members(p.poc, Some(p.python_fichier)), vec![p.dates, p.vers]);
    assert_eq!(p.t.calque_parent(forme), Some(p.dates));
    assert_eq!(p.t.calque_type(p.est_date), Some(p.python_fonction));
    assert_eq!(p.t.calque_type(forme), Some(p.variable));
    assert!(p.t.is(p.est_date, CALQUE) && !p.t.is(forme, CALQUE));
    assert_eq!(p.t.name(p.est_date), Some("est_date"));                             // le nom est écrit dans la portée du parent
    assert_eq!(p.t.id("est_date"), None);                                           // … pas dans la base
    assert_eq!(p.t.id("poc"), Some(p.poc));                                         // une racine est nommée dans la base
    assert!(p.t.is_in_calque(p.est_date, p.poc) && !p.t.is_in_calque(p.est_date, p.vers));
    // le noyau V3 : des ids réservés à la suite des 55 (D62)
    assert_eq!(p.t.vocabulary_id("dans"), Some(DANS));
    assert_eq!((DANS, CALQUE), (56, 60));
}

/// T11.4 — l'ancrage (D64) : la même ligne dans deux fonctions = deux nœuds ; dans la même, un seul, compté deux fois ; la partie
/// d'ancrage ne se projette pas.
#[test]
fn t11_04_anchor() {
    let mut p = projet();
    let (retour, value, n0) = (p.t.intern("retour").unwrap(), p.t.role("value").unwrap(), p.t.number("0").unwrap());
    let (first, created_first) = p.t.compound_in(p.est_date, retour, &[(value, n0)], 1).unwrap();
    let (second, created_second) = p.t.compound_in(p.autre, retour, &[(value, n0)], 1).unwrap();
    assert!(created_first && created_second && first != second);
    assert_eq!(p.t.compound_in(p.est_date, retour, &[(value, n0)], 1).unwrap(), (first, false));
    assert_eq!(p.t.compound_count(first), Some(2));
    assert_eq!(p.t.parts(first), vec![(DANS, p.est_date), (value, n0)]);          // triées par rôle : DANS = 56 d'abord
    let mut found = p.t.matching(Some(retour), &[(value, n0)], &[], &[]);
    found.sort();
    assert_eq!(found, vec![first, second]);
    assert_eq!(p.t.calque_members(p.est_date, None), vec![first]);
    assert_eq!(p.t.calque_parent(second), Some(p.autre));
    assert_eq!(p.t.weight(n0, value, retour), Some(3));                              // 2 + 1 : la projection des deux
    assert_eq!(p.t.memory().links_typed(p.est_date, FAMILIES.stats), vec![]);        // aucune arête comptée ne part d'un calque
    assert_eq!(p.t.find(retour, &[(value, n0)]), None);                              // sans ancrage, c'est un autre squelette
    let (global, _) = p.t.compound(retour, &[(value, n0)], 1).unwrap();
    assert!(global != first && global != second && p.t.calque_parent(global).is_none());
}

/// T11.5 — F8 : une partie vise un nœud d'un autre calque ; « qui appelle `est_date` ? » se lit dans le miroir, sans parcourir
/// les fichiers.
#[test]
fn t11_05_callers() {
    let mut p = projet();
    let (appel, fonction) = (p.t.intern("appel").unwrap(), p.t.role("fonction").unwrap());
    let (call, _) = p.t.compound_in(p.ecrire, appel, &[(fonction, p.est_date)], 1).unwrap();
    let (local_call, _) = p.t.compound_in(p.autre, appel, &[(fonction, p.est_date)], 1).unwrap();
    assert_eq!(p.t.callers(p.est_date, fonction), vec![(call, Some(p.ecrire)), (local_call, Some(p.autre))]);
    assert_eq!(p.t.callers(p.autre, fonction), vec![]);
    assert!(p.t.is_in_calque(call, p.vers) && !p.t.is_in_calque(call, p.dates));
}

/// T11.6 — les refus : rien n'est alloué, rien n'est écrit.
#[test]
fn t11_06_refusals() {
    let mut p = projet();
    let before = p.t.allocated();
    assert_eq!(p.t.create_calque(Some(999_999), p.python_fichier, "x.py"), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(p.t.create_calque(Some(p.poc), 999_999, "x.py"), Err(TakalayaError::Memory(MemoryError::NENode)));
    let notion = p.t.intern("pas_un_calque").unwrap();
    let before_notion = p.t.allocated();
    assert_eq!(before_notion, before + 1);
    assert_eq!(p.t.create_calque(Some(notion), p.python_fichier, "x.py"), Err(TakalayaError::NotACalque(notion)));
    assert_eq!(p.t.put_in(p.poc, p.est_date, None), Err(TakalayaError::Cycle(p.poc)));
    assert_eq!(p.t.put_in(p.est_date, p.est_date, None), Err(TakalayaError::Cycle(p.est_date)));
    let x = p.t.intern("x").unwrap();
    p.t.put_in(x, p.dates, None).unwrap();
    p.t.put_in(x, p.dates, None).unwrap();                                           // la même appartenance : rien ne change
    assert_eq!(p.t.put_in(x, p.vers, None), Err(TakalayaError::AlreadyInCalque { node: x, calque: p.dates }));
    assert_eq!(p.t.put_in(x, notion, None), Err(TakalayaError::NotACalque(notion)));
    let (retour, value) = (p.t.intern("retour").unwrap(), p.t.role("value").unwrap());
    let after_words = p.t.allocated();
    assert_eq!(p.t.compound_in(notion, retour, &[(value, x)], 1), Err(TakalayaError::NotACalque(notion)));
    assert_eq!(p.t.allocated(), after_words);
    assert_eq!(p.t.calque_members(p.dates, None), vec![p.est_date, p.autre, x]);
}

/// T11.6b — la copie déterministe (étape 9) porte les calques : un nœud sans nom dans la base (un calque nommé dans son parent), les
/// arêtes `dans→` et `type→` (famille nature, autres que `est`), les noms de portée, les composés ancrés.
#[test]
fn t11_06b_snapshot_keeps_calques() {
    let mut p = projet();
    let (retour, value, n0) = (p.t.intern("retour").unwrap(), p.t.role("value").unwrap(), p.t.number("0").unwrap());
    p.t.compound_in(p.est_date, retour, &[(value, n0)], 2).unwrap();
    let path = std::env::temp_dir().join(format!("takalaya_t11_06b_{}.rkyv", std::process::id()));
    p.t.export_snapshot(&path).unwrap();
    let back = Takalaya::import_snapshot(&path).unwrap();
    std::fs::remove_file(&path).ok();
    let poc = back.id("poc").unwrap();
    let names = |t: &Takalaya, ids: Vec<NodeId>| -> Vec<String> { ids.into_iter().map(|id| t.render(id)).collect() };
    let fichier = back.id("python_fichier").unwrap();
    assert_eq!(names(&back, back.calque_members(poc, Some(fichier))), vec!["ingestion/dates.py", "ingestion/vers_takalaya.py"]);
    let dates = back.calque_members(poc, Some(fichier))[0];
    let fonction = back.id("python_fonction").unwrap();
    let est_date = back.calque_members(dates, Some(fonction))[0];
    assert_eq!(back.render(est_date), "est_date");
    assert_eq!(back.calque_path(est_date), vec![est_date, dates, poc]);
    let lines = back.calque_members(est_date, None);
    assert_eq!(lines.len(), 1);
    assert_eq!(back.compound_count(lines[0]), Some(2));
    assert_eq!(back.id("est_date"), None);                                           // toujours un nom de portée, pas de la base
    assert!(back.is(est_date, CALQUE));
}

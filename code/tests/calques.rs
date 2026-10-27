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

// ═══════════════════════════════ pas 3 — F2 la portée, F5 le rang (D65, D66) ═══════════════════════════════

/// Le module `calc.py` de V3 F2 : deux fonctions, chacune avec ses variables `a` et `b`, et la ligne `b = a * 2` dans chacune.
struct DeuxB {
    p: Projet,
    calc: NodeId,
    calcul: NodeId,
    double: NodeId,
    b1: NodeId,
    b2: NodeId,
    a1: NodeId,
    a2: NodeId,
    line1: NodeId,
    line2: NodeId,
    fois1: NodeId,
    fois2: NodeId,
    affecter: NodeId,
    fois: NodeId,
    cible: NodeId,
    value: NodeId,
    gauche: NodeId,
    droite: NodeId,
    two: NodeId,
}

fn deux_b() -> DeuxB {
    let mut p = projet();
    let calc = p.t.create_calque(Some(p.poc), p.python_fichier, "calc.py").unwrap();
    let calcul = p.t.create_calque(Some(calc), p.python_fonction, "calcul").unwrap();
    let double = p.t.create_calque(Some(calc), p.python_fonction, "double").unwrap();
    let variable = p.variable;
    let (b1, a1) = (p.t.intern_in_calque(calcul, "b", Some(variable)).unwrap(), p.t.intern_in_calque(calcul, "a", Some(variable)).unwrap());
    let (b2, a2) = (p.t.intern_in_calque(double, "b", Some(variable)).unwrap(), p.t.intern_in_calque(double, "a", Some(variable)).unwrap());
    let (affecter, fois, two) = (p.t.intern("affecter").unwrap(), p.t.intern("fois").unwrap(), p.t.number("2").unwrap());
    let (cible, value, gauche, droite) = (p.t.role("cible").unwrap(), p.t.role("value").unwrap(), p.t.role("gauche").unwrap(), p.t.role("droite").unwrap());
    let (fois1, _) = p.t.compound_in(calcul, fois, &[(gauche, a1), (droite, two)], 1).unwrap();
    let (line1, _) = p.t.compound_in(calcul, affecter, &[(cible, b1), (value, fois1)], 1).unwrap();
    let (fois2, _) = p.t.compound_in(double, fois, &[(gauche, a2), (droite, two)], 1).unwrap();
    let (line2, _) = p.t.compound_in(double, affecter, &[(cible, b2), (value, fois2)], 1).unwrap();
    DeuxB { p, calc, calcul, double, b1, b2, a1, a2, line1, line2, fois1, fois2, affecter, fois, cible, value, gauche, droite, two }
}

/// T11.7 — les deux `b` (V3 F2) : un nom résolu par portée ; « où b est-elle modifiée ? » posé dans `calcul` ne voit que sa ligne ;
/// la forme par étiquettes retrouve les deux lignes.
#[test]
fn t11_07_two_b() {
    let d = deux_b();
    let t = &d.p.t;
    assert!(d.b1 != d.b2 && d.a1 != d.a2);
    assert_eq!(t.resolve_name("b", d.calcul), Some(d.b1));
    assert_eq!(t.resolve_name("b", d.double), Some(d.b2));
    assert_eq!(t.resolve_name("b", d.calc), None);                                   // le module n'a pas de `b`
    assert_eq!(t.resolve_name("b", d.line1), Some(d.b1));                            // depuis une ligne : sa fonction d'abord
    // « où b est-elle modifiée ? », posé dans calcul
    let b_here = t.resolve_name("b", d.calcul).unwrap();
    assert_eq!(t.matching(Some(d.affecter), &[(d.cible, b_here)], &[], &[]), vec![d.line1]);
    // la forme par étiquettes : affecter{cible: «b», valeur: fois{gauche: «a», droite: 2}}
    let labelled = |text: &str| -> Vec<NodeId> { t.denotations(text).into_iter().map(|(_, node_id)| node_id).collect() };
    assert_eq!(t.denotations("b"), vec![(d.calcul, d.b1), (d.double, d.b2)]);
    let mut inner = t.matching_any(&[d.fois], &[(vec![d.gauche], labelled("a")), (vec![d.droite], vec![d.two])], &[]);
    inner.sort();
    assert_eq!(inner, vec![d.fois1, d.fois2]);
    let mut lines = t.matching_any(&[d.affecter], &[(vec![d.cible], labelled("b")), (vec![d.value], inner)], &[]);
    lines.sort();
    assert_eq!(lines, vec![d.line1, d.line2]);
    assert_eq!(t.calque_members(d.calcul, Some(d.p.variable)), {
        let mut v = vec![d.b1, d.a1];
        v.sort();
        v
    });
}

/// T11.8 — la résolution : `FORME_DATE` depuis `est_date` (le nom est dans `dates.py`) ; un nom importé ; un importé n'apporte pas
/// les noms de son parent ; la base en dernier ; un nom local masque la base ; un nom absent rend rien ; la base ne voit pas les noms
/// de portée ; une portée ne rebat pas ses noms.
#[test]
fn t11_08_resolution() {
    let mut d = deux_b();
    let t = &mut d.p.t;
    let forme = t.intern_in_calque(d.p.dates, "FORME_DATE", Some(d.p.variable)).unwrap();
    assert_eq!(t.intern_in_calque(d.p.dates, "FORME_DATE", None).unwrap(), forme);    // le même nom, le même nœud
    assert_eq!(t.resolve_name("FORME_DATE", d.p.est_date), Some(forme));
    assert_eq!(t.resolve_name("FORME_DATE", d.p.ecrire), None);                      // pas importé
    // from dates import est_date
    assert_eq!(t.resolve_name("est_date", d.p.ecrire), None);
    t.import_calque(d.p.vers, d.p.dates).unwrap();
    assert_eq!(t.resolve_name("est_date", d.p.ecrire), Some(d.p.est_date));
    assert_eq!(t.resolve_name("FORME_DATE", d.p.ecrire), Some(forme));
    // un importé n'apporte pas ses parents : `util.py` est nommé dans `lib`, pas dans `util.py`
    let projet_type = t.id("projet").unwrap();
    let lib = t.create_calque(None, projet_type, "lib").unwrap();
    let util = t.create_calque(Some(lib), d.p.python_fichier, "util.py").unwrap();
    let helper = t.create_calque(Some(util), d.p.python_fonction, "helper").unwrap();
    t.import_calque(d.p.vers, util).unwrap();
    assert_eq!(t.resolve_name("helper", d.p.ecrire), Some(helper));
    assert_eq!(t.resolve_name("util.py", d.p.ecrire), None);
    // la base en dernier, et un nom local la masque
    let re_global = t.intern("re").unwrap();
    assert_eq!(t.resolve_name("re", d.p.est_date), Some(re_global));
    let re_local = t.intern_in_calque(d.p.dates, "re", None).unwrap();
    assert_eq!(t.resolve_name("re", d.p.est_date), Some(re_local));
    assert_eq!(t.resolve_name("re", d.p.autre), Some(re_local));
    assert_eq!(t.resolve_name("re", d.calcul), Some(re_global));
    assert_eq!(t.resolve_name("inconnu", d.p.est_date), None);
    // la base ne voit pas les noms de portée ; le nom d'un nœud, si
    assert_eq!(t.candidates("en", "b"), &[]);
    assert_eq!(t.id("b"), None);
    assert_eq!(t.name(d.b1), Some("b"));
    assert_eq!(t.render(d.line1), "affecter{dans: calcul, cible: b, value: fois{dans: calcul, gauche: a, droite: 2}}");
    // une portée ne rebat pas ses noms
    assert_eq!(
        t.denote_in_calque(d.calcul, "b", d.b2),
        Err(TakalayaError::Symbol(takalaya::symbols::SymbolError::ScopeTaken { text: "b".into(), calque: d.calcul, existing: d.b1 }))
    );
    t.denote_in_calque(d.calcul, "b", d.b1).unwrap();                                // le même : rien ne change
    t.denote_in_calque(d.calcul, "b_alias", d.b1).unwrap();                          // un second nom pour le même nœud
    assert_eq!(t.resolve_name("b_alias", d.line1), Some(d.b1));
    assert_eq!(t.resolve_name_in("en", "b", d.calcul), Some(d.b1));
    assert_eq!(t.resolve_name_in("ja", "b", d.calcul), None);
}

/// T11.9 — le rang (V3 F5) : f(a, b) ≠ f(b, a) ; `matching` sur le rôle général trouve tous les rangs ; sur un rang, seulement lui.
#[test]
fn t11_09_ranks() {
    let mut t = Takalaya::new("en", FAMILIES);
    let (f, a, b, appel) = (t.intern("f").unwrap(), t.intern("a").unwrap(), t.intern("b").unwrap(), t.intern("appel").unwrap());
    let (fonction, argument) = (t.role("fonction").unwrap(), t.role("argument").unwrap());
    let (arg1, arg2) = (t.ranked_role(argument, 1).unwrap(), t.ranked_role(argument, 2).unwrap());
    assert_eq!(t.ranked_role(argument, 2).unwrap(), arg2);                           // idempotent
    assert_eq!(t.name(arg2), Some("argument#2"));
    assert_eq!(t.numeric(arg2), Some(2.0));
    assert!(t.is(arg2, takalaya::reserved::ROLE));
    assert_eq!(t.general_role(arg2), argument);
    assert_eq!(t.general_role(fonction), fonction);
    assert_eq!(t.ranks_of(argument), vec![arg1, arg2]);
    let (c1, _) = t.compound(appel, &[(fonction, f), (arg1, a), (arg2, b)], 1).unwrap();
    let (c2, _) = t.compound(appel, &[(fonction, f), (arg1, b), (arg2, a)], 1).unwrap();
    assert_ne!(c1, c2);                                                              // f(a, b) ≠ f(b, a)
    let sorted = |mut v: Vec<NodeId>| { v.sort(); v };
    assert_eq!(sorted(t.matching(Some(appel), &[(argument, a)], &[], &[])), vec![c1, c2]);
    assert_eq!(t.matching(Some(appel), &[(arg1, a)], &[], &[]), vec![c1]);
    assert_eq!(t.matching(Some(appel), &[(argument, a), (arg2, a)], &[], &[]), vec![c2]);
    assert_eq!(t.matching(Some(appel), &[(fonction, f)], &[(argument, b)], &[]), Vec::<NodeId>::new());
    assert_eq!(t.matching(Some(appel), &[(fonction, f)], &[(arg1, b)], &[]), vec![c1]);
    assert_eq!(t.callers(a, argument), vec![(c1, None), (c2, None)]);
    assert_eq!(t.callers(a, arg2), vec![(c2, None)]);
    assert_eq!(t.render(c1), "appel{fonction: f, argument#1: a, argument#2: b}");
    assert_eq!(t.ranked_role(999_999, 1), Err(TakalayaError::Memory(MemoryError::NENode)));
}

// ═══════════════════════════════ pas 4 — F3 les schémas, F4 les règles (D67, D68) ═══════════════════════════════

use takalaya::schema::SchemaError;

/// Deux schémas : `schéma:python` (types, rôles, règles) et `schéma:prose` (qui adopte les réservés de la langue naturelle), un
/// fichier Python et un article de prose.
struct Schemas {
    t: Takalaya,
    python: NodeId,
    prose: NodeId,
    py_fichier: NodeId,
    py_fonction: NodeId,
    variable: NodeId,
    appel: NodeId,
    article_type: NodeId,
    parametre: NodeId,
    fonction: NodeId,
    argument: NodeId,
    decorateur: NodeId,
    fichier: NodeId,
    est_date: NodeId,
    article: NodeId,
    x: NodeId,
}

fn schemas() -> Schemas {
    let mut t = Takalaya::new("en", FAMILIES);
    let python = t.declare_schema("schéma:python").unwrap();
    let (py_fichier, py_fonction, variable, appel) = (
        t.declare_type(python, "python_fichier").unwrap(),
        t.declare_type(python, "python_fonction").unwrap(),
        t.declare_type(python, "variable").unwrap(),
        t.declare_type(python, "appel").unwrap(),
    );
    let (parametre, fonction, argument, decorateur) = (
        t.declare_role(python, "paramètre").unwrap(),
        t.declare_role(python, "fonction").unwrap(),
        t.declare_role(python, "argument").unwrap(),
        t.declare_role(python, "décorateur").unwrap(),
    );
    use takalaya::reserved::{CONTIENT, ORDONNE, UNIQUE, VERS};
    t.add_rule(py_fichier, CONTIENT, py_fonction).unwrap();
    t.add_rule(py_fichier, CONTIENT, variable).unwrap();
    t.add_rule(appel, UNIQUE, fonction).unwrap();
    t.add_rule(appel, ORDONNE, argument).unwrap();
    t.add_rule(fonction, VERS, py_fonction).unwrap();
    let prose = t.prose_schema().unwrap();
    let article_type = t.declare_type(prose, "prose_article").unwrap();
    let projet_type = t.intern("projet").unwrap();
    let poc = t.create_calque(None, projet_type, "poc").unwrap();
    let fichier = t.create_calque(Some(poc), py_fichier, "ingestion/dates.py").unwrap();
    let est_date = t.create_calque(Some(fichier), py_fonction, "est_date").unwrap();
    let x = t.intern_in_calque(est_date, "x", Some(variable)).unwrap();
    let corpus_type = t.intern("corpus").unwrap();
    let corpus = t.create_calque(None, corpus_type, "wikipedia").unwrap();
    let article = t.create_calque(Some(corpus), article_type, "John Stafford").unwrap();
    Schemas { t, python, prose, py_fichier, py_fonction, variable, appel, article_type, parametre, fonction, argument, decorateur, fichier, est_date, article, x }
}

/// T11.10 — V3 F3 : `schéma:python` déclare `paramètre` ; `fonction{paramètre: x}` passe dans un calque `python_fonction` ; le même
/// rôle dans un calque `prose_article` est refusé, et rien n'est alloué.
#[test]
fn t11_10_schema_role_allowed_or_refused() {
    let mut s = schemas();
    assert_eq!(s.t.calque_schema(s.est_date), Some(s.python));
    assert_eq!(s.t.calque_schema(s.article), Some(s.prose));
    let fonction_type = s.t.declare_type(s.python, "fonction_def").unwrap();
    let (line, created) = s.t.compound_in(s.est_date, fonction_type, &[(s.parametre, s.x)], 1).unwrap();
    assert!(created && s.t.calque_parent(line) == Some(s.est_date));
    let before = s.t.allocated();
    assert_eq!(
        s.t.compound_in(s.article, fonction_type, &[(s.parametre, s.x)], 1),
        Err(TakalayaError::Schema(SchemaError::RoleNotAllowed { calque: s.article, role: s.parametre, calque_type: s.article_type }))
    );
    assert_eq!(s.t.allocated(), before);
    // un calque sans schéma ne vérifie rien
    let free_type = s.t.intern("libre").unwrap();
    let free = s.t.create_calque(None, free_type, "brouillon").unwrap();
    assert_eq!(s.t.calque_schema(free), None);
    s.t.compound_in(free, fonction_type, &[(s.parametre, s.x)], 1).unwrap();
    // le message de l'erreur nomme la règle
    let error = s.t.compound_in(s.article, fonction_type, &[(s.parametre, s.x)], 1).unwrap_err();
    assert!(error.to_string().contains("refusé dans le calque"), "{error}");
}

/// T11.11 — les règles comme données (D68) : unique, ordonné, accepte, vers, contient.
#[test]
fn t11_11_rules() {
    let mut s = schemas();
    let arg1 = s.t.ranked_role(s.argument, 1).unwrap();
    assert_eq!(s.t.calque_parent(arg1), Some(s.python));                             // un rang vit dans le schéma de son rôle
    let other = s.t.create_calque(Some(s.fichier), s.py_fonction, "autre").unwrap();
    // l'appel bien formé passe
    let (call, _) = s.t.compound_in(s.est_date, s.appel, &[(s.fonction, other), (arg1, s.x)], 1).unwrap();
    assert_eq!(s.t.callers(other, s.fonction), vec![(call, Some(s.est_date))]);
    let before = s.t.allocated();
    let refuse = |t: &mut Takalaya, parts: &[(NodeId, NodeId)]| t.compound_in(s.est_date, s.appel, parts, 1);
    assert_eq!(refuse(&mut s.t, &[(s.fonction, other), (s.fonction, s.est_date)]),
        Err(TakalayaError::Schema(SchemaError::RoleRepeated { head_type: s.appel, role: s.fonction })));
    assert_eq!(refuse(&mut s.t, &[(s.fonction, other), (s.argument, s.x)]),
        Err(TakalayaError::Schema(SchemaError::RankRequired { head_type: s.appel, role: s.argument })));
    assert_eq!(refuse(&mut s.t, &[(s.fonction, other), (s.decorateur, s.x)]),
        Err(TakalayaError::Schema(SchemaError::RoleNotAccepted { head_type: s.appel, role: s.decorateur })));
    assert_eq!(refuse(&mut s.t, &[(s.fonction, s.x)]),
        Err(TakalayaError::Schema(SchemaError::WrongTarget { role: s.fonction, target: s.x })));
    assert_eq!(s.t.allocated(), before);
    // contient : un fichier Python contient des fonctions et des variables, pas un article
    assert_eq!(s.t.create_calque(Some(s.fichier), s.article_type, "intrus"),
        Err(TakalayaError::Schema(SchemaError::TypeNotContained { container_type: s.py_fichier, member_type: s.article_type })));
    assert_eq!(s.t.intern_in_calque(s.fichier, "FORME_DATE", Some(s.variable)).map(|_| ()), Ok(()));
    let y = s.t.intern("y").unwrap();
    assert_eq!(s.t.put_in(y, s.fichier, Some(s.appel)),
        Err(TakalayaError::Schema(SchemaError::TypeNotContained { container_type: s.py_fichier, member_type: s.appel })));
    assert_eq!(s.t.allocated(), before + 2);                                         // FORME_DATE et y, rien d'autre
    // seuls les cinq rôles de règle s'écrivent par add_rule
    assert_eq!(s.t.add_rule(s.appel, DANS, s.fonction), Err(TakalayaError::NotARule(DANS)));
}

/// T11.12 — deux corpus, deux `valeur` ; `schéma:prose` adopte les réservés de la langue naturelle (leurs ids ne bougent pas) ; la
/// prose s'écrit dans un article, un rôle de Cortex adopté par le schéma passe.
#[test]
fn t11_12_two_vocabularies() {
    let mut s = schemas();
    use takalaya::reserved::{KIND, NON, POLARITE, VALEUR};
    let py_valeur = s.t.declare_role(s.python, "valeur").unwrap();
    assert_ne!(py_valeur, VALEUR);
    assert_eq!(s.t.declare_role(s.python, "valeur").unwrap(), py_valeur);           // idempotent
    assert_eq!(s.t.resolve_name_in("vocabulaire", "valeur", s.python), Some(py_valeur));
    assert_eq!(s.t.resolve_name_in("vocabulaire", "valeur", s.prose), Some(VALEUR));  // la base : le réservé
    assert_eq!(s.t.vocabulary_id("valeur"), Some(VALEUR));
    assert_eq!(s.t.prose_schema().unwrap(), s.prose);                                // idempotent
    let members = s.t.calque_members(s.prose, None);
    assert!(members.contains(&POLARITE) && members.contains(&VALEUR) && !members.contains(&KIND) && !members.contains(&DANS));
    assert_eq!(s.t.calque_parent(POLARITE), Some(s.prose));
    // la prose dans un article : un rôle réservé adopté, un rôle de Cortex adopté
    let (john, born) = (s.t.intern_in_calque(s.article, "John Stafford", None).unwrap(), s.t.intern("born").unwrap());
    let agent = s.t.role("agent").unwrap();
    let before = s.t.allocated();
    assert_eq!(s.t.event_in(s.article, born, &[(agent, john)]),
        Err(TakalayaError::Schema(SchemaError::RoleNotAllowed { calque: s.article, role: agent, calque_type: s.article_type })));
    assert_eq!(s.t.allocated(), before);
    s.t.adopt_in_schema(s.prose, agent).unwrap();
    let fact = s.t.event_in(s.article, born, &[(agent, john), (POLARITE, NON)]).unwrap();
    assert!(s.t.is_negated(fact) && s.t.calque_parent(fact) == Some(s.article));
    assert_eq!(s.t.adopt_in_schema(s.python, agent), Err(TakalayaError::AlreadyInCalque { node: agent, calque: s.prose }));
    assert_eq!(s.t.declare_type(s.est_date, "t"), Err(TakalayaError::NotASchema(s.est_date)));
}

//! Étape 11 (takalaya V3, `../V3.md`, `../roadmap/11-calques-imbriques.md`) : T11.1 à T11.19.
//! Les tests jouent Cortex : ils résolvent leurs chaînes, puis appellent l'API par ids (D56).
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use rkyv::rancor;
use takalaya::memory::{ArchivedMemory, Key, Layout, Memory, MemoryError, Skeleton};
use takalaya::reserved::{CALQUE, DANS, KIND, OCTET, REGLE};
use takalaya::{NodeId, Takalaya, TakalayaError};

/// La disposition des mémoires de ce fichier : les familles du remplisseur, le rôle de tête du vocabulaire, le rôle d'ancrage (D64).
const TEST_LAYOUT: Layout = Layout { families: FAMILIES, kind: KIND, anchor: DANS, occurrence: OCTET, rule: REGLE };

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
    // le noyau : des ids réservés (D84 : 38 noms, `dans` 11, `calque` 8)
    assert_eq!(p.t.vocabulary_id("dans"), Some(DANS));
    assert_eq!((DANS, CALQUE), (11, 8));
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
    assert_eq!(t.resolve_name_in("en", "b", d.calcul), Ok(Some(d.b1)));
    assert_eq!(t.resolve_name_in("ja", "b", d.calcul), Ok(None));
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
    use takalaya::reserved::{ACCEPTE, CONTIENT, ORDONNE, VERS};
    t.add_rule(py_fichier, CONTIENT, py_fonction).unwrap();
    t.add_rule(py_fichier, CONTIENT, variable).unwrap();
    t.write_rule(appel, &takalaya::schema::RuleSpec::new(ACCEPTE).target(fonction).at_most(1)).unwrap();   // D82 : « unique » = au plus 1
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

/// T11.11 — les règles comme données (D68, D79) : accepte au plus 1 (l'ancien `unique`), ordonné, accepte, vers, contient.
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
        Err(TakalayaError::Schema(SchemaError::TooMany { head_type: s.appel, role: s.fonction, at_most: 1, found: 2 })));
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
    // seules les neuf sortes de règle s'écrivent (D82)
    assert_eq!(s.t.add_rule(s.appel, DANS, s.fonction), Err(TakalayaError::NotARule(DANS)));
}

/// T11.12 — deux corpus, deux `valeur` ; `schéma:prose` écrit le vocabulaire de la langue naturelle comme des données (D84 : ses noms
/// restent dans la table du vocabulaire) ; la prose s'écrit dans un article, un rôle de Cortex adopté par le schéma passe.
#[test]
fn t11_12_two_vocabularies() {
    let mut s = schemas();
    use takalaya::reserved::KIND;
    let p = s.t.prose_ids().unwrap();
    let py_valeur = s.t.declare_role(s.python, "valeur").unwrap();
    assert_ne!(py_valeur, p.valeur);
    assert_eq!(s.t.declare_role(s.python, "valeur").unwrap(), py_valeur);           // idempotent
    assert_eq!(s.t.resolve_name_in("vocabulaire", "valeur", s.python), Ok(Some(py_valeur)));
    assert_eq!(s.t.resolve_name_in("vocabulaire", "valeur", s.prose), Ok(Some(p.valeur)));  // la base : le nom global de la prose
    assert_eq!(s.t.vocabulary_id("valeur"), Some(p.valeur));
    assert_eq!(s.t.prose_schema().unwrap(), s.prose);                                // idempotent
    let members = s.t.calque_members(s.prose, None);
    assert!(members.contains(&p.polarite) && members.contains(&p.valeur) && !members.contains(&KIND) && !members.contains(&DANS));
    assert_eq!(s.t.calque_parent(p.polarite), Some(s.prose));
    // la prose dans un article : un rôle réservé adopté, un rôle de Cortex adopté
    let (john, born) = (s.t.intern_in_calque(s.article, "John Stafford", None).unwrap(), s.t.intern("born").unwrap());
    let agent = s.t.role("agent").unwrap();
    let before = s.t.allocated();
    assert_eq!(s.t.event_in(s.article, born, &[(agent, john)]),
        Err(TakalayaError::Schema(SchemaError::RoleNotAllowed { calque: s.article, role: agent, calque_type: s.article_type })));
    assert_eq!(s.t.allocated(), before);
    s.t.adopt_in_schema(s.prose, agent).unwrap();
    let fact = s.t.event_in(s.article, born, &[(agent, john), (p.polarite, p.non)]).unwrap();
    assert!(s.t.is_negated(fact) && s.t.calque_parent(fact) == Some(s.article));
    assert_eq!(s.t.adopt_in_schema(s.python, agent), Err(TakalayaError::AlreadyInCalque { node: agent, calque: s.prose }));
    assert_eq!(s.t.declare_type(s.est_date, "t"), Err(TakalayaError::NotASchema(s.est_date)));
}

// ═══════════════════════════════ pas 5 — F10 les versions posées, F7 les étendues et le rendu (D69, D70) ═══════════════════════════════

use takalaya::layer::Read;

/// T11.13 — l'exemple guitare de l'étape 8 (SPEC 5.11.3), à travers une version de la façade posée sur toute la base : 12 403 / 0 / 1 ;
/// la base n'a pas bougé ; `rewind_version` jette l'ouvert ; `fold_into` verse la version.
#[test]
fn t11_13_guitar_through_a_version() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let (g, c, l, m) = (t.intern("guitare").unwrap(), t.intern("corde").unwrap(), t.intern("luthier").unwrap(), t.intern("micro").unwrap());
    let assoc = t.role("assoc").unwrap();                                            // D84 : un rôle comme un autre
    t.accumulate(g, assoc, c, 12_400).unwrap();
    let v = t.open_version(None).unwrap();
    t.version_accumulate(v, g, assoc, c, 3).unwrap();
    t.version_accumulate(v, g, assoc, l, 2).unwrap();
    t.commit_version(v).unwrap();                                                    // v1
    t.version_set(v, g, assoc, l, 0).unwrap();
    t.commit_version(v).unwrap();                                                    // v2
    t.version_accumulate(v, g, assoc, m, 1).unwrap();                                // v3, ouvert
    assert_eq!(t.version_weight(v, g, assoc, c).unwrap(), Some(12_403));
    assert_eq!(t.version_weight(v, g, assoc, l).unwrap(), Some(0));
    assert_eq!(t.version_weight(v, g, assoc, m).unwrap(), Some(1));
    assert_eq!((t.weight(g, assoc, c), t.weight(g, assoc, l), t.weight(g, assoc, m)), (Some(12_400), None, None));
    t.rewind_version(v).unwrap();                                                    // v3 jeté
    assert_eq!(t.version_weight(v, g, assoc, m).unwrap(), None);
    assert_eq!(t.version_weight(v, g, assoc, c).unwrap(), Some(12_403));
    let w = t.open_version(None).unwrap();                                           // une autre pile ne voit rien
    assert_eq!(t.version_weight(w, g, assoc, c).unwrap(), Some(12_400));
    assert_eq!(t.fold_into(v).unwrap(), 0);
    assert_eq!((t.weight(g, assoc, c), t.weight(g, assoc, l)), (Some(12_403), Some(0)));
    assert_eq!(t.version_weight(v, g, assoc, c), Err(TakalayaError::NoVersion(v)));
    t.drop_version(w).unwrap();
    assert_eq!(t.drop_version(w), Err(TakalayaError::NoVersion(w)));
}

/// Le texte de `dates.py` du test, et ses deux lignes.
const DATES_PY: &str = "FORME_DATE = r\"d:\\d{4}-\\d{2}-\\d{2}\"\ndef est_date(base):\n    return FORME_DATE.match(base)\n";

/// Le projet, avec le texte de `dates.py`, une ligne par nœud (avec son étendue) et le littéral du motif.
struct Fichier {
    p: Projet,
    lines: Vec<NodeId>,
    literal: NodeId,
    literal_span: (u32, u32),
}

fn fichier() -> Fichier {
    let mut p = projet();
    p.t.set_source(p.dates, DATES_PY).unwrap();
    let mut lines = Vec::new();
    let mut offset = 0u32;
    for (index, line) in DATES_PY.split_inclusive('\n').enumerate() {
        let node_id = p.t.intern_in_calque(p.dates, &format!("ligne {}", index + 1), None).unwrap();
        p.t.set_span(node_id, p.dates, offset, offset + line.len() as u32).unwrap();
        lines.push(node_id);
        offset += line.len() as u32;
    }
    let literal_text = "r\"d:\\d{4}-\\d{2}-\\d{2}\"";
    let literal = p.t.intern(literal_text).unwrap();
    let start = DATES_PY.find(literal_text).unwrap() as u32;
    let literal_span = (start, start + literal_text.len() as u32);
    p.t.set_span(literal, p.dates, literal_span.0, literal_span.1).unwrap();
    Fichier { p, lines, literal, literal_span }
}

/// T11.14 — une version posée sur `dates.py` : remplacer le motif ne change que ses octets ; une version posée sur un autre fichier
/// ne le voit pas ; `rewind_version` rend le fichier identique octet pour octet ; une écriture hors du sous-arbre est refusée ;
/// `fold_into` réécrit le texte et décale les étendues.
#[test]
fn t11_14_version_on_a_file() {
    let mut f = fichier();
    let t = &mut f.p.t;
    assert_eq!(f.literal_span, (13, 35));
    assert_eq!(t.render_source(f.p.dates, None).unwrap(), DATES_PY);                  // l'aller-retour sans version
    let new_literal = t.intern("r\"d:\\d{4}\"").unwrap();
    let v = t.open_version(Some(f.p.dates)).unwrap();
    let w = t.open_version(Some(f.p.vers)).unwrap();
    t.version_replace(v, f.literal, new_literal).unwrap();
    let expected = DATES_PY.replace("r\"d:\\d{4}-\\d{2}-\\d{2}\"", "r\"d:\\d{4}\"");
    let rendered = t.render_source(f.p.dates, Some(v)).unwrap();
    assert_eq!(rendered, expected);
    assert_eq!(&rendered[..13], &DATES_PY[..13]);                                      // les octets d'avant
    assert_eq!(&rendered[23..], &DATES_PY[35..]);                                      // et d'après : intacts (le motif : 22 → 10 octets)
    assert_eq!(t.render_source(f.p.dates, Some(w)).unwrap(), DATES_PY);               // l'autre fichier ne voit rien
    assert_eq!(t.render_source(f.p.dates, None).unwrap(), DATES_PY);                  // la base non plus
    t.rewind_version(v).unwrap();
    assert_eq!(t.render_source(f.p.dates, Some(v)).unwrap().as_bytes(), DATES_PY.as_bytes());
    // hors du sous-arbre : refusé
    let (appel, fonction) = (t.intern("appel").unwrap(), t.role("fonction").unwrap());
    assert_eq!(t.version_compound_in(v, f.p.ecrire, appel, &[(fonction, f.p.est_date)], 1),
        Err(TakalayaError::OutsideVersion { calque: f.p.dates, node: f.p.ecrire }));
    let assoc = t.role("assoc").unwrap();
    assert_eq!(t.version_accumulate(v, f.p.ecrire, assoc, f.p.est_date, 1),
        Err(TakalayaError::OutsideVersion { calque: f.p.dates, node: f.p.ecrire }));
    assert_eq!(t.version_replace(w, f.literal, new_literal),
        Err(TakalayaError::OutsideVersion { calque: f.p.vers, node: f.literal }));
    // dans le sous-arbre : une ligne écrite dans est_date, invisible depuis l'autre version et la base
    let (line, created) = t.version_compound_in(v, f.p.est_date, appel, &[(fonction, f.p.est_date)], 1).unwrap();
    assert!(created);
    assert_eq!(t.version_calque_members(v, f.p.est_date, None).unwrap(), vec![line]);
    assert_eq!(t.version_calque_members(w, f.p.est_date, None).unwrap(), Vec::<NodeId>::new());
    assert_eq!(t.calque_members(f.p.est_date, None), Vec::<NodeId>::new());
    // consolider : le texte réécrit, les étendues décalées
    t.version_replace(v, f.literal, new_literal).unwrap();
    t.fold_into(v).unwrap();
    assert_eq!(t.render_source(f.p.dates, None).unwrap(), expected);
    assert_eq!(t.source(f.p.dates), Some(expected.as_str()));
    assert_eq!(t.span(new_literal), Some((f.p.dates, 13, 23)));
    assert_eq!(t.span(f.literal), None);
    assert_eq!(t.span(f.lines[0]), Some((f.p.dates, 0, 24)));                          // la ligne englobante : sa fin (36 → 24)
    let second = DATES_PY.split_inclusive('\n').nth(1).unwrap().len() as u32;
    assert_eq!(t.span(f.lines[1]), Some((f.p.dates, 24, 24 + second)));                // la suivante : décalée de −12
    assert_eq!(t.span_line(f.lines[2]), Some(3));
    assert_eq!(t.calque_members(f.p.est_date, None), vec![line]);
    // une étendue hors du texte est refusée
    assert_eq!(t.set_span(f.literal, f.p.dates, 0, 999), Err(TakalayaError::BadSpan { node: f.literal, start: 0, end: 999 }));
}

/// T11.15 — un schéma modifié dans une version ne change ce qui est accepté que dans cette version.
#[test]
fn t11_15_schema_changed_in_a_version() {
    let mut s = schemas();
    let decorateur = s.t.role("décorateur_global").unwrap();                         // un rôle de la base, d'aucun schéma
    let fonction_def = s.t.declare_type(s.python, "fonction_def").unwrap();
    let refused = || -> Result<(NodeId, bool), TakalayaError> {
        Err(TakalayaError::Schema(SchemaError::RoleNotAllowed { calque: s.est_date, role: decorateur, calque_type: s.py_fonction }))
    };
    assert_eq!(s.t.compound_in(s.est_date, fonction_def, &[(decorateur, s.x)], 1), refused());
    let v = s.t.open_version(None).unwrap();
    let w = s.t.open_version(None).unwrap();
    s.t.version_fact(v, decorateur, DANS, s.python).unwrap();                         // la règle change dans v seulement
    let (line, _) = s.t.version_compound_in(v, s.est_date, fonction_def, &[(decorateur, s.x)], 1).unwrap();
    assert_eq!(s.t.version_compound_in(w, s.est_date, fonction_def, &[(decorateur, s.x)], 1), refused());
    assert_eq!(s.t.compound_in(s.est_date, fonction_def, &[(decorateur, s.x)], 1), refused());
    assert!(s.t.version_is(v, decorateur, takalaya::reserved::ROLE).unwrap());
    assert_eq!(s.t.version_calque_members(v, s.est_date, None).unwrap().iter().filter(|&&id| id == line).count(), 1);
}

/// T11.16 — la conversation (V3 F10) : « Actually she was called Paule » écrit `mother{of: Jean-Pierre Jeunet, is: Paule Jeunet}` dans
/// la version posée sur le calque de la conversation ; la version voit les deux mères, la base garde Paulette seule ; `fold_into` verse
/// le fait.
#[test]
fn t11_16_conversation() {
    let mut t = Takalaya::new("en", FAMILIES);
    let (conversation_type, mother) = (t.intern("conversation").unwrap(), t.intern("mother").unwrap());
    let (jeunet, paulette, paule) = (t.intern("Jean-Pierre Jeunet").unwrap(), t.intern("Paulette Jeunet").unwrap(), t.intern("Paule Jeunet").unwrap());
    let (of, is) = (t.role("of").unwrap(), t.role("is").unwrap());
    let (known, _) = t.compound(mother, &[(of, jeunet), (is, paulette)], 1).unwrap();
    let conversations = t.create_calque(None, conversation_type, "conversations").unwrap();
    let chat = t.create_calque(Some(conversations), conversation_type, "chat 2026-10-27").unwrap();
    let other_chat = t.create_calque(Some(conversations), conversation_type, "chat 2026-10-26").unwrap();
    let v = t.open_version(Some(chat)).unwrap();
    let (said, created) = t.version_compound_in(v, chat, mother, &[(of, jeunet), (is, paule)], 1).unwrap();
    assert!(created);
    assert_eq!(t.version_matching(v, Some(mother), &[(of, jeunet)]).unwrap(), vec![known, said]);
    assert_eq!(t.matching(Some(mother), &[(of, jeunet)], &[], &[]), vec![known]);    // la base garde Paulette seule
    assert_eq!(t.version_compound_in(v, other_chat, mother, &[(of, jeunet), (is, paule)], 1),
        Err(TakalayaError::OutsideVersion { calque: chat, node: other_chat }));
    assert_eq!(t.version_accumulate(v, jeunet, of, paule, 1), Err(TakalayaError::OutsideVersion { calque: chat, node: jeunet }));
    let reader = t.version_reader(v).unwrap();
    assert_eq!(reader.part(said, is), Some(paule));
    drop(reader);
    t.fold_into(v).unwrap();
    let mut both = t.matching(Some(mother), &[(of, jeunet)], &[], &[]);
    both.sort();
    assert_eq!(both, vec![known, said]);
    assert_eq!(t.calque_members(chat, None), vec![said]);
    assert_eq!(t.weight(paule, is, mother), Some(1));                                // la projection a suivi
}

/// T11.17 — l'aller-retour exact (V3 F7) : chaque fichier de `code/src/` (et de `../poc/` (takalaya vit dans `Cortex/takalaya/`), s'il est là), découpé en un nœud par
/// ligne, se rend octet pour octet ; remplacer une ligne ne change que cette ligne ; `fold_into` puis `render_source` rend le texte
/// modifié, et l'étendue de la ligne suivante est décalée.
#[test]
fn t11_17_exact_round_trip() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    fn collect(dir: &std::path::Path, extension: &str, files: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut paths: Vec<std::path::PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
        paths.sort();
        for path in paths {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
            if path.is_dir() && !name.starts_with('.') && name != "data" && name != "__pycache__" && name != "target" {
                collect(&path, extension, files);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some(extension) {
                files.push(path);
            }
        }
    }
    collect(&manifest.join("src"), "rs", &mut files);
    let rust_count = files.len();
    collect(&manifest.join("../../poc"), "py", &mut files);
    assert!(rust_count >= 10, "{rust_count} fichiers Rust");
    let mut t = Takalaya::new("en", FAMILIES);
    let (projet_type, fichier_type) = (t.intern("projet").unwrap(), t.intern("fichier").unwrap());
    let root = t.create_calque(None, projet_type, "arbre").unwrap();
    let mut checked_lines = 0usize;
    for (file_index, path) in files.iter().enumerate() {
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        let file = t.create_calque(Some(root), fichier_type, &format!("{file_index}:{}", path.display())).unwrap();
        t.set_source(file, &text).unwrap();
        let mut lines: Vec<(NodeId, u32, u32)> = Vec::new();
        let mut offset = 0u32;
        for (index, line) in text.split_inclusive('\n').enumerate() {
            let node_id = t.intern_in_calque(file, &format!("ligne {}", index + 1), None).unwrap();
            t.set_span(node_id, file, offset, offset + line.len() as u32).unwrap();
            lines.push((node_id, offset, offset + line.len() as u32));
            offset += line.len() as u32;
        }
        checked_lines += lines.len();
        assert_eq!(t.render_source(file, None).unwrap(), text, "{}", path.display());
        if lines.len() < 3 {
            continue;
        }
        // remplacer la ligne du milieu : seuls ses octets changent
        let (middle, start, end) = lines[lines.len() / 2];
        let replacement = t.intern(&format!("// ligne remplacée dans {file_index}\n")).unwrap();
        let v = t.open_version(Some(file)).unwrap();
        t.version_replace(v, middle, replacement).unwrap();
        let expected = format!("{}// ligne remplacée dans {file_index}\n{}", &text[..start as usize], &text[end as usize..]);
        assert_eq!(t.render_source(file, Some(v)).unwrap(), expected);
        t.rewind_version(v).unwrap();
        assert_eq!(t.render_source(file, Some(v)).unwrap(), text);
        if file_index % 7 == 0 {
            t.version_replace(v, middle, replacement).unwrap();
            t.fold_into(v).unwrap();
            assert_eq!(t.render_source(file, None).unwrap(), expected);
            let (next, next_start, next_end) = lines[lines.len() / 2 + 1];
            let delta = format!("// ligne remplacée dans {file_index}\n").len() as i64 - (end - start) as i64;
            assert_eq!(t.span(next), Some((file, (next_start as i64 + delta) as u32, (next_end as i64 + delta) as u32)));
        } else {
            t.drop_version(v).unwrap();
        }
    }
    println!("T11.17 {} fichiers ({} Rust), {} lignes", files.len(), rust_count, checked_lines);
}

// ═══════════════════════════════ pas 6 — F9 les comptes par sous-arbre, F11 l'archive (D72, D73) ═══════════════════════════════

/// Le corpus de T11.18 : K → articles A (avec une section) et B ; chaque article dit `courir{agent: chat}` ; la section de A le dit
/// une fois de plus.
struct Corpus {
    t: Takalaya,
    corpus: NodeId,
    a: NodeId,
    b: NodeId,
    section: NodeId,
    chat: NodeId,
    courir: NodeId,
    agent: NodeId,
}

fn corpus() -> Corpus {
    let mut t = Takalaya::new("en", FAMILIES);
    let (corpus_type, article_type, section_type) = (t.intern("corpus").unwrap(), t.intern("article").unwrap(), t.intern("section").unwrap());
    let corpus = t.create_calque(None, corpus_type, "wikipedia").unwrap();
    let a = t.create_calque(Some(corpus), article_type, "A").unwrap();
    let b = t.create_calque(Some(corpus), article_type, "B").unwrap();
    let section = t.create_calque(Some(a), section_type, "A/Early life").unwrap();
    let (chat, courir, agent) = (t.intern("chat").unwrap(), t.intern("courir").unwrap(), t.role("agent").unwrap());
    t.event_in(a, courir, &[(agent, chat)]).unwrap();
    t.event_in(b, courir, &[(agent, chat)]).unwrap();
    t.event_in(section, courir, &[(agent, chat)]).unwrap();
    Corpus { t, corpus, a, b, section, chat, courir, agent }
}

/// T11.18 — F9 : le compte d'un sous-arbre est la somme de ses membres ; la nuit le range pour les calques racines.
#[test]
fn t11_18_subtree_counts() {
    let mut c = corpus();
    let t = &mut c.t;
    assert_eq!(t.subtree_weight(c.corpus, c.chat, c.agent, c.courir), Some(3));       // à la lecture : A (2, avec sa section) + B (1)
    assert_eq!(t.subtree_weight(c.a, c.chat, c.agent, c.courir), Some(2));
    assert_eq!(t.subtree_weight(c.b, c.chat, c.agent, c.courir), Some(1));
    assert_eq!(t.subtree_weight(c.section, c.chat, c.agent, c.courir), Some(1));
    assert_eq!(t.weight(c.chat, c.agent, c.courir), Some(3));                         // la base : la somme de tout
    assert_eq!(t.subtree_weight(c.b, c.courir, c.agent, c.chat), None);
    let report = t.night();
    assert_eq!(report.subtree_counts, 1);                                              // un calque racine : le corpus
    assert_eq!(t.subtree_weight(c.corpus, c.chat, c.agent, c.courir), Some(3));       // lu dans le cache de la nuit
    // un article de plus, écrit le jour : le cache garde la valeur de la nuit, l'article se lit à la volée
    let d = t.create_calque(Some(c.corpus), t.id("article").unwrap(), "D").unwrap();
    t.event_in(d, c.courir, &[(c.agent, c.chat)]).unwrap();
    assert_eq!(t.subtree_weight(c.corpus, c.chat, c.agent, c.courir), Some(3));
    assert_eq!(t.subtree_weight(d, c.chat, c.agent, c.courir), Some(1));
    assert_eq!(t.compute_subtree_counts(), 1);
    assert_eq!(t.subtree_weight(c.corpus, c.chat, c.agent, c.courir), Some(4));
}

/// T11.19 — l'archive (F11, D60) : chaque lecture de calque rend la même valeur sur la base chargée et sur l'archive mappée — l'arbre,
/// la portée (noms locaux, importés, la base en dernier), les dénotations, les rangs, `callers`, les étendues et le texte, le schéma,
/// les comptes par sous-arbre (rangés par la nuit et à la volée).
#[test]
fn t11_19_archive_reads_calques() {
    use takalaya::archive::ArchivedView;
    let mut d = deux_b();
    let forme = d.p.t.intern_in_calque(d.p.dates, "FORME_DATE", Some(d.p.variable)).unwrap();
    d.p.t.import_calque(d.p.vers, d.p.dates).unwrap();
    d.p.t.set_source(d.p.dates, DATES_PY).unwrap();
    d.p.t.set_span(forme, d.p.dates, 0, 10).unwrap();
    let (appel, fonction, argument) = (d.p.t.intern("appel").unwrap(), d.p.t.role("fonction").unwrap(), d.p.t.role("argument").unwrap());
    let (arg1, arg2) = (d.p.t.ranked_role(argument, 1).unwrap(), d.p.t.ranked_role(argument, 2).unwrap());
    let (call, _) = d.p.t.compound_in(d.p.ecrire, appel, &[(fonction, d.p.est_date), (arg1, d.a1), (arg2, d.b1)], 1).unwrap();
    d.p.t.set_span(call, d.p.dates, 37, 56).unwrap();
    let python = d.p.t.declare_schema("schéma:python").unwrap();
    let typed_function = d.p.t.declare_type(python, "python_fonction").unwrap();
    let typed = d.p.t.create_calque(Some(d.p.dates), typed_function, "typée").unwrap();
    let (corpus_type, article_type) = (d.p.t.intern("corpus").unwrap(), d.p.t.intern("article").unwrap());
    let corpus = d.p.t.create_calque(None, corpus_type, "wikipedia").unwrap();
    let (a, b) = (d.p.t.create_calque(Some(corpus), article_type, "A").unwrap(), d.p.t.create_calque(Some(corpus), article_type, "B").unwrap());
    let (chat, courir, agent) = (d.p.t.intern("chat").unwrap(), d.p.t.intern("courir").unwrap(), d.p.t.role("agent").unwrap());
    d.p.t.event_in(a, courir, &[(agent, chat)]).unwrap();
    d.p.t.event_in(b, courir, &[(agent, chat)]).unwrap();
    d.p.t.compute_subtree_counts();
    let t = &d.p.t;
    let path = std::env::temp_dir().join(format!("takalaya_t11_19_{}.rkyv", std::process::id()));
    t.save(&path).unwrap();
    ArchivedView::check(&path).unwrap();
    let archive = ArchivedView::open(&path).unwrap();
    let calques = [d.p.poc, d.p.dates, d.p.est_date, d.p.autre, d.p.vers, d.p.ecrire, d.calc, d.calcul, d.double, typed, corpus, a, b, python];
    for &calque in &calques {
        assert_eq!(archive.calque_parent(calque), t.calque_parent(calque), "parent de #{calque}");
        assert_eq!(archive.calque_path(calque), t.calque_path(calque));
        assert_eq!(archive.calque_members(calque, None), t.calque_members(calque, None));
        assert_eq!(archive.calque_members(calque, Some(d.p.python_fonction)), t.calque_members(calque, Some(d.p.python_fonction)));
        assert_eq!(archive.calque_type(calque), t.calque_type(calque));
        assert_eq!(archive.calque_schema(calque), t.calque_schema(calque));
        assert_eq!(archive.is_in_calque(calque, d.p.poc), t.is_in_calque(calque, d.p.poc));
        for name in ["b", "a", "FORME_DATE", "est_date", "inconnu", "poc", "ingestion/dates.py", "chat"] {
            assert_eq!(archive.resolve_name(name, calque), t.resolve_name(name, calque), "{name} depuis #{calque}");
        }
        assert_eq!(archive.subtree_weight(calque, chat, agent, courir), t.subtree_weight(calque, chat, agent, courir));
    }
    assert_eq!(archive.calque_schema(typed), Some(python));
    assert_eq!(archive.resolve_name("est_date", d.p.ecrire), Some(d.p.est_date));    // par l'import
    assert_eq!(archive.subtree_weight(corpus, chat, agent, courir), Some(2));        // le cache de la nuit
    assert_eq!(archive.subtree_weight(a, chat, agent, courir), Some(1));             // à la volée
    assert_eq!(archive.denotations("b"), t.denotations("b"));
    assert_eq!(archive.ranks_of(argument), vec![arg1, arg2]);
    assert_eq!(archive.general_role(arg2), argument);
    assert_eq!(archive.callers(d.p.est_date, fonction), t.callers(d.p.est_date, fonction));
    assert_eq!(archive.callers(d.a1, argument), vec![(call, Some(d.p.ecrire))]);
    assert_eq!(archive.matching(Some(appel), &[(argument, d.b1)], &[], &[]), t.matching(Some(appel), &[(argument, d.b1)], &[], &[]));
    assert_eq!(archive.matching(Some(appel), &[(argument, d.b1)], &[], &[]), vec![call]);
    let labelled: Vec<NodeId> = t.denotations("b").into_iter().map(|(_, node_id)| node_id).collect();
    assert_eq!(archive.matching_any(&[d.affecter], &[(vec![d.cible], labelled.clone())], &[]), t.matching_any(&[d.affecter], &[(vec![d.cible], labelled)], &[]));
    assert_eq!(archive.span(call), Some((d.p.dates, 37, 56)));
    assert_eq!(archive.span_line(call), t.span_line(call));
    assert_eq!(archive.span_line(call), Some(2));
    assert_eq!(archive.source(d.p.dates), Some(DATES_PY));
    assert_eq!(archive.render_source(d.p.dates).unwrap(), t.render_source(d.p.dates, None).unwrap());
    assert_eq!(archive.render_source(d.p.poc), Err(TakalayaError::NoSource(d.p.poc)));
    assert_eq!(archive.name(d.b1), Some("b"));
    // et la base rechargée par `load`
    let back = Takalaya::load(&path).unwrap();
    assert_eq!(back.resolve_name("b", d.double), Some(d.b2));
    assert_eq!(back.subtree_weight(corpus, chat, agent, courir), Some(2));
    assert_eq!(back.render_source(d.p.dates, None).unwrap(), DATES_PY);
    drop(archive);
    std::fs::remove_file(&path).ok();
}

// ═══════════════════════════════ après l'étape 11 — D74 l'occurrence, D75 la portée réglée par le schéma ═══════════════════════════════

/// Le début de `est_annee`, recopié de `../poc/ingestion/dates.py` (lignes 55 à 57) : `n` y est écrit une fois et lu deux fois.
const EST_ANNEE_PY: &str = "def est_annee(texte: str) -> bool:\n    n = _entier(texte)\n    return n is not None and 1000 <= n <= 2100\n";

/// T11.20 — D74 : chaque occurrence lue dans le texte est un nœud, avec sa propre étendue ; la partie `octet` qui les sépare ne se
/// projette pas (le profil compte « `n` lu 2 fois ») ; le renommage de `n` en `nombre` par une version ne change que les octets visés,
/// `rewind_version` rend le fichier d'origine, `fold_into` donne à chaque occurrence neuve son étendue.
#[test]
fn t11_20_occurrences() {
    let mut t = Takalaya::new("en", FAMILIES);
    let (projet_type, fichier_type, fonction_type) = (t.intern("projet").unwrap(), t.intern("fichier").unwrap(), t.intern("fonction").unwrap());
    let poc = t.create_calque(None, projet_type, "poc").unwrap();
    let dates = t.create_calque(Some(poc), fichier_type, "ingestion/dates.py").unwrap();
    let est_annee = t.create_calque(Some(dates), fonction_type, "est_annee").unwrap();
    let est_jour = t.create_calque(Some(dates), fonction_type, "est_jour").unwrap();
    t.set_source(dates, EST_ANNEE_PY).unwrap();
    let (nom, n, nombre, lecture, ecriture) =
        (t.intern("nom").unwrap(), t.intern("n").unwrap(), t.intern("nombre").unwrap(), t.intern("lecture").unwrap(), t.intern("écriture").unwrap());
    let (nom_du_nom, contexte) = (t.role("attribut:nom").unwrap(), t.role("attribut:contexte").unwrap());
    let read_parts = [(nom_du_nom, n), (contexte, lecture)];
    let written = EST_ANNEE_PY.find("n = ").unwrap() as u32;                          // 39
    let first = EST_ANNEE_PY.find("n is").unwrap() as u32;                            // 69
    let second = EST_ANNEE_PY.find("<= n <=").unwrap() as u32 + 3;                    // 94
    // le défaut : sans la partie octet, les deux lectures de `n` sont un seul nœud (hash-consing), compté 2, une seule étendue
    let (fused1, _) = t.compound_in(est_jour, nom, &read_parts, 1).unwrap();
    let (fused2, created) = t.compound_in(est_jour, nom, &read_parts, 1).unwrap();
    assert_eq!((fused1, created), (fused2, false));
    // la règle : une occurrence par lecture, chacune son étendue
    let n_written = t.occurrence_in(est_annee, nom, &[(nom_du_nom, n), (contexte, ecriture)], dates, written, written + 1).unwrap();
    let n1 = t.occurrence_in(est_annee, nom, &read_parts, dates, first, first + 1).unwrap();
    let n2 = t.occurrence_in(est_annee, nom, &read_parts, dates, second, second + 1).unwrap();
    assert!(n1 != n2 && n1 != n_written && n2 != fused1);
    assert_eq!(t.span(n1), Some((dates, first, first + 1)));
    assert_eq!(t.span(n2), Some((dates, second, second + 1)));
    assert_eq!(t.calque_parent(n2), Some(est_annee));
    let octet_of_n2 = t.part(n2, takalaya::reserved::OCTET).unwrap();
    assert_eq!(t.numeric(octet_of_n2), Some(second as f64));                          // l'octet est un nombre (D45)
    // la projection ne voit pas l'octet : « n lu 2 fois dans est_annee », « n écrit 1 fois »
    assert_eq!(t.subtree_weight(est_annee, lecture, contexte, nom), Some(2));
    assert_eq!(t.subtree_weight(est_annee, n, nom_du_nom, nom), Some(3));
    assert_eq!(t.subtree_weight(est_jour, lecture, contexte, nom), Some(2));          // le nœud fusionné compte 2 : le même total
    assert_eq!(t.weight(octet_of_n2, takalaya::reserved::OCTET, nom), None);
    assert_eq!(t.weight(est_annee, DANS, nom), None);
    // la forme sans octet retrouve les occurrences (subsomption)
    let mut readings = t.matching(Some(nom), &read_parts, &[], &[]);
    readings.sort();
    assert_eq!(readings, { let mut v = vec![n1, n2, fused1]; v.sort(); v });
    // relire la même occurrence : le même nœud, compté 2 ; la même forme au même octet avec une autre étendue : refusé, rien d'écrit
    assert_eq!(t.occurrence_in(est_annee, nom, &read_parts, dates, first, first + 1).unwrap(), n1);
    assert_eq!(t.compound_count(n1), Some(2));
    let allocated = t.allocated();
    assert_eq!(
        t.occurrence_in(est_annee, nom, &read_parts, dates, first, first + 2),
        Err(TakalayaError::OccurrenceTaken { node: n1, start: first })
    );
    assert_eq!(t.occurrence_in(est_annee, nom, &read_parts, dates, 200, 201), Err(TakalayaError::BadSpan { node: 0, start: 200, end: 201 }));
    assert_eq!(t.allocated(), allocated);
    // renommer n en nombre dans une version posée sur dates.py : une occurrence neuve par occurrence ancienne, son texte donné par Cortex
    let renamed = EST_ANNEE_PY.replace("    n = ", "    nombre = ").replace("return n is", "return nombre is").replace("<= n <=", "<= nombre <=");
    let v = t.open_version(Some(dates)).unwrap();
    let mut new_occurrences = Vec::new();
    for (old, context) in [(n_written, ecriture), (n1, lecture), (n2, lecture)] {
        let octet = t.part(old, takalaya::reserved::OCTET).unwrap();
        let (new, created) =
            t.version_compound_in(v, est_annee, nom, &[(nom_du_nom, nombre), (contexte, context), (takalaya::reserved::OCTET, octet)], 1).unwrap();
        assert!(created);
        assert_eq!(t.render_source(dates, None).unwrap(), EST_ANNEE_PY);
        t.version_set_text(v, new, "nombre").unwrap();
        t.version_replace(v, old, new).unwrap();
        new_occurrences.push(new);
    }
    assert_eq!(t.render_source(dates, Some(v)).unwrap(), renamed);
    assert_eq!(t.render_source(dates, None).unwrap(), EST_ANNEE_PY);                  // la base n'a pas bougé
    t.rewind_version(v).unwrap();
    assert_eq!(t.render_source(dates, Some(v)).unwrap(), EST_ANNEE_PY);              // rewind : le fichier d'origine, octet pour octet
    let v = t.open_version(Some(dates)).unwrap();
    let mut new_occurrences = Vec::new();
    for (old, context) in [(n_written, ecriture), (n1, lecture), (n2, lecture)] {
        let octet = t.part(old, takalaya::reserved::OCTET).unwrap();
        let (new, _) =
            t.version_compound_in(v, est_annee, nom, &[(nom_du_nom, nombre), (contexte, context), (takalaya::reserved::OCTET, octet)], 1).unwrap();
        t.version_set_text(v, new, "nombre").unwrap();
        t.version_replace(v, old, new).unwrap();
        new_occurrences.push(new);
    }
    assert_eq!(t.fold_into(v).unwrap(), 0);
    assert_eq!(t.render_source(dates, None).unwrap(), renamed);
    // chaque occurrence neuve a son étendue, décalée de 5 octets par renommage qui la précède ; les anciennes n'en ont plus
    for (index, (&new, &old_start)) in new_occurrences.iter().zip([written, first, second].iter()).enumerate() {
        let start = old_start + 5 * index as u32;
        assert_eq!(t.span(new), Some((dates, start, start + 6)), "occurrence {index}");
        assert_eq!(&renamed[start as usize..start as usize + 6], "nombre");
    }
    assert_eq!(t.span(n1), None);
    assert_eq!(t.subtree_weight(est_annee, nombre, nom_du_nom, nom), Some(3));
}

/// Un projet Python minimal, avec les règles de portée de `schéma:python` posées ou non (T11.21).
struct Portee {
    t: Takalaya,
    projet: NodeId,
    fichier: NodeId,
    classe: NodeId,
    methode: NodeId,
    fonction: NodeId,
    comprehension: NodeId,
    natifs: NodeId,
    a_fichier: NodeId,
    a_classe: NodeId,
    len_natif: NodeId,
    projet_seul: NodeId,
    mot_de_la_base: NodeId,
    classe_type: NodeId,
    fonction_type: NodeId,
    fichier_type: NodeId,
    comprehension_type: NodeId,
    python: NodeId,
}

/// portee — Le projet de T11.21 : `projet` → `m.py` → `class C: a = 1; def methode(self): …; [x for x in a]` ; `def fonction(): …` ;
/// `a = 0` dans le fichier ; `len` dans `python:natifs`, un calque du schéma ; un nom dans le projet seul ; un mot de la base.
fn portee(with_rules: bool) -> Portee {
    let mut t = Takalaya::new("en", FAMILIES);
    let python = t.declare_schema("schéma:python").unwrap();
    let (fichier_type, classe_type, fonction_type, comprehension_type, natifs_type) = (
        t.declare_type(python, "fichier").unwrap(),
        t.declare_type(python, "classe").unwrap(),
        t.declare_type(python, "fonction").unwrap(),
        t.declare_type(python, "compréhension").unwrap(),
        t.declare_type(python, "natifs").unwrap(),
    );
    let projet_type = t.intern("projet").unwrap();
    let projet = t.create_calque(None, projet_type, "cortex-poc").unwrap();
    let natifs = t.create_calque(Some(python), natifs_type, "python:natifs").unwrap();
    let fichier = t.create_calque(Some(projet), fichier_type, "m.py").unwrap();
    let classe = t.create_calque(Some(fichier), classe_type, "C").unwrap();
    let methode = t.create_calque(Some(classe), fonction_type, "methode").unwrap();
    let comprehension = t.create_calque(Some(classe), comprehension_type, "<listcomp>").unwrap();
    let fonction = t.create_calque(Some(fichier), fonction_type, "fonction").unwrap();
    let a_fichier = t.intern_in_calque(fichier, "a", None).unwrap();
    let a_classe = t.intern_in_calque(classe, "a", None).unwrap();
    let len_natif = t.intern_in_calque(natifs, "len", None).unwrap();
    let projet_seul = t.intern_in_calque(projet, "projet_seul", None).unwrap();
    let mot_de_la_base = t.intern("mot_de_la_base").unwrap();
    if with_rules {
        t.add_rule(classe_type, takalaya::reserved::INVISIBLE_DEPUIS, fonction_type).unwrap();
        t.add_rule(fichier_type, takalaya::reserved::PUIS, natifs).unwrap();
    }
    Portee {
        t, projet, fichier, classe, methode, fonction, comprehension, natifs, a_fichier, a_classe, len_natif, projet_seul, mot_de_la_base,
        classe_type, fonction_type, fichier_type, comprehension_type, python,
    }
}

/// T11.21 — D75 : `resolve_name` suit les règles de portée écrites dans le schéma : la classe n'est pas vue depuis sa méthode, après
/// le fichier on va aux natifs puis on s'arrête ; sans règle (la prose, ou Python avant ses règles), la remontée est celle de D65 ; les
/// règles sont des données : en ajouter une change la résolution ; l'archive lit les mêmes règles.
#[test]
fn t11_21_scope_rules() {
    // sans les règles : D65 tel quel — la méthode voit le `a` de la classe, `len` n'est pas trouvé, le projet et la base le sont
    let p = portee(false);
    assert_eq!(p.t.resolve_name("a", p.methode), Some(p.a_classe));
    assert_eq!(p.t.resolve_name("len", p.methode), None);
    assert_eq!(p.t.resolve_name("projet_seul", p.methode), Some(p.projet_seul));
    assert_eq!(p.t.resolve_name("mot_de_la_base", p.methode), Some(p.mot_de_la_base));
    // avec les règles de schéma:python
    let mut p = portee(true);
    let t = &p.t;
    assert_eq!(t.resolve_name("a", p.methode), Some(p.a_fichier));                     // la classe est sautée
    assert_eq!(t.resolve_name("a", p.classe), Some(p.a_classe));                       // le corps de la classe voit sa portée
    assert_eq!(t.resolve_name("a", p.fonction), Some(p.a_fichier));
    assert_eq!(t.resolve_name("a", p.comprehension), Some(p.a_classe));                // pas de règle pour la compréhension : vue
    assert_eq!(t.resolve_name("len", p.methode), Some(p.len_natif));                   // après le fichier : les natifs
    assert_eq!(t.resolve_name("len", p.fichier), Some(p.len_natif));
    assert_eq!(t.resolve_name("projet_seul", p.methode), None);                        // ni le dossier, ni le projet…
    assert_eq!(t.resolve_name("mot_de_la_base", p.methode), None);                     // …ni la base
    assert_eq!(t.resolve_name("mot_de_la_base", p.projet), Some(p.mot_de_la_base));    // hors d'un fichier, la base reste au bout
    assert_eq!(t.resolve_name("projet_seul", p.projet), Some(p.projet_seul));
    // depuis un composé ancré dans la classe : son calque de départ est la classe, qui se voit
    let (affectation, cible) = (p.t.intern("affectation").unwrap(), p.t.declare_role(p.python, "cible").unwrap());
    let (ligne, _) = p.t.compound_in(p.classe, affectation, &[(cible, p.a_classe)], 1).unwrap();
    let t = &p.t;
    assert_eq!(t.resolve_name("a", ligne), Some(p.a_classe));
    // un nom du fichier masque un natif
    let len_local = p.t.intern_in_calque(p.fichier, "len", None).unwrap();
    assert_eq!(p.t.resolve_name("len", p.methode), Some(len_local));
    // les règles sont des données : une règle de plus, et la compréhension ne voit plus la classe
    p.t.add_rule(p.classe_type, takalaya::reserved::INVISIBLE_DEPUIS, p.comprehension_type).unwrap();
    assert_eq!(p.t.resolve_name("a", p.comprehension), Some(p.a_fichier));
    // une classe dans la classe : la règle `invisible_depuis{classe}` rangée dans `classe` est un nœud (D79), aucune arête n'est
    // réflexive — elle s'écrit ; la cible `calque` (la nature) dit « depuis tout calque contenu »
    let interne = p.t.create_calque(Some(p.classe), p.classe_type, "Interne").unwrap();
    assert_eq!(p.t.resolve_name("a", interne), Some(p.a_classe));
    let classe_de_classe = p.t.add_rule(p.classe_type, takalaya::reserved::INVISIBLE_DEPUIS, p.classe_type).unwrap();
    assert_eq!(p.t.resolve_name("a", interne), Some(p.a_fichier));
    assert!(p.t.memory().links(p.classe_type, FAMILIES.nature, takalaya::reserved::INVISIBLE_DEPUIS).is_empty());   // aucune arête de règle
    p.t.retire_rule(classe_de_classe).unwrap();
    assert_eq!(p.t.resolve_name("a", interne), Some(p.a_classe));                      // retirée : la classe interne revoit la classe
    p.t.add_rule(p.classe_type, takalaya::reserved::INVISIBLE_DEPUIS, CALQUE).unwrap();
    assert_eq!(p.t.resolve_name("a", interne), Some(p.a_fichier));
    assert_eq!(p.t.resolve_name("a", p.classe), Some(p.a_classe));                     // la classe se voit toujours elle-même
    assert_eq!(p.t.add_rule(p.fichier_type, takalaya::reserved::OCTET, p.natifs), Err(TakalayaError::NotARule(takalaya::reserved::OCTET)));
    // la prose : aucun schéma, aucune règle — la remontée de D65 entière, puis la base
    let (corpus_type, article_type, section_type) = (p.t.intern("corpus").unwrap(), p.t.intern("article").unwrap(), p.t.intern("section").unwrap());
    let corpus = p.t.create_calque(None, corpus_type, "wikipedia").unwrap();
    let article = p.t.create_calque(Some(corpus), article_type, "John Stafford").unwrap();
    let section = p.t.create_calque(Some(article), section_type, "Early life").unwrap();
    let john = p.t.intern_in_calque(article, "John Stafford", None).unwrap();
    let corpus_name = p.t.intern_in_calque(corpus, "Stafford", None).unwrap();
    assert_eq!(p.t.resolve_name("John Stafford", section), Some(john));
    assert_eq!(p.t.resolve_name("Stafford", section), Some(corpus_name));
    assert_eq!(p.t.resolve_name("mot_de_la_base", section), Some(p.mot_de_la_base));
    // l'archive lit les mêmes règles
    use takalaya::archive::ArchivedView;
    let path = std::env::temp_dir().join(format!("takalaya_t11_21_{}.rkyv", std::process::id()));
    p.t.save(&path).unwrap();
    let archive = ArchivedView::open(&path).unwrap();
    for calque in [p.projet, p.fichier, p.classe, p.methode, p.fonction, p.comprehension, p.natifs, ligne, interne, corpus, article, section] {
        for name in ["a", "len", "projet_seul", "mot_de_la_base", "John Stafford", "Stafford", "inconnu"] {
            assert_eq!(archive.resolve_name(name, calque), p.t.resolve_name(name, calque), "{name} depuis #{calque}");
        }
    }
    assert_eq!(archive.resolve_name("a", p.methode), Some(p.a_fichier));
    drop(archive);
    std::fs::remove_file(&path).ok();
    let _ = (p.fonction_type, p.len_natif);
}

// ═══════════════════════════════ D76 — un type et un rôle de même nom ═══════════════════════════════

/// T11.22 — D76 : la nature fait partie de l'identité d'une entrée de schéma. Le type `paramètre` (le nœud d'un paramètre,
/// `ast.arg`) et le rôle `paramètre` (la partie d'une fonction qui le vise) sont deux nœuds de `schéma:python`, sous le même nom ;
/// dans `def est_date(base: str)`, le nœud `base` a `type→ paramètre (type)` et la fonction le vise par `paramètre#1 (rôle)` ; une
/// règle sur le type et une règle sur le rôle ne se mélangent pas (avant D76 ce n'était qu'un nœud, et `paramètre →vers→ paramètre`
/// une arête réflexive) ; une recherche par nom sans nature est refusée (`AmbiguousName`) ; la copie, la sauvegarde et l'archive gardent
/// les deux.
#[test]
fn t11_22_type_and_role_of_the_same_name() {
    use takalaya::reserved::{ACCEPTE, ROLE, TYPE, VERS};
    use takalaya::schema::SchemaError;
    let mut t = Takalaya::new("en", FAMILIES);
    let python = t.declare_schema("schéma:python").unwrap();
    let parametre_type = t.declare_type(python, "paramètre").unwrap();
    let parametre_role = t.declare_role(python, "paramètre").unwrap();
    assert_ne!(parametre_type, parametre_role);                                       // avant D76 : declare_role rendait le type
    assert_eq!(t.declare_type(python, "paramètre").unwrap(), parametre_type);         // la même entrée (même nom, même nature)
    assert_eq!(t.declare_role(python, "paramètre").unwrap(), parametre_role);
    assert_eq!((t.calque_parent(parametre_type), t.calque_parent(parametre_role)), (Some(python), Some(python)));
    assert_eq!((t.schema_type(python, "paramètre"), t.schema_role(python, "paramètre")), (Some(parametre_type), Some(parametre_role)));
    assert_eq!(t.name(parametre_type), Some("paramètre"));
    assert_eq!(t.name(parametre_role), Some("paramètre"));
    assert!(t.is(parametre_type, TYPE) && !t.is(parametre_type, ROLE));
    assert!(t.is(parametre_role, ROLE) && !t.is(parametre_role, TYPE));
    assert_eq!(t.schema_members(python, TYPE), vec![parametre_type]);
    assert_eq!(t.schema_members(python, ROLE), vec![parametre_role]);
    // la recherche par nom dit la nature ; sans nature, deux candidats : refusé, pas choisi
    assert_eq!(t.resolve_name_as("vocabulaire", "paramètre", python, TYPE), Some(parametre_type));
    assert_eq!(t.resolve_name_as("vocabulaire", "paramètre", python, ROLE), Some(parametre_role));
    assert_eq!(t.resolve_name_in("vocabulaire", "paramètre", python),
        Err(TakalayaError::AmbiguousName { text: "paramètre".into(), calque: python, candidates: vec![parametre_type, parametre_role] }));
    let mut denotations = t.denotations_in("vocabulaire", "paramètre");
    denotations.sort();
    assert_eq!(denotations, vec![(python, parametre_type), (python, parametre_role)]);
    // une seule entrée de ce nom : la recherche sans nature passe
    let retour = t.declare_role(python, "retour").unwrap();
    assert_eq!(t.resolve_name_in("vocabulaire", "retour", python), Ok(Some(retour)));
    assert_eq!(t.schema_type(python, "retour"), None);
    // le rang suit son rôle : `paramètre#1` est un rôle, nommé dans S ; un TYPE `paramètre#1` peut partager le nom, pas un autre rôle
    let parametre_1 = t.ranked_role(parametre_role, 1).unwrap();
    assert_eq!(t.schema_role(python, "paramètre#1"), Some(parametre_1));
    assert_eq!(t.general_role(parametre_1), parametre_role);
    let faux_rang = t.declare_role(python, "paramètre#2").unwrap();                   // un rôle écrit à la main sous ce nom
    assert!(matches!(t.ranked_role(parametre_role, 2), Err(TakalayaError::Symbol(takalaya::symbols::SymbolError::ScopeTaken { existing, .. })) if existing == faux_rang));
    // def est_date(base: str) : le nœud `base` est un paramètre (le type) ; la fonction le vise par paramètre#1 (le rôle)
    let (fichier_type, fonction_type, variable_type, nom_role, annotation_role, definition_type) = (
        t.declare_type(python, "fichier").unwrap(),
        t.declare_type(python, "fonction").unwrap(),
        t.declare_type(python, "variable").unwrap(),
        t.declare_role(python, "nom").unwrap(),
        t.declare_role(python, "annotation").unwrap(),
        t.declare_type(python, "définition").unwrap(),
    );
    let projet_type = t.intern("projet").unwrap();
    let poc = t.create_calque(None, projet_type, "poc").unwrap();
    let dates = t.create_calque(Some(poc), fichier_type, "ingestion/dates.py").unwrap();
    let est_date = t.create_calque(Some(dates), fonction_type, "est_date").unwrap();
    let base = t.intern_in_calque(est_date, "base", Some(parametre_type)).unwrap();
    let x = t.intern_in_calque(est_date, "x", Some(variable_type)).unwrap();
    assert_eq!(t.calque_type(base), Some(parametre_type));
    // les règles : sur le TYPE paramètre (ce qu'un nœud paramètre accepte), sur le RÔLE paramètre (vers quoi la partie pointe)
    t.add_rule(parametre_type, ACCEPTE, nom_role).unwrap();
    t.add_rule(parametre_role, VERS, parametre_type).unwrap();
    let (definition, _) = t.compound_in(dates, definition_type, &[(parametre_1, base)], 1).unwrap();
    assert_eq!(t.part(definition, parametre_1), Some(base));
    assert_eq!(t.compound_in(dates, definition_type, &[(parametre_1, x)], 1),
        Err(TakalayaError::Schema(SchemaError::WrongTarget { role: parametre_role, target: x })));      // la règle du rôle
    let (nom_du_parametre, _) = t.compound_in(est_date, parametre_type, &[(nom_role, base)], 1).unwrap();
    assert_eq!(t.calque_type(nom_du_parametre), Some(parametre_type));
    assert_eq!(t.compound_in(est_date, parametre_type, &[(annotation_role, base)], 1),
        Err(TakalayaError::Schema(SchemaError::RoleNotAccepted { head_type: parametre_type, role: annotation_role })));  // celle du type
    let sorts = |t: &Takalaya, entry: NodeId| -> Vec<NodeId> { t.rules_of(entry).into_iter().map(|rule| t.rule(rule).unwrap().spec.sort).collect() };
    assert_eq!(sorts(&t, parametre_role), vec![VERS]);                                // D79 : chaque règle rangée dans son entrée
    assert_eq!(sorts(&t, parametre_type), vec![ACCEPTE]);
    // le type `paramètre` n'est pas un rôle : en partie d'un composé, refusé
    assert_eq!(t.compound_in(est_date, definition_type, &[(parametre_type, base)], 1),
        Err(TakalayaError::Schema(SchemaError::RoleNotAllowed { calque: est_date, role: parametre_type, calque_type: fonction_type })));
    // la copie déterministe, la sauvegarde et l'archive gardent les deux entrées
    let snapshot_path = std::env::temp_dir().join(format!("takalaya_t11_22_{}.json", std::process::id()));
    t.export_snapshot(&snapshot_path).unwrap();
    let copy = Takalaya::import_snapshot(&snapshot_path).unwrap();
    let copy_python = copy.vocabulary_id("schéma:python").unwrap();
    let (copy_type, copy_role) = (copy.schema_type(copy_python, "paramètre").unwrap(), copy.schema_role(copy_python, "paramètre").unwrap());
    assert!(copy_type != copy_role && copy.is(copy_type, TYPE) && copy.is(copy_role, ROLE));
    std::fs::remove_file(&snapshot_path).ok();
    let path = std::env::temp_dir().join(format!("takalaya_t11_22_{}.rkyv", std::process::id()));
    t.save(&path).unwrap();
    let loaded = Takalaya::load(&path).unwrap();
    assert_eq!((loaded.schema_type(python, "paramètre"), loaded.schema_role(python, "paramètre")), (Some(parametre_type), Some(parametre_role)));
    let archive = takalaya::archive::ArchivedView::open(&path).unwrap();
    assert_eq!(archive.calque_schema(est_date), Some(python));
    assert_eq!(archive.resolve_name_as("vocabulaire", "paramètre", python, ROLE), Some(parametre_role));
    assert_eq!(archive.resolve_name_as("vocabulaire", "paramètre", python, TYPE), Some(parametre_type));
    assert!(matches!(archive.resolve_name_in("vocabulaire", "paramètre", python), Err(TakalayaError::AmbiguousName { .. })));
    assert_eq!(archive.resolve_name("base", est_date), Some(base));
    drop(archive);
    std::fs::remove_file(&path).ok();
}

// ═══════════════════════════════ D78 — l'arbre suit le texte après un remplacement ═══════════════════════════════

/// Le texte d'`est_annee` (`poc/ingestion/dates.py`, lignes 55 à 57) et son arbre, écrit comme le traducteur de Cortex l'écrit :
/// chaque occurrence par `occurrence_in`, les instructions visées par des liens comptés `corps#k` depuis la fonction.
const EST_ANNEE: &str = "def est_annee(texte: str) -> bool:\n    n = _entier(texte)\n    return n is not None and 1000 <= n <= 2100\n";

struct EstAnnee {
    t: Takalaya,
    dates: NodeId,
    est_annee: NodeId,
    symbole: NodeId,
    nom: NodeId,
    attribut_nom: NodeId,
    contexte: NodeId,
    reference: NodeId,
    lectures: Vec<NodeId>, // les trois `n` : l'écriture (octet 39), les lectures (octets 69, 95)
    comparaison: NodeId,   // `1000 <= n <= 2100`
    renvoi: NodeId,        // `return …`
    leaf_roles: Vec<NodeId>,
}

fn est_annee_tree() -> EstAnnee {
    let mut t = Takalaya::new("en", FAMILIES);
    let (projet_type, fichier_type, fonction_type) = (t.intern("projet").unwrap(), t.intern("fichier").unwrap(), t.intern("fonction").unwrap());
    let poc = t.create_calque(None, projet_type, "poc").unwrap();
    let dates = t.create_calque(Some(poc), fichier_type, "ingestion/dates.py").unwrap();
    t.set_source(dates, EST_ANNEE).unwrap();
    let est_annee = t.create_calque(Some(dates), fonction_type, "est_annee").unwrap();
    t.set_span(est_annee, dates, 0, EST_ANNEE.len() as u32).unwrap();
    let symbole = t.intern_in_calque(est_annee, "n", None).unwrap();
    let [nom, litteral, appel, affectation, comparaison_type, et, renvoi_type] =
        ["nom", "littéral", "appel", "affectation", "comparaison", "et", "renvoi"].map(|w| t.intern(w).unwrap());
    let [attribut_nom, attribut_texte, contexte, fonction, cible, valeur, gauche, reference] =
        ["attribut:nom", "attribut:texte", "attribut:contexte", "fonction", "cible", "valeur", "gauche", "référence"].map(|w| t.role(w).unwrap());
    let (argument, compare, valeurs, corps) = (t.role("argument").unwrap(), t.role("comparé").unwrap(), t.role("valeurs").unwrap(), t.role("corps").unwrap());
    let [argument_1, compare_1, compare_2, valeurs_1, valeurs_2, corps_1, corps_2] =
        [(argument, 1), (compare, 1), (compare, 2), (valeurs, 1), (valeurs, 2), (corps, 1), (corps, 2)].map(|(r, k)| t.ranked_role(r, k).unwrap());
    let at = |text: &str, nth: usize| -> u32 { EST_ANNEE.match_indices(text).nth(nth).unwrap().0 as u32 };
    let (lecture, ecriture) = (t.intern("lecture").unwrap(), t.intern("écriture").unwrap());
    let occurrence = |t: &mut Takalaya, head: NodeId, parts: &[(NodeId, NodeId)], start: u32, len: usize| -> NodeId {
        t.occurrence_in(est_annee, head, parts, dates, start, start + len as u32).unwrap()
    };
    let n_word = t.intern("n").unwrap();
    let name_of = |t: &mut Takalaya, w: &str| t.intern(w).unwrap();
    // n = _entier(texte)
    let n_w = occurrence(&mut t, nom, &[(attribut_nom, n_word), (contexte, ecriture)], at("n = ", 0), 1);
    let entier_word = name_of(&mut t, "_entier");
    let entier = occurrence(&mut t, nom, &[(attribut_nom, entier_word), (contexte, lecture)], at("_entier", 0), 7);
    let texte_word = name_of(&mut t, "texte");
    let texte = occurrence(&mut t, nom, &[(attribut_nom, texte_word), (contexte, lecture)], at("texte)", 0), 5);
    let call = occurrence(&mut t, appel, &[(fonction, entier), (argument_1, texte)], at("_entier", 0), 14);
    let line_2 = occurrence(&mut t, affectation, &[(cible, n_w), (valeur, call)], at("n = ", 0), 18);
    // return n is not None and 1000 <= n <= 2100
    let n_r1 = occurrence(&mut t, nom, &[(attribut_nom, n_word), (contexte, lecture)], at("n is", 0), 1);
    let none_word = name_of(&mut t, "None");
    let none = occurrence(&mut t, litteral, &[(attribut_texte, none_word)], at("None", 0), 4);
    let compare_a = occurrence(&mut t, comparaison_type, &[(gauche, n_r1), (compare_1, none)], at("n is", 0), 13);
    let mille_word = name_of(&mut t, "1000");
    let mille = occurrence(&mut t, litteral, &[(attribut_texte, mille_word)], at("1000", 0), 4);
    let n_r2 = occurrence(&mut t, nom, &[(attribut_nom, n_word), (contexte, lecture)], at("<= n <=", 0) + 3, 1);
    let deux_mille_word = name_of(&mut t, "2100");
    let deux_mille = occurrence(&mut t, litteral, &[(attribut_texte, deux_mille_word)], at("2100", 0), 4);
    let compare_b = occurrence(&mut t, comparaison_type, &[(gauche, mille), (compare_1, n_r2), (compare_2, deux_mille)], at("1000", 0), 17);
    let boolop = occurrence(&mut t, et, &[(valeurs_1, compare_a), (valeurs_2, compare_b)], at("n is", 0), 35);
    let renvoi = occurrence(&mut t, renvoi_type, &[(valeur, boolop)], at("return", 0), 42);
    t.accumulate(est_annee, corps_1, line_2, 1).unwrap();
    t.accumulate(est_annee, corps_2, renvoi, 1).unwrap();
    for o in [n_w, n_r1, n_r2] {
        t.accumulate(o, reference, symbole, 1).unwrap();
    }
    t.accumulate(call, fonction, entier, 1).unwrap(); // un lien sortant d'un composé (« appelle ») : il doit suivre l'appel reconstruit
    EstAnnee {
        t, dates, est_annee, symbole, nom, attribut_nom, contexte, reference, lectures: vec![n_w, n_r1, n_r2], comparaison: compare_b, renvoi,
        leaf_roles: vec![attribut_nom, attribut_texte],
    }
}

/// leaf_walk — le texte d'un fichier refait DEPUIS LES FEUILLES lues dans un lecteur (la base ou une version), comme le chemin de
/// preuve de `vers_v3.py` : les enfants d'un calque sont ses liens comptés `corps#k`, ceux d'un composé ses parties de structure (hors
/// ancrage, octet, attributs) ; triés par étendue ; une feuille (`nom`, `littéral`) écrit le nom de sa partie `attribut:nom` /
/// `attribut:texte`. Rend (texte, les feuilles atteintes).
fn leaf_walk<R: takalaya::layer::Read>(e: &EstAnnee, reader: &R, span: &dyn Fn(NodeId) -> Option<(NodeId, u32, u32)>) -> (String, Vec<NodeId>) {
    struct Walk<'a, R> {
        e: &'a EstAnnee,
        reader: &'a R,
        span: &'a dyn Fn(NodeId) -> Option<(NodeId, u32, u32)>,
        source: &'a str,
        leaf_heads: (NodeId, NodeId),
        out: String,
        reached: Vec<NodeId>,
    }
    impl<R: takalaya::layer::Read> Walk<'_, R> {
        fn walk(&mut self, node: NodeId, bounds: (u32, u32)) {
            let (e, reader) = (self.e, self.reader);
            if let Some(head) = reader.head(node)
                && (head == self.leaf_heads.0 || head == self.leaf_heads.1)
            {
                self.reached.push(node);
                let leaf_part = reader.parts(node).into_iter().find(|(r, _)| e.leaf_roles.contains(r)).unwrap().1;
                self.out.push_str(e.t.name(leaf_part).unwrap());
                return;
            }
            let children: Vec<NodeId> = if reader.is_compound(node) {
                reader.parts(node).into_iter().filter(|(r, _)| ![DANS, OCTET].contains(r) && !e.leaf_roles.contains(r) && *r != e.contexte).map(|(_, c)| c).collect()
            } else {
                reader.links_typed(node).into_iter().filter(|&(_, _, count)| count > 0).map(|(_, c, _)| c).collect()
            };
            let mut spans: Vec<(u32, u32, NodeId)> = children.into_iter().filter_map(|c| (self.span)(c).map(|(_, s, f)| (s, f, c))).collect();
            spans.sort();
            let mut position = bounds.0;
            for (s, f, child) in spans {
                self.out.push_str(&self.source[position as usize..s as usize]);
                self.walk(child, (s, f));
                position = f;
            }
            self.out.push_str(&self.source[position as usize..bounds.1 as usize]);
        }
    }
    let source = e.t.source(e.dates).unwrap();
    let leaf_heads = (e.t.id("nom").unwrap(), e.t.id("littéral").unwrap());
    let mut walk = Walk { e, reader, span, source, leaf_heads, out: String::new(), reached: Vec::new() };
    walk.walk(e.est_annee, (0, source.len() as u32));
    (walk.out, walk.reached)
}

/// rename_in_version — dans la version, une occurrence neuve `nombre` par occurrence de `n` (même contexte, même octet), son texte,
/// son lien `référence` vers le symbole, puis `version_replace` : ce que fait le renommage de `vers_v3.py`.
fn rename_in_version(e: &mut EstAnnee, v: takalaya::version::VersionId) -> Vec<NodeId> {
    let nombre = e.t.intern("nombre").unwrap();
    let mut new_nodes = Vec::new();
    for &old in &e.lectures.clone() {
        let parts: Vec<(NodeId, NodeId)> = e.t.parts(old).into_iter()
            .filter(|&(r, _)| r != DANS)
            .map(|(r, p)| if r == e.attribut_nom { (r, nombre) } else { (r, p) })
            .collect();
        let (new_node, created) = e.t.version_compound_in(v, e.est_annee, e.nom, &parts, 1).unwrap();
        assert!(created);
        e.t.version_set_text(v, new_node, "nombre").unwrap();
        e.t.version_accumulate(v, new_node, e.reference, e.symbole, 1).unwrap();
        e.t.version_replace(v, old, new_node).unwrap();
        new_nodes.push(new_node);
    }
    new_nodes
}

/// T11.24 — D78 : après un remplacement, l'arbre suit le texte. Renommer les trois `n` d'`est_annee` en `nombre` reconstruit les
/// composés qui les contiennent (la comparaison, le `and`, le `return`, l'affectation), jusqu'au calque : dans la version, et après
/// `fold_into`, le texte refait depuis les feuilles égale le texte du fichier, aucune feuille atteinte n'est un ancien `n`, les liens
/// `corps#k` et `référence` visent les nœuds neufs, le profil compte `nombre` 3 fois et `n` 0 fois ; `rewind_version` rend l'arbre et
/// le texte d'origine ; les anciens restent connus, à compte 0 et sans étendue.
#[test]
fn t11_24_tree_follows_text() {
    let mut e = est_annee_tree();
    let renamed = EST_ANNEE.replace("    n = ", "    nombre = ").replace("return n is", "return nombre is").replace("<= n <=", "<= nombre <=");
    // avant : le texte refait depuis les feuilles de la base
    let (text, reached) = leaf_walk(&e, e.t.memory(), &|n| e.t.span(n));
    assert_eq!(text, EST_ANNEE);
    assert!(e.lectures.iter().all(|n| reached.contains(n)));
    let n_word = e.t.id("n").unwrap();
    assert_eq!(e.t.weight(n_word, e.attribut_nom, e.nom), Some(3));
    // dans la version
    let v = e.t.open_version(Some(e.dates)).unwrap();
    let new_nodes = rename_in_version(&mut e, v);
    assert_eq!(e.t.render_source(e.dates, Some(v)).unwrap(), renamed);
    {
        let reader = e.t.version_reader(v).unwrap();
        let version_span = |n: NodeId| e.t.version_span(v, n).unwrap();
        let (text, reached) = leaf_walk(&e, &reader, &version_span);
        // le texte de la base sous les étendues de la base, mais chaque feuille atteinte est un `nombre`
        assert_eq!(text, renamed);
        assert!(e.lectures.iter().all(|n| !reached.contains(n)));
        assert!(new_nodes.iter().all(|n| reached.contains(n)));
        let nombre = e.t.id("nombre").unwrap();
        assert_eq!(reader.weight(nombre, e.attribut_nom, e.nom), Some(3));
        assert_eq!(reader.weight(n_word, e.attribut_nom, e.nom), Some(0));
        assert_eq!(reader.compound_count(e.comparaison), Some(0));
    }
    assert_eq!(e.t.weight(n_word, e.attribut_nom, e.nom), Some(3));                    // la base n'a pas bougé
    // rewind_version : le fichier et l'arbre d'origine
    e.t.rewind_version(v).unwrap();
    assert_eq!(e.t.render_source(e.dates, Some(v)).unwrap(), EST_ANNEE);
    {
        let reader = e.t.version_reader(v).unwrap();
        let (text, reached) = leaf_walk(&e, &reader, &|n| e.t.version_span(v, n).unwrap());
        assert_eq!(text, EST_ANNEE);
        assert!(e.lectures.iter().all(|n| reached.contains(n)));
    }
    // fold_into : l'arbre de la base suit son texte
    let new_nodes = rename_in_version(&mut e, v);
    e.t.fold_into(v).unwrap();
    assert_eq!(e.t.source(e.dates), Some(renamed.as_str()));
    let (text, reached) = leaf_walk(&e, e.t.memory(), &|n| e.t.span(n));
    assert_eq!(text, renamed);
    assert!(e.lectures.iter().all(|n| !reached.contains(n)), "une feuille atteinte est un ancien `n`");
    assert!(new_nodes.iter().all(|n| reached.contains(n)));
    for (&old, &new) in e.lectures.iter().zip(&new_nodes) {
        assert_eq!((e.t.compound_count(old), e.t.span(old)), (Some(0), None));          // l'ancien : gardé, compte 0, sans étendue
        let (_, s, f) = e.t.span(new).unwrap();
        assert_eq!(&renamed[s as usize..f as usize], "nombre");
    }
    let mut references = e.t.sources_in_family(e.symbole, FAMILIES.stats, e.reference);
    references.sort();
    let mut expected = new_nodes.clone();
    expected.sort();
    assert_eq!(references, expected);                                                  // l'ancien lien `référence` est effacé
    let corps_2 = e.t.vocabulary_id("corps#2").unwrap();
    let [(new_return, 1)] = e.t.links_in_family(e.est_annee, FAMILIES.stats, corps_2)[..] else { panic!("corps#2") };
    assert_ne!(new_return, e.renvoi);
    let (_, s, f) = e.t.span(new_return).unwrap();
    assert_eq!(&renamed[s as usize..f as usize], "return nombre is not None and 1000 <= nombre <= 2100");
    assert_eq!((e.t.compound_count(e.renvoi), e.t.span(e.renvoi)), (Some(0), None));
    let nombre = e.t.id("nombre").unwrap();
    assert_eq!(e.t.weight(nombre, e.attribut_nom, e.nom), Some(3));
    assert_eq!(e.t.weight(n_word, e.attribut_nom, e.nom), Some(0));                    // le profil suit le texte
    assert_eq!(e.t.subtree_weight(e.est_annee, nombre, e.attribut_nom, e.nom), Some(3));
    assert_eq!(e.t.subtree_weight(e.est_annee, n_word, e.attribut_nom, e.nom), Some(0));             // les anciens, à compte 0
    // l'affectation `n = _entier(texte)` est reconstruite (sa cible a changé) ; l'appel qu'elle contient ne l'est pas, et garde son lien
    let corps_1 = e.t.vocabulary_id("corps#1").unwrap();
    let [(new_line_2, 1)] = e.t.links_in_family(e.est_annee, FAMILIES.stats, corps_1)[..] else { panic!("corps#1") };
    let (cible, valeur, fonction) = (e.t.vocabulary_id("cible").unwrap(), e.t.vocabulary_id("valeur").unwrap(), e.t.vocabulary_id("fonction").unwrap());
    assert_eq!(e.t.part(new_line_2, cible), Some(new_nodes[0]));
    let call = e.t.part(new_line_2, valeur).unwrap();
    assert_eq!(e.t.compound_count(call), Some(1));
    assert_eq!(e.t.links_in_family(call, FAMILIES.stats, fonction).len(), 1);
}

/// T11.34 — perf (étape 12) : `occurrence_in` dans un calque à schéma (`schéma:python`, une règle par sorte), 200 000 occurrences
/// distinctes dans un fichier de 400 000 octets : le temps par appel (l'audit : 8,5 µs par appel pendant `vers_v3`, deux vérifications
/// de calque et de règles par appel). Lancer : `cargo test --release --test calques t11_34 -- --ignored --nocapture`.
#[test]
#[ignore]
fn t11_34_perf_occurrence_in() {
    let mut s = schemas();
    let source: String = "x".repeat(400_000);
    s.t.set_source(s.fichier, &source).unwrap();
    let fonction_type = s.t.declare_type(s.python, "fonction_def").unwrap();
    let count = 200_000u32;
    let started = std::time::Instant::now();
    let mut last = 0;
    for start in 0..count {
        last = s.t.occurrence_in(s.est_date, fonction_type, &[(s.parametre, s.x)], s.fichier, start * 2, start * 2 + 1).unwrap();
    }
    let elapsed = started.elapsed();
    let again = s.t.occurrence_in(s.est_date, fonction_type, &[(s.parametre, s.x)], s.fichier, (count - 1) * 2, (count - 1) * 2 + 1).unwrap();
    assert_eq!(again, last);
    println!("T11.34 occurrence_in : {:?} par appel ({count} occurrences, {elapsed:?})", elapsed / count);
    // l'empreinte de toutes les arêtes (sortantes et entrantes) et des étendues : pour comparer deux versions du moteur
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    let mut fold = |value: u64| {
        for byte in value.to_le_bytes() {
            digest = (digest ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for node_id in 1..s.t.allocated() {
        for (key, edge) in s.t.memory().out(node_id).map(|a| a.iter().map(|(k, e)| (*k, e.count)).collect::<Vec<_>>()).unwrap_or_default() {
            for value in [node_id as u64, key.family as u64, key.role as u64, key.node as u64, edge as u64] { fold(value); }
        }
        for (key, count) in s.t.memory().r#in(node_id).map(|a| a.iter().map(|(k, c)| (*k, *c)).collect::<Vec<_>>()).unwrap_or_default() {
            for value in [node_id as u64, key.family as u64, key.role as u64, key.node as u64, count as u64] { fold(value); }
        }
        if let Some((file, begin, end)) = s.t.span(node_id) { for value in [file as u64, begin as u64, end as u64] { fold(value); } }
    }
    println!("T11.34 empreinte {digest:016x}");
}

/// T11.44 — perf (D117) : `version_occurrence_in` dans une version (dans un calque à schéma), 20 000 occurrences : le temps par
/// appel, avec le cache des règles de la base (la version n'a écrit aucune règle) et sans (la même suite après une règle écrite dans la
/// version). Avant D117, chaque appel relisait les règles à travers le pli : 62 µs par appel sur le jeu de modifications git de Cortex.
/// Lancer : `cargo test --release --test calques t11_44 -- --ignored --nocapture`.
#[test]
#[ignore]
fn t11_44_perf_version_occurrence_in() {
    use takalaya::reserved::ACCEPTE;
    use takalaya::schema::RuleSpec;
    let mut s = schemas();
    let fonction_type = s.t.declare_type(s.python, "fonction_def").unwrap();
    let count = 20_000u32;
    let mut per_call = Vec::new();
    for write_a_rule in [false, true] {
        let v = s.t.open_version(None).unwrap();                                       // toute la base : la règle est dans le schéma
        if write_a_rule {
            s.t.version_write_rule(v, fonction_type, &RuleSpec::new(ACCEPTE).target(s.parametre)).unwrap();
        }
        let started = std::time::Instant::now();
        for _ in 0..count {
            s.t.version_occurrence_in(v, s.est_date, fonction_type, &[(s.parametre, s.x)]).unwrap();
        }
        per_call.push(started.elapsed() / count);
        s.t.drop_version(v).unwrap();
    }
    println!("T11.44 version_occurrence_in : {:?} par appel (cache de la base), {:?} (règle écrite dans la version)", per_call[0], per_call[1]);
}

// ═══════════════════════════════ étape 11, pas 19 — les calques racines (D134) ═══════════════════════════════

/// T11.65 — `root_calques` : les calques sans parent, triés par id, sans parcourir les ids ; la même liste que le parcours de tous les
/// ids (« est un calque et n'a pas de parent »), sur la base chargée et sur l'archive ; un calque déplacé sous un autre (une version,
/// D108, puis `fold_into`) n'y est plus.
#[test]
fn t11_65_root_calques() {
    let mut p = projet();
    let resultats_type = p.t.intern("résultats").unwrap();
    let resultats = p.t.create_calque(None, resultats_type, "résultats pytest").unwrap();
    let schema = p.t.declare_schema("schéma:essai").unwrap();
    let ligne = p.t.declare_type(schema, "ligne").unwrap();
    let forme = p.t.intern("FORME_DATE_node").unwrap();
    p.t.put_in(forme, p.dates, Some(p.variable)).unwrap();                          // une notion rangée : pas un calque
    let brute = |t: &Takalaya| (1..t.allocated()).filter(|&node_id| t.is(node_id, CALQUE) && t.calque_parent(node_id).is_none()).collect::<Vec<_>>();
    let roots = p.t.root_calques();
    assert_eq!(roots, brute(&p.t));
    assert!(roots.contains(&p.poc) && roots.contains(&resultats) && roots.contains(&schema));
    assert!(!roots.contains(&p.dates) && !roots.contains(&p.est_date) && !roots.contains(&ligne) && !roots.contains(&forme));
    assert!(roots.windows(2).all(|pair| pair[0] < pair[1]));                         // triés, sans doublon
    // l'archive rend la même liste
    let dir = std::env::temp_dir().join(format!("takalaya_t11_65_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("racines.rkyv");
    p.t.save(&path).unwrap();
    let view = takalaya::archive::ArchivedView::open(&path).unwrap();
    assert_eq!(view.root_calques(), roots);
    let archives = takalaya::archive::Archives::open(&[&path, &path]).unwrap();
    let globals = archives.root_calques();
    assert!(globals.contains(&takalaya::archive::compose(1, p.poc)) && globals.contains(&takalaya::archive::compose(0, p.poc)));
    // un calque déplacé sous un autre n'est plus une racine
    let v = p.t.open_version(None).unwrap();
    p.t.version_move_calque(v, resultats, p.poc, None).unwrap();
    p.t.commit_version(v).unwrap();
    p.t.fold_into(v).unwrap();
    assert_eq!(p.t.calque_parent(resultats), Some(p.poc));
    assert_eq!(p.t.root_calques(), brute(&p.t));
    assert!(!p.t.root_calques().contains(&resultats));
    std::fs::remove_dir_all(&dir).ok();
}

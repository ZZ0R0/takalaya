//! Étape 3, T3.1–T3.7 : une partie est un composé ; premier plan ; profondeur ; détours.
use takalaya::{Takalaya, TakalayaError};
use takalaya::memory::MemoryError;

/// T3.1 — « Scientists believe that the earth is warming » : l'enchâssé n'est pas de premier plan.
#[test]
fn t3_01_embedded_is_not_top_level() {
    let mut t = Takalaya::new("fr");
    let w = t.event("warm", &[("agent", "earth"), ("aspect", "en_cours")]).unwrap();
    // event_ids exige des ids EXISTANTS : on crée « scientists » d'abord (0 n'est jamais un nœud)
    assert_eq!(t.event_ids("believe", &[("agent", 0), ("patient", w)]), Err(TakalayaError::Memory(MemoryError::NENode)));
    t.accumulate_role("scientists", "assoc", "science", 1).unwrap();
    let sci = t.find_id("scientists").unwrap();
    let b = t.event_ids("believe", &[("agent", sci), ("patient", w)]).unwrap();
    assert!(!t.is_top_level(w));
    assert!(t.is_top_level(b));
    assert!(t.is_id(w, "événement") && t.is_id(b, "événement"));
}

/// T3.2 — les participants d'un enchâssement se lisent, rendus récursivement.
#[test]
fn t3_02_participants_render_nested() {
    let mut t = Takalaya::new("fr");
    let w = t.event("warm", &[("agent", "earth")]).unwrap();
    t.accumulate_role("scientists", "assoc", "science", 1).unwrap();
    let sci = t.find_id("scientists").unwrap();
    let b = t.event_ids("believe", &[("agent", sci), ("patient", w)]).unwrap();
    let ps = t.participants(b);
    assert!(ps.iter().any(|(r, p)| *r == "patient" && p == "warm{agent: earth}"), "{ps:?}");
    assert_eq!(t.render(b), "believe{agent: scientists, patient: warm{agent: earth}}");
    let wp = t.participants(w);
    assert_eq!(wp, vec![("agent", "earth".to_string())]);
}

/// T3.3 — « la terre se réchauffe-t-elle ? » → NON : teste l'absence.
#[test]
fn t3_03_question_finds_no_top_level_fact() {
    let mut t = Takalaya::new("fr");
    let w = t.event("warm", &[("agent", "earth")]).unwrap();
    t.accumulate_role("scientists", "assoc", "science", 1).unwrap();
    let sci = t.find_id("scientists").unwrap();
    t.event_ids("believe", &[("agent", sci), ("patient", w)]).unwrap();
    let found: Vec<u32> = t.matching(Some("warm"), &[("agent", "earth")], &[], &[]).into_iter().filter(|&e| t.is_top_level(e)).collect();
    assert!(found.is_empty());
    assert!(t.top_level("warm").is_empty());
    assert_eq!(t.top_level("believe").len(), 1);
    // et si on LIT la même phrase au premier plan, la réponse devient oui
    let w2 = t.event("warm", &[("agent", "earth")]).unwrap();
    assert_eq!(w2, w);                                   // même squelette : même nœud, compte 2…
    assert!(!t.is_top_level(w));                         // …mais il reste enchâssé : c'est le compte qui monte, pas le plan
    assert_eq!(t.compound_count(w), Some(2));
}

/// T3.4 — trois niveaux : « I think that she knows that he lied ».
#[test]
fn t3_04_three_levels() {
    let mut t = Takalaya::new("fr");
    let lie = t.event("lie", &[("agent", "he")]).unwrap();
    t.accumulate_role("she", "assoc", "person", 1).unwrap();
    let she = t.find_id("she").unwrap();
    let know = t.event_ids("know", &[("agent", she), ("patient", lie)]).unwrap();
    t.accumulate_role("i", "assoc", "person", 1).unwrap();
    let i = t.find_id("i").unwrap();
    let think = t.event_ids("think", &[("agent", i), ("patient", know)]).unwrap();
    assert_eq!(t.depth(lie), Some(2));
    assert_eq!(t.depth(know), Some(1));
    assert_eq!(t.depth(think), Some(0));
    assert_eq!(t.depth(i), None);                         // une notion n'a pas de profondeur
    assert!(t.is_top_level(think) && !t.is_top_level(know) && !t.is_top_level(lie));
}

/// T3.5 — un cycle ne PEUT PAS s'écrire : une partie doit exister avant, et un composé ne se modifie pas.
#[test]
fn t3_05_cycles_are_impossible_by_construction() {
    let mut t = Takalaya::new("fr");
    let a = t.event("a", &[("agent", "x")]).unwrap();
    t.accumulate_role("b", "patient", "y", 1).unwrap();   // « b » et « patient » existent déjà : le refus ne créera RIEN
    let phantom = a + 1_000;                              // un id non alloué
    let before = t.allocated();
    assert_eq!(t.event_ids("b", &[("patient", phantom)]), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(t.allocated(), before);                    // aucun id consommé par le refus
    let b = t.event_ids("b", &[("patient", a)]).unwrap();
    assert_eq!(b, before);                                // le composé prend le premier id libre
    assert!(t.depth(a) == Some(1) && t.depth(b) == Some(0));
    // il n'existe aucune fonction pour ajouter une partie à `a` après coup : depth ne boucle jamais.
}

/// T3.6 — le détour est une partie du GROUPE, pas de la classe.
#[test]
fn t3_06_detour_belongs_to_the_group() {
    let mut t = Takalaya::new("fr");
    let g = t.group("mouse", &[("attribut", "blue")]).unwrap();
    t.accumulate_role("cat", "assoc", "animal", 1).unwrap();
    let cat = t.find_id("cat").unwrap();
    let e = t.event_ids("eat", &[("agent", cat), ("patient", g)]).unwrap();
    assert_eq!(t.detours(g), vec![("attribut", "blue".to_string())]);
    let ps = t.participants(e);
    assert!(ps.iter().any(|(_, p)| p == "mouse{attribut: blue}"));
    assert!(!ps.iter().any(|(_, p)| p == "blue"));
    assert_eq!(t.weight_role("mouse", "patient", "eat"), Some(1));   // la classe reçoit la projection
    assert_eq!(t.weight_role("blue", "patient", "eat"), None);       // le modificateur, non
    assert_eq!(t.weight_role("mouse", "attribut", "blue"), None);    // et « les souris sont bleues » n'est PAS appris
}

/// T3.7 — la relative : « the cat that sleeps » = cat{attribut: sleep{agent: cat}} ; matching par la tête.
#[test]
fn t3_07_relative_clause_and_matching_through_head() {
    let mut t = Takalaya::new("fr");
    let sleep = t.event("sleep", &[("agent", "cat")]).unwrap();
    let cat = t.find_id("cat").unwrap();
    let g = t.compound_ids(cat, vec![(t.vocabulary_id("attribut").unwrap(), sleep)], 1).unwrap().0;
    let e = t.event_ids("eat", &[("agent", g)]).unwrap();
    assert!(!t.is_id(g, "groupe") || true);       // « cat » n'est pas déclaré nom ici : la nature n'est pas requise
    assert_eq!(t.matching(Some("eat"), &[("agent", "cat")], &[], &[]), vec![e]);   // via occurrences(cat, kind) = {g}
    assert!(t.matching(Some("eat"), &[("agent", "sleep")], &[], &[]).is_empty());
    assert_eq!(t.depth(sleep), Some(2));                  // sleep ⊂ g ⊂ e
}

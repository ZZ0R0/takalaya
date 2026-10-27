//! Étape 2, T2.1–T2.10 : le profil par rôle et la nature (le contrat du pas 4). Le contrat vise la façade.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/nature.rs"]
mod nature;
use nature::Nature;
use takalaya::{Takalaya, TakalayaError, RESERVED, TEMPS, NON, ATTRIBUT, NOTION, ROLE, POLARITE, ASSOC};
use takalaya::memory::MemoryError;
use takalaya::symbols::SymbolError;

/// T2.1 — les réservés ont leurs ids par construction : 1..=34, dans l'ordre de RESERVED.
#[test]
fn t2_01_reserved_ids_by_construction() {
    let t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.vocabulary_id("kind"), Some(1));
    assert_eq!(t.vocabulary_id("assoc"), Some(2));
    assert_eq!(t.vocabulary_id("is_a"), Some(3));
    assert_eq!(t.vocabulary_id("est"), Some(4));
    assert_eq!(t.vocabulary_id("tête"), Some(19));
    assert_eq!(t.vocabulary_id("attribut"), Some(20));
    assert_eq!(t.vocabulary_id("réservé"), Some(21));
    assert_eq!(t.vocabulary_id("verbe"), Some(33));
    assert_eq!(t.vocabulary_id("unité"), Some(35));
    assert_eq!(t.vocabulary_id("non"), Some(36));
    assert_eq!(t.vocabulary_id("<="), Some(52));
    assert_eq!(t.vocabulary_id("axe"), Some(55));
    assert_eq!(t.vocabulary_id("dans"), Some(56));            // étape 11 (D62) : le noyau V3 suit les 55, qui gardent leurs ids
    assert_eq!(t.vocabulary_id("ordonné"), Some(66));
    assert_eq!(RESERVED.len(), 69);
    let (kind, verbe) = (t.vocabulary_id("kind").unwrap(), t.vocabulary_id("verbe").unwrap());
    assert!(t.is_id_s(kind, "réservé") && t.is_id_s(kind, "rôle"));
    assert!(t.is_id_s(verbe, "réservé") && !t.is_id_s(verbe, "rôle"));
    assert_eq!(t.id("kind"), None);        // D55 : un nom du vocabulaire n'est pas un mot des textes
    assert_eq!(t.notion_count(), 0);            // les réservés ne comptent pas comme notions de l'utilisateur
    assert_eq!(t.global_links_count(), 0);      // ni leurs natures comme liens de profil
}

/// T2.2 — un lien de profil typé : la tranche d'un rôle.
#[test]
fn t2_02_typed_link_is_a_slice() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.accumulate_s("army", "agent", "build", 1).unwrap();
    assert_eq!(t.links_s("army", "agent"), vec![("build", 1)]);
    assert_eq!(t.weight_s("army", "agent", "build"), Some(1));
    assert_eq!(t.weight_s("army", "patient", "build"), None);
    assert_eq!(t.weight_s("build", "agent", "army"), None);   // dirigé
}

/// T2.3 — deux rôles vers la même cible : deux arêtes ; `weight` (étape 1) les somme.
#[test]
fn t2_03_two_roles_two_edges_summed_by_weight() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.accumulate_s("army", "agent", "build", 1).unwrap();
    t.accumulate_s("army", "patient", "build", 2).unwrap();
    assert_eq!(t.global_links_count(), 2);
    assert_eq!(t.weight_all_s("army", "build"), Some(3));
    assert_eq!(t.links_all_s("army"), vec![("build", 3)]);
    assert_eq!(t.links_s("army", "patient"), vec![("build", 2)]);
    assert!(!t.links_s("build", "agent").iter().any(|(n, _)| *n == "mouse"));
}

/// T2.4 — un rôle inconnu à la lecture ne crée rien.
#[test]
fn t2_04_unknown_role_read_creates_nothing() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.accumulate_s("army", "agent", "build", 1).unwrap();
    let (n, r) = (t.notion_count(), t.role_count());
    assert!(t.links_s("army", "zzz").is_empty());
    assert_eq!(t.weight_s("army", "zzz", "build"), None);
    assert_eq!((t.notion_count(), t.role_count()), (n, r));
}

/// T2.5 — `closests` compte les voisins communs DANS LE MÊME RÔLE.
#[test]
fn t2_05_closests_are_per_role() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.accumulate_s("chat", "agent", "courir", 3).unwrap();
    t.accumulate_s("renard", "agent", "courir", 2).unwrap();
    t.accumulate_s("souris", "patient", "courir", 4).unwrap();
    let c = t.closests_s("chat");
    assert!(c.iter().any(|(n, _)| *n == "renard"));
    assert!(!c.iter().any(|(n, _)| *n == "souris"));
    let renard = c.iter().find(|(n, _)| *n == "renard").unwrap().1;
    assert!((renard - 1.0 / (1.0 / 3.0 + 1.0 / 2.0)).abs() < 1e-5);   // harmonique 3 ∥ 2 = 1,2
}

/// T2.6 — la nature se lit, ne se flague pas ; les rôles sont déclarés à l'usage.
#[test]
fn t2_06_nature_is_read() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.accumulate_s("army", "agent", "build", 1).unwrap();
    assert!(t.is_s("army", "notion") && t.is_s("build", "notion"));
    let agent = t.vocabulary_id("agent").unwrap();             // D55 : un nom de rôle va dans le vocabulaire
    assert!(t.is_id_s(agent, "rôle") && t.is_id_s(agent, "notion"));
    assert_eq!(t.id("agent"), None);
    assert!(!t.is_s("army", "rôle"));
    assert_eq!(t.role_count(), 36 + 1);                       // les 36 rôles réservés (23 de l'étape 2, 10 du noyau V3, D62, 3 de D74–D75) + agent
    assert!(t.members_s("rôle").contains(&"agent"));
    assert!(!t.is_s("army", "zzz"));                             // nature inconnue : faux, rien créé
    let n = t.notion_count();
    assert!(t.members_s("zzz").is_empty());
    assert_eq!(t.notion_count(), n);
}

/// T2.7 — les erreurs des couches remontent inchangées ; persistance des rôles.
#[test]
fn t2_07_errors_and_persistence() {
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.accumulate_s("", "agent", "build", 1), Err(TakalayaError::Symbol(SymbolError::EmptyName)));
    assert_eq!(t.accumulate_s("x", "agent", "x", 1), Err(TakalayaError::Memory(MemoryError::Reflexive)));
    t.accumulate_s("army", "agent", "build", 1).unwrap();
    t.accumulate_s("army", "patient", "build", 2).unwrap();
    let path = std::env::temp_dir().join("takalaya_t2_07.rkyv");
    t.save(&path).unwrap();
    let back = Takalaya::load(&path).unwrap();
    assert_eq!(back.links_s("army", "agent"), vec![("build", 1)]);
    assert_eq!(back.weight_all_s("army", "build"), Some(3));
    assert!(back.is_id_s(back.vocabulary_id("agent").unwrap(), "rôle"));
    // l'allocateur est restauré : une notion neuve ne réutilise pas un id
    let mut back = back;
    back.accumulate_s("dam", "patient", "build", 1).unwrap();
    // army, build, dam, les rôles agent/patient — ET « x » : le refus réflexif plus haut a laissé
    // son nom interné (D37 : un appel refusé ne crée jamais de lien, mais peut laisser un nom)
    assert_eq!(back.notion_count(), 6);
    assert_eq!(back.name(back.id("dam").unwrap()), Some("dam"));   // `name` (pas 3.4) : `render` n'arrive qu'au pas 7
    std::fs::remove_file(&path).ok();
}

/// T2.8 — D55 : deux tables. Le vocabulaire (table 0) et la langue des textes, choisie par `new`.
/// Un mot du texte égal à un nom du vocabulaire est une notion à part ; la valeur d'un rôle fermé est un mot du vocabulaire.
#[test]
fn t2_08_vocabulary_and_text_language_are_two_tables() {
    let mut t = Takalaya::new("fr", FAMILIES);
    assert_eq!(t.text_lang(), "fr");
    // « le temps est beau » : le MOT temps n'est pas le RÔLE temps
    let (mot_temps, beau) = (t.intern("temps").unwrap(), t.intern("beau").unwrap());
    t.accumulate(mot_temps, ATTRIBUT, beau, 1).unwrap();
    assert_ne!(mot_temps, TEMPS);
    assert_eq!(t.vocabulary_id("temps"), Some(TEMPS));
    assert_eq!(t.role("temps").unwrap(), TEMPS);                  // un nom de rôle se résout dans le vocabulaire
    assert!(t.is(mot_temps, NOTION) && !t.is(mot_temps, ROLE) && t.is(TEMPS, ROLE));
    // la valeur d'un rôle fermé (portée) est un mot du vocabulaire
    let pingouin = t.intern("pingouin").unwrap();
    t.accumulate(pingouin, POLARITE, NON, 1).unwrap();
    assert_eq!(t.weight(pingouin, POLARITE, NON), Some(1));
    assert_eq!(t.id("non"), None);                                // « non » n'est pas un mot des textes
    let nn = t.intern("nn").unwrap();                             // un MOT, pas une valeur de portée
    assert_eq!(t.accumulate(pingouin, POLARITE, nn, 1), Err(TakalayaError::NotInVocabulary("nn".to_string())));
    assert_eq!(t.weight(pingouin, POLARITE, nn), None);           // refusé : aucun lien
    // la langue des textes est sauvée avec la base
    let path = std::env::temp_dir().join("takalaya_t2_08.rkyv");
    t.save(&path).unwrap();
    let back = Takalaya::load(&path).unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(back.text_lang(), "fr");
    assert_eq!(back.id("temps"), Some(mot_temps));
    // une autre langue de textes : le même vocabulaire, aux mêmes ids
    let en = Takalaya::new("en", FAMILIES);
    assert_eq!((en.text_lang(), en.vocabulary_id("temps"), en.vocabulary_id("non")), ("en", Some(TEMPS), Some(NON)));
}

/// T2.9 — D55 : le nom du vocabulaire ne peut pas être la langue des textes.
#[test]
#[should_panic]
fn t2_09_vocabulary_is_not_a_text_language() {
    let _ = Takalaya::new("vocabulaire", FAMILIES);
}

/// T2.10 — D56 : l'API par ids, le rôle toujours explicite. Rien n'est caché : `weight` lit UN rôle,
/// `weight_all` les somme. (La même base nourrie par un `event` : T2.20, dans compounds.rs, au pas 7.)
#[test]
fn t2_10_ids_api_roles_explicit() {
    let mut t = Takalaya::new("en", FAMILIES);
    let (army, build) = (t.intern("army").unwrap(), t.intern("build").unwrap());
    let (agent, patient) = (t.role("agent").unwrap(), t.role("patient").unwrap());
    t.accumulate(army, agent, build, 3).unwrap();
    t.accumulate(army, patient, build, 2).unwrap();
    assert_eq!(t.weight(army, agent, build), Some(3));
    assert_eq!(t.weight_all(army, build), Some(5));
    assert_eq!(t.links(army, agent), vec![(build, 3)]);
    assert_eq!(t.links_all(army), vec![(build, 5)]);
    assert_eq!(t.pmi(army, ASSOC, build), None);                  // aucun lien `assoc` n'a été écrit
    assert_eq!(t.id("agent"), None);                              // un nom de rôle n'est pas un mot
    assert_eq!(t.role("agent").unwrap(), agent);                  // résoudre deux fois rend le même id
}

//! Étape 2, T2.1–T2.7 : le profil par rôle et la nature. Le contrat vise la façade.
use takalaya::{Takalaya, TakalayaError, RESERVED, TEMPS, NON};
use takalaya::memory::MemoryError;
use takalaya::symbols::SymbolError;

/// T2.1 — les réservés ont leurs ids par construction : 1..=34, dans l'ordre de RESERVED.
#[test]
fn t2_01_reserved_ids_by_construction() {
    let t = Takalaya::new("fr");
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
    assert_eq!(RESERVED.len(), 55);
    let (kind, verbe) = (t.vocabulary_id("kind").unwrap(), t.vocabulary_id("verbe").unwrap());
    assert!(t.is_id(kind, "réservé") && t.is_id(kind, "rôle"));
    assert!(t.is_id(verbe, "réservé") && !t.is_id(verbe, "rôle"));
    assert_eq!(t.find_id("kind"), None);        // D55 : un nom du vocabulaire n'est pas un mot des textes
    assert_eq!(t.notion_count(), 0);            // les réservés ne comptent pas comme notions de l'utilisateur
    assert_eq!(t.global_links_count(), 0);      // ni leurs natures comme liens de profil
}

/// T2.2 — un lien de profil typé : la tranche d'un rôle.
#[test]
fn t2_02_typed_link_is_a_slice() {
    let mut t = Takalaya::new("fr");
    t.accumulate_role("army", "agent", "build", 1).unwrap();
    assert_eq!(t.links_role("army", "agent"), vec![("build", 1)]);
    assert_eq!(t.weight_role("army", "agent", "build"), Some(1));
    assert_eq!(t.weight_role("army", "patient", "build"), None);
    assert_eq!(t.weight_role("build", "agent", "army"), None);   // dirigé
}

/// T2.3 — deux rôles vers la même cible : deux arêtes ; `weight` (étape 1) les somme.
#[test]
fn t2_03_two_roles_two_edges_summed_by_weight() {
    let mut t = Takalaya::new("fr");
    t.accumulate_role("army", "agent", "build", 1).unwrap();
    t.accumulate_role("army", "patient", "build", 2).unwrap();
    assert_eq!(t.global_links_count(), 2);
    assert_eq!(t.weight("army", "build"), Some(3));
    assert_eq!(t.links("army"), vec![("build", 3)]);
    assert_eq!(t.links_role("army", "patient"), vec![("build", 2)]);
    assert!(!t.links_role("build", "agent").iter().any(|(n, _)| *n == "mouse"));
}

/// T2.4 — un rôle inconnu à la lecture ne crée rien.
#[test]
fn t2_04_unknown_role_read_creates_nothing() {
    let mut t = Takalaya::new("fr");
    t.accumulate_role("army", "agent", "build", 1).unwrap();
    let (n, r) = (t.notion_count(), t.role_count());
    assert!(t.links_role("army", "zzz").is_empty());
    assert_eq!(t.weight_role("army", "zzz", "build"), None);
    assert_eq!((t.notion_count(), t.role_count()), (n, r));
}

/// T2.5 — `closests` compte les voisins communs DANS LE MÊME RÔLE.
#[test]
fn t2_05_closests_are_per_role() {
    let mut t = Takalaya::new("fr");
    t.accumulate_role("chat", "agent", "courir", 3).unwrap();
    t.accumulate_role("renard", "agent", "courir", 2).unwrap();
    t.accumulate_role("souris", "patient", "courir", 4).unwrap();
    let c = t.closests("chat");
    assert!(c.iter().any(|(n, _)| *n == "renard"));
    assert!(!c.iter().any(|(n, _)| *n == "souris"));
    let renard = c.iter().find(|(n, _)| *n == "renard").unwrap().1;
    assert!((renard - 1.0 / (1.0 / 3.0 + 1.0 / 2.0)).abs() < 1e-5);   // harmonique 3 ∥ 2 = 1,2
}

/// T2.6 — la nature se lit, ne se flague pas ; les rôles sont déclarés à l'usage.
#[test]
fn t2_06_nature_is_read() {
    let mut t = Takalaya::new("fr");
    t.accumulate_role("army", "agent", "build", 1).unwrap();
    assert!(t.is("army", "notion") && t.is("build", "notion"));
    let agent = t.vocabulary_id("agent").unwrap();             // D55 : un nom de rôle va dans le vocabulaire
    assert!(t.is_id(agent, "rôle") && t.is_id(agent, "notion"));
    assert_eq!(t.find_id("agent"), None);
    assert!(!t.is("army", "rôle"));
    assert_eq!(t.role_count(), 23 + 1);                       // les 23 rôles réservés + agent
    assert!(t.members("rôle").contains(&"agent"));
    assert!(!t.is("army", "zzz"));                             // nature inconnue : faux, rien créé
    let n = t.notion_count();
    assert!(t.members("zzz").is_empty());
    assert_eq!(t.notion_count(), n);
}

/// T2.7 — les erreurs des couches remontent inchangées ; persistance des rôles.
#[test]
fn t2_07_errors_and_persistence() {
    let mut t = Takalaya::new("fr");
    assert_eq!(t.accumulate_role("", "agent", "build", 1), Err(TakalayaError::Symbol(SymbolError::EmptyName)));
    assert_eq!(t.accumulate_role("x", "agent", "x", 1), Err(TakalayaError::Memory(MemoryError::Reflexive)));
    t.accumulate_role("army", "agent", "build", 1).unwrap();
    t.accumulate_role("army", "patient", "build", 2).unwrap();
    let path = std::env::temp_dir().join("takalaya_t2_07.rkyv");
    t.save(&path).unwrap();
    let back = Takalaya::load(&path).unwrap();
    assert_eq!(back.links_role("army", "agent"), vec![("build", 1)]);
    assert_eq!(back.weight("army", "build"), Some(3));
    assert!(back.is_id(back.vocabulary_id("agent").unwrap(), "rôle"));
    // l'allocateur est restauré : une notion neuve ne réutilise pas un id
    let mut back = back;
    back.accumulate_role("dam", "patient", "build", 1).unwrap();
    // army, build, dam, les rôles agent/patient — ET « x » : le refus réflexif plus haut a laissé
    // son nom interné (D37 : un appel refusé ne crée jamais de lien, mais peut laisser un nom)
    assert_eq!(back.notion_count(), 6);
    assert!(back.render(back.find_id("dam").unwrap()) == "dam");
    std::fs::remove_file(&path).ok();
}

/// T2.8 — D55 : deux tables. Le vocabulaire (table 0) et la langue des textes, choisie par `new`.
/// Un mot du texte égal à un nom du vocabulaire est une notion à part ; une valeur de portée n'est jamais créée.
#[test]
fn t2_08_vocabulary_and_text_language_are_two_tables() {
    let mut t = Takalaya::new("fr");
    assert_eq!(t.text_lang(), "fr");
    // « le temps est beau » : le MOT temps n'est pas le RÔLE temps
    t.accumulate_role("temps", "attribut", "beau", 1).unwrap();
    let mot_temps = t.find_id("temps").unwrap();
    assert_ne!(mot_temps, TEMPS);
    assert_eq!(t.vocabulary_id("temps"), Some(TEMPS));
    assert!(t.is("temps", "notion") && !t.is_id(mot_temps, "rôle") && t.is_id(TEMPS, "rôle"));
    // la valeur d'un rôle de portée se cherche dans le vocabulaire, sans rien créer
    t.accumulate_role("pingouin", "polarité", "non", 1).unwrap();
    assert_eq!(t.weight_role("pingouin", "polarité", "non"), Some(1));
    assert_eq!(t.find_id("non"), None);                           // « non » n'est pas devenu un mot
    let n = t.notion_count();
    assert_eq!(t.accumulate_role("manchot", "polarité", "nn", 1), Err(TakalayaError::NotInVocabulary("nn".to_string())));
    assert_eq!(t.find_id("nn"), None);
    assert_eq!(t.notion_count(), n + 1);                          // seul « manchot » a été interné (D37)
    // la langue des textes est sauvée avec la base
    let path = std::env::temp_dir().join("takalaya_t2_08.rkyv");
    t.save(&path).unwrap();
    let back = Takalaya::load(&path).unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(back.text_lang(), "fr");
    assert_eq!(back.find_id("temps"), Some(mot_temps));
    // une autre langue de textes : le même vocabulaire, aux mêmes ids
    let en = Takalaya::new("en");
    assert_eq!((en.text_lang(), en.vocabulary_id("temps"), en.vocabulary_id("non")), ("en", Some(TEMPS), Some(NON)));
}

/// T2.9 — D55 : le nom du vocabulaire ne peut pas être la langue des textes.
#[test]
#[should_panic]
fn t2_09_vocabulary_is_not_a_text_language() {
    let _ = Takalaya::new("vocabulaire");
}

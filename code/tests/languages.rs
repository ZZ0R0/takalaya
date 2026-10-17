//! Étape 7, T7.1–T7.6 : plusieurs langues sur les mêmes notions ; les formes ; le son.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/languages.rs"]
mod langues;
use langues::Langues;
use takalaya::Takalaya;

/// T7.1 — deux langues, deux notions… jusqu'à ce qu'une dénotation les lie.
#[test]
fn t7_01_two_languages_share_a_notion_when_denoted() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let chat = t.intern_in("fr", "chat").unwrap();
    let cat = t.intern_in("en", "cat").unwrap();
    assert_ne!(chat, cat);
    assert_eq!(t.name_in(chat, "en"), None);
    t.denote("en", "cat", chat, 10).unwrap();                       // « cat » dénote chat, plus fort que sa propre notion
    assert_eq!(t.candidates("en", "cat")[0].0, chat);
    assert_eq!(t.name_in(chat, "en"), Some("cat"));
    assert_eq!(t.name_in(chat, "fr"), Some("chat"));
}

/// T7.2 — l'homonymie entre langues est séparée par la clé (langue, chaîne).
#[test]
fn t7_02_homonyms_across_languages() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let chat_fr = t.intern_in("fr", "chat").unwrap();
    let chat_en = t.intern_in("en", "chat").unwrap();               // la discussion
    assert_ne!(chat_fr, chat_en);
    assert_eq!(t.candidates("fr", "chat").len(), 1);
    assert_eq!(t.candidates("en", "chat").len(), 1);
    assert!(t.candidates("ja", "chat").is_empty());                  // langue inconnue : rien, rien créé
}

/// T7.3 — la polysémie (2.5 amendé) : une étiquette, deux notions, par compte décroissant.
#[test]
fn t7_03_polysemy_candidates_ordered() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let animal = t.intern_in("fr", "souris").unwrap();
    let device = t.intern_in("fr", "périphérique").unwrap();
    t.denote("fr", "souris", device, 140).unwrap();
    t.denote("fr", "souris", animal, 900).unwrap();                  // renforce l'animal : 1 + 900
    let c = t.candidates("fr", "souris");
    assert_eq!((c[0].0, c[1].0), (animal, device));
    assert!(c[0].1 > c[1].1);
}

/// T7.4 — un mot inconnu : Levenshtein sur les étiquettes de la même langue, longueur voisine.
#[test]
fn t7_04_nearest_unknown_word() {
    let mut t = Takalaya::new("fr", FAMILIES);
    for w in ["chat", "chats", "chien", "chatte", "chapeau"] { t.intern_in("fr", w).unwrap(); }
    let n = t.nearest("fr", "chattes", 2);
    assert_eq!(n[0], ("chatte", 1));
    assert!(n.iter().any(|(w, d)| *w == "chats" && *d == 2));
    assert!(!n.iter().any(|(w, _)| *w == "chien"));
    assert!(t.nearest("en", "chattes", 2).is_empty());
}

/// T7.5 — les formes fléchies : lemme + traits, et la génération inverse.
#[test]
fn t7_05_forms() {
    let mut t = Takalaya::new("fr", FAMILIES);
    const NUMBER: u8 = 0; const PLURAL: u8 = 1;
    t.add_form("fr", "chats", "chat", &[(NUMBER, PLURAL)]).unwrap();
    assert_eq!(t.lemma_of("fr", "chats"), vec![("chat", vec![(NUMBER, PLURAL)])]);
    assert_eq!(t.form_of("fr", "chat", &[(NUMBER, PLURAL)]), Some("chats"));
    // « court » : deux analyses
    t.add_form("fr", "court", "courir", &[(2, 3)]).unwrap();
    t.add_form("fr", "court", "court", &[]).unwrap();
    assert_eq!(t.lemma_of("fr", "court").len(), 2);
}

/// T7.6 — le son est une langue : les homophones ; `closests` n'est pas pollué.
#[test]
fn t7_06_sound_is_a_language() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let ver = t.intern_in("fr", "ver").unwrap();
    let verre = t.intern_in("fr", "verre").unwrap();
    let vert = t.intern_in("fr", "vert").unwrap();
    for (n, c) in [(ver, 3), (verre, 5), (vert, 4)] { t.denote("phon", "/vɛʁ/", n, c).unwrap(); }
    assert_eq!(t.sounds_like_s("ver"), vec!["verre", "vert"]);
    t.assoc_s("ver", "terre", 2).unwrap();
    assert!(t.closests_s("ver").is_empty());                         // aucun nœud « son » : rien à polluer
}

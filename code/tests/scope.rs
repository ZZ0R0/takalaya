//! Étape 4, T4.1–T4.13 : la portée (des parties), les nombres, les traits, le temps, la provenance, la surface.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/nature.rs"]
mod nature;
use nature::Nature;
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
#[path = "common/scope.rs"]
mod portee;
use portee::Portee;
use takalaya::schema::SchemaError;
use takalaya::{Takalaya, TakalayaError};

/// T4.1 — « No dog can fly » : nié, possible, quantifié ; et la question affirmative ne le trouve pas.
#[test]
fn t4_01_no_dog_can_fly() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let dogs = t.group_s("dog", &[("quant", "aucun")]).unwrap();
    let e = t.event_ids_s("fly", &[("agent", dogs), ("modalité", t.vocabulary_id("possible").unwrap()), ("polarité", t.vocabulary_id("non").unwrap())]).unwrap();
    assert!(t.is_negated(e));
    assert_eq!(t.modality_s(e), Some("possible"));
    assert_eq!(t.quantifier_s(dogs), Some("aucun"));
    assert_eq!(t.tense_s(e), None);                                    // le défaut : absent
    // « les chiens volent-ils ? » : agent dog (via le groupe), SANS négation → rien
    assert!(t.matching_s(Some("fly"), &[("agent", "dog")], &[("polarité", "non")], &[]).is_empty());
    // sans l'interdit, la subsomption le trouverait : c'est pour ça que forbidden existe
    assert_eq!(t.matching_s(Some("fly"), &[("agent", "dog")], &[], &[]), vec![e]);
}

/// T4.2 — « Robert can swim » : une possibilité, pas un fait.
#[test]
fn t4_02_robert_can_swim() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("swim", &[("agent", "robert"), ("modalité", "possible")]).unwrap();
    assert_eq!(t.modality_s(e), Some("possible"));
    assert!(!t.is_negated(e));
    assert!(t.matching_s(Some("swim"), &[("agent", "robert")], &[("modalité", "possible")], &[]).is_empty());
}

/// T4.3 — « All cats hunt » ≠ « Some cats hunt » : la quantification est dans l'empreinte (ex-D27, tranché).
#[test]
fn t4_03_all_vs_some_are_two_compounds() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let all = t.group_s("cat", &[("quant", "tous")]).unwrap();
    let some = t.group_s("cat", &[("quant", "certains")]).unwrap();
    assert_ne!(all, some);
    t.accumulate_s("mice", "assoc", "animal", 1).unwrap();
    let mice = t.id("mice").unwrap();
    let e1 = t.event_ids_s("hunt", &[("agent", all), ("patient", mice)]).unwrap();
    let e2 = t.event_ids_s("hunt", &[("agent", some), ("patient", mice)]).unwrap();
    assert_ne!(e1, e2);
    assert_eq!(t.compound_count(e1), Some(1));
    assert_eq!(t.weight_s("cat", "agent", "hunt"), Some(2));       // la classe reçoit les deux projections
}

/// T4.4 — « Rome was the capital » : passé ; le neutre n'a pas de partie temps.
#[test]
fn t4_04_past_tense_is_a_part() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let was = t.event_s("be", &[("agent", "rome"), ("identité", "capital"), ("temps", "passé")]).unwrap();
    let is = t.event_s("be", &[("agent", "rome"), ("identité", "capital")]).unwrap();
    assert_ne!(was, is);
    assert_eq!(t.tense_s(was), Some("passé"));
    assert_eq!(t.tense_s(is), None);
    assert_eq!(t.participants_s(is).len(), 2);                          // aucune partie temps
}

/// T4.5 — persistance : les parties sont dans le squelette, rien à faire.
#[test]
fn t4_05_scope_survives_save_load() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("fly", &[("agent", "dog"), ("polarité", "non")]).unwrap();
    let p = std::env::temp_dir().join("takalaya_t4_05.rkyv");
    t.save(&p).unwrap();
    let back = Takalaya::load(&p).unwrap();
    assert!(back.is_negated(e));
    assert_eq!(back.find_s("fly", &[("agent", "dog"), ("polarité", "non")]), Some(e));
    std::fs::remove_file(&p).ok();
}

/// T4.6 — les nombres sont des nœuds ; deux fois la même quantité → même id.
#[test]
fn t4_06_numbers_are_nodes() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let q1 = t.quantity_s("kg", "20", None).unwrap();
    let q2 = t.quantity_s("kg", "20", None).unwrap();
    assert_eq!(q1, q2);
    assert_eq!(t.numeric_s("20"), Some(20.0));
    assert!(t.is_s("20", "nombre") && t.is_s("kg", "unité") && t.is_id_s(q1, "quantité"));
    assert_eq!(t.number("abc"), Err(TakalayaError::NotANumber("abc".into())));
    assert_eq!(t.render(q1), "kg{valeur: 20}");
}

/// T4.7 — « plus d'une heure » : le comparateur est une partie ; trois ids distincts.
#[test]
fn t4_07_comparator_is_a_part() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let a = t.quantity_s("heure", "1", Some(">")).unwrap();
    let b = t.quantity_s("heure", "1", None).unwrap();
    let c = t.quantity_s("heure", "2", None).unwrap();
    assert!(a != b && b != c && a != c);
    assert_eq!(t.render(a), "heure{valeur: 1, cmp: >}");            // parties triées par rôle : valeur (16) avant cmp (17)
}

/// T4.8 — la moyenne pondérée est une LECTURE (D23).
#[test]
fn t4_08_mean_quantity_is_a_reading() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let q20 = t.quantity_s("kg", "20", None).unwrap();
    let q25 = t.quantity_s("kg", "25", None).unwrap();
    t.accumulate_q_s("lynx", "weight", q20, 3).unwrap();
    t.accumulate_q_s("lynx", "weight", q25, 1).unwrap();
    assert_eq!(t.mean_quantity_s("lynx", "weight"), Some((21.25, "kg")));
    assert_eq!(t.quantities_s("lynx", "weight").len(), 2);
    assert_eq!(t.mean_quantity_s("lynx", "height"), None);
}

/// T4.9 — `to_text` montre la quantité ; `numbers` survit à save/load.
#[test]
fn t4_09_text_and_persistence_of_numbers() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let q = t.quantity_s("kg", "20", None).unwrap();
    t.accumulate_q_s("lynx", "weight", q, 1).unwrap();
    let text = t.to_text();
    assert!(text.contains("lynx\n  --weight--> kg{valeur: 20} 1\n"), "{text}");
    let p = std::env::temp_dir().join("takalaya_t4_09.rkyv");
    t.save(&p).unwrap();
    let back = Takalaya::load(&p).unwrap();
    assert_eq!(back.numeric_s("20"), Some(20.0));
    assert_eq!(back.mean_quantity_s("lynx", "weight"), Some((20.0, "kg")));
    std::fs::remove_file(&p).ok();
}

/// T4.10 — les traits de surface : un histogramme par (cible, langue, trait).
#[test]
fn t4_10_surface_traits_histogram() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("run", &[("agent", "cat")]).unwrap();
    const NUMBER: u8 = 0; const PLURAL: u8 = 1; const SINGULAR: u8 = 0;
    let fr = t.lang("fr");                                            // la langue des textes : la table 1 (D55)
    for _ in 0..10 { t.add_trait(e, fr, NUMBER, PLURAL); }
    for _ in 0..3 { t.add_trait(e, fr, NUMBER, SINGULAR); }
    let h = t.traits(e, fr, NUMBER).unwrap();
    assert_eq!((h[&PLURAL], h[&SINGULAR]), (10, 3));
    let e2 = t.event_s("sleep", &[("agent", "cat")]).unwrap();
    assert!(t.traits(e2, fr, NUMBER).is_none());                       // un composé neutre n'a rien
}

/// T4.11 — le timecode : deux composés (le nié est un autre squelette), le récent gagne.
#[test]
fn t4_11_recency_and_negation_over_time() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let old = t.event_s("be", &[("agent", "pluto"), ("identité", "planet")]).unwrap();
    for _ in 0..49_999 { t.event_s("be", &[("agent", "pluto"), ("identité", "planet")]).unwrap(); }
    t.mark_seen(old, 1000);
    let new = t.event_s("be", &[("agent", "pluto"), ("identité", "planet"), ("polarité", "non")]).unwrap();
    for _ in 0..199 { t.event_s("be", &[("agent", "pluto"), ("identité", "planet"), ("polarité", "non")]).unwrap(); }
    t.mark_seen(new, 9000);
    assert_eq!(t.compound_count(old), Some(50_000));
    assert_eq!(t.compound_count(new), Some(200));
    let (wo, wn) = (t.weight_recent(old, 9100, 365).unwrap(), t.weight_recent(new, 9100, 365).unwrap());
    assert!(wn > wo, "{wn} > {wo}");
    assert_eq!(t.seen(old), Some((1000, 1000)));                      // l'ancien reste lisible avec sa date
}

/// T4.12 — la provenance est bornée à 8 documents.
#[test]
fn t4_12_provenance_bounded() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
    for i in 0..20 { t.add_provenance_s(e, &format!("doc{i}.txt")).unwrap(); }
    assert_eq!(t.provenance_s(e).len(), 8);
    assert_eq!(t.provenance_s(e)[0], "doc0.txt");
}

/// T4.13 — la surface, par langue ; la première gagne.
#[test]
fn t4_13_surface_per_language() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("open", &[("patient", "file")]).unwrap();
    t.set_surface(e, "rust", "let f = File::open(path)?;");
    t.set_surface(e, "rust", "std::fs::File::open(path)?");              // ignorée : la première gagne
    assert_eq!(t.surface(e, "rust"), Some("let f = File::open(path)?;"));
    assert_eq!(t.surface(e, "python"), None);
    let p = std::env::temp_dir().join("takalaya_t4_13.rkyv");
    t.save(&p).unwrap();
    let back = Takalaya::load(&p).unwrap();
    assert_eq!(back.surface(e, "rust"), Some("let f = File::open(path)?;"));
    std::fs::remove_file(&p).ok();
}

/// T4.14 — D55 : dans un événement, le mot « temps » et le rôle « temps » ne se confondent pas ;
/// la valeur d'un rôle de portée vient du vocabulaire (une des valeurs de la règle `parmi` du rôle, D82), à l'écriture comme à la lecture.
#[test]
fn t4_14_scope_values_come_from_the_vocabulary() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let p = t.prose().unwrap();                                                         // D84 : la prose d'abord, ses rôles avant `agent`
    let beau = t.event_s("être", &[("agent", "temps"), ("attribut", "beau")]).unwrap();   // « le temps est beau »
    let parti = t.event_s("partir", &[("agent", "il"), ("temps", "passé")]).unwrap();     // « il est parti »
    assert_ne!(t.id("temps"), Some(p.temps));
    assert_eq!(t.render(beau), "être{attribut: beau, agent: temps}");                   // les parties, par id de rôle : attribut (de la prose) avant agent
    assert_eq!(t.tense_s(parti), Some("passé"));
    assert_eq!(t.tense_s(beau), None);
    assert_eq!(t.id("passé"), None);                                                // rien créé dans la langue des textes
    assert_eq!(t.find_s("partir", &[("agent", "il"), ("temps", "passé")]), Some(parti));
    assert_eq!(t.matching_s(Some("partir"), &[("temps", "passé")], &[], &[]), vec![parti]);
    let (voler, nn) = (t.intern("voler").unwrap(), t.intern("nn").unwrap());              // « nn » : un mot, pas une valeur de portée
    assert_eq!(t.event(voler, &[(p.polarite, nn)]), Err(TakalayaError::Schema(SchemaError::ValueNotAllowed { role: p.polarite, value: nn })));
}

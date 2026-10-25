//! Étape 2, T2.8–T2.20 : le composé (hash-consing), la projection, les occurrences, matching (le contrat des pas 7 et 8).
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/nature.rs"]
mod nature;
use nature::Nature;
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
use std::time::Instant;
use takalaya::{Takalaya, TakalayaError, EVENEMENT, VERBE};

/// T2.8 — même structure, participants dans l'ordre inverse → même id, compte 2.
#[test]
fn t2_08_same_skeleton_same_id() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let (a, created_a) = t.compound_s("eat", &[("agent", "cat"), ("patient", "mouse")], 1).unwrap();
    let (b, created_b) = t.compound_s("eat", &[("patient", "mouse"), ("agent", "cat")], 1).unwrap();
    assert_eq!(a, b);
    assert!(created_a && !created_b);
    assert_eq!(t.compound_count(a), Some(2));
    assert_eq!(t.weight_s("cat", "agent", "eat"), Some(2));       // la projection suit le compte
}

/// T2.9 — trois distinctions : rôles inversés, groupe ≠ classe, tête sans partie ≠ notion.
#[test]
fn t2_09_distinct_skeletons_distinct_ids() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let (a, _) = t.compound_s("eat", &[("agent", "cat"), ("patient", "mouse")], 1).unwrap();
    let (b, _) = t.compound_s("eat", &[("agent", "mouse"), ("patient", "cat")], 1).unwrap();
    assert_ne!(a, b);
    let g = t.group_s("chat", &[("attribut", "bleu")]).unwrap();
    assert_ne!(g, t.id("chat").unwrap());
    assert!(t.is_compound(g) && !t.is_compound(t.id("chat").unwrap()));
    let (rain, _) = t.compound_s("pleuvoir", &[], 1).unwrap();
    assert_ne!(rain, t.id("pleuvoir").unwrap());
    assert!(t.is_compound(rain));
}

/// T2.10 — `skeleton_of(find(sk)) == sk` ; une partie invalide ne crée rien.
#[test]
fn t2_10_skeleton_roundtrip_and_refusal() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let (e, _) = t.compound_s("eat", &[("agent", "cat"), ("patient", "mouse")], 1).unwrap();
    assert_eq!(t.find_s("eat", &[("patient", "mouse"), ("agent", "cat")]), Some(e));
    assert_eq!(t.find_s("eat", &[("agent", "cat")]), None);            // pas la même structure
    let sk = t.skeleton_of(e).unwrap();
    assert_eq!(sk.head(&t.memory().layout()), t.id("eat"));
    let (n, l) = (t.notion_count(), t.global_links_count());
    assert_eq!(t.compound_s("eat", &[("agent", "")], 1), Err(TakalayaError::Symbol(takalaya::symbols::SymbolError::EmptyName)));
    assert_eq!((t.notion_count(), t.global_links_count()), (n, l));
    // un id de composé n'est jamais une notion nommée, et le rendu le montre
    assert_eq!(t.render(e), "eat{agent: cat, patient: mouse}");
}

/// T2.11 — le rendu, le texte, et « un composé n'a pas de nom ».
#[test]
fn t2_11_render_and_text() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let g = t.group_s("mouse", &[("attribut", "blue")]).unwrap();
    let e = t.event_s("eat", &[("agent", "cat"), ("patient", "blue mouse")]).unwrap();
    let _ = g;
    let e2 = t.event_s("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
    assert_ne!(e, e2);
    // eat, cat, mouse, blue, "blue mouse" + les rôles agent, patient (des notions aussi ; attribut est réservé)
    assert_eq!(t.notion_count(), 7);
    let text = t.to_text();
    assert!(text.contains("cat\n  --agent--> eat 2\n"), "{text}");
    assert!(text.contains("= eat{agent: cat, patient: mouse} 1"), "{text}");
    assert!(text.contains("= mouse{attribut: blue} 1"), "{text}");
}

/// T2.12 — persistance : squelettes, empreintes, occurrences, comptes.
#[test]
fn t2_12_persistence_of_compounds() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
    t.event_s("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
    let path = std::env::temp_dir().join("takalaya_t2_12.rkyv");
    t.save(&path).unwrap();
    let back = Takalaya::load(&path).unwrap();
    assert_eq!(back.find_s("eat", &[("agent", "cat"), ("patient", "mouse")]), Some(e));
    assert_eq!(back.compound_count(e), Some(2));
    assert_eq!(back.occurrences_s("mouse", "patient"), vec![e]);
    assert!(back.is_id_s(e, "événement"));
    std::fs::remove_file(&path).ok();
}

/// T2.13 — la projection : le groupe ET sa tête reçoivent le profil ; pas le modificateur.
#[test]
fn t2_13_projection_on_head_chain() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let g = t.group_s("army", &[("attribut", "united_states")]).unwrap();
    let e = t.event_ids_s("build", &[("agent", g)]).unwrap();
    assert_eq!(t.weight_s("army", "agent", "build"), Some(1));
    assert_eq!(t.weight_id_s(g, "agent", "build"), Some(1));
    assert_eq!(t.weight_s("united_states", "agent", "build"), None);
    assert!(t.is_top_level(e) && !t.is_top_level(g));
}

/// T2.14 — les deux lectures : somme sur les rôles / tranche par rôle.
#[test]
fn t2_14_two_readings() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.accumulate_s("army", "agent", "build", 1).unwrap();
    t.accumulate_s("army", "patient", "build", 2).unwrap();
    assert_eq!(t.weight_all_s("army", "build"), Some(3));
    assert_eq!(t.links_all_s("army"), vec![("build", 3)]);
    assert_eq!(t.links_s("army", "agent"), vec![("build", 1)]);
}

/// T2.15 — les marges suivent la projection (PMI non nul des deux côtés).
#[test]
fn t2_15_margins_follow_projection() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let g = t.group_s("army", &[("attribut", "united_states")]).unwrap();
    t.event_ids_s("build", &[("agent", g)]).unwrap();
    t.accumulate_s("dam", "patient", "build", 5).unwrap();
    t.sleep();                                                     // global_pmi_update
    assert!(t.pmi_s("army", "agent", "build").unwrap() >= 0.0);
    assert!(t.pmi_id_s(g, "agent", "build").is_some());
}

/// T2.16 — les occurrences et les participants.
#[test]
fn t2_16_occurrences_and_participants() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("build", &[("agent", "army"), ("patient", "dam"), ("lieu", "valley")]).unwrap();
    assert_eq!(t.occurrences_s("dam", "patient"), vec![e]);
    let ps = t.participants_s(e);
    assert_eq!(ps.len(), 3);
    assert!(ps.iter().any(|(r, p)| *r == "lieu" && p == "valley"));
}

/// T2.17 — matching : la subsomption.
#[test]
fn t2_17_matching_subsumes() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let e = t.event_s("build", &[("agent", "army"), ("patient", "dam"), ("lieu", "valley")]).unwrap();
    assert_eq!(t.matching_s(Some("build"), &[("patient", "dam")], &[], &[]), vec![e]);
    assert_eq!(t.matching_s(None, &[("patient", "dam"), ("lieu", "valley")], &[], &[]), vec![e]);
    assert!(t.matching_s(Some("build"), &[("lieu", "river")], &[], &[]).is_empty());
    assert!(t.matching_s(Some("build"), &[("patient", "dam")], &[("lieu", "valley")], &[]).is_empty());   // interdit
    assert_eq!(t.matching_s(None, &[], &[], &["événement"]).len(), 0);   // une nature seule n'est pas une table d'événements (D52.3) — par tête
    assert_eq!(t.matching_s(Some("build"), &[], &[], &[]), vec![e]);      // tous les build
}

/// T2.18 — « army » trouve l'événement dont l'agent est le GROUPE army{…}.
#[test]
fn t2_18_matching_through_head_groups() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let g = t.group_s("army", &[("attribut", "united_states")]).unwrap();
    let e = t.event_ids_s("build", &[("agent", g)]).unwrap();
    assert_eq!(t.matching_s(Some("build"), &[("agent", "army")], &[], &[]), vec![e]);
    assert_eq!(t.matching_s(Some("build"), &[("agent", "united_states")], &[], &[]), Vec::<u32>::new());
}

/// T2.20 — D56, par ids : un événement nourrit le profil par la projection (D44), en plus des écritures directes.
#[test]
fn t2_20_event_feeds_the_profile() {
    let mut t = Takalaya::new("en", FAMILIES);
    let (army, build, dam) = (t.intern("army").unwrap(), t.intern("build").unwrap(), t.intern("dam").unwrap());
    let (agent, patient) = (t.role("agent").unwrap(), t.role("patient").unwrap());
    t.accumulate(army, agent, build, 3).unwrap();
    let e = t.event(build, &[(agent, army), (patient, dam)]).unwrap();
    assert_eq!(t.weight(army, agent, build), Some(4));            // la projection : army →agent→ build, +1
    assert_eq!(t.weight(dam, patient, build), Some(1));
    assert_eq!(t.render(e), "build{agent: army, patient: dam}");
    assert!(t.is(e, EVENEMENT) && t.is(build, VERBE));            // la nature de l'événement se déduit de sa tête
}

/// T2.19 — performance : 100 000 événements à 3 rôles, matching < 1 ms, occurrences < 1 ms.
#[test]
#[ignore]
fn t2_19_perf_matching() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..20_000).map(|i| format!("n{i}")).collect();
    let verbs = ["build", "eat", "see", "give", "take"];
    let tt = Instant::now();
    for i in 0..100_000usize {
        let v = verbs[i % 5];
        t.event_s(v, &[("agent", &names[i % 20_000]), ("patient", &names[(i * 7 + 1) % 20_000]), ("lieu", &names[(i * 13 + 2) % 20_000])]).unwrap();
    }
    println!("T2.19 ingestion : {:?} pour 100 000 événements", tt.elapsed());
    let tt = Instant::now();
    let r = t.matching_s(Some("build"), &[("agent", "n5"), ("patient", "n36")], &[], &[]);
    let d = tt.elapsed();
    println!("T2.19 matching : {:?} → {} résultats", d, r.len());
    assert!(d.as_micros() < 1_000, "trop lent : {d:?}");
    let tt = Instant::now();
    let o = t.occurrences_s("n5", "agent");
    let d = tt.elapsed();
    println!("T2.19 occurrences : {:?} → {}", d, o.len());
    assert!(d.as_micros() < 1_000);
}

/// T2.21 (25 octobre 2026, pour l'éditabilité et le marcheur de Cortex) — `set_compound_count` fixe le compte d'un composé sans le
/// faire disparaître ; `links_typed` détaille les sorties par rôle ; `roles` liste les rôles connus.
#[test]
fn t2_21_set_compound_count_links_typed_roles() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let (e, _) = t.compound_s("eat", &[("agent", "cat"), ("patient", "mouse")], 3).unwrap();
    assert_eq!(t.compound_count(e), Some(3));
    t.set_compound_count(e, 0).unwrap();
    assert_eq!(t.compound_count(e), Some(0));           // l'événement reste connu, il ne pèse plus rien
    assert_eq!(t.parts(e).len(), 2);
    assert_eq!(t.weight_s("cat", "agent", "eat"), Some(3)); // la projection déjà écrite ne bouge pas
    let cat = t.id("cat").unwrap();
    assert!(matches!(t.set_compound_count(cat, 1), Err(TakalayaError::Memory(_)))); // pas un composé
    // les sorties typées : cat →agent→ eat 3, puis un lien de profil ajouté
    let eat = t.id("eat").unwrap();
    let agent = t.role("agent").unwrap();
    let patient = t.role("patient").unwrap();
    let mouse = t.id("mouse").unwrap();
    t.accumulate(cat, patient, mouse, 1).unwrap();
    assert_eq!(t.links_typed(cat), vec![(agent, eat, 3), (patient, mouse, 1)]);
    let roles = t.roles();
    assert!(roles.contains(&agent) && roles.contains(&patient));
    assert_eq!(roles.len(), t.role_count());
    assert!(roles.windows(2).all(|w| w[0] < w[1]));
}

/// T2.22 (25 octobre 2026) — un compte remis à 0 n'est plus listé : ni par `links` / `links_all` / `links_typed` / `sources_all`
/// (lien remis à 0 par `replace`), ni par `occurrences_all` (composé mis à 0 par `set_compound_count`) ; `weight` et
/// `compound_count` continuent de rendre `Some(0)` (le fait est connu, il ne pèse plus rien).
#[test]
fn t2_22_zero_counts_are_not_listed() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let (e, _) = t.compound_s("eat", &[("agent", "cat"), ("patient", "mouse")], 2).unwrap();
    let cat = t.id("cat").unwrap();
    let eat = t.id("eat").unwrap();
    let agent = t.role("agent").unwrap();
    assert_eq!(t.links(cat, agent), vec![(eat, 2)]);
    t.replace(cat, agent, eat, 0).unwrap();
    assert_eq!(t.weight(cat, agent, eat), Some(0));
    assert!(t.links(cat, agent).is_empty() && t.links_all(cat).is_empty() && t.links_typed(cat).is_empty());
    assert!(!t.sources_all(eat).iter().any(|(source, _)| *source == cat)); // mouse →patient→ eat 2 reste
    assert_eq!(t.occurrences_all(cat), vec![e]);
    t.set_compound_count(e, 0).unwrap();
    assert_eq!(t.compound_count(e), Some(0));
    assert!(t.occurrences_all(cat).is_empty());
    t.set_compound_count(e, 1).unwrap();
    assert_eq!(t.occurrences_all(cat), vec![e]);
}

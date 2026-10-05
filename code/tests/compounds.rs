//! Étape 2, T2.8–T2.19 : le composé (hash-consing), la projection, les occurrences, matching.
use std::time::Instant;
use takalaya::reserved::LAYOUT;
use takalaya::{Takalaya, TakalayaError};

/// T2.8 — même structure, participants dans l'ordre inverse → même id, compte 2.
#[test]
fn t2_08_same_skeleton_same_id() {
    let mut t = Takalaya::new("fr");
    let (a, created_a) = t.compound("eat", &[("agent", "cat"), ("patient", "mouse")], 1).unwrap();
    let (b, created_b) = t.compound("eat", &[("patient", "mouse"), ("agent", "cat")], 1).unwrap();
    assert_eq!(a, b);
    assert!(created_a && !created_b);
    assert_eq!(t.compound_count(a), Some(2));
    assert_eq!(t.weight_role("cat", "agent", "eat"), Some(2));       // la projection suit le compte
}

/// T2.9 — trois distinctions : rôles inversés, groupe ≠ classe, tête sans partie ≠ notion.
#[test]
fn t2_09_distinct_skeletons_distinct_ids() {
    let mut t = Takalaya::new("fr");
    let (a, _) = t.compound("eat", &[("agent", "cat"), ("patient", "mouse")], 1).unwrap();
    let (b, _) = t.compound("eat", &[("agent", "mouse"), ("patient", "cat")], 1).unwrap();
    assert_ne!(a, b);
    let g = t.group("chat", &[("attribut", "bleu")]).unwrap();
    assert_ne!(g, t.find_id("chat").unwrap());
    assert!(t.is_compound(g) && !t.is_compound(t.find_id("chat").unwrap()));
    let (rain, _) = t.compound("pleuvoir", &[], 1).unwrap();
    assert_ne!(rain, t.find_id("pleuvoir").unwrap());
    assert!(t.is_compound(rain));
}

/// T2.10 — `skeleton_of(find(sk)) == sk` ; une partie invalide ne crée rien.
#[test]
fn t2_10_skeleton_roundtrip_and_refusal() {
    let mut t = Takalaya::new("fr");
    let (e, _) = t.compound("eat", &[("agent", "cat"), ("patient", "mouse")], 1).unwrap();
    assert_eq!(t.find("eat", &[("patient", "mouse"), ("agent", "cat")]), Some(e));
    assert_eq!(t.find("eat", &[("agent", "cat")]), None);            // pas la même structure
    let sk = t.skeleton_of(e).unwrap();
    assert_eq!(sk.head(&LAYOUT), t.find_id("eat"));
    let (n, l) = (t.notion_count(), t.global_links_count());
    assert_eq!(t.compound("eat", &[("agent", "")], 1), Err(TakalayaError::Symbol(takalaya::symbols::SymbolError::EmptyName)));
    assert_eq!((t.notion_count(), t.global_links_count()), (n, l));
    // un id de composé n'est jamais une notion nommée, et le rendu le montre
    assert_eq!(t.render(e), "eat{agent: cat, patient: mouse}");
}

/// T2.11 — le rendu, le texte, et « un composé n'a pas de nom ».
#[test]
fn t2_11_render_and_text() {
    let mut t = Takalaya::new("fr");
    let g = t.group("mouse", &[("attribut", "blue")]).unwrap();
    let e = t.event("eat", &[("agent", "cat"), ("patient", "blue mouse")]).unwrap();
    let _ = g;
    let e2 = t.event("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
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
    let mut t = Takalaya::new("fr");
    let e = t.event("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
    t.event("eat", &[("agent", "cat"), ("patient", "mouse")]).unwrap();
    let path = std::env::temp_dir().join("takalaya_t2_12.rkyv");
    t.save(&path).unwrap();
    let back = Takalaya::load(&path).unwrap();
    assert_eq!(back.find("eat", &[("agent", "cat"), ("patient", "mouse")]), Some(e));
    assert_eq!(back.compound_count(e), Some(2));
    assert_eq!(back.occurrences_of("mouse", "patient"), vec![e]);
    assert!(back.is_id(e, "événement"));
    std::fs::remove_file(&path).ok();
}

/// T2.13 — la projection : le groupe ET sa tête reçoivent le profil ; pas le modificateur.
#[test]
fn t2_13_projection_on_head_chain() {
    let mut t = Takalaya::new("fr");
    let g = t.group("army", &[("attribut", "united_states")]).unwrap();
    let e = t.event_ids("build", &[("agent", g)]).unwrap();
    assert_eq!(t.weight_role("army", "agent", "build"), Some(1));
    assert_eq!(t.weight_role_id(g, "agent", "build"), Some(1));
    assert_eq!(t.weight_role("united_states", "agent", "build"), None);
    assert!(t.is_top_level(e) && !t.is_top_level(g));
}

/// T2.14 — les deux lectures : somme sur les rôles / tranche par rôle.
#[test]
fn t2_14_two_readings() {
    let mut t = Takalaya::new("fr");
    t.accumulate_role("army", "agent", "build", 1).unwrap();
    t.accumulate_role("army", "patient", "build", 2).unwrap();
    assert_eq!(t.weight("army", "build"), Some(3));
    assert_eq!(t.links("army"), vec![("build", 3)]);
    assert_eq!(t.links_role("army", "agent"), vec![("build", 1)]);
}

/// T2.15 — les marges suivent la projection (PMI non nul des deux côtés).
#[test]
fn t2_15_margins_follow_projection() {
    let mut t = Takalaya::new("fr");
    let g = t.group("army", &[("attribut", "united_states")]).unwrap();
    t.event_ids("build", &[("agent", g)]).unwrap();
    t.accumulate_role("dam", "patient", "build", 5).unwrap();
    t.sleep();                                                     // global_pmi_update
    assert!(t.pmi_role("army", "agent", "build").unwrap() >= 0.0);
    assert!(t.pmi_role_id(g, "agent", "build").is_some());
}

/// T2.16 — les occurrences et les participants.
#[test]
fn t2_16_occurrences_and_participants() {
    let mut t = Takalaya::new("fr");
    let e = t.event("build", &[("agent", "army"), ("patient", "dam"), ("lieu", "valley")]).unwrap();
    assert_eq!(t.occurrences_of("dam", "patient"), vec![e]);
    let ps = t.participants(e);
    assert_eq!(ps.len(), 3);
    assert!(ps.iter().any(|(r, p)| *r == "lieu" && p == "valley"));
}

/// T2.17 — matching : la subsomption.
#[test]
fn t2_17_matching_subsumes() {
    let mut t = Takalaya::new("fr");
    let e = t.event("build", &[("agent", "army"), ("patient", "dam"), ("lieu", "valley")]).unwrap();
    assert_eq!(t.matching(Some("build"), &[("patient", "dam")], &[], &[]), vec![e]);
    assert_eq!(t.matching(None, &[("patient", "dam"), ("lieu", "valley")], &[], &[]), vec![e]);
    assert!(t.matching(Some("build"), &[("lieu", "river")], &[], &[]).is_empty());
    assert!(t.matching(Some("build"), &[("patient", "dam")], &[("lieu", "valley")], &[]).is_empty());   // interdit
    assert_eq!(t.matching(None, &[], &[], &["événement"]).len(), 0);   // une nature seule n'est pas une table d'événements (D52.3) — par tête
    assert_eq!(t.matching(Some("build"), &[], &[], &[]), vec![e]);      // tous les build
}

/// T2.18 — « army » trouve l'événement dont l'agent est le GROUPE army{…}.
#[test]
fn t2_18_matching_through_head_groups() {
    let mut t = Takalaya::new("fr");
    let g = t.group("army", &[("attribut", "united_states")]).unwrap();
    let e = t.event_ids("build", &[("agent", g)]).unwrap();
    assert_eq!(t.matching(Some("build"), &[("agent", "army")], &[], &[]), vec![e]);
    assert_eq!(t.matching(Some("build"), &[("agent", "united_states")], &[], &[]), Vec::<u32>::new());
}

/// T2.19 — performance : 100 000 événements à 3 rôles, matching < 1 ms, occurrences < 1 ms.
#[test]
#[ignore]
fn t2_19_perf_matching() {
    let mut t = Takalaya::new("fr");
    let names: Vec<String> = (0..20_000).map(|i| format!("n{i}")).collect();
    let verbs = ["build", "eat", "see", "give", "take"];
    let tt = Instant::now();
    for i in 0..100_000usize {
        let v = verbs[i % 5];
        t.event(v, &[("agent", &names[i % 20_000]), ("patient", &names[(i * 7 + 1) % 20_000]), ("lieu", &names[(i * 13 + 2) % 20_000])]).unwrap();
    }
    println!("T2.19 ingestion : {:?} pour 100 000 événements", tt.elapsed());
    let tt = Instant::now();
    let r = t.matching(Some("build"), &[("agent", "n5"), ("patient", "n36")], &[], &[]);
    let d = tt.elapsed();
    println!("T2.19 matching : {:?} → {} résultats", d, r.len());
    assert!(d.as_micros() < 1_000, "trop lent : {d:?}");
    let tt = Instant::now();
    let o = t.occurrences_of("n5", "agent");
    let d = tt.elapsed();
    println!("T2.19 occurrences : {:?} → {}", d, o.len());
    assert!(d.as_micros() < 1_000);
}

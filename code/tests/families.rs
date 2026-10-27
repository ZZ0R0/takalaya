//! Étape 10, T10.10–T10.12 : les familles appartiennent à la BASE (D58). Celui qui remplit la base choisit leurs
//! numéros à sa création ; takalaya les relit dans la base, n'en écrit aucun, et range sans les interpréter
//! les familles que la base ne déclare pas (les familles libres).
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
use takalaya::{Families, Takalaya, TakalayaError, SIMILAIRE};

/// Le même remplissage pour toutes les bases : quatre co-occurrences, trois phrases, une déduction de nuit, le sommeil.
fn fill(t: &mut Takalaya) {
    t.assoc_s("math", "science", 2).unwrap();
    t.assoc_s("math", "calcul", 3).unwrap();
    t.assoc_s("physique", "science", 4).unwrap();
    t.assoc_s("physique", "calcul", 1).unwrap();
    t.event_s("build", &[("agent", "army"), ("patient", "dam")]).unwrap();
    t.event_s("build", &[("agent", "army"), ("patient", "dam")]).unwrap();
    t.event_s("build", &[("agent", "beaver"), ("patient", "dam")]).unwrap();
    let (math, physique) = (t.w("math"), t.w("physique"));
    t.link_derived(math, SIMILAIRE, physique, 0.85).unwrap();
    t.sleep();
}

/// T10.10 — une famille LIBRE se range et se lit ; une famille déclarée est refusée par cette porte ; ni la famille
/// comptée, ni la marge, ni le z_alpha ne bougent ; la famille libre survit au disque et à la Snapshot.
#[test]
fn t10_10_free_family() {
    const PROVENANCE: u8 = 4; // une famille que ce remplisseur invente : « ce document cite ce mot »
    let mut t = Takalaya::new("fr", FAMILIES);
    fill(&mut t);
    let (report, army, cite) = (t.w("rapport_2026"), t.w("army"), t.r("cite"));
    let (z_alpha_before, links_before) = (t.z_alpha().0, t.global_links_count());
    t.accumulate_in_family(report, PROVENANCE, cite, army, 2).unwrap();
    t.accumulate_in_family(report, PROVENANCE, cite, army, 1).unwrap();
    assert_eq!(t.weight_in_family(report, PROVENANCE, cite, army), Some(3));
    assert_eq!(t.links_in_family(report, PROVENANCE, cite), vec![(army, 3)]);
    assert_eq!(t.sources_in_family(army, PROVENANCE, cite), vec![report]);
    assert_eq!(t.weight(report, cite, army), None);                     // la famille comptée ne la voit pas
    assert_eq!((t.z_alpha().0, t.global_links_count()), (z_alpha_before, links_before)); // ni marge ni z_alpha
    t.replace_in_family(report, PROVENANCE, cite, army, 1).unwrap();
    assert_eq!(t.weight_in_family(report, PROVENANCE, cite, army), Some(1));
    for declared in [FAMILIES.structure, FAMILIES.stats, FAMILIES.nature, FAMILIES.derived] {
        assert_eq!(t.accumulate_in_family(report, declared, cite, army, 1), Err(TakalayaError::DeclaredFamily(declared)));
    }
    let path = std::env::temp_dir().join("takalaya_t10_10.rkyv");
    t.save(&path).unwrap();
    let loaded = Takalaya::load(&path).unwrap();
    assert_eq!(loaded.families(), FAMILIES);                            // la base rechargée dit elle-même ses familles
    assert_eq!(loaded.weight_in_family(report, PROVENANCE, cite, army), Some(1));
    t.export_snapshot(&path).unwrap();
    let imported = Takalaya::import_snapshot(&path).unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(imported.families(), FAMILIES);
    let (report, army, cite) = (imported.id("rapport_2026").unwrap(), imported.id("army").unwrap(), imported.vocabulary_id("cite").unwrap());
    assert_eq!(imported.weight_in_family(report, PROVENANCE, cite, army), Some(1));
}

/// T10.11 — la même base, remplie avec d'autres numéros de famille, répond exactement pareil : takalaya ne dépend
/// d'aucune valeur. Seul l'octet de famille des clés diffère sur le disque.
#[test]
fn t10_11_answers_do_not_depend_on_family_numbers() {
    let other = Families { structure: 7, stats: 5, nature: 3, derived: 1 };
    let (mut a, mut b) = (Takalaya::new("fr", FAMILIES), Takalaya::new("fr", other));
    fill(&mut a);
    fill(&mut b);
    assert_eq!(b.families(), other);
    let (math, science, army, build, dam) = (a.id("math").unwrap(), a.id("science").unwrap(), a.id("army").unwrap(), a.id("build").unwrap(), a.id("dam").unwrap());
    assert_eq!((b.id("math"), b.id("army"), b.id("build"), b.id("dam")), (Some(math), Some(army), Some(build), Some(dam))); // mêmes ids
    let (agent, assoc) = (a.vocabulary_id("agent").unwrap(), a.vocabulary_id("assoc").unwrap());
    assert_eq!((a.weight(army, agent, build), b.weight(army, agent, build)), (Some(2), Some(2)));
    assert_eq!(a.links_all(math), b.links_all(math));
    assert_eq!(a.pmi(math, assoc, science), b.pmi(math, assoc, science));
    assert!(a.pmi(math, assoc, science).unwrap() > 0.0);
    assert_eq!(a.closests(math), b.closests(math));
    let event = a.find_s("build", &[("agent", "army"), ("patient", "dam")]).unwrap();
    assert_eq!(b.find_s("build", &[("agent", "army"), ("patient", "dam")]), Some(event));
    assert_eq!((a.compound_count(event), b.compound_count(event)), (Some(2), Some(2)));
    assert_eq!(a.matching_s(Some("build"), &[("patient", "dam")], &[], &[]), b.matching_s(Some("build"), &[("patient", "dam")], &[], &[]));
    let (verbe_a, verbe_b) = (a.prose_ids().unwrap().verbe, b.prose_ids().unwrap().verbe);
    assert_eq!(verbe_a, verbe_b);                                     // la prose est écrite au même moment dans les deux bases
    assert!(a.is(build, verbe_a) && b.is(build, verbe_b));
    assert_eq!(a.members(verbe_a), b.members(verbe_b));
    assert_eq!(a.derived(math, SIMILAIRE), b.derived(math, SIMILAIRE));
    assert_eq!(a.to_text(), b.to_text());
    // sur le disque : l'arête army →agent→ build est rangée sous l'octet 1 dans a, sous l'octet 5 dans b
    assert_eq!(a.memory().weight(army, 1, agent, build), Some(2));
    assert_eq!(b.memory().weight(army, 5, agent, build), Some(2));
    assert_eq!(b.memory().weight(army, 1, agent, build), None);        // l'octet 1 est la famille dérivée de b
    // la Snapshot de b rapporte ses familles : l'import reconstruit une base rangée comme b
    let path = std::env::temp_dir().join("takalaya_t10_11.rkyv");
    b.export_snapshot(&path).unwrap();
    let imported = Takalaya::import_snapshot(&path).unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(imported.families(), other);
    let (army, build, agent, dam) = (imported.id("army").unwrap(), imported.id("build").unwrap(), imported.vocabulary_id("agent").unwrap(), imported.id("dam").unwrap());
    assert_eq!(imported.weight(army, agent, build), Some(2));
    assert_eq!(imported.weight_all(dam, build), Some(3));
}

/// T10.12 — deux fonctions dans une même famille mêleraient leurs arêtes (une nature compterait dans la marge) : `new` refuse.
#[test]
#[should_panic(expected = "deux fonctions de famille partagent un numéro")]
fn t10_12_families_must_be_distinct() {
    let _ = Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 1, derived: 3 });
}

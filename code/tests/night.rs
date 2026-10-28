//! Étape 8, T8.15–T8.19 : la nuit — schémas (M1), exceptions, prédiction masquée (M3), alias, perf.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
#[path = "common/walk.rs"]
mod parcours;
use parcours::Parcours;
use std::time::Instant;
use takalaya::memory::Skeleton;
use takalaya::reserved::KIND;
use takalaya::night;
use takalaya::Takalaya;

fn m1_base(noise: usize) -> Takalaya {
    let mut t = Takalaya::new("fr", FAMILIES);
    let carnivores = ["chat", "renard", "chouette", "belette"];
    let rongeurs = ["souris", "mulot", "campagnol"];
    for c in carnivores { t.accumulate_s(c, "is_a", "carnivore", 50).unwrap(); }
    for r in rongeurs { t.accumulate_s(r, "is_a", "rongeur", 50).unwrap(); }
    for c in carnivores { for r in rongeurs { for _ in 0..2 { t.event_s("manger", &[("agent", c), ("patient", r)]).unwrap(); } } }   // 12 instances, compte 2
    for i in 0..noise {                                                                                                   // du bruit : des paires uniques
        let (a, b, v) = (format!("a{i}"), format!("b{i}"), format!("v{}", i % 7));
        t.event_s(&v, &[("agent", &a), ("patient", &b)]).unwrap();
    }
    t
}

/// T8.15 — M1 : la règle plantée ressort avec support 12 ; aucun schéma de support ≥ 3 sur le bruit.
#[test]
fn t8_15_planted_rule_is_found_and_noise_is_not() {
    let t = m1_base(1000);
    let ids = t.ids_clone();
    let (layer, stats) = night::schemas(t.memory(), &ids, 3, 1.0);
    let (manger, agent, patient) = (t.id("manger").unwrap(), t.vocabulary_id("agent").unwrap(), t.vocabulary_id("patient").unwrap());
    let (carnivore, rongeur) = (t.id("carnivore").unwrap(), t.id("rongeur").unwrap());
    let target = Skeleton::canonical(&t.memory().layout(), manger, &[(agent, carnivore), (patient, rongeur)]);
    let id = layer.adds.find(&target).expect("le schéma existe dans le calque");
    let st = stats.iter().find(|s| s.id == id).unwrap();
    assert_eq!(st.support, 12);
    assert_eq!(st.num, 24);
    assert!((st.coverage - 1.0).abs() < 1e-6, "{}", st.coverage);          // 24 / 24 : tous les manger à agent carnivore suivent le motif
    assert_eq!(st.level, 2);
    for s in &stats { assert_eq!(layer.adds.head(s.id).or_else(|| t.memory().head(s.id)), Some(manger), "un schéma sur le bruit : {s:?}", s = s.id); }
    assert!(layer.adds.links(id, FAMILIES.derived, t.vocabulary_id("instance").unwrap()).len() == 8);   // 8 instances gardées sur 12
    let _ = KIND;
}

/// T8.16 — les exceptions : « les oiseaux volent » (couverture ≥ 0,5) + « le pingouin ne vole pas ».
#[test]
fn t8_16_exceptions() {
    let mut t = Takalaya::new("fr", FAMILIES);
    for b in ["moineau", "merle", "aigle", "mésange", "pingouin"] { t.accumulate_s(b, "is_a", "oiseau", 40).unwrap(); }
    for b in ["moineau", "merle", "aigle", "mésange"] { for _ in 0..3 { t.event_s("voler", &[("agent", b)]).unwrap(); } }
    for _ in 0..5 { t.event_s("voler", &[("agent", "pingouin"), ("polarité", "non")]).unwrap(); }
    let ids = t.ids_clone();
    let (sch, stats) = night::schemas(t.memory(), &ids, 3, 1.0);
    let (voler, agent, oiseau) = (t.id("voler").unwrap(), t.vocabulary_id("agent").unwrap(), t.id("oiseau").unwrap());
    let s = sch.adds.find(&Skeleton::canonical(&t.memory().layout(), voler, &[(agent, oiseau)])).expect("voler{[oiseau]}");
    let st = stats.iter().find(|x| x.id == s).unwrap();
    assert!(st.coverage >= 0.5, "{}", st.coverage);
    let exc = night::exceptions(t.memory(), &sch, &stats, 0.5, 1.0);
    let pingouin = t.id("pingouin").unwrap();
    let e = exc.adds.links(pingouin, FAMILIES.derived, t.vocabulary_id("exception").unwrap());
    assert_eq!(e, vec![(s, 5)]);
    // via la façade : la nuit entière, puis la lecture du jour
    let report = t.night();
    assert!(report.schemas >= 1 && report.exceptions >= 1, "{report:?}");
    assert!(!t.derived_ids_s(pingouin, "exception").is_empty());
}

/// T8.17 — M3 : la prédiction masquée « à la classe près » sur la base M1 : ≥ 60 % pour manger.
#[test]
fn t8_17_masked_prediction() {
    let t = m1_base(0);
    let res = night::motifs(t.memory(), 100);
    let manger = t.id("manger").unwrap();
    let patient = t.vocabulary_id("patient").unwrap();
    let lecture = res.iter().find(|((roles, h), _, _)| *h == manger && roles == &vec![KIND, patient]).expect("motif lecture/patient pour manger");
    assert!(lecture.2 >= 12, "tentatives : {}", lecture.2);
    assert!(lecture.1 >= 0.6, "précision à la classe près : {}", lecture.1);
}

/// T8.18 — alias : deux notions de même profil → confondues le jour (resolve), fusionnées la nuit.
#[test]
fn t8_18_alias_then_merge() {
    let mut t = Takalaya::new("fr", FAMILIES);
    // deux profils identiques ET riches (≥ 10 voisins : la garde de l'alias, D49)
    for (i, w) in ["roue", "moteur", "route", "volant", "essence", "frein", "phare", "siège", "pneu", "garage", "vitesse", "coffre"].iter().enumerate() {
        t.assoc_s("auto", w, 10 - i as u32 / 2).unwrap(); t.assoc_s("voiture", w, 10 - i as u32 / 2).unwrap();
    }
    t.assoc_s("vélo", "roue", 10).unwrap(); t.assoc_s("vélo", "pédale", 9).unwrap();
    let e1 = t.event_s("conduire", &[("patient", "auto")]).unwrap();
    let e2 = t.event_s("conduire", &[("patient", "voiture")]).unwrap();
    let (auto, voiture) = (t.id("auto").unwrap(), t.id("voiture").unwrap());
    assert_eq!(t.compute_aliases(0.9), 1);
    assert_eq!(t.resolve(voiture), auto);                                    // le jour : confondues
    assert_eq!(t.resolve(t.id("vélo").unwrap()), t.id("vélo").unwrap());
    let report = t.night();
    assert_eq!(report.aliases, 1);
    assert_eq!(t.id("voiture"), Some(auto));                            // l'étiquette dénote le survivant
    assert_eq!(t.weight_all_s("auto", "roue"), Some(20));                          // comptes sommés (10 + 10)
    assert_eq!(t.find_s("conduire", &[("patient", "auto")]), Some(e1));        // les deux composés réempreints : un seul
    assert_eq!(t.compound_count(e1), Some(2));
    assert!(t.compound_count(e2).is_none() || e2 == e1);
}

/// T8.19 — perf : la nuit complète sur 100 000 événements (× 10 pour l'échelle du cahier des charges).
#[test]
#[ignore]
fn t8_19_perf_night() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..20_000).map(|i| format!("n{i}")).collect();
    for (index, name) in names.iter().enumerate() { t.accumulate_s(name, "is_a", &format!("c{}", index % 200), 5).unwrap(); }
    let verbs = ["build", "eat", "see", "give", "take"];
    for i in 0..100_000usize {
        t.event_s(verbs[i % 5], &[("agent", &names[i % 20_000]), ("patient", &names[(i * 7 + 1) % 20_000])]).unwrap();
    }
    let tt = Instant::now();
    let r = t.night();
    println!("T8.19 nuit sur 100 000 événements : {:?} — {r:?}", tt.elapsed());
    assert!(tt.elapsed().as_secs() < 60);
}

/// T8.24 — D93 : la nuit ne construit plus la liste entière de `similarity`. Sur une base à moyeux (un verbe porte la moitié des
/// événements, des notions à profil identique), pour chaque notion, sur les PMI ET sur les comptes : `similarity_ranked` en `Top(k)`
/// rend exactement les `k` premiers de `similarity` (mêmes ids, mêmes bits), et en `AtLeast(s)` exactement ses éléments de score ≥ s ;
/// `alias` et `similaires` rendent ce que rendrait l'ancien calcul (l'alias des jumeaux est trouvé).
#[test]
fn t8_24_ranked_similarity_equals_reference() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..400).map(|i| format!("n{i}")).collect();
    let verbs: Vec<String> = (0..40).map(|i| if i == 0 { "direct".to_string() } else { format!("v{i}") }).collect();
    for i in 0..6_000usize {
        let verb = if i % 2 == 0 { &verbs[0] } else { &verbs[1 + (i * 31 % 39)] };
        let agent = &names[(i * i + 7 * i) % 400];
        let patient = &names[(i * 13 + 5) % 400];
        if agent != patient { t.event_s(verb, &[("agent", agent), ("patient", patient)]).unwrap(); }
        let twin = |name: &str| if name == "n4" { "n4 bis".to_string() } else { name.to_string() };
        if agent != patient && (agent == "n4" || patient == "n4") { t.event_s(verb, &[("agent", &twin(agent)), ("patient", &twin(patient))]).unwrap(); }
    }
    t.sleep();
    let memory = t.memory();
    for use_pmi in [true, false] {
        let weights = night::InboundWeights::build(memory, use_pmi);
        let mut scratch = night::SimilarityScratch::new(t.allocated() as usize + 1);
        for node_id in memory.ids() {
            let reference = night::similarity(memory, node_id, use_pmi);
            for top in [0usize, 1, 5, 50, 100_000] {
                let ranked = night::similarity_ranked(memory, &weights, node_id, use_pmi, &mut scratch, night::Keep::Top(top));
                assert_eq!(ranked, reference.iter().copied().take(top).collect::<Vec<_>>(), "nœud {node_id}, top {top}, pmi {use_pmi}");
            }
            for threshold in [0.0f32, 0.5, 0.9] {
                let ranked = night::similarity_ranked(memory, &weights, node_id, use_pmi, &mut scratch, night::Keep::AtLeast(threshold));
                let expected: Vec<(u32, f32)> = reference.iter().copied().filter(|&(_, score)| score >= threshold).collect();
                assert_eq!(ranked, expected, "nœud {node_id}, seuil {threshold}, pmi {use_pmi}");
            }
        }
    }
    // l'alias d'avant D93, recopié : les listes entières, le seuil appliqué en lisant
    let is_rich = |node_id: u32| memory.out(node_id).map(|adjacency| adjacency.family(FAMILIES.stats).count() >= night::ALIAS_MIN_PROFILE).unwrap_or(false);
    let notions: Vec<u32> = memory.ids().into_iter().filter(|&node_id| !memory.is_compound(node_id) && is_rich(node_id)).collect();
    let lists: std::collections::HashMap<u32, Vec<(u32, f32)>> = notions.iter().map(|&node_id| (node_id, night::similarity(memory, node_id, true))).collect();
    let mut expected: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for &survivor in &notions {
        for &(other, forward) in &lists[&survivor] {
            if other <= survivor || forward < 0.9 || !is_rich(other) { continue; }
            let backward = lists.get(&other).and_then(|list| list.iter().find(|(candidate, _)| *candidate == survivor)).map_or(0.0, |&(_, score)| score);
            if backward >= 0.9 { expected.entry(other).or_insert(survivor); }
        }
    }
    let aliases: std::collections::HashMap<u32, u32> = night::alias(memory, 0.9, true, &|_, _| true).into_iter().collect();
    assert!(!expected.is_empty());
    assert_eq!(aliases, expected);
    assert!(aliases.contains_key(&t.id("n4 bis").unwrap()));
}

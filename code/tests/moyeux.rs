//! Tests de performance sur une base À MOYEUX (plan 1 de PLAN-REFLEXION §4.2, point 7 ; audit d'optimisation §2.10) : les tests
//! synthétiques des étapes 1 à 10 ont 20 liens par notion et aucun moyeu, ils ne voient ni la tranche lue en parcourant tout l'arbre
//! archivé, ni la nuit quadratique, ni le pli qui hache toute une table. Cette base imite la forme de `2wiki-contextes` (la base
//! canonique de Cortex, illisible par le module V3 : format d'avant D61) :
//!   - un moyeu verbal, `direct`, tête de ~9 % des événements (56 682 sur 600 000 ; la canonique : 70 026) ;
//!   - un moyeu de lieu, `united states`, ~8 % des lieux (14 556 événements ; la canonique : 13 671 sources) ;
//!   - un rôle rare, `origine`, porté par un seul événement de `direct` : sa tranche dans la table entrante de `direct` a 1 arête,
//!     rangée APRÈS les 151 527 autres arêtes de sa table (structure, famille 0 ; profil, famille 1, rôles d'id plus petit).
//!
//! La base est déterministe (un générateur congruentiel, graine fixe) : deux constructions donnent le même fichier.
//!
//! Lancer : `cargo test --release --test moyeux -- --ignored --nocapture --test-threads=1`.
//! `TAKALAYA_MOYEUX_EVENTS` change la taille (600 000 par défaut) ; la nuit (`moyeux_nuit`) se lance à part, sous garde de mémoire :
//! `systemd-run --user --scope -p MemoryMax=20G cargo test --release --test moyeux moyeux_nuit -- --ignored --nocapture`.
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use std::sync::Arc;
use std::time::{Duration, Instant};
use takalaya::archive::ArchivedView;
use takalaya::layer::{View, freeze};
use takalaya::{NodeId, Takalaya};

/// Un générateur congruentiel 64 bits (Knuth MMIX) : le même tirage à chaque construction, sans dépendance.
struct Draw(u64);

impl Draw {
    /// next — Ce qu'elle fait : avance l'état, rend les 32 bits du haut.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 32
    }
    /// unit — Ce qu'elle fait : un réel dans [0, 1).
    fn unit(&mut self) -> f64 {
        self.next() as f64 / 4_294_967_296.0
    }
    /// zipf — À quoi ça sert : un rang tiré selon une loi de Zipf d'exposant 1 sur `n` rangs (le rang 0 est le plus fréquent).
    /// Exemple : sur 1 500 verbes, le rang 0 sort ~12,6 % du temps. Ce qu'elle fait : inverse approchée de la fonction de répartition
    /// (rang ≈ n^u − 1, borné).
    fn zipf(&mut self, n: usize) -> usize {
        let rank = ((n as f64 + 1.0).powf(self.unit()) - 1.0) as usize;
        rank.min(n - 1)
    }
    /// skewed — À quoi ça sert : une loi à tête lourde mais sans moyeu énorme (l'agent, le patient d'un événement).
    /// Ce qu'elle fait : `n × u²`.
    fn skewed(&mut self, n: usize) -> usize {
        let u = self.unit();
        ((n as f64) * u * u) as usize
    }
}

/// Le nombre de jumeaux : les 20 entités les plus fréquentes ont chacune une copie (« entity3 twin ») qui reçoit, dans le même rôle,
/// les mêmes événements qu'elle : la nuit doit les trouver comme alias (même profil, D49).
const TWIN_COUNT: usize = 20;

/// Les ids de la base à moyeux qu'un test relit.
pub struct Hubs {
    pub direct: NodeId,
    pub united_states: NodeId,
    pub origine: NodeId,
    pub agent: NodeId,
    pub lieu: NodeId,
    /// une notion riche (l'agent le plus fréquent), pour `closests`
    pub rich_entity: NodeId,
    pub entities: Vec<NodeId>,
}

/// event_count — Ce qu'elle fait : `TAKALAYA_MOYEUX_EVENTS`, 600 000 par défaut.
pub fn event_count() -> usize {
    std::env::var("TAKALAYA_MOYEUX_EVENTS").ok().and_then(|text| text.parse().ok()).unwrap_or(600_000)
}

/// build_hub_base — À quoi ça sert : la base à moyeux, de `events` événements.
/// Exemple : `build_hub_base(600_000)` : 200 000 entités, 1 500 verbes, 5 000 lieux, 2 000 dates ; `direct` porte 56 682
/// événements. Ce qu'elle fait : crée les noms, puis chaque événement : un verbe (Zipf sur 1 500), un agent et un patient (tête lourde
/// sur les entités), un lieu (30 %, Zipf sur les lieux), une date (20 %) ; le 1 000ᵉ événement de `direct` reçoit `origine` ; un
/// événement où paraît une des 20 premières entités est réécrit une seconde fois avec son jumeau à sa place. Puis `sleep`.
pub fn build_hub_base(events: usize) -> (Takalaya, Hubs) {
    let mut t = Takalaya::new("en", FAMILIES);
    let entity_count = (events / 3).max(1_000);
    let (verb_count, place_count, date_count) = (1_500usize, 5_000usize, 2_000usize);
    let agent = t.role("agent").unwrap();
    let patient = t.role("patient").unwrap();
    let lieu = t.role("lieu").unwrap();
    let moment = t.role("moment").unwrap();
    let origine = t.role("origine").unwrap();
    let verbs: Vec<NodeId> = (0..verb_count).map(|index| t.intern(&if index == 0 { "direct".to_string() } else { format!("verb{index}") }).unwrap()).collect();
    let places: Vec<NodeId> = (0..place_count).map(|index| t.intern(&if index == 0 { "united states".to_string() } else { format!("place{index}") }).unwrap()).collect();
    let dates: Vec<NodeId> = (0..date_count).map(|index| t.intern(&format!("{}", 1000 + index)).unwrap()).collect();
    let entities: Vec<NodeId> = (0..entity_count).map(|index| t.intern(&format!("entity{index}")).unwrap()).collect();
    let twins: Vec<NodeId> = (0..TWIN_COUNT).map(|index| t.intern(&format!("entity{index} twin")).unwrap()).collect();
    let mut draw = Draw(0x007a_6b61_6c61_7961);
    let mut direct_seen = 0usize;
    for _ in 0..events {
        let verb_rank = draw.zipf(verb_count);
        let mut parts = vec![(agent, entities[draw.skewed(entity_count)])];
        let patient_node_id = entities[draw.skewed(entity_count)];
        if patient_node_id != parts[0].1 {
            parts.push((patient, patient_node_id));
        }
        if draw.unit() < 0.3 {
            parts.push((lieu, places[draw.zipf(place_count)]));
        }
        if draw.unit() < 0.2 {
            parts.push((moment, dates[draw.skewed(date_count)]));
        }
        if verb_rank == 0 {
            direct_seen += 1;
            if direct_seen == 1_000 {
                parts.push((origine, places[1]));
            }
        }
        t.event(verbs[verb_rank], &parts).unwrap();
        let twin_parts: Vec<(NodeId, NodeId)> = parts
            .iter()
            .map(|&(role, part)| match entities[..TWIN_COUNT].iter().position(|&entity| entity == part) {
                Some(twin_index) => (role, twins[twin_index]),
                None => (role, part),
            })
            .collect();
        if twin_parts != parts {
            t.event(verbs[verb_rank], &twin_parts).unwrap();
        }
    }
    t.sleep();
    let rich_entity = entities[0];
    let hubs = Hubs { direct: verbs[0], united_states: places[0], origine, agent, lieu, rich_entity, entities };
    (t, hubs)
}

/// resident_bytes — la mémoire résidente du processus (RSS), lue dans `/proc/self/statm`.
fn resident_bytes() -> usize {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    statm.split_whitespace().nth(1).and_then(|pages| pages.parse::<usize>().ok()).unwrap_or(0) * 4096
}

/// peak_resident_bytes — le pic de mémoire résidente du processus (`VmHWM`, `/proc/self/status`).
fn peak_resident_bytes() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find(|line| line.starts_with("VmHWM:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|kib| kib.parse::<usize>().ok())
        .unwrap_or(0)
        * 1024
}

/// timed — Ce qu'elle fait : la durée MÉDIANE de `repeats` appels de `run` (et le résultat du dernier).
fn timed<T>(repeats: usize, mut run: impl FnMut() -> T) -> (Duration, T) {
    let mut durations = Vec::with_capacity(repeats);
    let mut last = None;
    for _ in 0..repeats {
        let started = Instant::now();
        last = Some(std::hint::black_box(run()));
        durations.push(started.elapsed());
    }
    durations.sort();
    (durations[repeats / 2], last.unwrap())
}

/// MOY.1 — la base à moyeux : construction, sauvegarde, chargement, ouverture en archive ; puis les lectures de moyeux sur la base
/// chargée et sur l'archive (mêmes résultats, temps imprimés) : la tranche rare `origine` de `direct` (1 arête derrière 151 527),
/// `sources_all(direct)`, `sources_in_family(direct, agent)`, `closests` d'une notion riche, `links_typed` du moyeu de lieu ; enfin la
/// lecture à travers une vue à un calque d'une seule arête (le pli).
#[test]
#[ignore]
fn moyeux_lectures() {
    let events = event_count();
    let started = Instant::now();
    let (t, hubs) = build_hub_base(events);
    let built = started.elapsed();
    let stats = FAMILIES.stats;
    let structure = FAMILIES.structure;
    let direct_in = t.memory().r#in(hubs.direct).map(|adjacency| adjacency.len()).unwrap_or(0);
    println!("MOY.1 construction : {built:?} pour {events} événements ; {} nœuds ; table entrante de direct : {direct_in} arêtes", t.allocated());
    let path = std::env::temp_dir().join("takalaya_moyeux.rkyv");
    let before_save = resident_bytes();
    reset_peak();
    let (saved, ()) = timed(1, || t.save(&path).unwrap());
    let save_peak = peak_resident_bytes().saturating_sub(before_save);
    let file_len = std::fs::metadata(&path).unwrap().len();
    let before_load = resident_bytes();
    reset_peak();
    let (loaded_in, loaded) = timed(1, || Takalaya::load(&path).unwrap());
    let load_peak = peak_resident_bytes().saturating_sub(before_load);
    let loaded_rss = resident_bytes().saturating_sub(before_load);
    println!(
        "MOY.1 save : {saved:?}, pic +{:.1} Mo ; fichier {:.1} Mo ; load : {loaded_in:?}, pic +{:.1} Mo, RSS +{:.1} Mo",
        save_peak as f64 / 1e6, file_len as f64 / 1e6, load_peak as f64 / 1e6, loaded_rss as f64 / 1e6
    );
    let (opened_in, archive) = timed(1, || ArchivedView::open(&path).unwrap());
    println!("MOY.1 ouverture en archive : {opened_in:?}");

    // la tranche rare : 1 arête, rangée après toutes les autres de la table entrante de direct
    let (rare_loaded, rare_live) = timed(101, || loaded.sources_in_family(hubs.direct, stats, hubs.origine));
    let (rare_archived, rare_archive) = timed(101, || archive.sources_in_family(hubs.direct, stats, hubs.origine));
    assert_eq!(rare_live, rare_archive);
    assert_eq!(rare_live.len(), 1);
    println!("MOY.1 tranche origine de direct (1 arête) : chargée {rare_loaded:?} ; archive {rare_archived:?}");

    // une grande tranche : les agents de direct (profil)
    let (agents_loaded, agents_live) = timed(21, || loaded.sources_in_family(hubs.direct, stats, hubs.agent));
    let (agents_archived, agents_archive) = timed(21, || archive.sources_in_family(hubs.direct, stats, hubs.agent));
    assert_eq!(agents_live, agents_archive);
    println!("MOY.1 tranche agent de direct ({} sources) : chargée {agents_loaded:?} ; archive {agents_archived:?}", agents_live.len());

    // toutes les sources de direct, triées par compte (D19)
    let (all_loaded, all_live) = timed(11, || loaded.sources_all(hubs.direct));
    let (all_archived, all_archive) = timed(11, || archive.sources_all(hubs.direct));
    assert_eq!(all_live, all_archive);
    println!("MOY.1 sources_all(direct) ({} sources) : chargée {all_loaded:?} ; archive {all_archived:?}", all_live.len());

    // les événements de direct (famille des structures, rôle kind)
    let kind = loaded.memory().layout().kind;
    let (occ_loaded, occ_live) = timed(11, || loaded.occurrences(hubs.direct, kind));
    let (occ_archived, occ_archive) = timed(11, || archive.occurrences(hubs.direct, kind));
    assert_eq!(occ_live, occ_archive);
    println!("MOY.1 occurrences(direct, kind) ({} événements) : chargée {occ_loaded:?} ; archive {occ_archived:?}", occ_live.len());

    // closests d'une notion riche (les appelants n'en gardent que 5)
    let (closest_loaded, closest_live) = timed(5, || loaded.closests(hubs.rich_entity));
    let (closest_archived, closest_archive) = timed(5, || archive.closests(hubs.rich_entity));
    assert_eq!(closest_live, closest_archive);
    println!("MOY.1 closests(entité riche) ({} candidats) : chargée {closest_loaded:?} ; archive {closest_archived:?}", closest_live.len());
    // D95 : les 5 premiers seulement, et les 200 premières sources (ce que Cortex garde)
    let (top_loaded, top_live) = timed(5, || loaded.closests_top(hubs.rich_entity, 5));
    let (top_archived, top_archive) = timed(5, || archive.closests_top(hubs.rich_entity, 5));
    assert_eq!(top_live, closest_live[..5]);
    assert_eq!(top_archive, closest_live[..5]);
    let (sources_top_loaded, sources_top) = timed(11, || loaded.sources_all_top(hubs.direct, 200));
    let (sources_top_archived, _) = timed(11, || archive.sources_all_top(hubs.direct, 200));
    assert_eq!(sources_top, all_live[..200]);
    println!("MOY.1 closests_top(entité riche, 5) : chargée {top_loaded:?} ; archive {top_archived:?} ; sources_all_top(direct, 200) : chargée {sources_top_loaded:?} ; archive {sources_top_archived:?}");

    // matching sur un moyeu : les événements de direct dont l'agent est la notion riche (`motifs` de la nuit, les requêtes de Cortex)
    let (match_loaded, match_live) = timed(21, || loaded.matching(Some(hubs.direct), &[(hubs.agent, hubs.rich_entity)], &[], &[]));
    let (match_archived, match_archive) = timed(21, || archive.matching(Some(hubs.direct), &[(hubs.agent, hubs.rich_entity)], &[], &[]));
    assert_eq!(match_live, match_archive);
    println!("MOY.1 matching(direct, agent: entité riche) ({} composés) : chargée {match_loaded:?} ; archive {match_archived:?}", match_live.len());

    // les lectures ponctuelles d'un moyeu : la tête et les parties d'un événement de direct, les liens du lieu-moyeu
    let some_event = occ_live[occ_live.len() / 2];
    let (head_loaded, _) = timed(1001, || loaded.head(some_event));
    let (head_archived, _) = timed(1001, || archive.head(some_event));
    let (us_loaded, us_live) = timed(101, || loaded.links_typed(hubs.united_states));
    let (us_archived, us_archive) = timed(101, || archive.links_typed(hubs.united_states));
    assert_eq!(us_live, us_archive);
    println!("MOY.1 head(événement) : chargée {head_loaded:?} ; archive {head_archived:?} ; links_typed(united states) ({} liens) : chargée {us_loaded:?} ; archive {us_archived:?}", us_live.len());
    let us_structure = loaded.memory().r#in(hubs.united_states).map(|adjacency| adjacency.family(structure).count()).unwrap_or(0);
    println!("MOY.1 united states : {us_structure} arêtes de structure entrantes");

    // le pli : une vue sur la base chargée, un calque d'une seule arête ailleurs
    let base = Arc::new(loaded.into_memory());
    let mut view = View::new(base.clone());
    view.accumulate(hubs.entities[5], hubs.agent, hubs.entities[7], 1).unwrap();
    view.commit();
    let (merged_base, merged_base_rows) = timed(11, || base.r#in(hubs.direct).map(|adjacency| adjacency.iter().count()).unwrap_or(0));
    let (merged_view, merged_view_rows) = timed(11, || view.merged_in(hubs.direct).len());
    assert_eq!(merged_base_rows, merged_view_rows);
    let (out_view, _) = timed(11, || view.merged_out(hubs.entities[0]).len());
    let (head_view, head_found) = timed(1001, || {
        let fold = view.fold();
        takalaya::layer::Read::head(&fold, some_event)
    });
    assert_eq!(head_found, Some(hubs.direct));
    let (occ_view, occ_view_rows) = timed(11, || takalaya::layer::Read::occurrences(&view.fold(), hubs.direct, kind).len());
    assert_eq!(occ_view_rows, base.occurrences(hubs.direct, kind).len());
    let (rare_view, rare_view_rows) = timed(101, || takalaya::layer::Read::sources_of_family(&view.fold(), hubs.direct, stats, hubs.origine).len());
    assert_eq!(rare_view_rows, 1);
    let (links_view, _) = timed(101, || takalaya::layer::Read::links_typed(&view.fold(), hubs.united_states).len());
    println!("MOY.1 pli : occurrences(direct, kind) vue {occ_view:?} ; tranche origine de direct vue {rare_view:?} ; links_typed(united states) vue {links_view:?}");
    println!("MOY.1 pli : table entrante de direct ({merged_view_rows} arêtes) base {merged_base:?} ; vue {merged_view:?} ; merged_out(entité riche) vue {out_view:?} ; head(événement) vue {head_view:?}");
    let _ = freeze;
    drop(archive);
    std::fs::remove_file(&path).ok();
}

/// MOY.2 — le déterminisme de la base à moyeux : deux constructions, deux fichiers identiques octet pour octet ; puis le fichier
/// rechargé et resauvé est identique aussi (le gel des tables ne dépend que de leur contenu).
#[test]
#[ignore]
fn moyeux_deterministe() {
    let events = event_count().min(200_000);
    let first = std::env::temp_dir().join("takalaya_moyeux_a.rkyv");
    let second = std::env::temp_dir().join("takalaya_moyeux_b.rkyv");
    let third = std::env::temp_dir().join("takalaya_moyeux_c.rkyv");
    build_hub_base(events).0.save(&first).unwrap();
    build_hub_base(events).0.save(&second).unwrap();
    Takalaya::load(&first).unwrap().save(&third).unwrap();
    let bytes = std::fs::read(&first).unwrap();
    assert!(bytes == std::fs::read(&second).unwrap(), "deux constructions, deux fichiers différents");
    assert!(bytes == std::fs::read(&third).unwrap(), "chargé puis resauvé : un autre fichier");
    println!("MOY.2 {events} événements : trois fichiers identiques ({} octets)", bytes.len());
    for path in [first, second, third] {
        std::fs::remove_file(path).ok();
    }
}

/// reset_peak — Ce qu'elle fait : remet le pic de mémoire résidente du processus (`VmHWM`) à la mémoire résidente actuelle (écrire
/// « 5 » dans `/proc/self/clear_refs`), pour mesurer le pic d'une étape seule.
fn reset_peak() {
    std::fs::write("/proc/self/clear_refs", "5").ok();
}

/// MOY.3 — la nuit sur la base à moyeux : le temps et le pic de mémoire de chaque étape (les alias, le sommeil, les similaires, les
/// schémas), puis de la nuit entière ; le rapport. À lancer seul, sous garde de mémoire (l'audit a vu 48 Go sur la canonique).
/// `TAKALAYA_MOYEUX_NUIT_SORTIE` : un chemin où sauver la base après la nuit, pour comparer deux versions octet pour octet.
#[test]
#[ignore]
fn moyeux_nuit() {
    let events = event_count();
    let (mut t, _) = build_hub_base(events);
    let gigabytes = |bytes: usize| bytes as f64 / 1e9;
    println!("MOY.3 {events} événements : base construite, RSS {:.2} Go", gigabytes(resident_bytes()));
    reset_peak();
    let started = Instant::now();
    let aliases = t.compute_aliases(0.9);
    println!("MOY.3 compute_aliases : {:?} ({aliases} alias), pic {:.2} Go", started.elapsed(), gigabytes(peak_resident_bytes()));
    reset_peak();
    let started = Instant::now();
    t.sleep();
    println!("MOY.3 sleep : {:?}, pic {:.2} Go", started.elapsed(), gigabytes(peak_resident_bytes()));
    reset_peak();
    let started = Instant::now();
    let similar_layer = takalaya::night::similaires(t.memory(), 50, true);
    println!("MOY.3 similaires(50) : {:?} ({} arêtes), pic {:.2} Go", started.elapsed(), similar_layer.adds.edge_count(), gigabytes(peak_resident_bytes()));
    drop(similar_layer);
    reset_peak();
    let started = Instant::now();
    let report = t.night();
    println!("MOY.3 night : {:?} — {report:?}, pic {:.2} Go", started.elapsed(), gigabytes(peak_resident_bytes()));
    println!("MOY.3 empreinte de la base après la nuit : {:016x}", memory_digest(&t));
    if let Ok(output) = std::env::var("TAKALAYA_MOYEUX_NUIT_SORTIE") {
        t.save(std::path::Path::new(&output)).unwrap();
        println!("MOY.3 base après la nuit sauvée dans {output}");
    }
}

/// fold_digest — Ce qu'elle fait : une empreinte FNV-1a 64 bits d'une suite de nombres (pour comparer deux versions du moteur sans
/// garder les listes).
fn fold_digest(digest: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *digest ^= byte as u64;
        *digest = digest.wrapping_mul(0x0100_0000_01b3);
    }
}

/// memory_digest — À quoi ça sert : comparer deux bases arête par arête, quel que soit le format du fichier (le gel D92 change les
/// octets, pas les arêtes). Ce qu'elle fait : pour chaque id alloué, dans l'ordre : chaque arête sortante (famille, rôle, cible, compte,
/// bits du PMI) et chaque arête entrante (famille, rôle, source, compte), puis la table des motifs ; le tout dans une empreinte FNV-1a.
fn memory_digest(t: &Takalaya) -> u64 {
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    let memory = t.memory();
    for node_id in 1..t.allocated() {
        fold_digest(&mut digest, node_id as u64);
        if let Some(adjacency) = memory.out(node_id) {
            for (key, edge) in adjacency.iter() {
                for value in [key.family as u64, key.role as u64, key.node as u64, edge.count as u64, edge.pmi.to_bits() as u64] {
                    fold_digest(&mut digest, value);
                }
            }
        }
        if let Some(adjacency) = memory.r#in(node_id) {
            for (key, &count) in adjacency.iter() {
                for value in [key.family as u64, key.role as u64, key.node as u64, count as u64] {
                    fold_digest(&mut digest, value);
                }
            }
        }
    }
    for (role_node_ids, head_node_id, confidence) in t.motifs() {
        for role_node_id in role_node_ids {
            fold_digest(&mut digest, role_node_id as u64);
        }
        fold_digest(&mut digest, head_node_id.map_or(0, |id| id as u64));
        fold_digest(&mut digest, confidence.to_bits() as u64);
    }
    digest
}

/// MOY.4 — l'empreinte des lectures : sur 3 000 nœuds tirés (dont les moyeux), `links_typed`, `sources_all`, `occurrences_all`,
/// `head`, `parts`, `closests` (les 50 premiers), lus sur la base chargée ET sur l'archive : les deux empreintes sont égales entre elles,
/// et imprimées pour être comparées entre deux versions du moteur (le gel change les octets du fichier, pas ce qu'on y lit).
#[test]
#[ignore]
fn moyeux_empreinte_des_lectures() {
    let events = event_count().min(300_000);
    let (t, hubs) = build_hub_base(events);
    let path = std::env::temp_dir().join("takalaya_moyeux_empreinte.rkyv");
    t.save(&path).unwrap();
    let loaded = Takalaya::load(&path).unwrap();
    let archive = ArchivedView::open(&path).unwrap();
    let allocated = loaded.allocated() as u64;
    let mut sample: Vec<NodeId> = vec![hubs.direct, hubs.united_states, hubs.rich_entity];
    sample.extend((0..3_000u64).map(|index| 1 + ((index * 7_919_003) % (allocated - 1)) as NodeId));
    let mut digests = [0xcbf2_9ce4_8422_2325u64; 2];
    for &node_id in &sample {
        let mut lines: [Vec<u64>; 2] = [Vec::new(), Vec::new()];
        for (which, line) in lines.iter_mut().enumerate() {
            let (links, sources, occurrences, head, parts, closests) = if which == 0 {
                (loaded.links_typed(node_id), loaded.sources_all(node_id), loaded.occurrences_all(node_id), loaded.head(node_id), loaded.parts(node_id), loaded.closests(node_id))
            } else {
                (archive.links_typed(node_id), archive.sources_all(node_id), archive.occurrences_all(node_id), archive.head(node_id), archive.parts(node_id), archive.closests(node_id))
            };
            for (role, target, count) in links { line.extend([role as u64, target as u64, count as u64]); }
            for (source, count) in sources { line.extend([source as u64, count as u64]); }
            line.extend(occurrences.into_iter().map(|id| id as u64));
            line.push(head.map_or(0, |id| id as u64));
            for (role, part) in parts { line.extend([role as u64, part as u64]); }
            for (candidate, score) in closests.into_iter().take(50) { line.extend([candidate as u64, score.to_bits() as u64]); }
        }
        assert_eq!(lines[0], lines[1], "nœud {node_id} : la base chargée et l'archive ne lisent pas la même chose");
        for (which, line) in lines.iter().enumerate() {
            for &value in line { fold_digest(&mut digests[which], value); }
        }
    }
    println!("MOY.4 {events} événements, {} nœuds lus : empreinte des lectures {:016x}", sample.len(), digests[0]);
    std::fs::remove_file(&path).ok();
}

/// minimum_and_median — Ce qu'elle fait : la durée minimale et la médiane de `repeats` appels de `run`.
fn minimum_and_median(repeats: usize, mut run: impl FnMut()) -> (Duration, Duration) {
    let mut durations: Vec<Duration> = (0..repeats)
        .map(|_| {
            let started = Instant::now();
            run();
            started.elapsed()
        })
        .collect();
    durations.sort();
    (durations[0], durations[repeats / 2])
}

/// MOY.5 — le temps de `save` sur la base à moyeux (D132 et après) : la base construite, puis la base rechargée, sauvées
/// `TAKALAYA_MOYEUX_REPETITIONS` fois (15 par défaut) dans `TAKALAYA_MOYEUX_DOSSIER` (`/dev/shm` par défaut : le disque ne compte pas) ;
/// le minimum et la médiane, la sérialisation seule en mémoire (`rkyv::to_bytes`), et une empreinte FNV des octets (deux versions du
/// moteur qui écrivent le même fichier ont la même). Exemple : `MOY.5 save construite : min 401 ms, médiane 420 ms`.
#[test]
#[ignore]
fn moyeux_sauvegarde() {
    let events = event_count();
    let repeats: usize = std::env::var("TAKALAYA_MOYEUX_REPETITIONS").ok().and_then(|text| text.parse().ok()).unwrap_or(15);
    let folder = std::path::PathBuf::from(std::env::var("TAKALAYA_MOYEUX_DOSSIER").unwrap_or_else(|_| "/dev/shm".to_string()));
    let path = folder.join(format!("takalaya_moy5_{}.rkyv", std::process::id()));
    let (t, _) = build_hub_base(events);
    t.save(&path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for chunk in bytes.chunks(8) {
        let mut word = [0u8; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        fold_digest(&mut digest, u64::from_le_bytes(word));
    }
    println!("MOY.5 {events} événements : {} octets, empreinte {digest:016x}", bytes.len());
    drop(bytes);
    let (minimum, median) = minimum_and_median(repeats, || t.save(&path).unwrap());
    println!("MOY.5 save construite : min {:.1} ms, médiane {:.1} ms", minimum.as_secs_f64() * 1e3, median.as_secs_f64() * 1e3);
    let (minimum, median) = minimum_and_median(repeats, || drop(std::hint::black_box(rkyv::to_bytes::<rkyv::rancor::Error>(&t).unwrap())));
    println!("MOY.5 to_bytes construite : min {:.1} ms, médiane {:.1} ms", minimum.as_secs_f64() * 1e3, median.as_secs_f64() * 1e3);
    drop(t);
    let loaded = Takalaya::load(&path).unwrap();
    let again = folder.join(format!("takalaya_moy5_{}_b.rkyv", std::process::id()));
    let (minimum, median) = minimum_and_median(repeats, || loaded.save(&again).unwrap());
    println!("MOY.5 save rechargée : min {:.1} ms, médiane {:.1} ms", minimum.as_secs_f64() * 1e3, median.as_secs_f64() * 1e3);
    assert!(std::fs::read(&path).unwrap() == std::fs::read(&again).unwrap(), "rechargée puis resauvée : un autre fichier");
    std::fs::remove_file(&path).ok();
    std::fs::remove_file(&again).ok();
}

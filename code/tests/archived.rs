//! Étape 8, T8.12–T8.13 : la forme archivée, ouverte par mmap, lue en place.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
use std::time::Instant;
use takalaya::archive::ArchivedView;
use takalaya::Takalaya;

/// T8.12 — ouverture < 10 ms ; lectures identiques à la base vivante (par id ET par nom).
#[test]
fn t8_12_archived_reads_match_live() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..2_000).map(|i| format!("n{i}")).collect();
    for i in 0..2_000usize { for j in 1..=20usize { let k = (i * 7919 + j * 104_729) % 2_000; if k != i { t.assoc_s(&names[i], &names[k], ((i + j) % 97) as u32 + 1).unwrap(); } } }
    let e = t.event_s("build", &[("agent", "n5"), ("patient", "n36")]).unwrap();
    t.event_s("build", &[("agent", "n5"), ("patient", "n36")]).unwrap();
    let p = std::env::temp_dir().join("takalaya_t8_12.rkyv");
    t.save(&p).unwrap();
    ArchivedView::check(&p).unwrap();                                       // valide une fois
    let tt = Instant::now();
    let v = ArchivedView::open(&p).unwrap();
    let opened = tt.elapsed();
    println!("T8.12 ouverture : {opened:?}");
    if !cfg!(debug_assertions) { assert!(opened.as_millis() < 10); }               // la validation `access` en debug prend ~13 ms ; la référence en release : < 1 ms
    for i in (0..2_000).step_by(37) {
        let (s, k) = (&names[i], &names[(i * 7919 + 3 * 104_729) % 2_000]);
        assert_eq!(v.weight_all(v.id(s).unwrap(), v.id(k).unwrap()), t.weight_all_s(s, k), "{s}→{k}");   // la porte archivée résout les chaînes
        let (si, ki) = (t.id(s).unwrap(), t.id(k).unwrap());
        assert_eq!(v.weight_all(si, ki), t.weight_all_s(s, k));
        let mut a = v.links_all(si); a.sort(); let mut b: Vec<(u32, u32)> = t.memory().links_all(si, FAMILIES.stats); b.sort();
        assert_eq!(a, b);
    }
    assert_eq!(v.compound_count(e), Some(2));
    assert_eq!(v.name(t.id("n42").unwrap()), Some("n42"));
    assert_eq!(v.id("n42"), t.id("n42"));
    assert_eq!(v.id("inconnu"), None);
    std::fs::remove_file(&p).ok();
}

/// T8.13 — cache absent ou périmé → on retombe sur le canonique et on le reconstruit.
#[test]
fn t8_13_fallback_when_missing_or_corrupt() {
    let p = std::env::temp_dir().join("takalaya_t8_13.rkyv");
    std::fs::remove_file(&p).ok();
    assert!(ArchivedView::open(&p).is_err());
    std::fs::write(&p, b"ceci n'est pas une base").unwrap();
    assert!(ArchivedView::check(&p).is_err());
    assert!(Takalaya::open_or_rebuild(&p).is_err());                        // ni cache, ni canonique lisible : erreur propre
    let mut t = Takalaya::new("fr", FAMILIES); t.assoc_s("a", "b", 1).unwrap(); t.save(&p).unwrap();
    let v = Takalaya::open_or_rebuild(&p).unwrap();
    assert_eq!(v.weight_all(v.id("a").unwrap(), v.id("b").unwrap()), Some(1));
    std::fs::remove_file(&p).ok();
}

// ═══════════════════════════════ D60 : l'archive porte toute la lecture ; plusieurs archives, une base ═══════════════════════════════

use takalaya::archive::{compose, decompose, Archives, BASE_SHIFT};
use takalaya::layer::Read;
use takalaya::walk::{self, Cursors, Frontier, Operation};
use takalaya::{COMPOSE, NOMBRE, NOTION, ROLE};

/// Une base de quelques centaines de nœuds avec tout ce qui se lit : liens, événements répétés, groupes, événements enchâssés,
/// quantités, négations, provenance, surface, jours, traits, motifs, dérivés, une seconde langue, le PMI calculé.
fn rich_base(seed: usize) -> Takalaya {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..150).map(|i| format!("w{i}")).collect();
    for i in 0..150usize {
        for j in 1..=6usize {
            let k = (i * 31 + j * 17 + seed) % 150;
            if k != i { t.assoc_s(&names[i], &names[k], ((i + j) % 9) as u32 + 1).unwrap(); }
        }
    }
    let verbs = ["build", "eat", "see", "give"];
    let mut events = Vec::new();
    for i in 0..40usize {
        let e = t.event_s(verbs[i % 4], &[("agent", &names[i]), ("patient", &names[(i * 7 + 3) % 150])]).unwrap();
        for _ in 0..(i % 3) { t.event_s(verbs[i % 4], &[("agent", &names[i]), ("patient", &names[(i * 7 + 3) % 150])]).unwrap(); }
        events.push(e);
    }
    for i in 0..10usize {
        let g = t.group_s(&names[100 + i], &[("attribut", &names[i])]).unwrap();
        t.event_ids_s("see", &[("agent", g), ("patient", events[i])]).unwrap();        // un groupe agent, un événement patient
    }
    let doc = t.intern("doc/a.txt").unwrap();
    let doc2 = t.intern("doc/b.txt").unwrap();
    for (index, &e) in events.iter().enumerate() {
        t.add_provenance(e, doc);
        if index % 2 == 0 { t.add_provenance(e, doc2); }
        t.mark_seen(e, 1000 + index as u32);
        t.set_surface(e, "fr", &format!("phrase {index}"));
        t.add_trait(e, 1, 0, (index % 2) as u8);
    }
    let kg = t.intern("kg").unwrap();
    let weight = t.role("weight").unwrap();
    for (i, name) in names.iter().take(8).enumerate() {
        let number = t.number(&format!("{}", 10 + i * 5)).unwrap();
        let q = t.quantity(kg, number, None).unwrap();
        t.accumulate(t.id(name).unwrap(), weight, q, (i as u32 % 3) + 1).unwrap();
    }
    let (fly, dog, agent) = (t.intern("fly").unwrap(), t.intern("dog").unwrap(), t.role("agent").unwrap());
    let p = t.prose().unwrap();
    t.event(fly, &[(agent, dog), (p.polarite, p.non)]).unwrap();
    t.event(fly, &[(agent, dog), (p.modalite, p.possible)]).unwrap();
    t.set_motif(&[takalaya::SIMILAIRE, agent], None, 0.8);
    t.set_motif(&[takalaya::SIMILAIRE, agent], Some(fly), 0.5);
    t.link_derived(t.id("w1").unwrap(), takalaya::SIMILAIRE, t.id("w2").unwrap(), 0.82).unwrap();
    t.denote("en", "word-one", t.id("w1").unwrap(), 3).unwrap();
    t.sleep();
    t
}

/// T8.20 — chaque lecture de l'archive donne le même résultat que la base chargée, sur TOUS les ids (composés, quantités,
/// provenance, surface, jours, motifs, dérivés, PMI, natures, deux langues).
#[test]
fn t8_20_archive_reads_equal_live_reads_exhaustively() {
    let t = rich_base(0);
    let p = std::env::temp_dir().join("takalaya_t8_20.rkyv");
    t.save(&p).unwrap();
    let v = ArchivedView::open(&p).unwrap();
    assert!(t.allocated() > 250, "{}", t.allocated());   // 297 ids : quelques centaines
    assert_eq!(v.allocated(), t.allocated());
    assert_eq!(v.notion_count(), t.notion_count());
    assert_eq!(v.text_lang(), t.text_lang());
    assert_eq!(v.families(), t.families());
    assert_eq!(v.roles(), t.roles());
    assert_eq!(v.role_count(), t.role_count());
    assert_eq!(v.motifs(), t.motifs());
    let pr = t.prose_ids().unwrap();
    for nature in [pr.verbe, pr.nom, ROLE, NOTION, NOMBRE] { assert_eq!(v.members(nature), t.members(nature), "members({nature})"); }
    for &role in &t.roles() { assert_eq!(v.vocabulary_id(t.name(role).unwrap()), Some(role)); assert_eq!(v.role(t.name(role).unwrap()), Some(role)); }
    assert_eq!(v.role("verbe"), None);
    assert_eq!(v.vocabulary_id("verbe"), Some(pr.verbe));
    assert_eq!(v.candidates("en", "word-one"), t.candidates("en", "word-one").to_vec());
    for id in 1..t.allocated() {
        assert_eq!(v.name(id), t.name(id), "name({id})");
        assert_eq!(v.name_in(id, "en"), t.name_in(id, "en"), "name_in({id})");
        if let Some(name) = t.name(id) && v.id(name).is_some() { assert_eq!(v.id(name), t.id(name), "id({name})"); }
        assert_eq!(v.render(id), t.render(id), "render({id})");
        assert_eq!(v.is_compound(id), t.is_compound(id), "is_compound({id})");
        assert_eq!(v.head(id), t.head(id), "head({id})");
        assert_eq!(v.parts(id), t.parts(id), "parts({id})");
        for &(role, part) in &t.parts(id) { assert_eq!(v.part(id, role), t.part(id, role)); assert!(v.occurrences(part, role).contains(&id)); }
        assert_eq!(v.compound_count(id), t.compound_count(id), "compound_count({id})");
        assert_eq!(v.numeric(id), t.numeric(id), "numeric({id})");
        assert_eq!(v.provenance(id), t.provenance(id).to_vec(), "provenance({id})");
        assert_eq!(v.seen(id), t.seen(id), "seen({id})");
        assert_eq!(v.surface(id, "fr"), t.surface(id, "fr"), "surface({id})");
        assert_eq!(v.confidence(id), t.confidence(id));
        assert_eq!(v.depth(id), t.depth(id), "depth({id})");
        assert_eq!(v.is_negated(id), t.is_negated(id));
        assert_eq!(v.modality(id), t.modality(id));
        assert_eq!(v.quantifier(id), t.quantifier(id));
        assert_eq!(v.links_typed(id), t.links_typed(id), "links_typed({id})");
        assert_eq!(v.links_all(id), t.links_all(id), "links_all({id})");
        assert_eq!(v.sources_all(id), t.sources_all(id), "sources_all({id})");
        assert_eq!(v.occurrences_all(id), t.occurrences_all(id), "occurrences_all({id})");
        assert_eq!(v.links_pmi(id), t.links_pmi(id), "links_pmi({id})");
        assert_eq!(v.links_lmi(id), t.links_lmi(id), "links_lmi({id})");
        assert_eq!(v.closests(id), t.closests(id), "closests({id})");
        assert_eq!(v.derived(id, takalaya::SIMILAIRE), t.derived(id, takalaya::SIMILAIRE));
        for nature in [COMPOSE, pr.evenement, pr.groupe, pr.quantite, pr.verbe, pr.nom, ROLE, NOTION, NOMBRE] { assert_eq!(v.is(id, nature), t.is(id, nature), "is({id}, {nature})"); }
        for &(role, target, count) in &t.links_typed(id) {
            assert_eq!(v.weight(id, role, target), Some(count));
            assert_eq!(v.links(id, role), t.links(id, role), "links({id}, {role})");
            assert_eq!(v.pmi(id, role, target), t.pmi(id, role, target), "pmi({id}, {role}, {target})");
            assert_eq!(v.weight_all(id, target), t.weight_all(id, target));
            assert_eq!(v.quantities(id, role), t.quantities(id, role));
        }
        if t.is_compound(id) {
            assert_eq!(v.find(t.head(id).unwrap(), &t.parts(id)), Some(id), "find({id})");
            assert_eq!(v.matching(t.head(id), &t.parts(id)[..1], &[], &[]), t.matching(t.head(id), &t.parts(id)[..1], &[], &[]), "matching({id})");
            assert_eq!(v.top_level(t.head(id).unwrap()), t.top_level(t.head(id).unwrap()));
        }
    }
    let fly = t.id("fly").unwrap();
    let agent = t.vocabulary_id("agent").unwrap();
    assert_eq!(v.matching(Some(fly), &[], &[(pr.polarite, pr.non)], &[]), t.matching(Some(fly), &[], &[(pr.polarite, pr.non)], &[]));
    assert_eq!(v.matching(None, &[(agent, t.id("dog").unwrap())], &[], &[pr.evenement]), t.matching(None, &[(agent, t.id("dog").unwrap())], &[], &[pr.evenement]));
    for &rule in &t.rules_of(pr.polarite) { assert_eq!(v.rule(rule), t.rule(rule)); }                   // D79 : les règles se lisent dans le fichier
    assert_eq!(v.rules_of(pr.polarite), t.rules_of(pr.polarite));
    assert_eq!(v.rules_of(pr.polarite).len(), 2);                                                       // parmi {non}, office négation pour non
    assert_eq!(v.offices(takalaya::OFFICE_NEGATION), t.offices(takalaya::OFFICE_NEGATION));
    assert_eq!(Read::motif_confidence(&v, &[takalaya::SIMILAIRE, agent], Some(fly)), 0.5);
    assert_eq!(Read::motif_confidence(&v, &[takalaya::SIMILAIRE, agent], Some(t.id("eat").unwrap())), 0.8);
    assert_eq!(Read::motif_confidence(&v, &[agent], None), 1.0);
    assert_eq!(v.weight(fly, agent, 999_999), None);
    assert_eq!(v.name(999_999), None);
    assert_eq!(v.links_typed(0), Vec::<(u32, u32, u32)>::new());
    std::fs::remove_file(&p).ok();
}

/// T8.21 — le raisonneur (`walk.rs`) lit l'archive comme la base : `step`, `fill`, `compare`, `plan` donnent la même chose.
#[test]
fn t8_21_walk_reads_the_archive_like_the_base() {
    let t = rich_base(1);
    let p = std::env::temp_dir().join("takalaya_t8_21.rkyv");
    t.save(&p).unwrap();
    let v = ArchivedView::open(&p).unwrap();
    let cursors = Cursors { width: 10, max_depth: 3, threshold: 0.0 };
    let agent = t.vocabulary_id("agent").unwrap();
    for start in ["w0", "w5", "w17", "eat"] {
        let n = t.id(start).unwrap();
        let (f_live, f_view) = (walk::step(t.memory(), &Frontier::start(n), &Operation::Closest(3), &cursors), walk::step(&v, &Frontier::start(n), &Operation::Closest(3), &cursors));
        assert_eq!(f_live.partials, f_view.partials, "closest depuis {start}");
        let (g_live, g_view) = (walk::step(t.memory(), &f_live, &Operation::Follow(Some(agent)), &cursors), walk::step(&v, &f_view, &Operation::Follow(Some(agent)), &cursors));
        assert_eq!(g_live.partials, g_view.partials, "follow depuis {start}");
        let (d_live, d_view) = (walk::step(t.memory(), &Frontier::start(n), &Operation::Diffuse, &cursors), walk::step(&v, &Frontier::start(n), &Operation::Diffuse, &cursors));
        assert_eq!(d_live.partials, d_view.partials, "diffuse depuis {start}");
    }
    let weight = t.vocabulary_id("weight").unwrap();
    assert_eq!(walk::compare(&v, t.id("w0").unwrap(), t.id("w7").unwrap(), weight, 3), walk::compare(t.memory(), t.id("w0").unwrap(), t.id("w7").unwrap(), weight, 3));
    let question = takalaya::memory::Skeleton::canonical(&t.memory().layout(), t.id("eat").unwrap(), &[(agent, t.id("w1").unwrap())]);
    let (a_live, a_view) = (walk::fill(t.memory(), &question, &cursors), walk::fill(&v, &question, &cursors));
    assert_eq!((a_live.verdict, a_live.yes, a_live.no), (a_view.verdict, a_view.yes, a_view.no));
    assert_eq!(walk::proximity(&v, t.id("w3").unwrap(), &[t.id("w4").unwrap(), t.id("w9").unwrap()]), walk::proximity(t.memory(), t.id("w3").unwrap(), &[t.id("w4").unwrap(), t.id("w9").unwrap()]));
    std::fs::remove_file(&p).ok();
}

/// T8.22 — plusieurs archives, une base : les ids composés, le vocabulaire accordé par le nom, chaque lecture dans la base de l'id.
#[test]
fn t8_22_archives_read_several_bases_as_one() {
    // deux bases dont les rôles n'ont PAS les mêmes ids : créés dans un ordre différent
    let mut a = Takalaya::new("fr", FAMILIES);
    a.event_s("build", &[("agent", "army"), ("patient", "dam")]).unwrap();
    a.accumulate_s("paris", "publication", "journal", 4).unwrap();
    let mut b = Takalaya::new("fr", FAMILIES);
    b.accumulate_s("rome", "pays", "italie", 2).unwrap();
    let e_b = b.event_s("eat", &[("patient", "mouse"), ("agent", "cat")]).unwrap();
    b.accumulate_s("paris", "pays", "france", 7).unwrap();
    let doc_x = b.intern("doc/x").unwrap();
    b.add_provenance(e_b, doc_x);
    assert_ne!(a.vocabulary_id("agent"), b.vocabulary_id("agent"));
    let (pa, pb) = (std::env::temp_dir().join("takalaya_t8_22a.rkyv"), std::env::temp_dir().join("takalaya_t8_22b.rkyv"));
    a.save(&pa).unwrap();
    b.save(&pb).unwrap();
    let both = Archives::open(&[&pa, &pb]).unwrap();
    assert_eq!(both.base_count(), 2);
    assert_eq!((compose(3, 57) >> BASE_SHIFT, decompose(compose(3, 57))), (3, (3, 57)));
    // la base 0 se lit sans traduction : ses ids sont ses ids
    let paris_a = both.id("paris").unwrap();
    assert_eq!(paris_a, a.id("paris").unwrap() as u64);
    let paris_b = compose(1, b.id("paris").unwrap());
    assert_eq!(both.ids("paris"), vec![paris_a, paris_b]);
    assert_eq!(both.twins(paris_a), vec![paris_b]);
    assert_eq!(both.twins(paris_b), vec![paris_a]);
    assert_eq!(both.id("rome"), Some(compose(1, b.id("rome").unwrap())));
    assert_eq!(both.id("inconnu"), None);
    // le vocabulaire par le nom : « agent » a l'id de la base 0, même lu depuis la base 1
    let agent = both.vocabulary_id("agent").unwrap();
    assert_eq!(agent, a.vocabulary_id("agent").unwrap() as u64);
    assert_eq!(both.role("agent"), Some(agent));
    assert_eq!(both.role("verbe"), None);
    let pays = both.role("pays").unwrap();                                   // seule la base 1 le connaît : id composé
    assert_eq!(pays, compose(1, b.vocabulary_id("pays").unwrap()));
    let cat_b = compose(1, b.id("cat").unwrap());
    assert_eq!(both.links_typed(cat_b), vec![(agent, compose(1, b.id("eat").unwrap()), 1)]);
    assert_eq!(both.links_typed(paris_b), vec![(pays, compose(1, b.id("france").unwrap()), 7)]);
    assert_eq!(both.links(paris_b, pays), vec![(compose(1, b.id("france").unwrap()), 7)]);
    assert_eq!(both.links(paris_a, pays), Vec::<(u64, u32)>::new());          // la base 0 ne connaît pas « pays »
    assert_eq!(both.links_all(paris_a), vec![(a.id("journal").unwrap() as u64, 4)]);
    // les rôles : l'union par le nom, une fois chacun
    let roles = both.roles();
    let names: Vec<&str> = roles.iter().map(|&r| both.name(r).unwrap()).collect();
    assert_eq!(names.iter().filter(|&&n| n == "agent").count(), 1);
    assert!(names.contains(&"pays") && names.contains(&"publication"));
    assert_eq!(roles.len(), 15 + 14 + 4);                                     // les 15 rôles réservés (D84), les 14 rôles de la prose, agent, patient, publication, pays
    // un composé de la base 1 : ses parties, sa provenance, son rendu, le hash-consing en lecture
    let e_b_global = compose(1, e_b);
    assert!(both.is_compound(e_b_global) && !both.is_compound(cat_b));
    assert_eq!(both.head(e_b_global), Some(compose(1, b.id("eat").unwrap())));
    let mut parts = both.parts(e_b_global);                                   // l'ordre de la base 1 (ses ids de rôles) est conservé
    parts.sort_unstable();
    assert_eq!(parts, vec![(agent, cat_b), (both.vocabulary_id("patient").unwrap(), compose(1, b.id("mouse").unwrap()))]);
    assert_eq!(both.part(e_b_global, agent), Some(cat_b));
    assert_eq!(both.render(e_b_global), b.render(e_b));                       // « eat{patient: mouse, agent: cat} » : l'ordre des rôles de la base 1
    assert_eq!(both.provenance(e_b_global), vec![compose(1, b.id("doc/x").unwrap())]);
    assert_eq!(both.occurrences_all(cat_b), vec![e_b_global]);
    assert_eq!(both.find(compose(1, b.id("eat").unwrap()), &[(agent, cat_b)]), None);
    assert_eq!(both.find(compose(1, b.id("eat").unwrap()), &both.parts(e_b_global)), Some(e_b_global));
    assert_eq!(both.matching(Some(compose(1, b.id("eat").unwrap())), &[(agent, cat_b)], &[], &[]), vec![e_b_global]);
    let evenement = both.vocabulary_id("événement").unwrap();                // une nature de la prose, accordée par le nom (D84)
    assert!(both.is(e_b_global, evenement) && both.is(cat_b, NOTION as u64));
    assert_eq!(both.weight(cat_b, agent, compose(1, b.id("eat").unwrap())), Some(1));
    assert_eq!(both.weight(cat_b, agent, a.id("build").unwrap() as u64), None);   // deux bases : pas de lien
    assert_eq!(both.name(compose(7, 5)), None);                                   // une base qui n'existe pas
    assert_eq!(both.notion_count(), a.notion_count() + b.notion_count());
    assert_eq!(both.allocated_in(1), Some(b.allocated()));
    assert!(Archives::open::<&std::path::PathBuf>(&[]).is_err());
    std::fs::remove_file(&pa).ok();
    std::fs::remove_file(&pb).ok();
}

/// resident_bytes — la mémoire résidente du processus (RSS), lue dans `/proc/self/statm` (pages × 4096).
fn resident_bytes() -> usize {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    statm.split_whitespace().nth(1).and_then(|pages| pages.parse::<usize>().ok()).unwrap_or(0) * 4096
}

/// T8.23 — perf : une base de N événements (1 000 000 par défaut, soit un fichier de 103 Mo ; `TAKALAYA_PERF_EVENTS` pour un autre N),
/// sauvée, rouverte en archive : ouverture < 50 ms ; la mémoire résidente n'augmente pas à l'ouverture (au-delà de 64 Mio, rien n'est
/// validé ni lu : les pages se chargent à la lecture). Après 2 000 nœuds lus au hasard, le test IMPRIME la mémoire résidente : c'est du
/// cache de pages (chaque nœud touche ~6 endroits du fichier et le noyau mappe 64 Kio autour de chaque défaut de page), réclamable, jamais
/// du tas — à comparer au `load` de la même base, imprimé aussi. En dessous de 64 Mio, l'ouverture valide tous les octets
/// (`VALIDATED_UP_TO`) et touche donc toutes les pages : le test demande N assez grand pour dépasser cette taille.
#[test]
#[ignore]
fn t8_23_perf_archive_open_and_resident_memory() {
    let event_count: usize = std::env::var("TAKALAYA_PERF_EVENTS").ok().and_then(|s| s.parse().ok()).unwrap_or(1_000_000);
    let name_count = (event_count / 5).max(1_000);
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..name_count).map(|i| format!("n{i}")).collect();
    for (index, name) in names.iter().enumerate() { t.accumulate_s(name, "is_a", &format!("c{}", index % 200), 5).unwrap(); }
    let verbs = ["build", "eat", "see", "give", "take"];
    for i in 0..event_count {
        let e = t.event_s(verbs[i % 5], &[("agent", &names[i % name_count]), ("patient", &names[(i * 7 + 1) % name_count])]).unwrap();
        if i % 3 == 0 { t.add_provenance(e, 1 + (i % 50) as u32); t.mark_seen(e, 1000 + (i % 365) as u32); }
    }
    t.sleep();
    let p = std::env::temp_dir().join("takalaya_t8_23.rkyv");
    t.save(&p).unwrap();
    let file_len = std::fs::metadata(&p).unwrap().len() as usize;
    drop(t);
    let before = resident_bytes();
    let tt = Instant::now();
    let v = ArchivedView::open(&p).unwrap();
    let opened = tt.elapsed();
    let after_open = resident_bytes();
    let tt = Instant::now();
    let mut touched = 0usize;
    for i in 0..2_000u64 {
        let id = 56 + ((i * 7_919_003) % (v.allocated() as u64 - 56)) as u32;
        touched += v.links_typed(id).len() + v.parts(id).len() + v.name(id).map_or(0, str::len) + v.provenance(id).len();
    }
    let reads = tt.elapsed();
    let after_reads = resident_bytes();
    println!(
        "T8.23 {event_count} événements : fichier {:.1} Mo ; ouverture {opened:?} ; RSS +{:.1} Mo après ouverture, +{:.1} Mo après 2 000 nœuds lus en {reads:?} ({touched} valeurs)",
        file_len as f64 / 1e6, (after_open.saturating_sub(before)) as f64 / 1e6, (after_reads.saturating_sub(before)) as f64 / 1e6
    );
    assert!(opened.as_millis() < 50, "ouverture {opened:?}");
    assert!(file_len > 64 << 20, "le fichier doit dépasser 64 Mio pour que l'ouverture ne le valide pas : {file_len} octets");
    assert!(after_open.saturating_sub(before) < file_len / 10, "RSS +{} à l'ouverture pour un fichier de {file_len}", after_open - before);
    // la même base CHARGÉE, pour comparer : le temps et la mémoire que l'archive évite
    drop(v);
    let before_load = resident_bytes();
    let tt = Instant::now();
    let loaded = Takalaya::load(&p).unwrap();
    println!("T8.23 la même base par `load` : {:?}, RSS +{:.1} Mo ({} notions)", tt.elapsed(), (resident_bytes().saturating_sub(before_load)) as f64 / 1e6, loaded.notion_count());
    std::fs::remove_file(&p).ok();
}

/// T8.25 — D95 : `closests_top(n, k)` rend exactement les `k` premiers de `closests(n)` (score décroissant, puis id), et
/// `sources_all_top(n, l)` les `l` premiers de `sources_all(n)`, sur la base, sur l'archive et (pour `closests_top`, par le trait
/// `Read`) à travers une vue ; pour chaque nœud d'une base à moyeu (un verbe porte la moitié des événements).
#[test]
fn t8_25_top_reads_are_the_head_of_full_reads() {
    use takalaya::layer::{Read, View};
    let mut m = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..300).map(|i| format!("n{i}")).collect();
    for i in 0..4_000usize {
        let verb = if i % 2 == 0 { "direct".to_string() } else { format!("v{}", i * 7 % 23) };
        let (agent, patient) = (&names[(i * i) % 300], &names[(i * 11 + 3) % 300]);
        if agent != patient { m.event_s(&verb, &[("agent", agent), ("patient", patient)]).unwrap(); }
        m.assoc_s(agent, &names[(i * 5) % 300], 1 + (i % 4) as u32).ok();
    }
    let path = std::env::temp_dir().join(format!("takalaya_t8_25_{}.rkyv", std::process::id()));
    m.save(&path).unwrap();
    let archive = takalaya::archive::ArchivedView::open(&path).unwrap();
    let base = std::sync::Arc::new(Takalaya::load(&path).unwrap().into_memory());
    let mut view = View::new(base.clone());
    view.accumulate(m.id("n1").unwrap(), m.vocabulary_id("assoc").unwrap(), m.id("n2").unwrap(), 3).unwrap();
    for node_id in 1..m.allocated() {
        let closest = m.closests(node_id);
        let sources = m.sources_all(node_id);
        for k in [0usize, 1, 5, 200, 100_000] {
            let head: Vec<(u32, f32)> = closest.iter().copied().take(k).collect();
            assert_eq!(m.closests_top(node_id, k), head, "nœud {node_id}, k {k}");
            assert_eq!(archive.closests_top(node_id, k), head, "archive, nœud {node_id}, k {k}");
            assert_eq!(m.sources_all_top(node_id, k), sources.iter().copied().take(k).collect::<Vec<_>>(), "nœud {node_id}, limite {k}");
            assert_eq!(archive.sources_all_top(node_id, k), sources.iter().copied().take(k).collect::<Vec<_>>());
            let mut through_view = view.fold().closests(node_id);
            through_view.sort_by(takalaya::memory::by_score_then_id);
            through_view.truncate(k);
            assert_eq!(view.fold().closests_top(node_id, k), through_view, "vue, nœud {node_id}, k {k}");
        }
    }
    // D102 : matching, base chargée (comparée en debug à l'ancienne forme par listes) = archive, sur la tête et chaque partie de chaque
    // composé, et sur des contraintes de moyeu (la tête direct seule ; direct et un agent)
    let loaded = Takalaya::load(&path).unwrap();
    let direct = m.id("direct").unwrap();
    let agent = m.vocabulary_id("agent").unwrap();
    for node_id in 1..m.allocated() {
        let Some(head) = m.head(node_id) else { continue };
        for (role, part) in m.parts(node_id) {
            assert_eq!(loaded.matching(Some(head), &[(role, part)], &[], &[]), archive.matching(Some(head), &[(role, part)], &[], &[]));
            assert_eq!(loaded.matching(None, &[(role, part)], &[(agent, direct)], &[]), archive.matching(None, &[(role, part)], &[(agent, direct)], &[]));
        }
    }
    for name in names.iter().take(50) {
        let entity = m.id(name).unwrap();
        assert_eq!(loaded.matching(Some(direct), &[(agent, entity)], &[], &[]), archive.matching(Some(direct), &[(agent, entity)], &[], &[]));
    }
    assert_eq!(loaded.matching(Some(direct), &[], &[], &[]).len(), loaded.occurrences(direct, takalaya::reserved::KIND).len());
    drop(archive);
    std::fs::remove_file(&path).ok();
}

//! D132 — le déterminisme du fichier : une base chargée puis resauvée redonne le même fichier, octet pour octet (MOY.2 en petit, sur
//! une base qui remplit CHAQUE table de hachage sauvée).
use takalaya::{Families, NodeId, Takalaya};

const FAMILIES: Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };

/// every_table_base — À quoi ça sert : une base qui remplit chaque table de hachage que `save` écrit : les chaînes de deux langues et
/// leurs formes, les dénotations de portée (des noms dans des calques), les empreintes des composés, les nombres, les histogrammes de
/// traits, les jours de lecture, les provenances, les surfaces, les motifs, les étendues et les textes sources, les alias du jour.
/// Exemple : 3 000 mots « mot0 »… ; 2 000 événements `verbeK{agent: motI, patient: motJ}`, chacun avec un document ; un projet
/// `poc` → 20 fichiers, chacun avec son texte et une fonction nommée dans sa portée.
/// Ce qu'elle fait : un générateur congruentiel à graine fixe tire les mots et les verbes ; les écritures se font dans un ordre
/// mêlé (les tables grandissent par étapes, comme dans une ingestion), pour que l'ordre d'itération d'une table en mémoire diffère de
/// celui d'une table rechargée.
fn every_table_base() -> Takalaya {
    let mut t = Takalaya::new("en", FAMILIES);
    t.prose().unwrap();
    let mut state: u64 = 0x5eed;
    let mut draw = |n: usize| -> usize {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) as usize) % n
    };
    let words: Vec<NodeId> = (0..3_000).map(|index| t.intern(&format!("mot{index}")).unwrap()).collect();
    let verbs: Vec<NodeId> = (0..40).map(|index| t.intern(&format!("verbe{index}")).unwrap()).collect();
    let (agent, patient, lieu) = (t.role("agent").unwrap(), t.role("patient").unwrap(), t.role("lieu").unwrap());
    let french = t.lang("fr");
    for index in 0..1_500 {
        t.intern_in("fr", &format!("chose{index}")).unwrap();
        t.add_form("fr", &format!("choses{index}"), &format!("chose{index}"), &[(1, 2)]).unwrap();
    }
    let date = t.intern("date").unwrap();
    for index in 0..2_000 {
        let (first, second) = (words[draw(words.len())], words[draw(words.len())]);
        let mut parts = vec![(agent, first)];
        if second != first {
            parts.push((patient, second));
        }
        if index % 3 == 0 {
            let number = t.number(&format!("{}", 1_800 + draw(300))).unwrap();
            let when = t.quantity(date, number, None).unwrap();
            parts.push((lieu, when));
        }
        let event = t.event(verbs[draw(verbs.len())], &parts).unwrap();
        let document = t.intern_in("doc", &format!("Document {}", draw(700))).unwrap();
        t.add_provenance(event, document);
        t.mark_seen(event, draw(50) as u32);
        if index % 5 == 0 {
            t.set_surface(event, "en", &format!("la phrase {index}"));
        }
        t.add_trait(first, french, (index % 4) as u8, draw(6) as u8);
        t.accumulate(first, lieu, words[draw(words.len())], 1).unwrap();
    }
    // deux jumeaux : le même profil, que `compute_aliases` rend alias l'un de l'autre
    let (twin_a, twin_b) = (t.intern("jumeau a").unwrap(), t.intern("jumeau b").unwrap());
    for &word in &words[..30] {
        t.accumulate(twin_a, agent, word, 3).unwrap();
        t.accumulate(twin_b, agent, word, 3).unwrap();
    }
    for index in 0..30 {
        t.set_motif(&[agent, verbs[index % verbs.len()]], if index % 2 == 0 { Some(verbs[index]) } else { None }, 0.5 + index as f32 / 100.0);
    }
    let (projet, fichier, fonction) = (t.intern("projet").unwrap(), t.intern("fichier").unwrap(), t.intern("fonction").unwrap());
    let poc = t.create_calque(None, projet, "poc").unwrap();
    for index in 0..20 {
        let file = t.create_calque(Some(poc), fichier, &format!("module{index}.py")).unwrap();
        let text = format!("def lire{index}():\n    return {index}\n");
        t.set_source(file, &text).unwrap();
        let function = t.create_calque(Some(file), fonction, &format!("lire{index}")).unwrap();
        t.set_span(function, file, 0, text.len() as u32).unwrap();
        t.intern_in_calque(file, "valeur", None).unwrap();
    }
    t.compute_aliases(0.9);
    t
}

/// T12.4 `save_load_save_same_bytes` — À quoi ça sert (D132, MOY.2) : le fichier d'une base ne dépend que de son contenu. Une base
/// construite, sauvée, rechargée et resauvée donne le même fichier ; une seconde construction aussi ; et l'archive se lit pareil.
/// Exemple : avant D132, la table `by_string` (les 4 500 chaînes) se réécrivait dans l'ordre de la table rechargée : deux fichiers de
/// même taille, des milliers d'octets différents.
/// Ce qu'elle fait : construit `every_table_base` deux fois ; sauve la première (a), la seconde (b) ; recharge a et le resauve (c), recharge
/// c et le resauve (d) ; a = b = c = d octet pour octet.
#[test]
fn save_load_save_same_bytes() {
    let dir = std::env::temp_dir().join(format!("takalaya_determinisme_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| dir.join(name);
    let base = every_table_base();
    assert!(base.calque_members(base.id("poc").unwrap(), None).len() == 20);
    base.save(&path("a.rkyv")).unwrap();
    every_table_base().save(&path("b.rkyv")).unwrap();
    Takalaya::load(&path("a.rkyv")).unwrap().save(&path("c.rkyv")).unwrap();
    Takalaya::load(&path("c.rkyv")).unwrap().save(&path("d.rkyv")).unwrap();
    let bytes = std::fs::read(path("a.rkyv")).unwrap();
    for other in ["b.rkyv", "c.rkyv", "d.rkyv"] {
        let other_bytes = std::fs::read(path(other)).unwrap();
        let differing = bytes.iter().zip(&other_bytes).filter(|(left, right)| left != right).count();
        assert!(
            bytes == other_bytes,
            "a.rkyv et {other} diffèrent : {} contre {} octets, {differing} octets différents",
            bytes.len(),
            other_bytes.len()
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

/// T12.5 `save_load_save_real_file` — le même aller-retour sur un fichier réel, donné par `TAKALAYA_BASE_REELLE` (ignoré sans elle).
/// Exemple : `TAKALAYA_BASE_REELLE=…/poc/data/takalaya/2wiki-contextes.rkyv cargo test --release --test determinisme -- --ignored`.
/// Ce qu'elle fait : charge le fichier et le sauve (a) — un fichier écrit avant D132 n'a pas l'ordre des clés, a peut en différer ;
/// recharge a et le resauve (b) : a = b.
#[test]
#[ignore]
fn save_load_save_real_file() {
    let Ok(real) = std::env::var("TAKALAYA_BASE_REELLE") else {
        println!("TAKALAYA_BASE_REELLE absent : rien à faire");
        return;
    };
    let dir = std::env::temp_dir().join(format!("takalaya_determinisme_reel_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (first, second) = (dir.join("a.rkyv"), dir.join("b.rkyv"));
    Takalaya::load(std::path::Path::new(&real)).unwrap().save(&first).unwrap();
    Takalaya::load(&first).unwrap().save(&second).unwrap();
    let (a, b) = (std::fs::read(&first).unwrap(), std::fs::read(&second).unwrap());
    let original = std::fs::read(&real).unwrap();
    println!(
        "T12.5 {real} : {} octets ; resauvé {} octets, {} ; rechargé et resauvé : {}",
        original.len(),
        a.len(),
        if a == original { "identique à l'original" } else { "différent de l'original (écrit avant D132)" },
        if a == b { "identique" } else { "DIFFÉRENT" }
    );
    assert!(a == b, "rechargé puis resauvé : un autre fichier");
    std::fs::remove_dir_all(&dir).ok();
}

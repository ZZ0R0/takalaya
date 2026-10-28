//! Tests de l'étape 1 (le noyau lisible et éditable), sur la façade `Takalaya`.
//!
//! Chaque test porte le numéro de `tests/SPECS-TESTS.md` (T1.1 … T1.21).
//! Ils testent le **contrat public** de `takalaya::Takalaya` (la fusion symbols +
//! memory : elle traduit chaîne ↔ entier et délègue — les invariants sont portés par
//! les couches : noms par `Symbols`, liens par `Memory`), jamais l'intérieur.
//!
//! Le poids stocké est un **compte** (`u32`, D38) : le nombre de fois où le lien a été
//! vu. Négatif et NaN sont impossibles **par le type** — il n'y a rien à tester, ça ne
//! compile pas. Les scores calculés (`closest`, harmonique D21) sont des `f32`, et
//! `Edge.pmi` (D38.5) est un cache f32 hors du fichier canonique — invisible d'ici.
//!
//! Lancer :
//!   cargo test --test takalaya                → les tests fonctionnels (T1.1 – T1.17)
//!   cargo test --test takalaya t1_06          → un seul test
//!   cargo test --release --test takalaya -- --ignored   → les tests de performance (T1.18 – T1.21)

// Les aides qui jouent Cortex (résoudre les chaînes, puis appeler l'API par ids) — celles du pas 3.4.5 seulement.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
use std::path::PathBuf;
use std::time::Instant;
use takalaya::memory::MemoryError;
use takalaya::symbols::SymbolError;
use takalaya::{Takalaya, TakalayaError};

/// Un chemin de fichier temporaire unique par test (dans le dossier temp du système).
fn temp_file(name: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("takalaya-test-{}-{}.rkyv", name, std::process::id()));
    p
}

// ---------------------------------------------------------------------------
// 1. Les deux sémantiques d'écriture
// ---------------------------------------------------------------------------

/// T1.1 — accumuler deux fois additionne les comptes.
#[test]
fn t1_01_accumulate_adds_up() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 2).unwrap();
    m.assoc_s("math", "science", 3).unwrap();
    assert_eq!(m.weight_all_s("math", "science"), Some(5));
}

/// T1.2 — remplacer écrase. C'est la thèse : on modifie, la valeur change.
#[test]
fn t1_02_replace_overwrites() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 5).unwrap();
    m.replace_assoc_s("math", "science", 0).unwrap();
    assert_eq!(m.weight_all_s("math", "science"), Some(0));
}

/// T1.3 — accumuler et remplacer ne se confondent pas : 1 → 10 → 11.
#[test]
fn t1_03_accumulate_and_replace_do_not_mix() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("a", "b", 1).unwrap();
    m.replace_assoc_s("a", "b", 10).unwrap();
    m.assoc_s("a", "b", 1).unwrap();
    assert_eq!(m.weight_all_s("a", "b"), Some(11));
}

// ---------------------------------------------------------------------------
// 2. Lecture
// ---------------------------------------------------------------------------

/// T1.4 — lire le compte d'un lien existant.
#[test]
fn t1_04_weight_of_existing_link() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 5).unwrap();
    assert_eq!(m.weight_all_s("math", "science"), Some(5));
}

/// T1.5 — un lien inexistant rend None : ni erreur, ni 0.
#[test]
fn t1_05_weight_of_missing_link_is_none() {
    let mut m = Takalaya::new("fr", FAMILIES);
    // base vide : ni la source ni la cible n'existent
    assert_eq!(m.weight_all_s("math", "science"), None);
    // les deux notions existent, mais pas ce lien-là
    m.assoc_s("math", "calcul", 1).unwrap();
    m.assoc_s("science", "calcul", 1).unwrap();
    assert_eq!(m.weight_all_s("math", "science"), None);
    // le lien existe dans l'autre sens seulement : toujours None (lien dirigé, D11)
    m.assoc_s("science", "math", 1).unwrap();
    assert_eq!(m.weight_all_s("math", "science"), None);
}

/// T1.6 — lister les liens d'une notion, triés par compte décroissant.
#[test]
fn t1_06_links_sorted_by_weight_desc() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 2).unwrap();
    m.assoc_s("math", "calcul", 3).unwrap();
    m.assoc_s("math", "physique", 1).unwrap();
    assert_eq!(
        m.links_all_s("math"),
        vec![("calcul", 3), ("science", 2), ("physique", 1)]
    );
}

/// T1.6 bis — à compte égal, l'ordre est alphabétique (déterministe, lisible).
#[test]
fn t1_06b_links_tie_broken_by_name() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("x", "zebre", 1).unwrap();
    m.assoc_s("x", "abeille", 1).unwrap();
    m.assoc_s("x", "mouton", 1).unwrap();
    assert_eq!(
        m.links_all_s("x"),
        vec![("abeille", 1), ("mouton", 1), ("zebre", 1)]
    );
}

/// T1.7 — les liens d'une notion inconnue : liste vide, pas d'erreur.
#[test]
fn t1_07_links_of_unknown_notion_is_empty() {
    let m = Takalaya::new("fr", FAMILIES);
    assert!(m.links_all_s("math").is_empty());
    // une notion connue mais sans lien sortant (elle n'est que cible) : vide aussi
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 1).unwrap();
    assert!(m.links_all_s("science").is_empty());
}

// ---------------------------------------------------------------------------
// 3. Proximité (voisins communs, score harmonique f32 — SPEC 5.6.9.2, D21)
// ---------------------------------------------------------------------------

/// Égalité de flottants à 1e-5 près (les scores harmoniques ne sont pas des entiers).
fn close_to(got: &[(&str, f32)], expected: &[(&str, f32)]) -> bool {
    got.len() == expected.len()
        && got.iter().zip(expected).all(|((gn, gs), (en, es))| gn == en && (gs - es).abs() < 1e-5)
}

/// T1.8 — le cas calculable exact. Chaque voisin commun v de `math` et `physique` est un
/// chemin `math → v ← physique` combiné en série (harmonique) ; les voisins communs
/// s'additionnent en parallèle :
///   via science : 1/(1/2 + 1/4) = 1,3333
///   via calcul  : 1/(1/3 + 1/1) = 0,75
///   score       = 2,0833
/// `histoire` absente (aucun voisin commun) ; `math` absente de ses propres résultats ;
/// un lien à compte 0 (`math → zero`) ne contribue rien.
#[test]
fn t1_08_closest_exact_score() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 2).unwrap();
    m.assoc_s("math", "calcul", 3).unwrap();
    m.assoc_s("physique", "science", 4).unwrap();
    m.assoc_s("physique", "calcul", 1).unwrap();
    m.assoc_s("histoire", "guerre", 5).unwrap();
    m.assoc_s("math", "zero", 0).unwrap();
    m.assoc_s("physique", "zero", 5).unwrap();

    let close = m.closests_s("math");
    assert!(close_to(&close, &[("physique", 4.0 / 3.0 + 0.75)]), "{close:?}");
}

/// T1.8 bis — une notion sans voisin, ou inconnue, n'a aucune proche.
#[test]
fn t1_08b_closest_of_isolated_or_unknown_is_empty() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 2).unwrap();
    assert!(m.closests_s("inconnue").is_empty());
    assert!(m.closests_s("science").is_empty()); // science n'a pas de lien sortant
    assert!(m.closests_s("math").is_empty()); // personne d'autre ne pointe vers science
}

/// T1.9 — TOUS les candidats, triés décroissant ; la limite appartient à l'APPELANT
/// (décision du 04/09 : pas de k dans l'API — l'appelant tronque le Vec s'il veut,
/// comme le fera le curseur `largeur` de l'étape 5).
///
/// Construction : `a` pointe vers 100 voisins n0..n99 (compte 1). Cinquante autres
/// notions o0..o49 partagent chacune deux voisins avec `a` : o_i → n_{2i} et n_{2i+1},
/// compte (i+1). Par voisin commun : 1/(1/1 + 1/(i+1)) = (i+1)/(i+2) ; deux voisins →
/// score(o_i) = 2(i+1)/(i+2). Croissant en i : le meilleur est o49 (1,9608), puis o48, …
#[test]
fn t1_09_closests_all_sorted_caller_truncates() {
    let mut m = Takalaya::new("fr", FAMILIES);
    for j in 0..100 {
        m.assoc_s("a", &format!("n{j}"), 1).unwrap();
    }
    for i in 0..50u32 {
        m.assoc_s(&format!("o{i}"), &format!("n{}", 2 * i), i + 1).unwrap();
        m.assoc_s(&format!("o{i}"), &format!("n{}", 2 * i + 1), i + 1).unwrap();
    }
    let close = m.closests_s("a");
    assert_eq!(close.len(), 50); // tous les candidats, aucune troncature
    // trié décroissant de bout en bout
    assert!(close.windows(2).all(|w| w[0].1 >= w[1].1), "{close:?}");
    // les 10 meilleurs sont exacts…
    let expected: Vec<(String, f32)> = (0..10)
        .map(|r| {
            let i = (49 - r) as f32;
            (format!("o{}", 49 - r), 2.0 * (i + 1.0) / (i + 2.0))
        })
        .collect();
    let expected_ref: Vec<(&str, f32)> = expected.iter().map(|(n, s)| (n.as_str(), *s)).collect();
    assert!(close_to(&close[..10], &expected_ref), "{:?}", &close[..10]);
    // …et c'est l'appelant qui tronque, trivialement :
    let top3: Vec<_> = close.iter().take(3).collect();
    assert_eq!(top3.len(), 3);
}

// ---------------------------------------------------------------------------
// 4. Comptage
// ---------------------------------------------------------------------------

/// T1.10 — 4 notions (les cibles comptent), 3 liens.
#[test]
fn t1_10_counts() {
    let mut m = Takalaya::new("fr", FAMILIES);
    assert_eq!(m.notion_count(), 0);
    assert_eq!(m.global_links_count(), 0);
    m.assoc_s("math", "science", 1).unwrap();
    m.assoc_s("math", "calcul", 1).unwrap();
    m.assoc_s("physique", "science", 1).unwrap();
    assert_eq!(m.notion_count(), 4 + 1);           // D84 : `assoc` n'est plus réservé ; créé au premier usage, il compte comme `agent`
    assert_eq!(m.global_links_count(), 3);
    // accumuler sur un lien existant ne crée ni notion ni lien
    m.assoc_s("math", "science", 1).unwrap();
    assert_eq!(m.notion_count(), 4 + 1);
    assert_eq!(m.global_links_count(), 3);
}

// ---------------------------------------------------------------------------
// 5. Persistance
// ---------------------------------------------------------------------------

/// T1.11 — écrire puis relire donne une base identique, au bit près.
#[test]
fn t1_11_save_then_load_is_identical() {
    let mut m = Takalaya::new("fr", FAMILIES);
    let notions = [
        "math", "science", "calcul", "physique", "histoire", "guerre", "art", "musique",
        "guitare", "corde",
    ];
    // ~30 liens de comptes variés, déterministes
    for (i, s) in notions.iter().enumerate() {
        for j in 1..=3usize {
            let t = notions[(i + j) % notions.len()];
            m.assoc_s(s, t, ((i * 3 + j * 7) % 50 + 1) as u32).unwrap();
        }
    }
    m.assoc_s("mémoire", "entrée", 125).unwrap(); // un peu d'unicode

    let path = temp_file("t1_11");
    m.save(&path).unwrap();
    let back = Takalaya::load(&path).unwrap();
    std::fs::remove_file(&path).ok();

    assert_eq!(back.notion_count(), m.notion_count());
    assert_eq!(back.global_links_count(), m.global_links_count());
    for s in notions.iter().chain(["mémoire", "entrée"].iter()) {
        assert_eq!(back.links_all_s(s), m.links_all_s(s), "liens de {s}");
    }
    // et la proximité, qui dépend de l'index inversé reconstruit au chargement
    assert_eq!(back.closests_s("math"), m.closests_s("math"));
}

/// T1.11 bis — charger un fichier absent ou corrompu échoue proprement.
#[test]
fn t1_11b_load_missing_or_corrupt_file_is_an_error() {
    let missing = temp_file("t1_11b_missing");
    assert!(Takalaya::load(&missing).is_err());

    let corrupt = temp_file("t1_11b_corrupt");
    std::fs::write(&corrupt, b"ceci n'est pas une base takalaya").unwrap();
    let r = Takalaya::load(&corrupt);
    std::fs::remove_file(&corrupt).ok();
    assert!(r.is_err());
}

/// T1.12 — la forme texte reflète le contenu, triée par compte décroissant.
#[test]
fn t1_12_text_form_is_readable() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "science", 2).unwrap();
    m.assoc_s("math", "calcul", 3).unwrap();
    let text = m.to_text();
    assert!(text.contains("math"), "{text}");
    assert!(text.contains("calcul 3"), "{text}");
    assert!(text.contains("science 2"), "{text}");
    let pos_calcul = text.find("calcul 3").unwrap();
    let pos_science = text.find("science 2").unwrap();
    assert!(pos_calcul < pos_science, "calcul (3) doit précéder science (2) :\n{text}");
}

// ---------------------------------------------------------------------------
// 6. Cas limites
// ---------------------------------------------------------------------------

/// T1.13 — un nom vide est rejeté par `Symbols` ; aucun lien n'est créé (D37).
#[test]
fn t1_13_empty_name_rejected() {
    let mut m = Takalaya::new("fr", FAMILIES);
    // la source vide échoue avant toute création : rien du tout
    assert_eq!(m.assoc_s("", "science", 1), Err(TakalayaError::Symbol(SymbolError::EmptyName)));
    assert_eq!(m.notion_count(), 0);
    // la cible vide échoue après l'internement de la source : "math" peut exister,
    // mais AUCUN lien (c'est le contrat D37 — un appel refusé ne crée jamais de lien)
    assert_eq!(m.assoc_s("math", "", 1), Err(TakalayaError::Symbol(SymbolError::EmptyName)));
    assert_eq!(m.replace_assoc_s("", "science", 1), Err(TakalayaError::Symbol(SymbolError::EmptyName)));
    assert_eq!(m.global_links_count(), 0);
    assert!(m.links_all_s("math").is_empty());
    assert_eq!(m.weight_all_s("math", ""), None);
}

/// T1.14 — un lien réflexif (math → math) est rejeté par `Memory` ; aucun lien créé.
/// (Le nom "math" a été interné avant le refus — bénin, D37 : un nom sans lien.)
#[test]
fn t1_14_reflexive_link_rejected() {
    let mut m = Takalaya::new("fr", FAMILIES);
    assert_eq!(m.assoc_s("math", "math", 1), Err(TakalayaError::Memory(MemoryError::Reflexive)));
    assert_eq!(m.replace_assoc_s("math", "math", 1), Err(TakalayaError::Memory(MemoryError::Reflexive)));
    assert_eq!(m.global_links_count(), 0);
    assert_eq!(m.weight_all_s("math", "math"), None);
    assert!(m.links_all_s("math").is_empty());
}

/// T1.15 — remplacer un lien inexistant le crée (décision D14).
#[test]
fn t1_15_replace_missing_link_creates_it() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.replace_assoc_s("math", "science", 5).unwrap();
    assert_eq!(m.weight_all_s("math", "science"), Some(5));
    assert_eq!(m.notion_count(), 2 + 1);           // math, science, et le rôle `assoc` (D84)
    assert_eq!(m.global_links_count(), 1);
}

/// T1.16 — zéro est un compte valide, distinct de « n'existe pas » (D15/D38).
/// Le négatif et NaN n'ont pas de test : le compte est un `u32`, ils ne compilent pas.
#[test]
fn t1_16_zero_is_a_valid_count() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("math", "calcul", 0).unwrap();
    assert_eq!(m.weight_all_s("math", "calcul"), Some(0)); // le lien existe, à 0
    assert_eq!(m.global_links_count(), 1);
    m.assoc_s("math", "science", 5).unwrap();
    m.replace_assoc_s("math", "science", 0).unwrap(); // « couper » un lien sans le supprimer
    assert_eq!(m.weight_all_s("math", "science"), Some(0));
    // un lien à 0 reste visible dans links (l'humain le voit dans le texte)
    assert_eq!(m.links_all_s("math"), vec![("calcul", 0), ("science", 0)]);
}

/// T1.17 — unicode préservé ; la casse distingue (takalaya ne normalise rien, D16).
#[test]
fn t1_17_unicode_and_case() {
    let mut m = Takalaya::new("fr", FAMILIES);
    m.assoc_s("mémoire", "entrée", 1).unwrap();
    m.assoc_s("café", "thé", 1).unwrap();
    assert_eq!(m.weight_all_s("mémoire", "entrée"), Some(1));
    assert_eq!(m.weight_all_s("memoire", "entree"), None);
    assert_eq!(m.links_all_s("café"), vec![("thé", 1)]);

    m.assoc_s("Math", "science", 1).unwrap();
    m.assoc_s("math", "science", 2).unwrap();
    assert_eq!(m.weight_all_s("Math", "science"), Some(1));
    assert_eq!(m.weight_all_s("math", "science"), Some(2));
}

// ---------------------------------------------------------------------------
// 7. Performance — `cargo test --release --test takalaya -- --ignored`
// ---------------------------------------------------------------------------

const PERF_NOTIONS: usize = 100_000;
const PERF_LINKS_PER_NOTION: usize = 20;

/// Une base de 100 000 notions × 20 liens (≈ 2 M liens), déterministe, sans dépendance.
fn perf_base() -> Takalaya {
    let mut m = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..PERF_NOTIONS).map(|i| format!("n{i}")).collect();
    for i in 0..PERF_NOTIONS {
        for j in 1..=PERF_LINKS_PER_NOTION {
            // cible pseudo-aléatoire mais déterministe, jamais réflexive
            let t = (i * 7919 + j * 104_729) % PERF_NOTIONS;
            let t = if t == i { (t + 1) % PERF_NOTIONS } else { t };
            let w = ((i + j) % 97) as u32 + 1;
            m.assoc_s(&names[i], &names[t], w).unwrap();
        }
    }
    m
}

/// T1.18 — charger 100 000 notions en quelques secondes.
#[test]
#[ignore]
fn t1_18_perf_ingest_100k_notions() {
    let t = Instant::now();
    let m = perf_base();
    let elapsed = t.elapsed();
    println!("T1.18 ingestion : {:?} pour {} notions / {} liens", elapsed, m.notion_count(), m.global_links_count());
    // + 1 : le rôle « assoc », une notion du vocabulaire depuis que le noyau réservé n'a plus que les noms du moteur (D84)
    assert_eq!(m.notion_count(), PERF_NOTIONS + 1);
    assert!(m.global_links_count() >= PERF_NOTIONS * PERF_LINKS_PER_NOTION * 9 / 10);
    assert!(elapsed.as_secs() < 30, "trop lent : {elapsed:?}");
}

/// T1.19 — lire les liens d'une notion : < 1 ms en moyenne.
#[test]
#[ignore]
fn t1_19_perf_read_links() {
    let m = perf_base();
    let t = Instant::now();
    let mut total = 0usize;
    for r in 0..1_000usize {
        let i = (r * 6_151) % PERF_NOTIONS;
        total += m.links_all_s(&format!("n{i}")).len();
    }
    let per_read = t.elapsed() / 1_000;
    println!("T1.19 lecture : {:?} par lecture ({} liens lus)", per_read, total);
    assert!(per_read.as_micros() < 1_000, "trop lent : {per_read:?} par lecture");
}

/// T1.20 — proximité d'une notion : quelques millisecondes.
#[test]
#[ignore]
fn t1_20_perf_closest() {
    let m = perf_base();
    let t = Instant::now();
    let close = m.closests_s("n12345");
    let elapsed = t.elapsed();
    println!("T1.20 proximité : {:?} → {} résultats", elapsed, close.len());
    assert!(elapsed.as_millis() < 100, "trop lent : {elapsed:?}");
}

/// T1.21 — écrire puis relire 100 000 notions : quelques secondes, base identique.
#[test]
#[ignore]
fn t1_21_perf_save_load() {
    let m = perf_base();
    let path = temp_file("t1_21");
    let t = Instant::now();
    m.save(&path).unwrap();
    let saved = t.elapsed();
    let t = Instant::now();
    let back = Takalaya::load(&path).unwrap();
    let loaded = t.elapsed();
    let file_len = std::fs::metadata(&path).map(|metadata| metadata.len()).unwrap_or(0);
    std::fs::remove_file(&path).ok();
    println!("T1.21 écriture : {:?}, relecture : {:?}, fichier {:.1} Mo", saved, loaded, file_len as f64 / 1e6);
    assert!(saved.as_secs() < 30 && loaded.as_secs() < 30);
    assert_eq!(back.notion_count(), m.notion_count());
    assert_eq!(back.global_links_count(), m.global_links_count());
    for i in [0usize, 1, 999, 50_000, PERF_NOTIONS - 1] {
        let n = format!("n{i}");
        assert_eq!(back.links_all_s(&n), m.links_all_s(&n));
    }
}

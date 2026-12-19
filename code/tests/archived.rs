//! Étape 8, T8.12–T8.13 : la forme archivée, ouverte par mmap, lue en place.
//! + la fixture A6 `archive_tronquee_et_generation_precedente` : résister à une fermeture au mauvais moment.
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

/// A6 — archive tronquée ET génération précédente : chaque entrée invalide donne une erreur PROPRE,
/// avant d'exposer la base ; une génération publiée remplace l'ancienne entière ou pas du tout.
#[test]
fn archive_tronquee_et_generation_precedente() {
    let dir = std::env::temp_dir().join("takalaya_a6");
    std::fs::create_dir_all(&dir).unwrap();

    // 1. l'archive crue, tronquée en pleine racine : ni `open` ni `check` ne rendent une base
    let mut t = Takalaya::new("fr", FAMILIES);
    for i in 0..200u32 {
        t.assoc_s(&format!("a{i}"), &format!("b{}", i % 17), 1).unwrap();
    }
    let archive = dir.join("tronquee.rkyv");
    t.save(&archive).unwrap();
    let bytes = std::fs::read(&archive).unwrap();
    std::fs::write(&archive, &bytes[..bytes.len() / 2]).unwrap();
    assert!(ArchivedView::open(&archive).is_err(), "archive tronquée doit échouer");
    assert!(ArchivedView::check(&archive).is_err());
    assert!(Takalaya::load(&archive).is_err());
    assert!(Takalaya::open_or_rebuild(&archive).is_err());
    std::fs::remove_file(&archive).ok();

    // 2. la génération durable : tronquée, d'autre format, ou d'UNE VERSION ANCIENNE → erreur propre
    let durable = dir.join("gen.rkyv");
    t.save_durable(&durable, 1).unwrap();
    let durable_bytes = std::fs::read(&durable).unwrap();
    assert_eq!(Takalaya::durable_generation(&durable).unwrap(), 1);
    // tronquée
    std::fs::write(&durable, &durable_bytes[..durable_bytes.len() - 5]).unwrap();
    assert!(Takalaya::load_durable(&durable).is_err(), "durable tronquée doit échouer");
    // autre format (le fichier de travail CRU, sans enveloppe)
    t.save(&durable).unwrap();
    assert!(Takalaya::load_durable(&durable).is_err(), "le format de travail sans enveloppe doit être refusé");
    // version ancienne : l'en-tête dit une version inconnue
    let mut old = durable_bytes.clone();
    old[8..12].copy_from_slice(&0u32.to_le_bytes());
    std::fs::write(&durable, &old).unwrap();
    assert!(Takalaya::load_durable(&durable).is_err(), "une ancienne version doit être refusée");
    // empreinte falsifiée dans le corps
    let mut dirty = durable_bytes.clone();
    let last = dirty.len() - 1;
    dirty[last] ^= 0xFF;
    std::fs::write(&durable, &dirty).unwrap();
    assert!(Takalaya::load_durable(&durable).is_err(), "corps falsifié doit échouer");

    // 3. publication : G2 remplace G1 entière ou pas du tout ; l'ancien fichier survit à une écriture interrompue
    t.assoc_s("a200", "b3", 7).unwrap();
    t.save_durable(&durable, 2).unwrap();
    assert_eq!(Takalaya::durable_generation(&durable).unwrap(), 2, "la génération annoncée est la nouvelle");
    let back = Takalaya::load_durable(&durable).unwrap();
    assert_eq!(back.weight_all_s("a200", "b3"), Some(7));
    // interruption AVANT publication : le temporariste existe, G1 est intacte — la publication suivante l'écrase
    let temporary = dir.join(format!("gen.rkyv.{}.tmp", std::process::id()));
    std::fs::write(&temporary, "moitié écrite…".as_bytes()).unwrap();
    assert_eq!(Takalaya::durable_generation(&durable).unwrap(), 2, "G1 intacte après une écriture interrompue");
    t.save_durable(&durable, 3).unwrap();
    assert!(!temporary.exists(), "le temporariste ne survit pas à la publication");
    assert_eq!(Takalaya::durable_generation(&durable).unwrap(), 3);

    // 4. rejeu : le même registre de contributions, deux fois, dans deux bases neuves → mêmes lectures
    let registre: Vec<(&str, &str, &str, u32)> = vec![
        ("chat", "is_a", "carnivore", 5),
        ("renard", "is_a", "carnivore", 3),
        ("chat", "assoc", "souris", 9),
        ("renard", "assoc", "mulot", 4),
    ];
    let rejouer = || {
        let mut base = Takalaya::new("fr", FAMILIES);
        for (source, role, target, count) in &registre {
            base.accumulate_s(source, role, target, *count).unwrap();
        }
        base
    };
    let (premiere, seconde) = (rejouer(), rejouer());
    for (source, role, target, _) in &registre {
        assert_eq!(premiere.weight_s(source, role, target), seconde.weight_s(source, role, target));
    }
    assert_eq!(premiere.notion_count(), seconde.notion_count());
    assert_eq!(premiere.to_text(), seconde.to_text());
    std::fs::remove_file(&archive).ok();
    std::fs::remove_file(&durable).ok();
}

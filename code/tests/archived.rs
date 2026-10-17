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

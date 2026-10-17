//! Étape 10, T10.7–T10.9 : le PMI — la formule du cours 09, les marges vivantes, la vitesse.
#[path = "common/profile.rs"]
mod profile;
use profile::{Profil, FAMILIES};
use std::time::Instant;
use takalaya::Takalaya;

/// T10.7 — les quatre valeurs du cours 09 §7 (g→c 12, c→g 3, g→m 2, p→m 8) : 0,893 / 0 / 0 / 1,545.
#[test]
fn t10_07_pmi_matches_the_course() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.assoc_s("guitare", "corde", 12).unwrap();
    t.assoc_s("corde", "guitare", 3).unwrap();
    t.assoc_s("guitare", "musique", 2).unwrap();
    t.assoc_s("piano", "musique", 8).unwrap();
    t.sleep();
    let p = |s: &str, o: &str| t.pmi_assoc_s(s, o).unwrap();
    assert!((p("guitare", "corde") - 0.893).abs() < 1e-3, "{}", p("guitare", "corde"));
    assert!((p("corde", "guitare") - 0.0).abs() < 1e-6);
    assert!((p("guitare", "musique") - 0.0).abs() < 1e-6);
    assert!((p("piano", "musique") - 1.545).abs() < 1e-3, "{}", p("piano", "musique"));
    // le PMI vivant donne les MÊMES valeurs, sans passe globale
    let mut u = Takalaya::new("fr", FAMILIES);
    u.enable_live_pmi();
    u.assoc_s("guitare", "corde", 12).unwrap(); u.assoc_s("corde", "guitare", 3).unwrap();
    u.assoc_s("guitare", "musique", 2).unwrap(); u.assoc_s("piano", "musique", 8).unwrap();
    // les arêtes écrites AVANT que les marges bougent ont un PMI périmé : c'est la dérive bornée de D38.5 —
    // `sleep` la remet à zéro ; l'arête écrite en DERNIER est juste tout de suite
    assert!((u.pmi_assoc_s("piano", "musique").unwrap() - 1.545).abs() < 1e-3);
    u.sleep();
    assert!((u.pmi_assoc_s("guitare", "corde").unwrap() - 0.893).abs() < 1e-3);
}

/// T10.8 — après un replace à la baisse, z_alpha entretenu par différence = z_alpha recompté.
#[test]
fn t10_08_z_alpha_stays_exact() {
    let mut t = Takalaya::new("fr", FAMILIES);
    t.enable_live_pmi();
    for i in 0..200u32 { t.assoc_s(&format!("a{i}"), &format!("b{}", i % 17), i % 9 + 1).unwrap(); }
    t.replace_assoc_s("a5", "b5", 1).unwrap();
    t.replace_assoc_s("a7", "b7", 0).unwrap();
    t.accumulate_s("a3", "is_a", "b3", 40).unwrap();
    let (kept, recount) = t.z_alpha();
    assert!((kept - recount).abs() < 1e-6 * recount.max(1.0), "{kept} vs {recount}");
}

/// T10.9 — 1 000 lectures pmi < 1 ms ; et l'écriture vivante reste rapide (release).
#[test]
#[ignore]
fn t10_09_pmi_read_speed() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let names: Vec<String> = (0..20_000).map(|i| format!("n{i}")).collect();
    t.enable_live_pmi();
    let tt = Instant::now();
    for i in 0..20_000usize { for j in 1..=20usize { let k = (i * 7919 + j * 104_729) % 20_000; if k != i { t.assoc_s(&names[i], &names[k], ((i + j) % 97) as u32 + 1).unwrap(); } } }
    println!("T10.9 ingestion avec PMI vivant : {:?} pour 400 000 liens", tt.elapsed());
    let tt = Instant::now(); let mut s = 0.0f32;
    for i in 0..1_000usize { s += t.pmi_assoc_s(&names[i], &names[(i * 7919 + 104_729) % 20_000]).unwrap_or(0.0); }
    let d = tt.elapsed();
    println!("T10.9 1 000 lectures pmi : {d:?} (somme {s})");
    assert!(d.as_micros() < 1_000);
}

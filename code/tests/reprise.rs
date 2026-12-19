#[path = "common/profile.rs"]
mod profile;
#[path = "common/compound.rs"]
mod compound;
use compound::Composes;
use takalaya::Takalaya;

#[test]
fn moyenne_par_unite() {
    let mut t = Takalaya::new("fr", profile::FAMILIES);
    let lynx = t.intern("lynx").unwrap();
    let poids = t.role("weight").unwrap();
    let kg = t.intern("kg").unwrap();
    let metre = t.intern("m").unwrap();
    assert_eq!(t.mean_quantity(lynx, poids), None);
    for (unite, texte, compte) in [(kg, "20", 3), (kg, "25", 1), (metre, "2", 5)] {
        let nombre = t.number(texte).unwrap();
        let quantite = t.quantity(unite, nombre, None).unwrap();
        t.accumulate(lynx, poids, quantite, compte).unwrap();
    }
    let avant = t.quantities(lynx, poids);
    assert_eq!(avant[0].1, kg);
    assert_eq!(t.mean_quantity(lynx, poids), Some((21.25, kg)));
    assert_eq!(t.quantities(lynx, poids), avant);
}

/// T4.10 — les traits de surface : un histogramme par (cible, langue, trait).
#[test]
fn t4_10_surface_traits_histogram() {
    let mut t = Takalaya::new("fr", profile::FAMILIES);
    let e = t.event_s("run", &[("agent", "cat")]).unwrap();
    const NUMBER: u8 = 0; const PLURAL: u8 = 1; const SINGULAR: u8 = 0;
    let fr = t.lang("fr");                                            // la langue des textes : la table 1 (D55)
    for _ in 0..10 { t.add_trait(e, fr, NUMBER, PLURAL); }
    for _ in 0..3 { t.add_trait(e, fr, NUMBER, SINGULAR); }
    let h = t.traits(e, fr, NUMBER).unwrap();
    assert_eq!((h[&PLURAL], h[&SINGULAR]), (10, 3));
    let e2 = t.event_s("sleep", &[("agent", "cat")]).unwrap();
    assert!(t.traits(e2, fr, NUMBER).is_none());                       // un composé neutre n'a rien
}
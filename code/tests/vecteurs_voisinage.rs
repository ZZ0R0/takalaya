//! Plan de fusion F1 (1er novembre 2026) : D147 (le vecteur d'un nœud, de base et d'activation), D148 (le voisinage par lots). T11.76 à
//! T11.78. Chaque lecture est vérifiée sur la base chargée, sur l'archive mappée et sur deux archives réunies.
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use std::path::PathBuf;
use std::time::Instant;
use takalaya::archive::{compose, ArchivedView, Archives};
use takalaya::memory::MemoryError;
use takalaya::reserved::{EST, NOTION, ROLE, TYPE};
use takalaya::vectors::{f16_to_f32, f32_to_f16, vectors_path, Vectors, VectorsFile};
use takalaya::{NodeId, Takalaya, TakalayaError};

/// scratch — le dossier des fichiers de test : `TAKALAYA_SCRATCH` (le scratchpad de la session) sinon le dossier temporaire ; un
/// sous-dossier par test, pour que les tests parallèles ne se marchent pas dessus.
fn scratch(name: &str) -> PathBuf {
    let root = std::env::var_os("TAKALAYA_SCRATCH").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = root.join(format!("takalaya_f1_{}_{}", std::process::id(), &name[..6]));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// Une base de code comme l'analyseur Python l'écrit : un projet, deux fichiers, la fonction `f` (un calque) appelée trois fois dans
/// `a.py` et une fois dans `b.py` — le cas du plan (une fonction et ses appelants dans plusieurs fichiers), en petit.
#[allow(dead_code)]
struct Code {
    t: Takalaya,
    schema: NodeId,
    projet: NodeId,
    a_py: NodeId,
    b_py: NodeId,
    f_def: NodeId,
    appels: Vec<NodeId>,
    arguments: Vec<NodeId>,
    appel_type: NodeId,
    nom_type: NodeId,
    fonction_type: NodeId,
    attribut_nom: NodeId,
    contexte: NodeId,
    fonction_role: NodeId,
    argument_1: NodeId,
    corps_1: NodeId,
    lecture: NodeId,
    x_word: NodeId,
}

const A_PY: &str = "def f(x):\n    return x\nf(x)\nf(x)\nf(x)\n";
const B_PY: &str = "f(x)\n";

fn code(reversed: bool) -> Code {
    let mut t = Takalaya::new("en", FAMILIES);
    let schema = t.declare_schema("schéma:python").unwrap();
    let mut type_names = vec!["projet", "fichier", "fonction", "nom", "appel"];
    let mut role_names = vec!["attribut:nom", "attribut:contexte", "fonction", "argument", "corps"];
    if reversed {
        type_names.reverse();
        role_names.reverse();
    }
    for name in &type_names {
        t.declare_type(schema, name).unwrap();
    }
    for name in &role_names {
        t.declare_role(schema, name).unwrap();
    }
    let ty = |t: &Takalaya, name: &str| t.resolve_name_as("vocabulaire", name, schema, TYPE).unwrap();
    let ro = |t: &Takalaya, name: &str| t.resolve_name_as("vocabulaire", name, schema, ROLE).unwrap();
    let [projet_type, fichier_type, fonction_type, nom_type, appel_type] = ["projet", "fichier", "fonction", "nom", "appel"].map(|name| ty(&t, name));
    let [attribut_nom, contexte, fonction_role, argument, corps] = ["attribut:nom", "attribut:contexte", "fonction", "argument", "corps"].map(|name| ro(&t, name));
    let (argument_1, corps_1) = (t.ranked_role(argument, 1).unwrap(), t.ranked_role(corps, 1).unwrap());
    let projet = t.create_calque(None, projet_type, "projet").unwrap();
    let a_py = t.create_calque(Some(projet), fichier_type, "a.py").unwrap();
    t.set_source(a_py, A_PY).unwrap();
    let b_py = t.create_calque(Some(projet), fichier_type, "b.py").unwrap();
    t.set_source(b_py, B_PY).unwrap();
    let f_def = t.create_calque(Some(a_py), fonction_type, "f").unwrap();
    t.set_span(f_def, a_py, 0, A_PY.find("f(x)\n").unwrap() as u32).unwrap();
    t.denote_in_calque(a_py, "f", f_def).unwrap();
    let (lecture, x_word) = (t.intern("lecture").unwrap(), t.intern("x").unwrap());
    let x_read = t.occurrence_in(f_def, nom_type, &[(attribut_nom, x_word), (contexte, lecture)], a_py, 21, 22).unwrap();
    t.accumulate(f_def, corps_1, x_read, 1).unwrap();
    let mut appels = Vec::new();
    let mut arguments = Vec::new();
    let mut call_at = |t: &mut Takalaya, file: NodeId, start: u32| {
        let argument_x = t.occurrence_in(file, nom_type, &[(attribut_nom, x_word), (contexte, lecture)], file, start + 2, start + 3).unwrap();
        let appel = t.occurrence_in(file, appel_type, &[(fonction_role, f_def), (argument_1, argument_x)], file, start, start + 4).unwrap();
        appels.push(appel);
        arguments.push(argument_x);
    };
    for (index, _) in A_PY.match_indices("f(x)\n") {
        call_at(&mut t, a_py, index as u32);
    }
    call_at(&mut t, b_py, 0);
    Code { t, schema, projet, a_py, b_py, f_def, appels, arguments, appel_type, nom_type, fonction_type, attribut_nom, contexte, fonction_role, argument_1, corps_1, lecture, x_word }
}

/// row — une ligne de test de dimension `d`, reconnaissable : `seed + k / 8` (exact en f16 pour les petites valeurs).
fn row(seed: f32, d: usize) -> Vec<f32> {
    (0..d).map(|k| seed + k as f32 / 8.0).collect()
}

// ═══════════════════════════════ T11.76 — D147 : le vecteur d'un nœud ═══════════════════════════════

#[test]
fn t11_76a_f16_conversion() {
    for (value, half) in [(0.0f32, 0x0000u16), (1.0, 0x3C00), (-2.5, 0xC100), (0.5, 0x3800), (65504.0, 0x7BFF), (f32::INFINITY, 0x7C00), (6.1035156e-5, 0x0400), (5.9604645e-8, 0x0001)] {
        assert_eq!(f32_to_f16(value), half, "{value}");
        assert_eq!(f16_to_f32(half), value, "{half:#06x}");
    }
    assert_eq!(f32_to_f16(70000.0), 0x7C00, "déborde : l'infini");
    assert_eq!(f32_to_f16(1e-9), 0, "sous le plus petit dénormalisé : zéro");
    assert_eq!(f32_to_f16(-1e-9), 0x8000);
    assert!(f16_to_f32(f32_to_f16(f32::NAN)).is_nan());
    // l'arrondi au plus près, pair en cas d'égalité : 1 + 2⁻¹¹ est à mi-chemin entre 1 et 1 + 2⁻¹⁰ → 1 (pair) ; 1 + 3·2⁻¹¹ → 1 + 2·2⁻¹⁰
    assert_eq!(f32_to_f16(1.0 + 2f32.powi(-11)), 0x3C00);
    assert_eq!(f32_to_f16(1.0 + 3.0 * 2f32.powi(-11)), 0x3C02);
    for value in [0.1f32, 1.234567, -1234.5, 0.000123, 42.0] {
        let back = f16_to_f32(f32_to_f16(value));
        assert!((back - value).abs() <= value.abs() * 1e-3, "{value} → {back}");
    }
}

#[test]
fn t11_76b_vectors_on_a_loaded_base_then_saved_then_archived() {
    let mut t = Takalaya::new("en", FAMILIES);
    let (army, dam, cat) = (t.intern("army").unwrap(), t.intern("dam").unwrap(), t.intern("cat").unwrap());
    assert_eq!(t.vector_dimension(), None);
    assert_eq!(t.vectors_get(&[army]), (Vec::new(), vec![false]), "sans vecteurs : une matrice vide, tout faux");
    assert_eq!(t.vectors_count(), 0);
    // la première écriture fixe d = 4
    let matrix: Vec<f32> = [row(1.0, 4), row(2.0, 4)].concat();
    t.vectors_set(&[army, dam], &matrix).unwrap();
    assert_eq!(t.vector_dimension(), Some(4));
    assert_eq!(t.vectors_count(), 2);
    assert!(t.vector_has(army) && !t.vector_has(cat));
    let (read, mask) = t.vectors_get(&[dam, cat, army]);
    assert_eq!(mask, vec![true, false, true]);
    assert_eq!(read, [row(2.0, 4), vec![0.0; 4], row(1.0, 4)].concat(), "dam, des zéros pour cat, army");
    // les refus, sans rien écrire
    assert_eq!(t.vectors_set(&[cat], &row(3.0, 3)), Err(TakalayaError::VectorShape { ids: 1, values: 3 }), "3 valeurs pour d = 4");
    assert_eq!(t.vectors_set(&[cat, army], &row(3.0, 4)), Err(TakalayaError::VectorShape { ids: 2, values: 4 }));
    assert_eq!(t.vectors_set(&[999_999], &row(3.0, 4)), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(t.vectors_count(), 2);
    assert_eq!(Vectors::new(0).err(), Some(TakalayaError::BadVectorDimension(0)));
    assert_eq!(Vectors::new(5000).err(), Some(TakalayaError::BadVectorDimension(5000)));
    // une ligne remplacée
    t.vectors_set(&[army], &row(7.0, 4)).unwrap();
    assert_eq!(t.vectors_get(&[army]).0, row(7.0, 4));
    assert_eq!(t.vectors_count(), 2);
    // sauvée à côté de la base, relue par `load`, lue par l'archive sans charger
    let path = scratch("t11_76_base.rkyv");
    t.save(&path).unwrap();
    let vectors_file = vectors_path(&path);
    assert!(vectors_file.is_file(), "{}", vectors_file.display());
    assert_eq!(vectors_file.extension().unwrap(), "vecteurs");
    let first_bytes = std::fs::read(&vectors_file).unwrap();
    assert_eq!(&first_bytes[..8], b"TKVEC01\0");
    t.save(&path).unwrap();
    assert_eq!(std::fs::read(&vectors_file).unwrap(), first_bytes, "deux sauvegardes des mêmes vecteurs : les mêmes octets");
    let reloaded = Takalaya::load(&path).unwrap();
    assert_eq!(reloaded.vector_dimension(), Some(4));
    assert_eq!(reloaded.vectors_get(&[dam, cat, army]), t.vectors_get(&[dam, cat, army]));
    let view = ArchivedView::open(&path).unwrap();
    assert_eq!(view.vector_dimension(), Some(4));
    assert_eq!(view.vectors_count(), 2);
    assert_eq!(view.vectors_get(&[dam, cat, army]), t.vectors_get(&[dam, cat, army]), "l'archive lit le fichier mappé");
    assert!(view.vector_has(army) && !view.vector_has(cat) && !view.vector_has(999_999));
    assert_eq!(view.vectors_check(), Ok(()));
    // l'archive écrit dans le fichier, en place ; la base `.rkyv` ne bouge pas
    let base_bytes = std::fs::read(&path).unwrap();
    view.vectors_set(&[cat], &row(5.0, 4)).unwrap();
    assert_eq!(view.vectors_get(&[cat]), (row(5.0, 4), vec![true]));
    assert_eq!(view.vectors_count(), 3);
    assert_eq!(std::fs::read(&path).unwrap(), base_bytes, "le .rkyv est intact");
    assert_eq!(view.vectors_set(&[cat], &row(5.0, 3)), Err(TakalayaError::VectorShape { ids: 1, values: 3 }));
    assert_eq!(view.vectors_set(&[999_999], &row(5.0, 4)), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(Takalaya::load(&path).unwrap().vectors_get(&[cat]).1, vec![true], "la base rechargée voit ce que l'archive a écrit");
    // une archive SANS fichier de vecteurs : rien, pas d'erreur
    let bare = scratch("t11_76_sans.rkyv");
    Takalaya::new("en", FAMILIES).save(&bare).unwrap();
    assert!(!vectors_path(&bare).exists());
    let bare_view = ArchivedView::open(&bare).unwrap();
    assert_eq!(bare_view.vector_dimension(), None);
    assert_eq!(bare_view.vectors_get(&[1, 2]), (Vec::new(), vec![false, false]));
    assert!(matches!(bare_view.vectors_check(), Err(TakalayaError::Io(_))));
    // ... puis la première écriture sur l'archive crée le fichier, dense, une ligne par id alloué, déterministe
    bare_view.vectors_set(&[1, 3], &[row(1.0, 8), row(3.0, 8)].concat()).unwrap();
    assert_eq!(bare_view.vector_dimension(), Some(8));
    assert_eq!(bare_view.vectors_get(&[3, 2, 1]), ([row(3.0, 8), vec![0.0; 8], row(1.0, 8)].concat(), vec![true, false, true]));
    let written = std::fs::read(vectors_path(&bare)).unwrap();
    assert_eq!(written.len(), 32 + 16 + bare_view.allocated() as usize * 8 * 2, "en-tête, carte arrondie à 16 octets, table dense");
    std::fs::remove_file(vectors_path(&bare)).unwrap();
    bare_view.vectors_set(&[3], &row(3.0, 8)).unwrap();
    bare_view.vectors_set(&[1], &row(1.0, 8)).unwrap();
    assert_eq!(std::fs::read(vectors_path(&bare)).unwrap(), written, "les mêmes vecteurs, écrits dans un autre ordre : le même fichier");
    assert_eq!(bare_view.vectors_set(&[1], &row(1.0, 4)), Err(TakalayaError::VectorShape { ids: 1, values: 4 }), "d est fixé par le fichier");
    // un fichier corrompu : `Corrupt` pour qui l'ouvre, absent pour l'archive (qui le dit par `vectors_check`)
    std::fs::write(vectors_path(&bare), b"TKVEC01\0pas un fichier de vecteurs").unwrap();
    assert!(matches!(Vectors::open(&vectors_path(&bare)), Err(TakalayaError::Corrupt(_))));
    assert!(matches!(VectorsFile::open(&vectors_path(&bare)), Err(TakalayaError::Corrupt(_))));
    let corrupt_view = ArchivedView::open(&bare).unwrap();
    assert_eq!(corrupt_view.vector_dimension(), None);
    assert!(matches!(corrupt_view.vectors_check(), Err(TakalayaError::Corrupt(_))));
    assert!(matches!(Takalaya::load(&bare), Err(TakalayaError::Corrupt(_))), "la base chargée refuse un fichier de vecteurs illisible");
}

#[test]
fn t11_76c_vectors_of_two_archives() {
    let (mut t0, mut t1) = (Takalaya::new("en", FAMILIES), Takalaya::new("en", FAMILIES));
    let a0 = t0.intern("army").unwrap();
    let a1 = t1.intern("army").unwrap();
    let b1 = t1.intern("boat").unwrap();
    t0.vectors_set(&[a0], &row(1.0, 4)).unwrap();
    t1.vectors_set(&[a1], &row(2.0, 4)).unwrap();
    let (p0, p1) = (scratch("t11_76_deux_0.rkyv"), scratch("t11_76_deux_1.rkyv"));
    t0.save(&p0).unwrap();
    t1.save(&p1).unwrap();
    let archives = Archives::open(&[&p0, &p1]).unwrap();
    assert_eq!(archives.vector_dimension(), Some(4));
    let (matrix, mask) = archives.vectors_get(&[compose(1, a1), a0 as u64, compose(1, b1), compose(7, 1)]).unwrap();
    assert_eq!(mask, vec![true, true, false, false]);
    assert_eq!(matrix, [row(2.0, 4), row(1.0, 4), vec![0.0; 4], vec![0.0; 4]].concat());
    archives.vectors_set(&[compose(1, b1), a0 as u64], &[row(9.0, 4), row(8.0, 4)].concat()).unwrap();
    assert_eq!(archives.vectors_get(&[compose(1, b1), a0 as u64]).unwrap(), ([row(9.0, 4), row(8.0, 4)].concat(), vec![true, true]));
    assert_eq!(archives.vectors_set(&[compose(7, 1)], &row(1.0, 4)), Err(TakalayaError::Memory(MemoryError::NENode)));
    // une base sans vecteurs parmi d'autres : ses nœuds n'en ont pas
    let p2 = scratch("t11_76_deux_2.rkyv");
    let mut t2 = Takalaya::new("en", FAMILIES);
    let c2 = t2.intern("cat").unwrap();
    t2.save(&p2).unwrap();
    let three = Archives::open(&[&p0, &p1, &p2]).unwrap();
    assert_eq!(three.vectors_get(&[compose(2, c2), a0 as u64]).unwrap().1, vec![false, true]);
    // deux dimensions différentes : refusé
    let p3 = scratch("t11_76_deux_3.rkyv");
    let mut t3 = Takalaya::new("en", FAMILIES);
    let c3 = t3.intern("cat").unwrap();
    t3.vectors_set(&[c3], &row(1.0, 8)).unwrap();
    t3.save(&p3).unwrap();
    let mixed = Archives::open(&[&p0, &p3]).unwrap();
    assert_eq!(mixed.vectors_get(&[compose(1, c3)]), Err(TakalayaError::VectorDimension { expected: 4, got: 8 }));
}

#[test]
fn t11_76d_activation_vectors_follow_the_version() {
    let mut t = Takalaya::new("en", FAMILIES);
    let (army, dam) = (t.intern("army").unwrap(), t.intern("dam").unwrap());
    t.vectors_set(&[army], &row(1.0, 4)).unwrap();
    let v = t.open_version(None).unwrap();
    assert_eq!(t.version_vector_dimension(v), Ok(Some(4)));
    assert_eq!(t.version_vectors_get(v, &[army, dam]).unwrap(), ([row(1.0, 4), vec![0.0; 4]].concat(), vec![true, false]), "sans activation : la base");
    t.version_vectors_set(v, &[army, dam], &[row(10.0, 4), row(20.0, 4)].concat()).unwrap();
    assert_eq!(t.version_vectors_get(v, &[army, dam]).unwrap(), ([row(10.0, 4), row(20.0, 4)].concat(), vec![true, true]), "l'activation masque la base");
    assert_eq!(t.vectors_get(&[army, dam]), ([row(1.0, 4), vec![0.0; 4]].concat(), vec![true, false]), "la base n'a pas bougé");
    assert_eq!(t.version_vectors_set(v, &[999_999], &row(1.0, 4)), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(t.version_vectors_set(v, &[army], &row(1.0, 3)), Err(TakalayaError::VectorShape { ids: 1, values: 3 }));
    // gelée avec l'étape ; l'ouvert rembobiné revient à l'étape gelée ; `rewind_to(0)` à la base
    t.commit_version(v).unwrap();
    assert_eq!(t.version_step_count(v), Ok(1));
    t.version_vectors_set(v, &[army], &row(30.0, 4)).unwrap();
    assert_eq!(t.version_vectors_get(v, &[army]).unwrap().0, row(30.0, 4));
    t.rewind_version(v).unwrap();
    assert_eq!(t.version_vectors_get(v, &[army, dam]).unwrap().0, [row(10.0, 4), row(20.0, 4)].concat(), "l'étape gelée reste");
    t.rewind_to(v, 0).unwrap();
    assert_eq!(t.version_vectors_get(v, &[army, dam]).unwrap(), ([row(1.0, 4), vec![0.0; 4]].concat(), vec![true, false]), "tout rembobiné : la base");
    // une activation seule gèle une étape (elle doit survivre à `rewind_version`)
    t.version_vectors_set(v, &[dam], &row(40.0, 4)).unwrap();
    t.commit_version(v).unwrap();
    assert_eq!(t.version_step_count(v), Ok(1));
    // `fold_into` jette l'activation ; `fold_into_with(…, true)` l'écrit dans la base
    t.fold_into(v).unwrap();
    assert_eq!(t.vectors_get(&[dam]).1, vec![false], "jetée");
    let v2 = t.open_version(None).unwrap();
    t.version_vectors_set(v2, &[dam], &row(50.0, 4)).unwrap();
    t.commit_version(v2).unwrap();
    t.version_vectors_set(v2, &[army], &row(60.0, 4)).unwrap();
    t.fold_into_with(v2, true).unwrap();
    assert_eq!(t.vectors_get(&[army, dam]), ([row(60.0, 4), row(50.0, 4)].concat(), vec![true, true]), "gardée : les deux étapes");
    assert_eq!(t.version_vectors_get(v2, &[army]), Err(TakalayaError::NoVersion(v2)));
    // une base SANS vecteurs : la version fixe d ; gardée au `fold_into`, la base les reçoit avec ce d
    let mut bare = Takalaya::new("en", FAMILIES);
    let cat = bare.intern("cat").unwrap();
    let v = bare.open_version(None).unwrap();
    assert_eq!(bare.version_vector_dimension(v), Ok(None));
    assert_eq!(bare.version_vectors_get(v, &[cat]).unwrap(), (Vec::new(), vec![false]));
    bare.version_vectors_set(v, &[cat], &row(1.0, 6)).unwrap();
    assert_eq!(bare.version_vector_dimension(v), Ok(Some(6)));
    assert_eq!(bare.version_vectors_get(v, &[cat]).unwrap(), (row(1.0, 6), vec![true]));
    assert_eq!(bare.version_vectors_set(v, &[cat], &row(1.0, 4)), Err(TakalayaError::VectorShape { ids: 1, values: 4 }), "d fixé par la version");
    assert_eq!(bare.vector_dimension(), None);
    bare.fold_into_with(v, true).unwrap();
    assert_eq!(bare.vector_dimension(), Some(6));
    assert_eq!(bare.vectors_get(&[cat]), (row(1.0, 6), vec![true]));
    // une version à ids propres (D112) : le vecteur d'un nœud né dans la version suit son id de base au `fold_into`
    let mut code = code(false);
    let v = code.t.open_version_with(Some(code.a_py), true).unwrap();
    let appel = code.t.version_occurrence_in(v, code.a_py, code.appel_type, &[(code.fonction_role, code.f_def), (code.argument_1, code.arguments[0])]).unwrap();
    assert!(takalaya::version::is_version_local(appel));
    code.t.version_vectors_set(v, &[appel, code.f_def], &[row(1.0, 4), row(2.0, 4)].concat()).unwrap();
    assert_eq!(code.t.version_vectors_get(v, &[appel]).unwrap(), (row(1.0, 4), vec![true]));
    let (_, renumbered) = code.t.fold_into_with(v, true).unwrap();
    let base_id = renumbered.iter().find(|&&(local, _)| local == appel).map(|&(_, base)| base).unwrap();
    assert_eq!(code.t.vectors_get(&[base_id, code.f_def]), ([row(1.0, 4), row(2.0, 4)].concat(), vec![true, true]));
    assert!(code.t.is_compound(base_id));
}

// ═══════════════════════════════ T11.77 — D148 : le voisinage par lots ═══════════════════════════════

#[test]
fn t11_77_neighbors_in_batches_on_the_three_readers() {
    let (structure, stats, nature) = (FAMILIES.structure, FAMILIES.stats, FAMILIES.nature);
    let mut t = Takalaya::new("en", FAMILIES);
    let (army, dam, cat, build) = (t.intern("army").unwrap(), t.intern("dam").unwrap(), t.intern("cat").unwrap(), t.intern("build").unwrap());
    let (agent, patient, assoc) = (t.role("agent").unwrap(), t.role("patient").unwrap(), t.role("assoc").unwrap());
    let (e, _) = t.compound(build, &[(agent, army), (patient, dam)], 3).unwrap();
    t.accumulate(army, assoc, cat, 1).unwrap();
    // les sortantes d'army : la projection D44 (stats), le lien assoc (stats), sa nature (nature) ; les entrantes : le composé (structure)
    let out = t.neighbors(&[army], None, None, false);
    assert_eq!(out, vec![(army, agent, build, stats), (army, assoc, cat, stats), (army, EST, NOTION, nature)]);
    let all = t.neighbors(&[army], None, None, true);
    assert_eq!(all, [out.clone(), vec![(e, agent, army, structure)]].concat(), "les entrantes après les sortantes : le composé qui contient army");
    assert_eq!(t.neighbors(&[army], Some(&[structure]), None, true), vec![(e, agent, army, structure)]);
    assert_eq!(t.neighbors(&[army], Some(&[stats]), Some(1), true), vec![(army, agent, build, stats)], "la borne vaut par nœud et par sens");
    assert_eq!(t.neighbors(&[e], Some(&[structure]), None, false), vec![(e, takalaya::KIND, build, structure), (e, agent, army, structure), (e, patient, dam, structure)]);
    assert_eq!(t.neighbors(&[999_999], None, None, true), vec![], "un nœud inconnu : rien");
    assert_eq!(t.neighbors(&[], None, None, true), vec![]);
    // N nœuds : la concaténation dans l'ordre donné, un nœud répété rendu deux fois
    assert_eq!(t.neighbors(&[dam, army, dam], Some(&[structure]), None, true), vec![(e, patient, dam, structure), (e, agent, army, structure), (e, patient, dam, structure)]);
    // la cohérence avec les lectures unitaires : `links_typed` (stats, sortantes) et `parts`
    for (source, role, target, family) in t.neighbors(&[army, dam, e], None, None, false) {
        if family == stats {
            assert!(t.links_typed(source).contains(&(role, target, t.weight(source, role, target).unwrap())), "{source} {role} {target}");
        }
        if family == structure && role != takalaya::KIND {
            assert!(t.parts(source).contains(&(role, target)));
        }
    }
    // à travers une version : une arête écrite se voit, un composé retiré (compte 0) disparaît
    let v = t.open_version(None).unwrap();
    t.version_accumulate(v, army, assoc, dam, 2).unwrap();
    let seen = t.version_neighbors(v, &[army], Some(&[stats]), None, false).unwrap();
    assert_eq!(seen, vec![(army, agent, build, stats), (army, assoc, dam, stats), (army, assoc, cat, stats)], "l'ordre des clés : (rôle, cible)");
    assert_eq!(t.neighbors(&[army], Some(&[stats]), None, false).len(), 2, "la base ne la voit pas");
    t.version_retire(v, e).unwrap();
    assert_eq!(t.version_neighbors(v, &[army], Some(&[structure]), None, true).unwrap(), vec![], "le composé retiré ne compte plus");
    assert_eq!(t.neighbors(&[army], Some(&[structure]), None, true), vec![(e, agent, army, structure)]);
    assert_eq!(t.version_neighbors(99, &[army], None, None, true), Err(TakalayaError::NoVersion(99)));
    t.drop_version(v).unwrap();
    // l'archive : les mêmes arêtes, dans le même ordre, pour chaque nœud de la base
    let path = scratch("t11_77_prose.rkyv");
    t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let every: Vec<NodeId> = (1..t.allocated()).collect();
    assert_eq!(view.neighbors(&every, None, None, true), t.neighbors(&every, None, None, true));
    assert_eq!(view.neighbors(&[army], Some(&[stats]), Some(1), true), t.neighbors(&[army], Some(&[stats]), Some(1), true));
    // le cas du plan : une fonction et ses appelants dans deux fichiers, sur la base, l'archive et deux archives
    let code = code(false);
    let structure_in: Vec<(NodeId, NodeId, NodeId, u8)> = code.t.neighbors(&[code.f_def], Some(&[structure]), None, true);
    let x_read = code.t.calque_members(code.f_def, None)[0];
    let callers: Vec<(NodeId, NodeId, NodeId, u8)> = code.appels.iter().map(|&appel| (appel, code.fonction_role, code.f_def, structure)).collect();
    assert_eq!(structure_in, [vec![(x_read, takalaya::DANS, code.f_def, structure)], callers.clone()].concat(), "l'occurrence ancrée dans f (`dans`), puis les quatre `appel{{fonction: f}}` (trois dans a.py, un dans b.py), par id d'appel croissant");
    assert_eq!(callers.len(), 4);
    let incoming_nature = code.t.neighbors(&[code.f_def], Some(&[nature]), None, true);
    assert!(incoming_nature.contains(&(code.f_def, takalaya::DANS, code.a_py, nature)), "f →dans→ a.py");
    assert!(incoming_nature.contains(&(code.f_def, takalaya::TYPE, code.fonction_type, nature)));
    assert!(!incoming_nature.iter().any(|&(_, role, target, _)| role == takalaya::DANS && target == code.f_def), "l'ancrage d'une occurrence est une partie (structure), pas un fait de nature");
    let body: Vec<_> = code.t.neighbors(&[code.f_def], Some(&[stats]), None, false);
    assert_eq!(body, vec![(code.f_def, code.fonction_role, code.appel_type, stats), (code.f_def, code.corps_1, x_read, stats)], "la projection D44 (f est la `fonction` d'appels), puis le corps de f : un lien compté vers la lecture de x");
    let code_path = scratch("t11_77_code0.rkyv");
    code.t.save(&code_path).unwrap();
    let code_view = ArchivedView::open(&code_path).unwrap();
    let every: Vec<NodeId> = (1..code.t.allocated()).collect();
    assert_eq!(code_view.neighbors(&every, None, None, true), code.t.neighbors(&every, None, None, true));
    assert_eq!(code_view.neighbors(&[code.f_def], Some(&[structure]), Some(2), true), structure_in[..2].to_vec());
    // deux archives (D137) : la base 1 déclare le schéma à l'envers (ses ids diffèrent) ; les rôles sont traduits par le nom
    let other = self::code(true);
    assert_ne!(other.attribut_nom, code.attribut_nom, "le rôle `attribut:nom` n'a pas le même id dans les deux bases");
    let other_path = scratch("t11_77_code1.rkyv");
    other.t.save(&other_path).unwrap();
    let archives = Archives::open(&[&code_path, &other_path]).unwrap();
    let g = |node_id: NodeId| compose(1, node_id);
    let global_callers = archives.neighbors(&[g(other.f_def)], Some(&[structure]), None, true);
    assert_eq!(global_callers[1..], other.appels.iter().map(|&appel| (g(appel), g(other.fonction_role), g(other.f_def), structure)).collect::<Vec<_>>(), "D137 : un rôle de schéma rendu garde l'id de sa base (comparer par le nom) ; les nœuds sont ceux de la base 1");
    assert_eq!(archives.name(g(other.fonction_role)), Some("fonction"));
    assert_eq!(global_callers[0].1, takalaya::DANS as u64, "un réservé garde son id partout");
    assert_eq!(archives.neighbors(&[code.f_def as u64], Some(&[structure]), None, true), structure_in.iter().map(|&(s, r, c, f)| (s as u64, r as u64, c as u64, f)).collect::<Vec<_>>());
    let argument_edges = archives.neighbors(&[g(other.arguments[0])], Some(&[structure]), None, false);
    assert!(argument_edges.contains(&(g(other.arguments[0]), g(other.attribut_nom), g(other.x_word), structure)), "{argument_edges:?}");
    // un rôle du VOCABULAIRE (créé par `role`, table 0) est accordé par le nom : celui de la base 0 pour les deux bases (D60)
    let (p0, p1) = (scratch("t11_77_voc0.rkyv"), scratch("t11_77_voc1.rkyv"));
    let mut v0 = Takalaya::new("en", FAMILIES);
    let mut v1 = Takalaya::new("en", FAMILIES);
    let (a0, b0) = (v0.intern("a").unwrap(), v0.intern("b").unwrap());
    let r0 = v0.role("lie").unwrap();
    v0.accumulate(a0, r0, b0, 1).unwrap();
    v1.role("autre").unwrap();
    let (a1, b1) = (v1.intern("a").unwrap(), v1.intern("b").unwrap());
    let r1 = v1.role("lie").unwrap();
    assert_ne!(r0, r1);
    v1.accumulate(a1, r1, b1, 2).unwrap();
    v0.save(&p0).unwrap();
    v1.save(&p1).unwrap();
    let vocabulary = Archives::open(&[&p0, &p1]).unwrap();
    assert_eq!(vocabulary.neighbors(&[compose(1, a1)], Some(&[stats]), None, false), vec![(compose(1, a1), r0 as u64, compose(1, b1), stats)], "le rôle `lie` de la base 1 rendu sous l'id de la base 0");
    assert_eq!(archives.neighbors(&[compose(5, 1)], None, None, true), vec![], "une base qui n'existe pas : rien");
    // la forme compacte
    let packed = takalaya::neighbors::pack(&callers);
    assert_eq!(packed.len(), 16 * 4);
    assert_eq!(&packed[..4], &callers[0].0.to_le_bytes());
    assert_eq!(&packed[12..16], &(structure as u32).to_le_bytes());
    assert_eq!(takalaya::neighbors::pack_global(&global_callers).len(), 32 * 5);
}

// ═══════════════════════════════ T11.78 — les mesures (ignoré : `--release -- --ignored --nocapture`) ═══════════════════════════════

/// stdlib_path — `code-stdlib.rkyv` de Cortex, en lecture seule ; le test est sauté sans elle.
fn stdlib_path() -> Option<PathBuf> {
    let path = PathBuf::from("../../poc/data/takalaya/code-stdlib.rkyv");
    path.is_file().then_some(path)
}

#[test]
#[ignore]
fn t11_78_performance_vectors_and_neighbors() {
    // 1. l'écriture de 1 M de vecteurs de d = 128 (la table en mémoire sauvée, puis le fichier d'archive écrit en place)
    let (rows, d) = (1_000_000u32, 128usize);
    let node_ids: Vec<NodeId> = (1..rows).collect();
    let matrix: Vec<f32> = (0..(rows as usize - 1) * d).map(|k| (k % 977) as f32 / 977.0).collect();
    let mut vectors = Vectors::new(d as u32).unwrap();
    let started = Instant::now();
    let halves = takalaya::vectors::to_f16(&matrix);
    let converted = started.elapsed();
    let started = Instant::now();
    vectors.set_many(&node_ids, &halves).unwrap();
    let set = started.elapsed();
    let path = scratch("t11_78_million.rkyv.vecteurs");
    let started = Instant::now();
    vectors.save(&path, rows).unwrap();
    let saved = started.elapsed();
    let size = std::fs::metadata(&path).unwrap().len();
    println!("T11.78 vecteurs : 1 M × 128 : f32→f16 {converted:?}, set_many {set:?}, save {saved:?}, fichier {size} octets ({:.1} Mo)", size as f64 / 1e6);
    let archive_path = scratch("t11_78_archive.rkyv.vecteurs");
    let started = Instant::now();
    VectorsFile::write(&archive_path, rows, d as u32, &node_ids, &halves).unwrap();
    let written = started.elapsed();
    assert_eq!(std::fs::read(&archive_path).unwrap(), std::fs::read(&path).unwrap(), "le fichier écrit en place = la table sauvée");
    println!("T11.78 vecteurs : VectorsFile::write (créé + écrit en place) {written:?}");
    // 2. l'ouverture, et la lecture de 2 000 vecteurs par lots
    let started = Instant::now();
    let file = VectorsFile::open(&path).unwrap();
    let opened = started.elapsed();
    let sample: Vec<NodeId> = (0..2000).map(|k| 1 + (k * 499) % (rows - 1)).collect();
    let mut best = std::time::Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        let (read, mask) = file.get_many(&sample);
        best = best.min(started.elapsed());
        assert_eq!(read.len(), 2000 * d);
        assert!(mask.iter().all(|&present| present));
    }
    let started = Instant::now();
    let (_, mask) = {
        let (halves, mask) = file.get_many(&sample);
        (takalaya::vectors::to_f32(&halves), mask)
    };
    let with_conversion = started.elapsed();
    assert!(mask.iter().all(|&present| present));
    println!("T11.78 vecteurs : ouverture {opened:?} ; get_many(2 000) meilleur {best:?}, avec f16→f32 {with_conversion:?} (cible < 1 ms)");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(&archive_path);
    // 3. le voisinage de 2 000 nœuds de `code-stdlib.rkyv`
    let Some(stdlib) = stdlib_path() else {
        println!("T11.78 voisinage : code-stdlib.rkyv absente, sauté");
        return;
    };
    let mut opened = std::time::Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        let _ = ArchivedView::open(&stdlib).unwrap();
        opened = opened.min(started.elapsed()); // la première ouverture paie la page de la racine (disque froid) ; les suivantes sont le coût propre
    }
    let view = ArchivedView::open(&stdlib).unwrap();
    let allocated = view.allocated();
    let compounds: Vec<NodeId> = (1..allocated).filter(|&node_id| view.is_compound(node_id)).step_by(97).take(2000).collect();
    assert_eq!(compounds.len(), 2000);
    let fonction = view.schema_entry(view.root_calques().iter().copied().find(|&c| view.name(c) == Some("schéma:python")).unwrap(), "fonction", TYPE);
    let functions: Vec<NodeId> = match fonction {
        Some(fonction_type) => (1..allocated).filter(|&node_id| view.calque_type(node_id) == Some(fonction_type)).take(2000).collect(),
        None => Vec::new(),
    };
    for (label, sample, incoming) in [("2 000 composés, sortantes", &compounds, false), ("2 000 composés, sortantes + entrantes", &compounds, true), ("2 000 fonctions, sortantes + entrantes", &functions, true)] {
        if sample.is_empty() {
            continue;
        }
        let mut best = std::time::Duration::MAX;
        let mut edges = 0;
        for _ in 0..5 {
            let started = Instant::now();
            let neighbors = view.neighbors(sample, None, None, incoming);
            best = best.min(started.elapsed());
            edges = neighbors.len();
        }
        let started = Instant::now();
        let packed = takalaya::neighbors::pack(&view.neighbors(sample, None, None, incoming));
        let packed_time = started.elapsed();
        println!("T11.78 voisinage ({label}) : ouverture {opened:?} ; {edges} arêtes, meilleur tour {best:?} ({:.0} ns par arête) ; empaqueté {packed_time:?} ({} octets)", best.as_nanos() as f64 / edges.max(1) as f64, packed.len());
    }
}

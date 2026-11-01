//! Plan de fusion F1 (1er novembre 2026) : D149, les versions posées sur une `Archive` : T11.79 (le comportement, sur la base de code de la
//! fixture : une occurrence neuve, sa dénotation, un calque créé, des liens, un composé retiré, un remplacement rendu, les étapes, les
//! vecteurs d'activation, l'export des opérations rejoué sur la base chargée), T11.80 (les mesures sur `code-stdlib.rkyv`, ignoré).
#[path = "common/profile.rs"]
mod profile;
#[path = "common/code_fixture.rs"]
mod code_fixture;
use code_fixture::{code, A_PY};
use profile::FAMILIES;
use std::path::PathBuf;
use std::time::Instant;
use takalaya::archive::ArchivedView;
use takalaya::archive_version::Operation;
use takalaya::memory::MemoryError;
use takalaya::reserved::{DANS, OCTET, TYPE};
use takalaya::symbols::SymbolError;
use takalaya::{NodeId, Takalaya, TakalayaError};

/// scratch — le dossier des fichiers de test : `TAKALAYA_SCRATCH` sinon le dossier temporaire ; un sous-dossier par test.
fn scratch(name: &str) -> PathBuf {
    let root = std::env::var_os("TAKALAYA_SCRATCH").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = root.join(format!("takalaya_f1v_{}_{}", std::process::id(), &name[..6]));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// row — une ligne de test de dimension `d`.
fn row(seed: f32, d: usize) -> Vec<f32> {
    (0..d).map(|k| seed + k as f32 / 8.0).collect()
}

// ═══════════════════════════════ T11.79 — D149 : une version posée sur une archive ═══════════════════════════════

#[test]
fn t11_79_a_version_on_an_archive_writes_reads_renders_and_exports() {
    let (structure, stats) = (FAMILIES.structure, FAMILIES.stats);
    let c = code(false);
    let path = scratch("t11_79_code.rkyv");
    c.t.save(&path).unwrap();
    let before = std::fs::read(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let allocated = view.allocated();
    // ouvrir : les refus, les numéros
    assert_eq!(view.open_version(Some(999_999)), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(view.open_version(Some(c.x_word)), Err(TakalayaError::NotACalque(c.x_word)));
    let v = view.open_version(Some(c.a_py)).unwrap();
    let v2 = view.open_version(None).unwrap();
    assert_eq!((v, v2), (0, 1));
    assert_eq!(view.version_calque(v), Ok(Some(c.a_py)));
    assert_eq!(view.open_versions(), vec![0, 1]);
    assert_eq!(view.version_calque(7), Err(TakalayaError::NoVersion(7)));
    // une occurrence neuve dans `f` : `y` lu ; deux appels de même forme donnent deux nœuds (D74) ; l'archive ne la connaît pas
    let nom_y = [(c.attribut_nom, c.y_word), (c.contexte, c.lecture)];
    let occ = view.version_occurrence_in(v, c.f_def, c.nom_type, &nom_y).unwrap();
    assert!(occ >= allocated, "un id au-delà de ceux de l'archive : {occ} ≥ {allocated}");
    assert_eq!(view.version_exists(v, occ), Ok(true));
    assert_eq!(view.version_exists(v2, occ), Ok(false), "deux versions sont deux piles");
    assert!(!view.memory().exists(occ));
    assert_eq!(view.version_head(v, occ), Ok(Some(c.nom_type)));
    assert_eq!(view.version_is_compound(v, occ), Ok(true));
    assert_eq!(view.version_compound_count(v, occ), Ok(Some(1)));
    let parts = view.version_parts(v, occ).unwrap();
    assert!(parts.contains(&(c.attribut_nom, c.y_word)) && parts.contains(&(DANS, c.f_def)));
    let octet = parts.iter().find(|&&(role, _)| role == OCTET).map(|&(_, node)| node).expect("l'octet de naissance");
    assert!(octet >= allocated);
    let birth = view.version_numeric(v, octet).unwrap().unwrap();
    assert!(birth < 0.0 && view.version_name(v, octet) == Ok(Some(format!("{}", birth as i64))), "le nombre −id, nommé dans la version");
    let occ2 = view.version_occurrence_in(v, c.f_def, c.nom_type, &nom_y).unwrap();
    assert_ne!(occ2, occ);
    // les refus, sans rien écrire
    assert_eq!(view.version_occurrence_in(v, c.b_py, c.nom_type, &nom_y), Err(TakalayaError::OutsideVersion { calque: c.a_py, node: c.b_py }));
    assert_eq!(view.version_occurrence_in(v, c.x_word, c.nom_type, &nom_y), Err(TakalayaError::NotACalque(c.x_word)));
    assert_eq!(view.version_occurrence_in(v, 999_999, c.nom_type, &nom_y), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(view.version_occurrence_in(v, c.f_def, c.nom_type, &[(c.attribut_nom, 999_999)]), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(view.version_occurrence_in(7, c.f_def, c.nom_type, &nom_y), Err(TakalayaError::NoVersion(7)));
    let in_b = view.version_occurrence_in(v2, c.b_py, c.nom_type, &nom_y).unwrap(); // la version sans point d'attache écrit partout
    assert!(in_b > occ2, "le compteur d'ids est partagé par les versions de l'archive");
    // dénoter, résoudre, les noms visibles (D108, D142, D143, D146)
    assert_eq!(view.version_resolve_name(v, "y", c.f_def), Ok(Some(c.y_word)), "avant la dénotation : la notion de la base (recherche ouverte)");
    view.version_denote_in_calque(v, c.f_def, "y", occ).unwrap();
    assert_eq!(view.version_resolve_name(v, "y", c.f_def), Ok(Some(occ)));
    assert_eq!(view.version_resolve_name(v, "y", c.a_py), Ok(Some(c.y_word)), "hors de f, rien n'a changé");
    assert_eq!(view.resolve_name("y", c.f_def), Some(c.y_word), "l'archive ne voit pas la version");
    let visible = view.version_visible_names(v, c.f_def, &[]).unwrap();
    assert_eq!(visible[0], ("y".to_string(), occ, c.f_def));
    assert_eq!(&visible[1..], &view.visible_names(c.f_def, &[])[..], "le reste est la portée de l'archive");
    assert!(!view.version_visible_names(v, c.f_def, &[c.f_def]).unwrap().iter().any(|(name, _, _)| name == "y"), "le trou cache le nom");
    assert_eq!(view.version_denote_in_calque(v, c.f_def, "y", occ2), Err(TakalayaError::Symbol(SymbolError::ScopeTaken { text: "y".into(), calque: c.f_def, existing: occ })));
    assert_eq!(view.version_denote_in_calque(v, c.f_def, "", occ), Err(TakalayaError::Symbol(SymbolError::EmptyName)));
    // un calque neuf (D91)
    let g = view.version_create_calque(v, c.a_py, c.fonction_type, "g").unwrap();
    assert!(g >= allocated);
    assert_eq!(view.version_is_calque(v, g), Ok(true));
    assert_eq!(view.version_calque_parent(v, g), Ok(Some(c.a_py)));
    assert_eq!(view.version_calque_type(v, g), Ok(Some(c.fonction_type)));
    assert_eq!(view.version_calque_path(v, g), Ok(vec![g, c.a_py, c.projet]));
    assert_eq!(view.version_resolve_name(v, "g", c.a_py), Ok(Some(g)));
    assert_eq!(view.version_name(v, g), Ok(Some("g".to_string())));
    assert_eq!(view.version_name(v, c.f_def), Ok(Some("f".to_string())));
    assert_eq!(view.version_calque_members(v, c.a_py, Some(c.fonction_type)), Ok(vec![c.f_def, g]));
    assert_eq!(view.calque_members(c.a_py, Some(c.fonction_type)), vec![c.f_def]);
    assert_eq!(view.version_create_calque(v, c.b_py, c.fonction_type, "h"), Err(TakalayaError::OutsideVersion { calque: c.a_py, node: c.b_py }));
    assert_eq!(view.version_create_calque(v, c.a_py, c.fonction_type, ""), Err(TakalayaError::Symbol(SymbolError::EmptyName)));
    // des liens comptés et des faits (D107, D114)
    view.version_accumulate(v, g, c.corps_1, occ, 1).unwrap();
    assert_eq!(view.version_weight(v, g, c.corps_1, occ), Ok(Some(1)));
    assert_eq!(view.version_links_typed(v, g), Ok(vec![(c.corps_1, occ, 1)]));
    assert_eq!(view.version_links_in_family(v, g, stats, c.corps_1), Ok(vec![(occ, 1)]));
    assert_eq!(view.version_sources_in_family(v, occ, stats, c.corps_1), Ok(vec![g]));
    assert_eq!(view.version_neighbors(v, &[g], Some(&[stats]), None, false), Ok(vec![(g, c.corps_1, occ, stats)]));
    assert_eq!(view.version_accumulate(v, c.b_py, c.corps_1, occ, 1), Err(TakalayaError::OutsideVersion { calque: c.a_py, node: c.b_py }));
    assert_eq!(view.version_accumulate(v, g, c.corps_1, 999_999, 1), Err(TakalayaError::Memory(MemoryError::NENode)));
    view.version_set(v, g, c.corps_1, occ, 0).unwrap();
    assert_eq!(view.version_weight(v, g, c.corps_1, occ), Ok(Some(0)));
    assert_eq!(view.version_links_typed(v, g), Ok(vec![]));
    view.version_fact(v, g, TYPE, c.fonction_type).unwrap(); // déjà vu : rien n'est écrit
    assert_eq!(view.version_links_in_family(v, g, FAMILIES.nature, TYPE), Ok(vec![(c.fonction_type, 1)]));
    // un composé retiré (D91) : le compte à 0, plus dans le voisinage ni dans les sorties ; l'archive le garde
    let (retired, kept) = (c.appels[0], c.appels[1]);
    view.version_retire(v, retired).unwrap();
    assert_eq!(view.version_compound_count(v, retired), Ok(Some(0)));
    assert_eq!(view.compound_count(retired), Some(1));
    let callers: Vec<NodeId> = view.version_neighbors(v, &[c.f_def], Some(&[structure]), None, true).unwrap().into_iter().filter(|&(_, role, _, _)| role == c.fonction_role).map(|(source, _, _, _)| source).collect();
    assert_eq!(callers, c.appels[1..].to_vec());
    assert_eq!(view.version_exits(v, c.f_def, None).unwrap().events[0].compounds, 3);
    assert_eq!(view.exits(c.f_def, None).events[0].compounds, 4);
    assert_eq!(view.version_retire(v, c.x_word), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert!(view.version_matching(v, Some(c.appel_type), &[(c.fonction_role, c.f_def)]).unwrap().contains(&kept));
    // un remplacement rendu (F7) : le texte de l'archive où `x` du second appel devient `y`
    view.version_set_text(v, occ, "y").unwrap();
    view.version_replace(v, c.arguments[1], occ).unwrap();
    assert_eq!(view.version_render_node(v, kept), Ok("f(y)".to_string()));
    assert_eq!(view.render_node(kept), Ok("f(x)".to_string()));
    let (_, start, end) = view.span(kept).unwrap();
    let expected = format!("{}f(y){}", &A_PY[..start as usize], &A_PY[end as usize..]);
    assert_eq!(view.version_render_source(v, c.a_py), Ok(expected.clone()));
    assert_eq!(view.version_span(v, occ), Ok(view.span(c.arguments[1])), "le remplaçant prend l'étendue du remplacé");
    assert_eq!(view.version_render_source(v, c.projet), Err(TakalayaError::NoSource(c.projet)));
    assert_eq!(view.version_replace(v, c.arguments[3], occ), Err(TakalayaError::OutsideVersion { calque: c.a_py, node: c.arguments[3] }), "l'argument de b.py");
    // les vecteurs d'activation (D147 b) : l'archive n'a pas de fichier, la version fixe d
    assert_eq!(view.version_vector_dimension(v), Ok(None));
    view.version_vectors_set(v, &[occ, c.f_def], &[row(1.0, 4), row(2.0, 4)].concat()).unwrap();
    assert_eq!(view.version_vector_dimension(v), Ok(Some(4)));
    assert_eq!(view.version_vectors_get(v, &[c.f_def, occ, g]).unwrap(), ([row(2.0, 4), row(1.0, 4), vec![0.0; 4]].concat(), vec![true, true, false]));
    assert_eq!(view.vectors_get(&[c.f_def]), (Vec::new(), vec![false]));
    assert_eq!(view.version_vectors_set(v, &[999_999], &row(1.0, 4)), Err(TakalayaError::Memory(MemoryError::NENode)));
    assert_eq!(view.version_vectors_set(v, &[occ], &row(1.0, 3)), Err(TakalayaError::VectorShape { ids: 1, values: 3 }));
    // les étapes (D111) : geler, rembobiner l'ouvert, revenir à une étape, trop loin
    assert_eq!(view.version_step_count(v), Ok(0));
    view.commit_version(v).unwrap();
    assert_eq!(view.version_step_count(v), Ok(1));
    view.version_set_text(v, occ, "z").unwrap();
    assert_eq!(view.version_render_node(v, kept), Ok("f(z)".to_string()));
    view.rewind_version(v).unwrap();
    assert_eq!(view.version_render_node(v, kept), Ok("f(y)".to_string()), "l'étape gelée reste");
    assert_eq!(view.version_vectors_get(v, &[occ]).unwrap().1, vec![true]);
    assert_eq!(view.rewind_to(v, 5), Err(TakalayaError::NoStep { version: v, step: 5, steps: 1 }));
    view.rewind_to(v, 0).unwrap();
    assert_eq!(view.version_exists(v, occ), Ok(false));
    assert_eq!(view.version_render_source(v, c.a_py), Ok(A_PY.to_string()));
    assert_eq!(view.version_vectors_get(v, &[c.f_def]).unwrap(), (vec![0.0; 4], vec![false]), "plus d'activation ; la dimension fixée par la version reste");
    assert_eq!(view.version_compound_count(v, retired), Ok(Some(1)));
    assert_eq!(view.version_operations(v), Ok(vec![]));
    // une activation seule gèle une étape
    view.version_vectors_set(v, &[c.f_def], &row(3.0, 4)).unwrap();
    view.commit_version(v).unwrap();
    assert_eq!(view.version_step_count(v), Ok(1));
    // l'export des opérations (le remplaçant de `fold_into`), rejoué sur la base chargée : le même rendu
    let v3 = view.open_version(Some(c.a_py)).unwrap();
    let occ3 = view.version_occurrence_in(v3, c.f_def, c.nom_type, &nom_y).unwrap();
    view.version_denote_in_calque(v3, c.f_def, "y", occ3).unwrap();
    view.version_set_text(v3, occ3, "y").unwrap();
    view.commit_version(v3).unwrap();
    view.version_replace(v3, c.arguments[1], occ3).unwrap();
    let operations = view.version_operations(v3).unwrap();
    assert_eq!(
        operations,
        vec![
            Operation::OccurrenceIn { node: occ3, calque: c.f_def, head: c.nom_type, parts: nom_y.to_vec() },
            Operation::DenoteInCalque { calque: c.f_def, text: "y".into(), node: occ3 },
            Operation::SetText { node: occ3, text: "y".into() },
            Operation::Replace { old: c.arguments[1], new: occ3 },
        ]
    );
    let mut t = Takalaya::load(&path).unwrap();
    let tv = t.open_version(Some(c.a_py)).unwrap();
    let mut translated: std::collections::HashMap<NodeId, NodeId> = std::collections::HashMap::new();
    let id = |translated: &std::collections::HashMap<NodeId, NodeId>, node_id: NodeId| *translated.get(&node_id).unwrap_or(&node_id);
    for operation in &operations {
        match operation {
            Operation::OccurrenceIn { node, calque, head, parts } => {
                let parts: Vec<(NodeId, NodeId)> = parts.iter().map(|&(role, part)| (role, id(&translated, part))).collect();
                let created = t.version_occurrence_in(tv, id(&translated, *calque), *head, &parts).unwrap();
                translated.insert(*node, created);
            }
            Operation::DenoteInCalque { calque, text, node } => t.version_denote_in_calque(tv, id(&translated, *calque), text, id(&translated, *node)).unwrap(),
            Operation::SetText { node, text } => t.version_set_text(tv, id(&translated, *node), text).unwrap(),
            Operation::Replace { old, new } => t.version_replace(tv, id(&translated, *old), id(&translated, *new)).unwrap(),
            other => panic!("opération inattendue : {other:?}"),
        }
    }
    assert_eq!(t.render_source(c.a_py, Some(tv)).unwrap(), expected);
    assert_eq!(t.render_source(c.a_py, Some(tv)).unwrap(), view.version_render_source(v3, c.a_py).unwrap());
    assert_eq!(t.version_resolve_name(tv, "y", c.f_def).unwrap(), Some(translated[&occ3]));
    // l'archive est en lecture seule : le fichier n'a pas bougé ; jeter une version
    assert_eq!(std::fs::read(&path).unwrap(), before);
    view.drop_version(v).unwrap();
    assert_eq!(view.version_exists(v, occ), Err(TakalayaError::NoVersion(v)));
    assert_eq!(view.open_versions(), vec![1, 2]);
    assert_eq!(view.open_version(None), Ok(0), "le numéro jeté est redonné");
    assert_eq!(view.drop_version(9), Err(TakalayaError::NoVersion(9)));
}

// ═══════════════════════════════ T11.80 — les mesures (ignoré : `--release -- --ignored --nocapture`) ═══════════════════════════════

#[test]
#[ignore]
fn t11_80_performance_of_a_version_on_code_stdlib() {
    let stdlib = PathBuf::from("../../poc/data/takalaya/code-stdlib.rkyv");
    if !stdlib.is_file() {
        println!("T11.80 : code-stdlib.rkyv absente, sauté");
        return;
    }
    let mut opened = std::time::Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        let _ = ArchivedView::open(&stdlib).unwrap();
        opened = opened.min(started.elapsed());
    }
    let view = ArchivedView::open(&stdlib).unwrap();
    let schema = view.root_calques().into_iter().find(|&calque| view.name(calque) == Some("schéma:python")).expect("le schéma Python");
    let fonction_type = view.schema_entry(schema, "fonction", TYPE).expect("le type fonction");
    let nom_type = view.schema_entry(schema, "nom", TYPE).expect("le type nom");
    let attribut_nom = view.schema_entry(schema, "attribut:nom", takalaya::reserved::ROLE).expect("le rôle attribut:nom");
    let contexte = view.schema_entry(schema, "attribut:contexte", takalaya::reserved::ROLE).expect("le rôle attribut:contexte");
    let logging = view.id("logging").expect("la notion logging");
    let lecture = view.id("lecture").expect("la notion lecture");
    let functions: Vec<NodeId> = (1..view.allocated()).filter(|&node_id| view.calque_type(node_id) == Some(fonction_type)).take(200).collect();
    let function = functions[functions.len() / 2];
    let mut open_version = std::time::Duration::MAX;
    for _ in 0..5 {
        let started = Instant::now();
        let v = view.open_version(Some(function)).unwrap();
        open_version = open_version.min(started.elapsed());
        view.drop_version(v).unwrap();
    }
    let v = view.open_version(Some(function)).unwrap();
    let started = Instant::now();
    let first = view.version_occurrence_in(v, function, nom_type, &[(attribut_nom, logging), (contexte, lecture)]).unwrap();
    let first_occurrence = started.elapsed();
    let started = Instant::now();
    for _ in 0..100 {
        view.version_occurrence_in(v, function, nom_type, &[(attribut_nom, logging), (contexte, lecture)]).unwrap();
    }
    let per_occurrence = started.elapsed() / 100;
    view.version_denote_in_calque(v, function, "logging_local", first).unwrap();
    let started = Instant::now();
    let visible = view.version_visible_names(v, function, &[]).unwrap();
    let visible_first = started.elapsed();
    let started = Instant::now();
    let visible_again = view.version_visible_names(v, function, &[]).unwrap();
    let visible_next = started.elapsed();
    assert_eq!(visible, visible_again);
    let started = Instant::now();
    let rendered = view.version_render_node(v, function).unwrap();
    let render = started.elapsed();
    let started = Instant::now();
    let neighbors = view.version_neighbors(v, &functions, None, None, true).unwrap();
    let neighbors_time = started.elapsed();
    let started = Instant::now();
    view.rewind_version(v).unwrap();
    let rewind = started.elapsed();
    println!(
        "T11.80 version sur code-stdlib ({} ids) : ouverture de l'archive {opened:?} ; open_version {open_version:?} ; première occurrence {first_occurrence:?}, puis {per_occurrence:?} par occurrence ; version_visible_names {} noms : {visible_first:?} (construit l'index de portée) puis {visible_next:?} ; version_render_node de la fonction ({} octets) {render:?} ; version_neighbors de 200 fonctions ({} arêtes) {neighbors_time:?} ; rewind_version {rewind:?}",
        view.allocated(),
        visible.len(),
        rendered.len(),
        neighbors.len()
    );
}

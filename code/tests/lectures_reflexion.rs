//! Les lectures demandées par F3, F2-corrections et P4 (2 novembre 2026, midi) : D155 (le voisinage et les lignes d'une version de la base
//! chargée, faits de P4 compris), D156 (les noms vus par une version : `name_keys`, `nodes_with_name`, la clé d'un texte), D157 (`node_lines`
//! complété : entrantes par rôle, textes courts, drapeaux de version), D158 (la fourche d'une version), D159 (la vie d'une partie de fait).
//! T11.87 à T11.92 ; T11.92 (ignoré) mesure sur `code-cortex.rkyv` chargée, un calque de réparation de la forme de ceux de F3 (64 nœuds,
//! 214 arêtes, 10 faits).
#[path = "common/profile.rs"]
mod profile;
#[path = "common/code_fixture.rs"]
mod code_fixture;
use code_fixture::{code, Code, A_PY};
use profile::FAMILIES;
use std::path::PathBuf;
use std::time::Instant;
use takalaya::lines::{cut_text, text_key, LinesQuery, FLAG_CALQUE, FLAG_COMPOUND, FLAG_EXISTS, FLAG_NEW, FLAG_REPLACED, FLAG_TOUCHED, F_CALQUE, F_FLAGS, F_IN_DEGREE, F_NAME_NODE, F_PARTS, F_TYPE, NO_NAME_KEY};
use takalaya::reserved::{DANS, ROLE, TYPE};
use takalaya::version::{is_version_local, VERSION_IDS_BASE, VERSION_IDS_WIDTH};
use takalaya::{NodeId, Takalaya, TakalayaError};

/// Le schéma des faits de la réflexion, comme `poc/reflexion/environnement.py` (`Journal`) l'écrit : les types `tâches` (la racine), `tâche`,
/// `note`, `erreur_de_test`, `cadre_d_erreur`, `valeur_locale` ; les rôles `sorte`, `cible`, `valeur`, `site`, `exception`, `message`,
/// `fichier`, `ligne`, `niveau`, `nom`, `cadre`, `locale` (des rôles de schéma : « cible » et « sorte » déclarés ici ne sont pas les réservés
/// `CIBLE` et `SORTE` des règles, D76 : la nature et le calque font l'identité d'une entrée).
struct Reflexion {
    tous: NodeId,
    types: std::collections::HashMap<&'static str, NodeId>,
    roles: std::collections::HashMap<&'static str, NodeId>,
}

const FACT_TYPES: [&str; 6] = ["tâches", "tâche", "note", "erreur_de_test", "cadre_d_erreur", "valeur_locale"];
const FACT_ROLES: [&str; 12] = ["sorte", "cible", "valeur", "site", "exception", "message", "fichier", "ligne", "niveau", "nom", "cadre", "locale"];

fn reflexion(t: &mut Takalaya) -> Reflexion {
    let schema = t.declare_schema("schéma:réflexion").unwrap();
    for name in FACT_TYPES {
        t.declare_type(schema, name).unwrap();
    }
    for name in FACT_ROLES {
        t.declare_role(schema, name).unwrap();
    }
    let types = FACT_TYPES.iter().map(|&name| (name, t.resolve_name_as("vocabulaire", name, schema, TYPE).unwrap())).collect::<std::collections::HashMap<_, _>>();
    let roles = FACT_ROLES.iter().map(|&name| (name, t.resolve_name_as("vocabulaire", name, schema, ROLE).unwrap())).collect::<std::collections::HashMap<_, _>>();
    let tous = t.create_calque(None, types["tâches"], "tâches").unwrap();
    Reflexion { tous, types, roles }
}

/// Un fait écrit comme `Journal.ecrire` : un composé de tête `sorte` rangé dans `calque` ; une partie `NOEUDS` vise un nœud du code, un
/// nombre est un nombre, le reste une notion (son texte).
enum Part<'a> {
    Node(NodeId),
    Number(i64),
    Text(&'a str),
}

fn fact(t: &mut Takalaya, r: &Reflexion, version: u32, calque: NodeId, sorte: &str, parts: &[(&str, Part)]) -> NodeId {
    let mut roles = Vec::new();
    for (role, part) in parts {
        let node = match part {
            Part::Node(node_id) => *node_id,
            Part::Number(value) => t.number(&value.to_string()).unwrap(),
            Part::Text(text) => t.intern(text).unwrap(),
        };
        roles.push((r.roles[role], node));
    }
    t.version_compound_in(version, calque, r.types[sorte], &roles, 1).unwrap().0
}

/// La requête des tests : les rôles de structure de la fixture ET ceux du schéma de la réflexion (les parties d'un fait sont des parties de
/// structure), l'attribut `attribut:nom`, le nom par `attribut:nom`, la profondeur depuis le fichier, les entrantes `fonction` (le nombre
/// d'appels d'une fonction dans la fixture : `appel{fonction: f}`) et `cible` (le nombre de faits qui visent un nœud).
fn query<'a>(code: &Code, r: &Reflexion, structure_roles: &'a mut Vec<NodeId>, name_roles: &'a mut Vec<NodeId>, incoming_roles: &'a mut Vec<NodeId>) -> LinesQuery<'a> {
    structure_roles.clear();
    structure_roles.extend([code.fonction_role, code.t.general_role(code.argument_1), code.t.general_role(code.corps_1)]);
    structure_roles.extend(FACT_ROLES.iter().map(|name| r.roles[name]));
    name_roles.clear();
    name_roles.push(code.attribut_nom);
    incoming_roles.clear();
    incoming_roles.extend([code.fonction_role, r.roles["cible"]]);
    LinesQuery { structure_roles: Some(structure_roles), attribute_roles: name_roles, name_roles, depth_type: code.t.calque_type(code.a_py), incoming_roles }
}

// ═══════════════════════════════ T11.87 — D155 : le voisinage d'une version de la base chargée, faits compris ═══════════════════════════════

#[test]
fn t11_87_version_neighbors_and_lines_see_the_facts_of_a_task() {
    let mut code = code(false);
    let r = reflexion(&mut code.t);
    let (structure, stats) = (FAMILIES.structure, FAMILIES.stats);
    // la version de la tâche (ids propres, posée sur `tâches`, comme `Journal`) et la version du code (ids propres, posée sur a.py)
    let task_version = code.t.open_version_with(Some(r.tous), true).unwrap();
    let code_version = code.t.open_version_with(Some(code.a_py), true).unwrap();
    let task = code.t.version_create_calque(task_version, r.tous, r.types["tâche"], "tâche:1").unwrap();
    assert!(is_version_local(task));
    let f = code.f_def;
    let appel_1 = code.appels[0];
    // les faits de P4 : une note sur l'appel, une erreur de test avec son cadre et une valeur locale, une note sur un nœud neuf du code
    let note = fact(&mut code.t, &r, task_version, task, "note", &[("sorte", Part::Text("hypothèse")), ("cible", Part::Node(appel_1)), ("valeur", Part::Text("x"))]);
    let cadre = fact(&mut code.t, &r, task_version, task, "cadre_d_erreur", &[("fichier", Part::Node(code.a_py)), ("ligne", Part::Number(3)), ("niveau", Part::Number(1)), ("site", Part::Node(f))]);
    let locale = fact(&mut code.t, &r, task_version, task, "valeur_locale", &[("nom", Part::Text("x")), ("valeur", Part::Text("1")), ("cadre", Part::Node(cadre))]);
    let erreur = fact(&mut code.t, &r, task_version, task, "erreur_de_test", &[("exception", Part::Text("AssertionError")), ("message", Part::Text("1 != 2")), ("cible", Part::Node(f)), ("site", Part::Node(appel_1)), ("cadre", Part::Node(cadre))]);
    for fact_node_id in [note, cadre, locale, erreur] {
        assert!(is_version_local(fact_node_id) && !code.t.is_compound(fact_node_id)); // né dans la version : la base ne le connaît pas
    }
    // 1. les parties des faits en une lecture : les sortantes de structure de `note` sont (kind, sorte, cible, valeur, dans)
    let out = code.t.version_neighbors(task_version, &[note], Some(&[structure]), None, false).unwrap();
    let roles: Vec<NodeId> = out.iter().map(|&(_, role_node_id, _, _)| role_node_id).collect();
    assert!(roles.contains(&r.roles["sorte"]) && roles.contains(&r.roles["cible"]) && roles.contains(&r.roles["valeur"]) && roles.contains(&DANS));
    assert!(out.contains(&(note, r.roles["cible"], appel_1, structure)));
    assert!(out.iter().all(|&(source, _, _, _)| source == note));
    // la base ne les voit pas, la version du code non plus (deux piles, D69)
    assert!(code.t.neighbors(&[note], None, None, true).is_empty());
    assert!(code.t.version_neighbors(code_version, &[note], None, None, true).unwrap().is_empty());
    // 2. le fait est une arête ENTRANTE du nœud du code qu'il vise : `(note, cible, appel_1)` et `(erreur, site, appel_1)` en plus des arêtes de la base
    let base_in = code.t.neighbors(&[appel_1], Some(&[structure]), None, true);
    let version_in = code.t.version_neighbors(task_version, &[appel_1], Some(&[structure]), None, true).unwrap();
    assert_eq!(version_in.len(), base_in.len() + 2);
    assert!(version_in.contains(&(note, r.roles["cible"], appel_1, structure)) && version_in.contains(&(erreur, r.roles["site"], appel_1, structure)));
    assert_eq!(code.t.version_incoming_counts(task_version, &[appel_1], Some(&[structure])).unwrap()[0], code.t.incoming_counts(&[appel_1], Some(&[structure]))[0] + 2);
    // 3. un lot : les 4 faits, la tâche, les nœuds du code visés, un inconnu — toutes les lignes en un appel
    let (mut structure_roles, mut name_roles, mut incoming_roles) = (Vec::new(), Vec::new(), Vec::new());
    let q = query(&code, &r, &mut structure_roles, &mut name_roles, &mut incoming_roles);
    let ids = [note, cadre, locale, erreur, task, f, appel_1, 999_999_999];
    let lines = code.t.version_node_lines(task_version, &ids, &q).unwrap();
    assert_eq!(lines.len(), ids.len());
    let line_note = lines.line(0);
    assert_eq!(line_note[F_TYPE], r.types["note"]);
    assert_eq!(line_note[F_FLAGS] & (FLAG_EXISTS | FLAG_COMPOUND | FLAG_NEW), FLAG_EXISTS | FLAG_COMPOUND | FLAG_NEW);
    assert_eq!(line_note[F_CALQUE], task);
    assert_eq!(line_note[F_PARTS], 3); // sorte, cible, valeur (l'ancrage `dans` n'est pas une partie)
    assert_eq!(lines.line(1)[F_TYPE], r.types["cadre_d_erreur"]);
    assert_eq!(lines.line(1)[F_PARTS], 4);
    assert_eq!(lines.line(2)[F_TYPE], r.types["valeur_locale"]);
    assert_eq!(lines.line(3)[F_TYPE], r.types["erreur_de_test"]);
    assert_eq!(lines.line(3)[F_PARTS], 5);
    let line_task = lines.line(4);
    assert_eq!(line_task[F_TYPE], r.types["tâche"]);
    assert_eq!(line_task[F_FLAGS] & (FLAG_CALQUE | FLAG_NEW), FLAG_CALQUE | FLAG_NEW);
    assert_eq!(line_task[F_NAME_NODE], task); // D156 : un calque créé dans la version a son nom
    assert_eq!(lines.line(5)[F_FLAGS] & FLAG_NEW, 0); // f est dans la base
    assert_eq!(lines.incoming_of(5), &[4, 1]); // D157 : 4 appels (`appel{fonction: f}`), 1 fait qui vise f par `cible` (l'erreur)
    assert_eq!(lines.incoming_of(6), &[0, 1]); // appel_1 : la note le vise
    assert_eq!(lines.line(7)[F_FLAGS], 0);
    assert_eq!(lines.incoming_of(7), &[0, 0]);
    // les noms des parties, en un appel : les valeurs sont des notions de la base, la tâche porte son nom de version
    let value_nodes: Vec<NodeId> = code.t.version_parts(task_version, note).unwrap().into_iter().filter(|&(role, _)| role == r.roles["valeur"]).map(|(_, node)| node).collect();
    assert_eq!(code.t.version_node_names(task_version, &[task, value_nodes[0], note]).unwrap(), vec![Some("tâche:1".to_string()), Some("x".to_string()), None]);
    // 4. la version du code ne voit pas la tâche ; `version_calque_members` liste les faits comme `Journal.membres`
    assert_eq!(code.t.version_calque_members(task_version, task, Some(r.types["note"])).unwrap(), vec![note]);
    assert!(matches!(code.t.version_neighbors(99, &[note], None, None, false), Err(TakalayaError::NoVersion(99))));
    let _ = code.t.incoming_counts(&[f], Some(&[stats]));
}

// ═══════════════════════════════ T11.88 — D156 : les noms vus par une version ═══════════════════════════════

#[test]
fn t11_88_name_keys_and_nodes_with_name_through_a_version() {
    let mut code = code(false);
    let r = reflexion(&mut code.t);
    let name_roles = [code.attribut_nom];
    let v = code.t.open_version_with(Some(code.a_py), true).unwrap();
    // une occurrence neuve `nom{attribut:nom: x}` dans a.py : même clé que les occurrences de la base et que la notion « x »
    let neuf = code.t.version_occurrence_in(v, code.a_py, code.nom_type, &[(code.attribut_nom, code.x_word), (code.contexte, code.lecture)]).unwrap();
    let keys = code.t.version_name_keys(v, &[neuf, code.arguments[0], code.x_word], &name_roles).unwrap();
    assert!(keys[0] != NO_NAME_KEY && keys[0] == keys[1] && keys[1] == keys[2]);
    assert_eq!(keys[0], text_key("x"));
    // sans la version, le nœud neuf n'a pas de clé (la base ne le connaît pas)
    assert_eq!(code.t.name_keys(&[neuf], &name_roles)[0], NO_NAME_KEY);
    // un calque créé dans la version a la clé de son nom ; la base lui donne 0
    let g = code.t.version_create_calque(v, code.a_py, code.fonction_type, "g").unwrap();
    assert_eq!(code.t.version_name_keys(v, &[g], &name_roles).unwrap()[0], text_key("g"));
    assert_eq!(code.t.name_keys(&[g], &name_roles)[0], NO_NAME_KEY);
    // un texte posé sur un nœud neuf sans nom : sa clé est celle du texte (un littéral « 1 »)
    let litteral = code.t.version_occurrence_in(v, code.a_py, code.nom_type, &[(code.contexte, code.lecture)]).unwrap();
    assert_eq!(code.t.version_name_keys(v, &[litteral], &name_roles).unwrap()[0], NO_NAME_KEY);
    code.t.version_set_text(v, litteral, "1").unwrap();
    assert_eq!(code.t.version_name_keys(v, &[litteral], &name_roles).unwrap()[0], text_key("1"));
    // les arêtes « même nom » relient le neuf et la base ; `nodes_with_name` à travers la version trouve le neuf
    let edges = code.t.version_same_name_edges(v, &[neuf], &[code.arguments[0], code.appels[0], code.x_word], &name_roles).unwrap();
    assert_eq!(edges, vec![(neuf, code.arguments[0]), (neuf, code.x_word)]);
    let in_a = code.t.version_nodes_with_name(v, "x", &name_roles, Some(code.a_py)).unwrap();
    let base_in_a = code.t.nodes_with_name("x", &name_roles, Some(code.a_py));
    assert_eq!(in_a.len(), base_in_a.len() + 1);
    assert!(in_a.contains(&neuf));
    assert_eq!(code.t.version_nodes_with_name(v, "x", &name_roles, Some(code.b_py)).unwrap(), code.t.nodes_with_name("x", &name_roles, Some(code.b_py)));
    // le nom d'une portée écrit par la version : `g` est trouvé sous « g » ; un nom retiré ne l'est plus
    assert_eq!(code.t.version_nodes_with_name(v, "g", &name_roles, None).unwrap(), vec![g]);
    assert!(code.t.nodes_with_name("g", &name_roles, None).is_empty());
    assert_eq!(code.t.version_nodes_with_name(v, "f", &name_roles, None).unwrap(), vec![code.f_def]);
    // la clé d'un texte : celle que `version_name_keys` donne à un nœud de ce texte — la note « x » se relie au paramètre x sans id
    assert_eq!(text_key("x"), keys[0]);
    assert_ne!(text_key("x"), text_key("y"));
    assert_ne!(text_key(""), NO_NAME_KEY);
    // sur une version sans ids propres, pareil
    let w = code.t.open_version(Some(code.a_py)).unwrap();
    let h = code.t.version_create_calque(w, code.a_py, code.fonction_type, "h").unwrap();
    assert_eq!(code.t.version_name_keys(w, &[h], &name_roles).unwrap()[0], text_key("h"));
    assert!(matches!(code.t.version_name_keys(42, &[h], &name_roles), Err(TakalayaError::NoVersion(42))));
    let _ = r;
}

// ═══════════════════════════════ T11.89 — D157 : `node_lines` complété ═══════════════════════════════

#[test]
fn t11_89_incoming_roles_short_texts_and_version_flags() {
    let mut code = code(false);
    let r = reflexion(&mut code.t);
    let (mut structure_roles, mut name_roles, mut incoming_roles) = (Vec::new(), Vec::new(), Vec::new());
    let q = query(&code, &r, &mut structure_roles, &mut name_roles, &mut incoming_roles);
    let x_read = code.t.calque_members(code.f_def, None)[0];
    // 1. les entrantes par rôle : f est la `fonction` de 4 appels ; un argument n'en a aucune ; la notion x : 0 (son rôle entrant est attribut:nom)
    let lines = code.t.node_lines(&[code.f_def, code.arguments[0], code.x_word, 999_999], &q);
    assert_eq!(lines.incoming.len(), 4 * 2);
    assert_eq!(lines.incoming_of(0), &[4, 0]);
    assert_eq!(lines.incoming_of(1), &[0, 0]);
    assert_eq!(lines.incoming_of(2), &[0, 0]);
    assert_eq!(lines.incoming_of(3), &[0, 0]);
    // un rôle à rangs compte tous ses rangs : `argument` compte les `argument#1` entrants d'un argument
    let argument = code.t.general_role(code.argument_1);
    let by_argument = LinesQuery { incoming_roles: &[argument, code.argument_1], ..q };
    assert_eq!(code.t.node_lines(&[code.arguments[0]], &by_argument).incoming_of(0), &[1, 1]);
    // sans rôle demandé : rien
    let none = LinesQuery { incoming_roles: &[], ..q };
    assert!(code.t.node_lines(&[code.f_def], &none).incoming.is_empty());
    let (_, _, _, packed_incoming) = lines.pack();
    assert_eq!(packed_incoming.len(), 4 * 2 * 4);
    assert_eq!(&packed_incoming[0..4], &4u32.to_le_bytes());
    // 2. les textes courts : la première ligne de l'étendue, le nom sinon, rien sans l'un ni l'autre
    let texts = code.t.short_texts(&[code.f_def, code.appels[0], x_read, code.x_word, code.a_py, 999_999], 60);
    assert_eq!(texts, vec![Some("def f(x):".to_string()), Some("f(x)".to_string()), Some("x".to_string()), Some("x".to_string()), Some("a.py".to_string()), None]); // le fichier n'a pas d'étendue : son nom
    assert_eq!(code.t.short_texts(&[code.f_def], 5), vec![Some("def …".to_string())]);
    assert_eq!(cut_text("  \n  abc  \n  def", 10), "abc");
    assert_eq!(cut_text("éèàçù", 3), "éè…");
    assert_eq!(cut_text("abc", 3), "abc");
    // 3. à travers une version : un nœud neuf a le texte posé, un calque créé son nom ; la base garde ses textes
    let v = code.t.open_version_with(Some(code.a_py), true).unwrap();
    let y = code.t.version_occurrence_in(v, code.f_def, code.nom_type, &[(code.attribut_nom, code.y_word), (code.contexte, code.lecture)]).unwrap();
    code.t.version_set_text(v, y, "y").unwrap();
    let g = code.t.version_create_calque(v, code.a_py, code.fonction_type, "g").unwrap();
    assert_eq!(code.t.version_short_texts(v, &[y, g, code.f_def, 999_999], 60).unwrap(), vec![Some("y".to_string()), Some("g".to_string()), Some("def f(x):".to_string()), None]);
    assert_eq!(code.t.short_texts(&[y, g], 60), vec![None, None]);
    // 4. les drapeaux de version : neuf, remplacé, écrit par la version
    code.t.version_replace(v, code.arguments[1], y).unwrap();
    code.t.version_accumulate(v, code.f_def, code.corps_1, y, 1).unwrap();
    let lines = code.t.version_node_lines(v, &[y, code.arguments[1], code.f_def, code.appels[0], g], &q).unwrap();
    let flags: Vec<u32> = (0..5).map(|k| lines.line(k)[F_FLAGS]).collect();
    assert_eq!(flags[0] & (FLAG_NEW | FLAG_REPLACED | FLAG_TOUCHED), FLAG_NEW);
    assert_eq!(flags[1] & (FLAG_NEW | FLAG_REPLACED), FLAG_REPLACED); // remplacé (et touché : `version_replace` réécrit ses arêtes, D89)
    assert_eq!(flags[2] & (FLAG_NEW | FLAG_REPLACED | FLAG_TOUCHED), FLAG_TOUCHED);
    assert_eq!(flags[3] & (FLAG_NEW | FLAG_REPLACED | FLAG_TOUCHED), 0);
    assert_eq!(flags[4] & (FLAG_NEW | FLAG_CALQUE), FLAG_NEW | FLAG_CALQUE);
    assert_eq!(lines.line(4)[F_NAME_NODE], g);
    // sans version, aucun drapeau de version, et la ligne de f est la même hors drapeaux
    let base_lines = code.t.node_lines(&[code.f_def], &q);
    assert_eq!(base_lines.line(0)[F_FLAGS] & (FLAG_NEW | FLAG_REPLACED | FLAG_TOUCHED), 0);
    let mut masked = lines.line(2).to_vec();
    masked[F_FLAGS] &= !(FLAG_NEW | FLAG_REPLACED | FLAG_TOUCHED);
    assert_eq!(masked[F_PARTS], base_lines.line(0)[F_PARTS] + 1); // la version a ajouté `corps#1 → y`
    masked[F_PARTS] = base_lines.line(0)[F_PARTS];
    assert!(masked[F_IN_DEGREE] > base_lines.line(0)[F_IN_DEGREE]); // le remplacement a reconstruit l'appel (D78) : un `fonction → f` de plus
    masked[F_IN_DEGREE] = base_lines.line(0)[F_IN_DEGREE];
    assert_eq!(masked, base_lines.line(0).to_vec());
    // après un gel, les drapeaux restent (les étapes gelées comptent)
    code.t.commit_version(v).unwrap();
    let after = code.t.version_node_lines(v, &[y, code.arguments[1], code.f_def], &q).unwrap();
    assert_eq!((0..3).map(|k| after.line(k)[F_FLAGS] & (FLAG_NEW | FLAG_REPLACED)).collect::<Vec<_>>(), vec![FLAG_NEW, FLAG_REPLACED, 0]);
    assert_eq!(after.line(2)[F_FLAGS] & FLAG_TOUCHED, FLAG_TOUCHED);
    // sur l'archive : les mêmes entrantes et les mêmes textes courts que la base
    let path = scratch("t11_89.rkyv");
    code.t.save(&path).unwrap();
    let view = takalaya::archive::ArchivedView::open(&path).unwrap();
    let all: Vec<NodeId> = (1..code.t.allocated()).collect();
    assert_eq!(view.node_lines(&all, &q), code.t.node_lines(&all, &q));
    assert_eq!(view.short_texts(&all, 60), code.t.short_texts(&all, 60));
    let both = takalaya::archive::Archives::open(&[path.clone(), path.clone()]).unwrap();
    let global_query = takalaya::lines::GlobalLinesQuery { incoming_roles: vec![code.fonction_role as u64], ..Default::default() };
    let global = both.node_lines(&[code.f_def as u64, takalaya::archive::compose(1, code.f_def)], &global_query);
    assert_eq!(global.incoming, vec![4, 4]);
    assert_eq!(both.short_texts(&[code.f_def as u64, takalaya::archive::compose(1, code.appels[0]), 7 << 40], 60), vec![Some("def f(x):".to_string()), Some("f(x)".to_string()), None]);
    std::fs::remove_file(&path).ok();
}

// ═══════════════════════════════ T11.90 — D158 : la fourche d'une version ═══════════════════════════════

#[test]
fn t11_90_fork_version_sees_the_parent_and_diverges() {
    let mut code = code(false);
    let v = code.t.open_version_with(Some(code.a_py), true).unwrap();
    // la version 0 (la tâche) écrit `f(y)` à la place du second `f(x)` et gèle, puis crée un calque `g` dans l'ouvert
    let y = code.t.version_occurrence_in(v, code.a_py, code.nom_type, &[(code.attribut_nom, code.y_word), (code.contexte, code.lecture)]).unwrap();
    code.t.version_set_text(v, y, "y").unwrap();
    code.t.version_replace(v, code.arguments[1], y).unwrap();
    code.t.commit_version(v).unwrap();
    let g = code.t.version_create_calque(v, code.a_py, code.fonction_type, "g").unwrap();
    let before_fork = code.t.render_source(code.a_py, Some(v)).unwrap();
    assert_eq!(before_fork.matches("f(y)").count(), 1);
    // la fourche : un essai qui part de la tête de la tâche
    let started = Instant::now();
    let w = code.t.fork_version(v).unwrap();
    let fork_cost = started.elapsed();
    assert_ne!(w, v);
    assert!(code.t.version_has_own_ids(w).unwrap());
    assert_eq!(code.t.version_calque(w).unwrap(), Some(code.a_py));
    assert_eq!(code.t.version_step_count(w).unwrap(), 1);
    // 1. l'essai voit tout : le remplacement, le texte, le calque créé et son nom, le même rendu
    assert_eq!(code.t.render_source(code.a_py, Some(w)).unwrap(), before_fork);
    assert!(code.t.version_exists(w, y).unwrap() && code.t.version_exists(w, g).unwrap());
    assert_eq!(code.t.version_name(w, g).unwrap(), Some("g".to_string()));
    assert_eq!(code.t.version_calque_members(w, code.a_py, Some(code.fonction_type)).unwrap(), code.t.version_calque_members(v, code.a_py, Some(code.fonction_type)).unwrap());
    assert_eq!(code.t.version_resolve_name(w, "g", code.a_py).unwrap(), Some(g));
    // 2. l'essai écrit : il retire le troisième appel et crée un nœud neuf, dans SA plage d'ids (D112) ; la tâche ne le voit pas
    code.t.version_retire(w, code.appels[2]).unwrap();
    let z = code.t.version_occurrence_in(w, code.a_py, code.nom_type, &[(code.attribut_nom, code.x_word), (code.contexte, code.lecture)]).unwrap();
    assert!(is_version_local(z));
    assert_ne!((z - VERSION_IDS_BASE) / VERSION_IDS_WIDTH, (y - VERSION_IDS_BASE) / VERSION_IDS_WIDTH);
    assert_eq!(code.t.version_compound_count(w, code.appels[2]).unwrap(), Some(0));
    assert_eq!(code.t.version_compound_count(v, code.appels[2]).unwrap(), Some(1));
    assert!(!code.t.version_exists(v, z).unwrap());
    // 3. la tâche écrit après la fourche : l'essai ne le voit pas
    let h = code.t.version_create_calque(v, code.a_py, code.fonction_type, "h").unwrap();
    assert!(code.t.version_exists(v, h).unwrap() && !code.t.version_exists(w, h).unwrap());
    assert_eq!(code.t.version_resolve_name(w, "h", code.a_py).unwrap(), None);
    // 4. jeter l'essai ne change rien à la tâche ; une seconde fourche part du nouvel état
    code.t.drop_version(w).unwrap();
    assert_eq!(code.t.render_source(code.a_py, Some(v)).unwrap(), before_fork);
    assert!(code.t.version_exists(v, h).unwrap() && code.t.version_exists(v, y).unwrap());
    let w2 = code.t.fork_version(v).unwrap();
    assert!(code.t.version_exists(w2, h).unwrap());
    // 5. garder l'essai : `fold_into` de la fourche verse tout dans la base (les deux plages d'ids renumérotées), la tâche se jette
    code.t.version_retire(w2, code.appels[2]).unwrap();
    let expected = code.t.render_source(code.a_py, Some(w2)).unwrap();
    assert_eq!(expected.matches("f(y)").count(), 1);
    code.t.drop_version(v).unwrap();
    code.t.fold_into(w2).unwrap();
    assert_eq!(code.t.source(code.a_py).unwrap(), expected);
    assert_eq!(code.t.resolve_name("g", code.a_py).map(|node| code.t.name(node).map(str::to_string)), Some(Some("g".to_string())));
    assert!(code.t.resolve_name("h", code.a_py).is_some());
    // une fourche d'une version inconnue, ou sans ids propres
    assert!(matches!(code.t.fork_version(77), Err(TakalayaError::NoVersion(77))));
    let plain = code.t.open_version(Some(code.b_py)).unwrap();
    let forked = code.t.fork_version(plain).unwrap();
    assert!(!code.t.version_has_own_ids(forked).unwrap());
    assert_eq!(code.t.version_calque(forked).unwrap(), Some(code.b_py));
    println!("T11.90 : fourche d'une version (1 étape gelée partagée, 1 calque créé dans l'ouvert) en {fork_cost:?}");
    let _ = A_PY;
}

// ═══════════════════════════════ T11.91 — D159 : une partie de fait suit la vie de sa cible ═══════════════════════════════

#[test]
fn t11_91_parts_alive_follow_the_target_of_a_fact() {
    let mut code = code(false);
    let r = reflexion(&mut code.t);
    let task_version = code.t.open_version_with(Some(r.tous), true).unwrap();
    let code_version = code.t.open_version_with(Some(code.a_py), true).unwrap();
    let task = code.t.version_create_calque(task_version, r.tous, r.types["tâche"], "tâche:1").unwrap();
    // la version du code crée un appel neuf, puis gèle ; une note de la tâche le vise ; une autre vise la base
    let argument = code.t.version_occurrence_in(code_version, code.a_py, code.nom_type, &[(code.attribut_nom, code.x_word), (code.contexte, code.lecture)]).unwrap();
    let appel_neuf = code.t.version_occurrence_in(code_version, code.a_py, code.appel_type, &[(code.fonction_role, code.f_def), (code.argument_1, argument)]).unwrap();
    code.t.commit_version(code_version).unwrap();
    let appel_ouvert = code.t.version_occurrence_in(code_version, code.a_py, code.appel_type, &[(code.fonction_role, code.f_def), (code.argument_1, argument)]).unwrap();
    let note_1 = fact(&mut code.t, &r, task_version, task, "note", &[("sorte", Part::Text("hypothèse")), ("cible", Part::Node(code.f_def)), ("valeur", Part::Text("x"))]);
    let note_2 = fact(&mut code.t, &r, task_version, task, "note", &[("sorte", Part::Text("étape")), ("cible", Part::Node(appel_ouvert)), ("valeur", Part::Text("1"))]);
    let note_3 = fact(&mut code.t, &r, task_version, task, "note", &[("sorte", Part::Text("valeur_retenue")), ("cible", Part::Node(appel_neuf)), ("valeur", Part::Text("y"))]);
    let alive_of = |t: &Takalaya, note: NodeId| -> Vec<(NodeId, NodeId, bool)> { t.version_parts_alive(task_version, note).unwrap().into_iter().filter(|&(role, _, _)| role == r.roles["cible"]).collect() };
    // 1. tout vit : la base, l'ouvert de la version du code, son étape gelée
    assert_eq!(alive_of(&code.t, note_1), vec![(r.roles["cible"], code.f_def, true)]);
    assert_eq!(alive_of(&code.t, note_2), vec![(r.roles["cible"], appel_ouvert, true)]);
    assert_eq!(alive_of(&code.t, note_3), vec![(r.roles["cible"], appel_neuf, true)]);
    assert!(code.t.version_dead_parts(task_version, &[note_1, note_2, note_3]).unwrap().is_empty());
    // les autres parties (des notions de la base) vivent
    assert!(code.t.version_parts_alive(task_version, note_1).unwrap().iter().all(|&(_, _, alive)| alive));
    // 2. `rewind_version` du code : l'appel de l'ouvert meurt, celui de l'étape gelée vit encore
    code.t.rewind_version(code_version).unwrap();
    assert_eq!(alive_of(&code.t, note_2), vec![(r.roles["cible"], appel_ouvert, false)]);
    assert_eq!(alive_of(&code.t, note_3), vec![(r.roles["cible"], appel_neuf, true)]);
    assert_eq!(code.t.version_dead_parts(task_version, &[note_1, note_2, note_3]).unwrap(), vec![(note_2, r.roles["cible"], appel_ouvert)]);
    // `version_parts` lui-même ne dit rien (il rend toujours la partie) : c'est la lecture D159 qui le dit
    assert!(code.t.version_parts(task_version, note_2).unwrap().contains(&(r.roles["cible"], appel_ouvert)));
    // 3. `rewind_to(0)` puis `drop_version` du code : tout ce qui y est né est mort ; la base vit
    code.t.rewind_to(code_version, 0).unwrap();
    assert_eq!(alive_of(&code.t, note_3), vec![(r.roles["cible"], appel_neuf, false)]);
    code.t.drop_version(code_version).unwrap();
    assert_eq!(code.t.version_dead_parts(task_version, &[note_1, note_2, note_3]).unwrap(), vec![(note_2, r.roles["cible"], appel_ouvert), (note_3, r.roles["cible"], appel_neuf)]);
    assert_eq!(alive_of(&code.t, note_1), vec![(r.roles["cible"], code.f_def, true)]);
    // 4. une nouvelle version du code reprend la même plage d'ids (D112) mais n'a pas (encore) ce nœud : la partie reste morte
    let code_version_2 = code.t.open_version_with(Some(code.a_py), true).unwrap();
    assert_eq!(alive_of(&code.t, note_2), vec![(r.roles["cible"], appel_ouvert, false)]);
    let reborn = code.t.version_occurrence_in(code_version_2, code.a_py, code.nom_type, &[(code.attribut_nom, code.x_word), (code.contexte, code.lecture)]).unwrap();
    assert_eq!(reborn, argument); // les mêmes écritures donnent les mêmes ids (D112) : ce qui est né à nouveau vit
    // 5. un fait d'une version jetée vu depuis la tâche, un composé inconnu, une version inconnue
    assert!(code.t.version_parts_alive(task_version, 999_999).unwrap().is_empty());
    assert!(matches!(code.t.version_parts_alive(55, note_1), Err(TakalayaError::NoVersion(55))));
    // écrire un fait dont la cible n'existe nulle part est refusé (`NENode`) : seule une cible vivante dans une version ouverte passe
    assert!(matches!(code.t.version_compound_in(task_version, task, r.types["note"], &[(r.roles["cible"], appel_ouvert)], 1), Err(TakalayaError::Memory(takalaya::memory::MemoryError::NENode))));
}

// ═══════════════════════════════ T11.92 — les mesures sur une base réelle chargée ═══════════════════════════════

fn scratch(name: &str) -> PathBuf {
    let root = std::env::var_os("TAKALAYA_SCRATCH").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = root.join(format!("takalaya_reflexion_{}_{}", std::process::id(), &name[..6]));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn cortex_path() -> Option<PathBuf> {
    let path = PathBuf::from("../../poc/data/takalaya/code-cortex.rkyv");
    path.is_file().then_some(path)
}

fn best_of<T>(rounds: usize, mut read: impl FnMut() -> T) -> (std::time::Duration, T) {
    let started = Instant::now();
    let mut result = read();
    let mut best = started.elapsed();
    for _ in 1..rounds {
        let started = Instant::now();
        result = read();
        best = best.min(started.elapsed());
    }
    (best, result)
}

/// T11.92 (ignoré, `--release`) : `code-cortex.rkyv` chargée (la base du monde de la réflexion : `poc/`), une tâche de réparation de la
/// forme de celles de F3 (10 faits : une erreur, un cadre, huit valeurs locales et notes) posée en version à ids propres, le calque de travail
/// = la fonction visée, ses parties, son fichier, ses appelants : 64 nœuds ; ce que le pilote lit à chaque pas (`version_neighbors` +
/// `version_node_lines` + `version_node_names` + `version_short_texts` : quatre appels) comparé à la lecture nœud par nœud (`version_parts`,
/// `name`, `version_calque_type`, `span` par nœud et par partie, comme `Etat.lu` et `parties_visibles`) ; la fourche ; `nodes_with_name`.
#[test]
#[ignore]
fn t11_92_performance_on_code_cortex_loaded() {
    let Some(path) = cortex_path() else {
        println!("T11.92 : code-cortex.rkyv absente, sauté");
        return;
    };
    let started = Instant::now();
    let mut t = Takalaya::load(&path).unwrap();
    println!("T11.92 : code-cortex.rkyv chargée en {:?} ({} ids)", started.elapsed(), t.allocated());
    let schema = t.root_calques().into_iter().find(|&c| t.name(c) == Some("schéma:python")).expect("le schéma Python");
    let fonction_type = t.schema_entry(schema, "fonction", TYPE).expect("le type fonction");
    let fichier_type = t.schema_entry(schema, "fichier", TYPE);
    let appelle = t.schema_entry(schema, "appelle", ROLE);
    let renvois = ["référence", "appelle", "attribut_de", "importe", "hérite"];
    let (mut structure_roles, mut attribute_roles): (Vec<NodeId>, Vec<NodeId>) = (Vec::new(), Vec::new());
    for entry in t.calque_members(schema, None) {
        if !t.is(entry, ROLE) {
            continue;
        }
        let Some(name) = t.name(entry) else { continue };
        if name.starts_with("attribut:") {
            attribute_roles.push(entry);
        } else if !renvois.contains(&name) && !name.contains('#') {
            structure_roles.push(entry);
        }
    }
    let name_roles: Vec<NodeId> = ["attribut:nom", "attribut:texte"].iter().filter_map(|name| t.schema_entry(schema, name, ROLE)).collect();
    // la fonction la plus appelée parmi les 2 000 premières : le calque de travail d'une réparation
    let functions: Vec<NodeId> = (1..t.allocated()).filter(|&node_id| t.calque_type(node_id) == Some(fonction_type)).take(2000).collect();
    let callers = |t: &Takalaya, f: NodeId| appelle.map(|role| t.sources_in_family(f, FAMILIES.stats, role).len()).unwrap_or(0);
    let target = *functions.iter().max_by_key(|&&f| callers(&t, f)).unwrap();
    println!("T11.92 : la fonction {target} « {} » ({} appelants) dans {:?}", t.name(target).unwrap_or("?"), callers(&t, target), t.calque_parent(target).and_then(|c| t.name(c).map(str::to_string)));
    // la réflexion : son schéma, sa version à ids propres, une tâche, dix faits qui visent la fonction, son fichier et ses membres
    let r = reflexion(&mut t);
    let task_version = t.open_version_with(Some(r.tous), true).unwrap();
    let task = t.version_create_calque(task_version, r.tous, r.types["tâche"], "tâche:réparation").unwrap();
    let file = t.calque_parent(target).unwrap();
    let members = t.calque_members(target, None);
    let mut facts: Vec<NodeId> = Vec::new();
    let cadre = fact(&mut t, &r, task_version, task, "cadre_d_erreur", &[("fichier", Part::Node(file)), ("ligne", Part::Number(12)), ("niveau", Part::Number(1)), ("site", Part::Node(target))]);
    facts.push(cadre);
    facts.push(fact(&mut t, &r, task_version, task, "erreur_de_test", &[("exception", Part::Text("AssertionError")), ("message", Part::Text("assert 3 == 4")), ("cible", Part::Node(target)), ("site", Part::Node(*members.first().unwrap_or(&target))), ("cadre", Part::Node(cadre))]));
    for (k, &member) in members.iter().take(6).enumerate() {
        facts.push(fact(&mut t, &r, task_version, task, "valeur_locale", &[("nom", Part::Text(["a", "b", "c", "d", "e", "f"][k])), ("valeur", Part::Text(["1", "None", "'x'", "[]", "0", "True"][k])), ("cadre", Part::Node(cadre)), ("cible", Part::Node(member))]));
    }
    facts.push(fact(&mut t, &r, task_version, task, "note", &[("sorte", Part::Text("hypothèse")), ("cible", Part::Node(target)), ("valeur", Part::Text("la borne est fausse"))]));
    facts.push(fact(&mut t, &r, task_version, task, "note", &[("sorte", Part::Text("à_vérifier")), ("cible", Part::Node(*members.last().unwrap_or(&target))), ("valeur", Part::Text("1"))]));
    while facts.len() < 10 {
        facts.push(fact(&mut t, &r, task_version, task, "note", &[("sorte", Part::Text("étape")), ("cible", Part::Node(target)), ("valeur", Part::Text("x"))]));
    }
    // le calque de travail : la fonction, son fichier, ses membres (parties directes), ses appelants, les faits — 64 nœuds
    let mut calque: Vec<NodeId> = vec![target, file];
    calque.extend(members.iter().copied());
    if let Some(role) = appelle {
        calque.extend(t.sources_in_family(target, FAMILIES.stats, role));
    }
    for (_, _, target_node_id, _) in t.neighbors(&members, Some(&[FAMILIES.structure]), Some(8), false) {
        calque.push(target_node_id);
    }
    calque.sort_unstable();
    calque.dedup();
    calque.truncate(64 - facts.len());
    calque.extend(facts.iter().copied());
    let fact_structure: Vec<NodeId> = structure_roles.iter().copied().chain(FACT_ROLES.iter().map(|name| r.roles[name])).collect();
    let incoming_roles: Vec<NodeId> = appelle.into_iter().chain([r.roles["cible"]]).collect();
    let query = LinesQuery { structure_roles: Some(&fact_structure), attribute_roles: &attribute_roles, name_roles: &name_roles, depth_type: fichier_type, incoming_roles: &incoming_roles };
    // 1. les quatre lectures par lots, à travers la version
    let (neighbors_time, neighbors) = best_of(7, || t.version_neighbors_filtered(task_version, &calque, None, None, true, None, Some(16)).unwrap());
    let (lines_time, lines) = best_of(7, || t.version_node_lines(task_version, &calque, &query).unwrap());
    let name_nodes: Vec<NodeId> = (0..lines.len()).map(|k| lines.line(k)[F_NAME_NODE]).filter(|&n| n != 0).collect();
    let (names_time, names) = best_of(7, || t.version_node_names(task_version, &name_nodes).unwrap());
    let (texts_time, texts) = best_of(7, || t.version_short_texts(task_version, &calque, 60).unwrap());
    let total = neighbors_time + lines_time + names_time + texts_time;
    println!(
        "T11.92 D155 : calque de {} nœuds dont {} faits ; version_neighbors {} arêtes en {neighbors_time:?} ; version_node_lines {} lignes ({} attributs) en {lines_time:?} ; version_node_names {} en {names_time:?} ; version_short_texts {} en {texts_time:?} — total {total:?} pour un pas",
        calque.len(),
        facts.len(),
        neighbors.len(),
        lines.len(),
        lines.attributes.len() / 2,
        names.iter().filter(|n| n.is_some()).count(),
        texts.iter().filter(|n| n.is_some()).count()
    );
    // 1 bis. le détail des lectures brutes sur le pli, pour les 64 nœuds : où va le temps de `version_node_lines`
    {
        use takalaya::form::Names;
        use takalaya::layer::Read;
        let fold = t.version_reader(task_version).unwrap();
        let names = t.version_name_reader(task_version).unwrap();
        let layout = fold.layout();
        let mut detail: Vec<String> = Vec::new();
        let mut time = |label: &str, mut read: Box<dyn FnMut(NodeId) + '_>| {
            let (best, _) = best_of(5, || {
                for &node_id in &calque {
                    read(node_id);
                }
            });
            detail.push(format!("{label} {best:?}"));
        };
        time("exists", Box::new(|n| { fold.exists(n); }));
        time("edges_out", Box::new(|n| { fold.edges_out(n); }));
        time("in_slices", Box::new(|n| { fold.in_slices(n); }));
        time("in_degree", Box::new(|n| { fold.in_degree(n); }));
        time("compound_count", Box::new(|n| { fold.compound_count(n); }));
        time("head", Box::new(|n| { fold.head(n); }));
        time("part(dans)", Box::new(|n| { fold.part(n, takalaya::reserved::DANS); }));
        time("first_link(nature, dans)", Box::new(|n| { fold.first_link_of_family(n, layout.families.nature, takalaya::reserved::DANS); }));
        time("calque::parent", Box::new(|n| { takalaya::calque::parent(&fold, n); }));
        time("type_of", Box::new(|n| { takalaya::calque::type_of(&fold, n); }));
        time("is_schema_type", Box::new(|n| { takalaya::calque::is_schema_type(&fold, n); }));
        time("span_of", Box::new(|n| { names.span_of(n); }));
        time("name_of", Box::new(|n| { names.name_of(n); }));
        time("first_source(structure, cible)", Box::new(|n| { fold.first_source_of_family(n, layout.families.structure, r.roles["cible"]); }));
        time("sources_of_family(structure, cible)", Box::new(|n| { fold.sources_of_family(n, layout.families.structure, r.roles["cible"]); }));
        println!("T11.92 détail (64 nœuds, 5 tours) : {}", detail.join(", "));
        let touched_out = calque.iter().filter(|&&n| fold.out_touched(n)).count();
        let touched_in = calque.iter().filter(|&&n| fold.in_touched(n)).count();
        println!("T11.92 détail : {touched_out} nœuds touchés en sortie, {touched_in} en entrée, sur {}", calque.len());
    }
    // 2. la lecture nœud par nœud, comme le pilote aujourd'hui : par nœud `version_parts` (ou `links_typed`), `version_calque_type`, `name`,
    //    `span`, puis pour chaque partie `name` et `version_calque_type`
    let (per_node_time, per_node_calls) = best_of(5, || {
        let mut calls = 0usize;
        for &node_id in &calque {
            let parts = t.version_parts(task_version, node_id).unwrap();
            calls += 1;
            let _ = t.version_calque_type(task_version, node_id);
            let _ = t.name(node_id);
            let _ = t.span(node_id);
            calls += 3;
            for (_, part_node_id) in parts {
                let _ = t.name(part_node_id);
                let _ = t.version_calque_type(task_version, part_node_id);
                calls += 2;
            }
        }
        calls
    });
    println!("T11.92 témoin : lecture nœud par nœud {per_node_calls} appels en {per_node_time:?} (× {:.1} du lot)", per_node_time.as_secs_f64() / total.as_secs_f64().max(1e-9));
    // 3. D156 : la clé d'un texte et `nodes_with_name` à travers la version pour la valeur locale « a »
    let (key_time, _) = best_of(7, || text_key("a"));
    let (with_name_time, found) = best_of(5, || t.version_nodes_with_name(task_version, "self", &name_roles, Some(target)).unwrap());
    let (with_name_all_time, found_all) = best_of(3, || t.version_nodes_with_name(task_version, "self", &name_roles, None).unwrap());
    println!("T11.92 D156 : text_key {key_time:?} ; version_nodes_with_name(« self », dans la fonction) {} nœuds en {with_name_time:?} ; dans toute la base {} en {with_name_all_time:?}", found.len(), found_all.len());
    // 4. D157 : les textes courts de 2 000 fonctions, les entrantes par rôle ; D158 : la fourche ; D159 : les parties vivantes des faits
    let (texts_2000_time, texts_2000) = best_of(5, || t.short_texts(&functions, 60));
    let (lines_2000_time, lines_2000) = best_of(5, || t.node_lines(&functions, &query));
    let no_incoming = LinesQuery { incoming_roles: &[], ..query };
    let (lines_2000_plain_time, _) = best_of(5, || t.node_lines(&functions, &no_incoming));
    println!("T11.92 D157 : short_texts de 2 000 fonctions {} textes en {texts_2000_time:?} ; node_lines 2 000 fonctions avec 2 colonnes d'entrantes {lines_2000_time:?} (sans {lines_2000_plain_time:?}) ; appelants médians {}", texts_2000.iter().filter(|x| x.is_some()).count(), {
        let mut counts: Vec<u32> = (0..lines_2000.len()).map(|k| lines_2000.incoming_of(k)[0]).collect();
        counts.sort_unstable();
        counts[counts.len() / 2]
    });
    let code_version = t.open_version_with(Some(file), true).unwrap();
    for &member in members.iter().take(20) {
        t.version_accumulate(code_version, target, r.roles["site"], member, 1).ok();
    }
    let (fork_open_time, forked) = best_of(1, || t.fork_version(code_version).unwrap());
    t.commit_version(code_version).unwrap();
    let (fork_frozen_time, forked_2) = best_of(1, || t.fork_version(code_version).unwrap());
    println!("T11.92 D158 : fourche d'une version dont l'ouvert a {} écritures {fork_open_time:?} ; après `commit_version` (étape gelée partagée) {fork_frozen_time:?}", members.len().min(20));
    t.drop_version(forked).unwrap();
    t.drop_version(forked_2).unwrap();
    let (alive_time, dead) = best_of(7, || t.version_dead_parts(task_version, &facts).unwrap());
    println!("T11.92 D159 : version_dead_parts de {} faits en {alive_time:?} ({} mortes)", facts.len(), dead.len());
    assert!(dead.is_empty());
    assert_eq!(lines.len(), calque.len());
    assert!(neighbors.len() >= facts.len() * 3);
    let _ = (FLAG_EXISTS, FLAG_COMPOUND, FLAG_NEW, F_TYPE, F_CALQUE, F_PARTS, DANS);
}

//! Étape 11, pas 21 (1er novembre 2026) : les lectures demandées par la base de connaissance de code de Cortex — D137 (les lectures de
//! calque sur `Archives`), D138 (les formes et leur index), D139 (`search_words`), D140 (`parts_ordered`), D141 (`in_calque_many`).
//! T11.68 à T11.73. Chaque lecture est vérifiée sur la base chargée, sur l'archive et sur deux archives réunies.
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use std::path::PathBuf;
use std::time::Instant;
use takalaya::archive::{compose, ArchivedView, Archives, FormIndexes};
use takalaya::form::{words_of, FormIndex, LEAF_KEY};
use takalaya::reserved::{DANS, OCTET, ROLE, TYPE};
use takalaya::{NodeId, Takalaya, TakalayaError};

/// Le texte de `log.py` : deux appels de même forme (`mod.func(arg)`), une fonction, une lambda.
const LOG_PY: &str = "import logging\nlogger = logging.getLogger(__package__)\ndef getLogger(name):\n    return name\ny = mod.func(b)\nf = lambda: 0\n";

/// Une base de code comme l'analyseur Python de Cortex l'écrit : un schéma, un projet, un fichier avec son texte, des occurrences avec
/// leurs étendues, une fonction et une lambda (des calques), des noms liés dans le fichier.
#[allow(dead_code)]
struct Code {
    t: Takalaya,
    schema: NodeId,
    projet: NodeId,
    fichier: NodeId,
    autre_fichier: NodeId,
    get_logger_def: NodeId,
    lambda: NodeId,
    /// `logger = logging.getLogger(__package__)` : l'affectation, l'appel, la cible, la valeur, l'objet `logging`, l'argument.
    affectation: NodeId,
    appel: NodeId,
    cible: NodeId,
    objet_logging: NodeId,
    argument_package: NodeId,
    /// `y = mod.func(b)` : la seconde affectation et son appel.
    affectation_2: NodeId,
    appel_2: NodeId,
    /// `f = lambda: 0` : l'affectation dont la valeur est un calque.
    affectation_lambda: NodeId,
    // le schéma
    contexte: NodeId,
    attribut_nom: NodeId,
    fonction_role: NodeId,
    cible_1: NodeId,
    valeur: NodeId,
    corps_1: NodeId,
    appel_type: NodeId,
    nom_type: NodeId,
    // les notions
    logging: NodeId,
    get_logger_word: NodeId,
    package: NodeId,
    lecture: NodeId,
    ecriture: NodeId,
}

/// code — `reversed` : les rôles et les types du schéma sont déclarés dans l'ordre inverse, pour que leurs ids diffèrent d'une base à
/// l'autre (D60 : le vocabulaire s'accorde par le nom, pas par l'id).
fn code(reversed: bool) -> Code {
    let mut t = Takalaya::new("en", FAMILIES);
    let schema = t.declare_schema("schéma:python").unwrap();
    let mut type_names = vec!["projet", "fichier", "fonction", "lambda", "nom", "appel", "attribut", "affectation", "littéral"];
    let mut role_names = vec!["attribut:nom", "attribut:contexte", "attribut:texte", "fonction", "objet", "argument", "cible", "valeur", "corps"];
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
    let [projet_type, fichier_type, fonction_type, lambda_type, nom_type, appel_type, attribut_type, affectation_type, litteral_type] =
        ["projet", "fichier", "fonction", "lambda", "nom", "appel", "attribut", "affectation", "littéral"].map(|name| ty(&t, name));
    let [attribut_nom, contexte, attribut_texte, fonction_role, objet, argument, cible_role, valeur, corps] =
        ["attribut:nom", "attribut:contexte", "attribut:texte", "fonction", "objet", "argument", "cible", "valeur", "corps"].map(|name| ro(&t, name));
    let (argument_1, cible_1, corps_1) = (t.ranked_role(argument, 1).unwrap(), t.ranked_role(cible_role, 1).unwrap(), t.ranked_role(corps, 1).unwrap());
    let projet = t.create_calque(None, projet_type, "stdlib").unwrap();
    let fichier = t.create_calque(Some(projet), fichier_type, "log.py").unwrap();
    t.set_source(fichier, LOG_PY).unwrap();
    let autre_fichier = t.create_calque(Some(projet), fichier_type, "other.py").unwrap();
    t.set_source(autre_fichier, "def other_logger():\n    pass\n").unwrap();
    let autre_def = t.create_calque(Some(autre_fichier), fonction_type, "other_logger").unwrap();
    t.set_span(autre_def, autre_fichier, 0, 24).unwrap();
    let at = |text: &str, nth: usize| -> u32 { LOG_PY.match_indices(text).nth(nth).unwrap().0 as u32 };
    let [logging, get_logger_word, package, lecture, ecriture, logger_word, y_word, mod_word, func_word, b_word, f_word, zero_word] =
        ["logging", "getLogger", "__package__", "lecture", "écriture", "logger", "y", "mod", "func", "b", "f", "0"].map(|w| t.intern(w).unwrap());
    let occurrence = |t: &mut Takalaya, calque: NodeId, head: NodeId, parts: &[(NodeId, NodeId)], start: u32, len: usize| -> NodeId {
        t.occurrence_in(calque, head, parts, fichier, start, start + len as u32).unwrap()
    };
    // logger = logging.getLogger(__package__)
    let cible = occurrence(&mut t, fichier, nom_type, &[(attribut_nom, logger_word), (contexte, ecriture)], at("logger =", 0), 6);
    let objet_logging = occurrence(&mut t, fichier, nom_type, &[(attribut_nom, logging), (contexte, lecture)], at("logging.", 0), 7);
    let attribut = occurrence(&mut t, fichier, attribut_type, &[(objet, objet_logging), (attribut_nom, get_logger_word), (contexte, lecture)], at("logging.", 0), 17);
    let argument_package = occurrence(&mut t, fichier, nom_type, &[(attribut_nom, package), (contexte, lecture)], at("__package__", 0), 11);
    let appel = occurrence(&mut t, fichier, appel_type, &[(fonction_role, attribut), (argument_1, argument_package)], at("logging.", 0), 30);
    let affectation = occurrence(&mut t, fichier, affectation_type, &[(cible_1, cible), (valeur, appel)], at("logger =", 0), 39);
    // def getLogger(name): return name
    let get_logger_def = t.create_calque(Some(fichier), fonction_type, "getLogger").unwrap();
    t.set_span(get_logger_def, fichier, at("def getLogger", 0), at("y = mod", 0)).unwrap();
    let name_word = t.intern("name").unwrap();
    let name_read = occurrence(&mut t, get_logger_def, nom_type, &[(attribut_nom, name_word), (contexte, lecture)], at("return name", 0) + 7, 4);
    t.accumulate(get_logger_def, corps_1, name_read, 1).unwrap();
    // y = mod.func(b)
    let cible_2 = occurrence(&mut t, fichier, nom_type, &[(attribut_nom, y_word), (contexte, ecriture)], at("y = mod", 0), 1);
    let objet_mod = occurrence(&mut t, fichier, nom_type, &[(attribut_nom, mod_word), (contexte, lecture)], at("mod.func", 0), 3);
    let attribut_2 = occurrence(&mut t, fichier, attribut_type, &[(objet, objet_mod), (attribut_nom, func_word), (contexte, lecture)], at("mod.func", 0), 8);
    let argument_b = occurrence(&mut t, fichier, nom_type, &[(attribut_nom, b_word), (contexte, lecture)], at("(b)", 0) + 1, 1);
    let appel_2 = occurrence(&mut t, fichier, appel_type, &[(fonction_role, attribut_2), (argument_1, argument_b)], at("mod.func", 0), 11);
    let affectation_2 = occurrence(&mut t, fichier, affectation_type, &[(cible_1, cible_2), (valeur, appel_2)], at("y = mod", 0), 15);
    // f = lambda: 0
    let cible_f = occurrence(&mut t, fichier, nom_type, &[(attribut_nom, f_word), (contexte, ecriture)], at("f = lambda", 0), 1);
    let lambda = t.create_calque(Some(fichier), lambda_type, "<lambda>").unwrap();
    t.set_span(lambda, fichier, at("lambda: 0", 0), at("lambda: 0", 0) + 9).unwrap();
    let zero = occurrence(&mut t, lambda, litteral_type, &[(attribut_texte, zero_word)], at("lambda: 0", 0) + 8, 1);
    t.accumulate(lambda, corps_1, zero, 1).unwrap();
    let affectation_lambda = occurrence(&mut t, fichier, affectation_type, &[(cible_1, cible_f), (valeur, lambda)], at("f = lambda", 0), 13);
    // les noms liés dans le fichier
    t.denote_in_calque(fichier, "logger", cible).unwrap();
    Code {
        t, schema, projet, fichier, autre_fichier, get_logger_def, lambda, affectation, appel, cible, objet_logging, argument_package, affectation_2,
        appel_2, affectation_lambda, contexte, attribut_nom, fonction_role, cible_1, valeur, corps_1, appel_type, nom_type, logging, get_logger_word,
        package, lecture, ecriture,
    }
}

/// temp_path — un dossier par test (les six premiers caractères du nom : `t11_68`), pour que les tests, parallèles, ne se suppriment pas
/// leurs fichiers.
fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("takalaya_t11_lectures_{}_{}", std::process::id(), &name[..6]));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

// ═══════════════════════════════ T11.68 — D140 : l'ordre du texte des parties ═══════════════════════════════

#[test]
fn t11_68_parts_ordered_follows_the_text() {
    let c = code(false);
    let path = temp_path("t11_68.rkyv");
    c.t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    // `parts()` : l'ordre des clés — `cible#1` a un id plus grand que `valeur` (le rang est créé après les rôles), donc vient après
    let parts = c.t.parts(c.affectation);
    assert!(c.valeur < c.cible_1);
    assert!(parts.iter().position(|&(role, _)| role == c.valeur).unwrap() < parts.iter().position(|&(role, _)| role == c.cible_1).unwrap());
    // `parts_ordered()` : l'ordre du texte — la cible (octets 15–21) avant la valeur (24–54), puis l'ancrage et l'octet (sans étendue)
    let ordered = c.t.parts_ordered(c.affectation);
    assert_eq!(ordered.len(), parts.len());
    assert_eq!(ordered[0], (c.cible_1, c.cible));
    assert_eq!(ordered[1], (c.valeur, c.appel));
    assert!(ordered[2..].iter().all(|&(role, _)| role == DANS || role == OCTET));
    assert_eq!(ordered[2..].to_vec(), parts.iter().copied().filter(|&(role, _)| role == DANS || role == OCTET).collect::<Vec<_>>()); // l'ordre des clés
    // l'archive rend la même liste ; un nœud qui n'est pas un composé rend `[]` ; un composé sans étendue rend `parts()` tel quel
    assert_eq!(view.parts_ordered(c.affectation), ordered);
    assert_eq!(view.parts_ordered(c.appel), c.t.parts_ordered(c.appel));
    assert_eq!(c.t.parts_ordered(c.appel)[0], (c.fonction_role, c.t.part(c.appel, c.fonction_role).unwrap()));
    assert_eq!(c.t.parts_ordered(c.logging), Vec::<(NodeId, NodeId)>::new());
    assert_eq!(view.parts_ordered(c.fichier), Vec::<(NodeId, NodeId)>::new());
    assert_eq!(c.t.parts_ordered(c.t.allocated() + 10), Vec::<(NodeId, NodeId)>::new());
    let mut t = Takalaya::new("fr", FAMILIES);
    let (build, army, agent) = (t.intern("build").unwrap(), t.intern("army").unwrap(), t.role("agent").unwrap());
    let event = t.event(build, &[(agent, army)]).unwrap();
    assert_eq!(t.parts_ordered(event), t.parts(event)); // la prose : pas d'étendue
    // la valeur qui est un calque (la lambda, avec une étendue dans celle de l'affectation) est ordonnée par son étendue
    let ordered_lambda = c.t.parts_ordered(c.affectation_lambda);
    assert_eq!(ordered_lambda[1], (c.valeur, c.lambda));
    // deux archives : la seconde base a les rôles dans l'autre ordre, l'ordre du texte est le même
    let d = code(true);
    let path_2 = temp_path("t11_68_b.rkyv");
    d.t.save(&path_2).unwrap();
    let both = Archives::open(&[&path, &path_2]).unwrap();
    let ordered_2 = both.parts_ordered(compose(1, d.affectation));
    assert_eq!(ordered_2[0], (compose(1, d.cible_1), compose(1, d.cible)));
    assert_eq!(ordered_2[1], (compose(1, d.valeur), compose(1, d.appel)));
    assert_eq!(both.parts_ordered(compose(0, c.affectation)), ordered.iter().map(|&(r, p)| (r as u64, p as u64)).collect::<Vec<_>>());
    assert_eq!(both.parts_ordered(compose(7, 5)), Vec::<(u64, u64)>::new());
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

// ═══════════════════════════════ T11.69 — D138 : la forme et son index ═══════════════════════════════

#[test]
fn t11_69_form_key_and_index() {
    let c = code(false);
    let path = temp_path("t11_69.rkyv");
    c.t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let fixed = [c.contexte];
    // deux appels de même forme (`mod.func(arg)`) : même clé ; une notion, un calque : rien ; une affectation ≠ un appel
    let key = c.t.form_key(c.appel, &fixed).unwrap();
    assert_eq!(c.t.form_key(c.appel_2, &fixed), Some(key));
    assert_ne!(c.t.form_key(c.affectation, &fixed), Some(key));
    assert_eq!(c.t.form_key(c.logging, &fixed), None);
    assert_eq!(c.t.form_key(c.get_logger_def, &fixed), None);
    assert_eq!(c.t.form_key(c.t.allocated() + 10, &fixed), None);
    assert_ne!(key, LEAF_KEY);
    // sans rôle fixé : une autre clé (la valeur « lecture » n'y entre plus), toujours égale entre les deux appels
    let key_free = c.t.form_key(c.appel, &[]).unwrap();
    assert_ne!(key_free, key);
    assert_eq!(c.t.form_key(c.appel_2, &[]), Some(key_free));
    // la cible (écriture) et l'objet (lecture) : même forme sans rôle fixé, deux formes avec `attribut:contexte` fixé
    assert_eq!(c.t.form_key(c.cible, &[]), c.t.form_key(c.objet_logging, &[]));
    assert_ne!(c.t.form_key(c.cible, &fixed), c.t.form_key(c.objet_logging, &fixed));
    // les feuilles libres, dans l'ordre du texte
    assert_eq!(c.t.form_leaves(c.appel, &fixed), vec![c.logging, c.get_logger_word, c.package]);
    assert_eq!(c.t.form_leaves(c.appel, &[]), vec![c.logging, c.lecture, c.get_logger_word, c.lecture, c.package, c.lecture]);
    assert_eq!(c.t.form_leaves(c.affectation, &fixed), vec![c.t.id("logger").unwrap(), c.logging, c.get_logger_word, c.package]);
    assert_eq!(c.t.form_leaves(c.logging, &fixed), Vec::<NodeId>::new());
    // la lambda en partie : une feuille de type « calque lambda » dans la clé, aucune feuille libre
    assert_eq!(c.t.form_leaves(c.affectation_lambda, &fixed), vec![c.t.id("f").unwrap()]);
    assert_ne!(c.t.form_key(c.affectation_lambda, &fixed), c.t.form_key(c.affectation, &fixed));
    // l'archive rend les mêmes clés et les mêmes feuilles pour chaque id
    for node_id in 1..c.t.allocated() {
        assert_eq!(view.form_key(node_id, &fixed), c.t.form_key(node_id, &fixed), "clé de {node_id}");
        assert_eq!(view.form_leaves(node_id, &fixed), c.t.form_leaves(node_id, &fixed), "feuilles de {node_id}");
    }
    // l'index : chaque composé y est avec la clé de `form_key` ; les composés d'une forme ; la limite ; le compte
    let index = view.form_index(&fixed);
    let compounds: Vec<NodeId> = (1..c.t.allocated()).filter(|&node_id| c.t.is_compound(node_id)).collect();
    assert_eq!(index.len(), compounds.len());
    for &node_id in &compounds {
        assert_eq!(index.key_of(node_id), c.t.form_key(node_id, &fixed));
    }
    assert_eq!(index.key_of(c.logging), None);
    assert_eq!(index.nodes_of_form(key, None), vec![c.appel, c.appel_2]);
    assert_eq!(index.nodes_of_form(key, Some(1)), vec![c.appel]);
    assert_eq!(index.nodes_of_form(key, Some(0)), Vec::<NodeId>::new());
    assert_eq!(index.count_of_form(key), 2);
    assert_eq!(index.nodes_of_form(0xdead_beef, None), Vec::<NodeId>::new());
    assert_eq!(index.fixed_role_names(), ["attribut:contexte"]);
    // la base chargée construit le même index
    let live_index = c.t.form_index(&fixed);
    assert_eq!(live_index.len(), index.len());
    for &node_id in &compounds {
        assert_eq!(live_index.key_of(node_id), index.key_of(node_id));
    }
    // sauvé puis relu : identique ; deux sauvegardes : les mêmes octets ; un fichier absent : Io ; un fichier faux : Corrupt
    let index_path = temp_path("t11_69.rkyv.formes");
    index.save(&index_path).unwrap();
    let again = temp_path("t11_69_again.formes");
    live_index.save(&again).unwrap();
    assert_eq!(std::fs::read(&index_path).unwrap(), std::fs::read(&again).unwrap());
    let reopened = FormIndex::open(&index_path).unwrap();
    assert_eq!(reopened.len(), index.len());
    assert_eq!(reopened.fixed_role_names(), index.fixed_role_names());
    for &node_id in &compounds {
        assert_eq!(reopened.key_of(node_id), index.key_of(node_id));
    }
    assert_eq!(reopened.nodes_of_form(key, None), vec![c.appel, c.appel_2]);
    assert!(matches!(FormIndex::open(&temp_path("t11_69_absent.formes")), Err(TakalayaError::Io(_))));
    std::fs::write(temp_path("t11_69_faux.formes"), b"pas un index des formes du tout").unwrap();
    assert!(matches!(FormIndex::open(&temp_path("t11_69_faux.formes")), Err(TakalayaError::Corrupt(_))));
    let mut truncated = std::fs::read(&index_path).unwrap();
    truncated.truncate(truncated.len() - 5);
    std::fs::write(temp_path("t11_69_tronque.formes"), truncated).unwrap();
    assert!(matches!(FormIndex::open(&temp_path("t11_69_tronque.formes")), Err(TakalayaError::Corrupt(_))));
    // deux bases dont les ids diffèrent : la même clé (les noms), `nodes_of_form` rend les composés des deux
    let d = code(true);
    assert_ne!(d.appel_type, c.appel_type);
    assert_ne!(d.contexte, c.contexte);
    assert_eq!(d.t.form_key(d.appel, &[d.contexte]), Some(key));
    let path_2 = temp_path("t11_69_b.rkyv");
    d.t.save(&path_2).unwrap();
    let both = Archives::open(&[&path, &path_2]).unwrap();
    assert_eq!(both.form_key(compose(1, d.appel), &[compose(0, c.contexte)]), Some(key)); // le rôle de la base 0, traduit par le nom
    assert_eq!(both.form_key(compose(1, d.appel), &[compose(1, d.contexte)]), Some(key));
    assert_eq!(both.form_leaves(compose(1, d.appel), &[compose(0, c.contexte)]), vec![compose(1, d.logging), compose(1, d.get_logger_word), compose(1, d.package)]);
    let indexes = both.form_index(&[compose(0, c.contexte)]);
    assert_eq!(indexes.base_count(), 2);
    assert_eq!(indexes.len(), 2 * index.len());
    assert_eq!(indexes.nodes_of_form(key, None), vec![compose(0, c.appel), compose(0, c.appel_2), compose(1, d.appel), compose(1, d.appel_2)]);
    assert_eq!(indexes.nodes_of_form(key, Some(3)), vec![compose(0, c.appel), compose(0, c.appel_2), compose(1, d.appel)]);
    assert_eq!(indexes.count_of_form(key), 4);
    assert_eq!(indexes.key_of(compose(1, d.appel_2)), Some(key));
    assert_eq!(indexes.key_of(compose(1, d.logging)), None);
    let paths = [temp_path("t11_69_a.formes"), temp_path("t11_69_c.formes")];
    indexes.save(&paths).unwrap();
    let reopened = FormIndexes::open(&paths).unwrap();
    assert_eq!(reopened.nodes_of_form(key, None), indexes.nodes_of_form(key, None));
    assert!(matches!(indexes.save(&paths[..1]), Err(TakalayaError::Corrupt(_))));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

// ═══════════════════════════════ T11.70 — D139 : les mots d'un nom et la recherche par mot ═══════════════════════════════

#[test]
fn t11_70_words_and_search_words() {
    assert_eq!(words_of("getLogger"), ["get", "logger", "getlogger"]);
    assert_eq!(words_of("setup_logging"), ["setup", "logging", "setup_logging"]);
    assert_eq!(words_of("HTTPServer"), ["http", "server", "httpserver"]);
    assert_eq!(words_of("base64"), ["base", "64", "base64"]);
    assert_eq!(words_of("logging.handlers"), ["logging", "handlers", "logging.handlers"]);
    assert_eq!(words_of("__init__"), ["init", "__init__"]);
    assert_eq!(words_of("logging"), ["logging"]);
    assert_eq!(words_of("écrire_opération"), ["écrire", "opération", "écrire_opération"]);
    assert_eq!(words_of("utf8_decode"), ["utf", "8", "decode", "utf8_decode"]);
    assert_eq!(words_of("a_a"), ["a", "a_a"]);
    assert_eq!(words_of(""), Vec::<String>::new());
    assert_eq!(words_of("___"), ["___"]);
    let c = code(false);
    let path = temp_path("t11_70.rkyv");
    c.t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    // « logger » : la fonction `getLogger` (nom lié dans le fichier), le nom lié `logger` (la cible), les notions « getLogger » et « logger »
    let hits = c.t.search_words("logger", None);
    let logger_word = c.t.id("logger").unwrap();
    assert_eq!(
        hits,
        vec![
            (Some(c.fichier), c.cible, "logger".to_string()),
            (None, logger_word, "logger".to_string()),
            (Some(c.fichier), c.get_logger_def, "getLogger".to_string()),
            (None, c.get_logger_word, "getLogger".to_string()),
            (Some(c.autre_fichier), c.t.resolve_name("other_logger", c.autre_fichier).unwrap(), "other_logger".to_string()),
        ]
    );
    assert_eq!(c.t.search_words("logger", Some(2)), hits[..2].to_vec());
    assert_eq!(c.t.search_words("LOGGER", None), hits); // la casse de la question ne compte pas
    assert_eq!(c.t.search_words("getlogger", None), hits[2..4].to_vec()); // le nom entier
    assert_eq!(c.t.search_words("", None), Vec::new());
    assert_eq!(c.t.search_words("   ", None), Vec::new());
    assert_eq!(c.t.search_words("inconnu", None), Vec::new());
    assert_eq!(c.t.search_words("logg", None), Vec::new()); // un morceau, pas un préfixe
    // l'archive : les mêmes résultats ; une seconde recherche relit l'index construit
    assert_eq!(view.search_words("logger", None), hits);
    assert_eq!(view.search_words("logger", Some(3)), hits[..3].to_vec());
    assert_eq!(view.search_words("", Some(3)), Vec::new());
    assert_eq!(view.search_words("package", None), vec![(None, c.package, "__package__".to_string())]);
    // la base vivante : un nom écrit après la première recherche est trouvé (l'index se refait)
    let mut c = c;
    let nouveau = c.t.intern_in_calque(c.fichier, "my_logger", None).unwrap();
    assert!(c.t.search_words("logger", None).contains(&(Some(c.fichier), nouveau, "my_logger".to_string())));
    // deux archives : l'union, globalisée, retriée ; la limite s'applique au tout
    let d = code(true);
    let path_2 = temp_path("t11_70_b.rkyv");
    d.t.save(&path_2).unwrap();
    let both = Archives::open(&[&path, &path_2]).unwrap();
    let both_hits = both.search_words("logger", None);
    assert_eq!(both_hits.len(), 2 * hits.len());
    assert_eq!(both_hits[0], (Some(compose(0, c.fichier)), compose(0, c.cible), "logger".to_string()));
    assert_eq!(both_hits[1], (Some(compose(1, d.fichier)), compose(1, d.cible), "logger".to_string()));
    assert_eq!(both.search_words("logger", Some(3)), both_hits[..3].to_vec());
    assert!(both_hits.windows(2).all(|pair| (pair[0].2.chars().count(), &pair[0].2) <= (pair[1].2.chars().count(), &pair[1].2)));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

// ═══════════════════════════════ T11.71 — D141 : l'appartenance à un calque, pour une liste ═══════════════════════════════

#[test]
fn t11_71_in_calque_many() {
    let c = code(false);
    let path = temp_path("t11_71.rkyv");
    c.t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let nodes = [c.appel, c.get_logger_def, c.fichier, c.projet, c.schema, c.logging, c.autre_fichier, c.t.allocated() + 10, c.lambda];
    let expected: Vec<bool> = nodes.iter().map(|&node_id| c.t.is_in_calque(node_id, c.fichier)).collect();
    assert_eq!(expected, [true, true, true, false, false, false, false, false, true]);
    assert_eq!(c.t.in_calque_many(&nodes, c.fichier), expected);
    assert_eq!(view.in_calque_many(&nodes, c.fichier), expected);
    assert!(view.is_in_calque(c.appel, c.projet) && !view.is_in_calque(c.appel, c.autre_fichier));
    // le calque racine contient tout le projet ; un nœud est dans lui-même ; une liste vide
    assert_eq!(c.t.in_calque_many(&nodes, c.projet), [true, true, true, true, false, false, true, false, true]);
    assert_eq!(c.t.in_calque_many(&[c.fichier], c.fichier), [true]);
    assert_eq!(c.t.in_calque_many(&[], c.fichier), Vec::<bool>::new());
    // une notion de la base entière n'est dans aucun calque ; un calque absent : tout faux
    assert_eq!(c.t.in_calque_many(&[c.logging, c.lecture], c.projet), [false, false]);
    // un calque absent : tout faux, sauf l'id lui-même (un nœud est dans lui-même, comme `is_in_calque(x, x)`)
    let absent = c.t.allocated() + 10;
    assert_eq!(view.in_calque_many(&nodes, absent), nodes.iter().map(|&node_id| node_id == absent).collect::<Vec<_>>());
    assert_eq!(view.in_calque_many(&nodes, absent), nodes.iter().map(|&node_id| view.is_in_calque(node_id, absent)).collect::<Vec<_>>());
    // deux archives : un nœud d'une autre base que le calque est dehors
    let d = code(true);
    let path_2 = temp_path("t11_71_b.rkyv");
    d.t.save(&path_2).unwrap();
    let both = Archives::open(&[&path, &path_2]).unwrap();
    let globals = [compose(0, c.appel), compose(1, d.appel), compose(0, c.logging), compose(1, d.fichier), compose(5, 7)];
    assert_eq!(both.in_calque_many(&globals, compose(1, d.fichier)), [false, true, false, true, false]);
    assert_eq!(both.in_calque_many(&globals, compose(0, c.projet)), [true, false, false, false, false]);
    assert!(both.is_in_calque(compose(1, d.appel), compose(1, d.projet)) && !both.is_in_calque(compose(1, d.appel), compose(0, c.projet)));
    assert!(!both.is_in_calque(compose(5, 7), compose(0, c.projet)));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

// ═══════════════════════════════ T11.72 — D137 : les lectures de calque sur `Archives` ═══════════════════════════════

#[test]
fn t11_72_archives_calque_reads() {
    let c = code(false);
    let d = code(true);
    let (path, path_2) = (temp_path("t11_72.rkyv"), temp_path("t11_72_b.rkyv"));
    c.t.save(&path).unwrap();
    d.t.save(&path_2).unwrap();
    let both = Archives::open(&[&path, &path_2]).unwrap();
    let g = |node_id: NodeId| compose(1, node_id);
    // les rôles et les types du schéma n'ont pas les mêmes ids dans les deux bases
    assert_ne!(c.fonction_role, d.fonction_role);
    assert_ne!(c.appel_type, d.appel_type);
    // l'arbre des calques, dans la base de l'id
    assert_eq!(both.calque_parent(g(d.get_logger_def)), Some(g(d.fichier)));
    assert_eq!(both.calque_parent(g(d.projet)), None);
    assert_eq!(both.calque_parent(compose(9, 1)), None);
    assert_eq!(both.calque_path(g(d.appel)), vec![g(d.appel), g(d.fichier), g(d.projet)]);
    assert_eq!(both.calque_path(compose(0, c.appel)), vec![c.appel as u64, c.fichier as u64, c.projet as u64]);
    assert_eq!(both.calque_path(compose(9, 1)), Vec::<u64>::new());
    assert_eq!(both.calque_type(g(d.get_logger_def)), Some(g(d.t.calque_type(d.get_logger_def).unwrap())));
    assert_eq!(both.name(both.calque_type(g(d.get_logger_def)).unwrap()), Some("fonction"));
    // les membres filtrés par un type de L'AUTRE base : traduit par son nom
    let fonction_type_0 = c.t.calque_type(c.get_logger_def).unwrap();
    assert_eq!(both.calque_members(g(d.fichier), Some(compose(0, fonction_type_0))), vec![g(d.get_logger_def)]);
    assert_eq!(both.calque_members(g(d.fichier), Some(g(d.t.calque_type(d.get_logger_def).unwrap()))), vec![g(d.get_logger_def)]);
    assert_eq!(both.calque_members(g(d.fichier), None), d.t.calque_members(d.fichier, None).into_iter().map(g).collect::<Vec<_>>());
    assert_eq!(both.calque_members(g(d.fichier), Some(compose(0, c.logging))), Vec::<u64>::new()); // pas une entrée de schéma
    // résoudre un nom depuis un calque d'une base
    assert_eq!(both.resolve_name("getLogger", g(d.fichier)), Some(g(d.get_logger_def)));
    assert_eq!(both.resolve_name("getLogger", compose(0, c.fichier)), Some(c.get_logger_def as u64));
    assert_eq!(both.resolve_name("logger", g(d.get_logger_def)), Some(g(d.cible)));
    assert_eq!(both.resolve_name("inconnu", g(d.fichier)), None);
    assert_eq!(both.resolve_name("getLogger", compose(9, 1)), None);
    assert_eq!(both.resolve_name_in("en", "getLogger", g(d.fichier)).unwrap(), Some(g(d.get_logger_def)));
    assert_eq!(both.resolve_name_in("ja", "getLogger", g(d.fichier)).unwrap(), None);
    assert_eq!(both.resolve_name_as("vocabulaire", "fonction", g(d.schema), ROLE as u64), Some(g(d.fonction_role)));
    assert_eq!(both.resolve_name_as("vocabulaire", "fonction", g(d.schema), TYPE as u64), Some(g(d.t.calque_type(d.get_logger_def).unwrap())));
    // les dénotations : l'union des deux bases, triée
    assert_eq!(both.denotations("getLogger"), vec![(c.fichier as u64, c.get_logger_def as u64), (g(d.fichier), g(d.get_logger_def))]);
    assert_eq!(both.denotations_in("ja", "getLogger"), Vec::new());
    assert_eq!(both.denotations("inconnu"), Vec::new());
    // les étendues et le texte
    assert_eq!(both.span(g(d.appel)), Some((g(d.fichier), 24, 54)));
    assert_eq!(both.span(g(d.logging)), None);
    assert_eq!(both.span_line(g(d.appel)), Some(2));
    assert_eq!(both.span_line(g(d.appel_2)), Some(5));
    assert_eq!(both.source(g(d.fichier)), Some(LOG_PY));
    assert_eq!(both.source(g(d.appel)), None);
    assert_eq!(both.render_node(g(d.appel)).unwrap(), "logging.getLogger(__package__)");
    assert!(both.render_node(compose(9, 1)).is_err());
    // les liens de structure et comptés avec le rôle de la base 0, lu dans la base 1
    let structure = FAMILIES.structure;
    assert_eq!(both.links_in_family(g(d.appel), structure, compose(0, c.fonction_role)), vec![(g(d.t.part(d.appel, d.fonction_role).unwrap()), 1)]);
    assert_eq!(both.links_in_family(g(d.appel), structure, g(d.fonction_role)), both.links_in_family(g(d.appel), structure, compose(0, c.fonction_role)));
    assert_eq!(both.sources_in_family(g(d.appel), structure, compose(0, c.valeur)), vec![g(d.affectation)]);
    assert_eq!(both.links_in_family(g(d.get_logger_def), FAMILIES.stats, compose(0, c.corps_1)), vec![(g(d.t.links_in_family(d.get_logger_def, FAMILIES.stats, d.corps_1)[0].0), 1)]);
    assert_eq!(both.weight_in_family(g(d.get_logger_def), FAMILIES.stats, compose(0, c.corps_1), both.links_in_family(g(d.get_logger_def), FAMILIES.stats, compose(0, c.corps_1))[0].0), Some(1));
    assert_eq!(both.links_in_family(g(d.appel), structure, compose(0, c.logging)), Vec::new()); // pas une entrée de schéma : rien
    assert_eq!(both.links_in_family(compose(9, 1), structure, compose(0, c.fonction_role)), Vec::new());
    let attribut_2 = d.t.part(d.appel, d.fonction_role).unwrap();
    assert_eq!(both.callers(g(attribut_2), compose(0, c.fonction_role)), vec![(g(d.appel), Some(g(d.fichier)))]);
    // les lectures de la base 0 répondent comme la vue seule
    let view = ArchivedView::open(&path).unwrap();
    for node_id in 1..c.t.allocated() {
        assert_eq!(both.calque_parent(node_id as u64), view.calque_parent(node_id).map(|p| p as u64), "{node_id}");
        assert_eq!(both.span(node_id as u64), view.span(node_id).map(|(f, s, e)| (f as u64, s, e)));
    }
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

// ═══════════════════════════════ T11.74 — D142, D143, D146 : les noms visibles, à travers une version, avec un trou ═══════════════════════════════

#[test]
fn t11_74_visible_names() {
    let mut c = code(false);
    // deux noms liés dans la fonction : `name` (le paramètre) et `logger` (qui cache le `logger` du fichier)
    let name_param = c.t.intern_in_calque(c.get_logger_def, "name", None).unwrap();
    let logger_local = c.t.intern_in_calque(c.get_logger_def, "logger", None).unwrap();
    let expected = vec![
        ("logger".to_string(), logger_local, c.get_logger_def),
        ("name".to_string(), name_param, c.get_logger_def),
        ("<lambda>".to_string(), c.lambda, c.fichier),
        ("getLogger".to_string(), c.get_logger_def, c.fichier),
        ("log.py".to_string(), c.fichier, c.projet),
        ("other.py".to_string(), c.autre_fichier, c.projet),
    ];
    let visible = c.t.visible_names(c.get_logger_def, &[]);
    assert_eq!(visible, expected);
    // l'ordre est celui de `resolve_name` : chaque nom rendu se résout sur le nœud rendu, depuis le départ
    for (name, node_id, _) in &visible {
        assert_eq!(c.t.resolve_name(name, c.get_logger_def), Some(*node_id), "{name}");
    }
    assert_eq!(c.t.resolve_name("logger", c.get_logger_def), Some(logger_local));
    // depuis le fichier : pas les noms de la fonction ; depuis une notion de la base : rien ; depuis un id inconnu : rien
    assert_eq!(c.t.visible_names(c.fichier, &[]).iter().map(|(name, _, _)| name.as_str()).collect::<Vec<_>>(), ["<lambda>", "getLogger", "logger", "log.py", "other.py"]);
    assert_eq!(c.t.visible_names(c.logging, &[]), Vec::<(String, NodeId, NodeId)>::new());
    assert_eq!(c.t.visible_names(c.t.allocated() + 10, &[]), Vec::new());
    // D146 : un sous-arbre exclu (le trou) : ses étages ne sont pas lus, ses nœuds ne sont pas visibles, le nom est pris plus loin
    let hole = c.t.visible_names(c.get_logger_def, &[c.get_logger_def]);
    assert_eq!(hole, vec![("<lambda>".to_string(), c.lambda, c.fichier), ("logger".to_string(), c.cible, c.fichier), ("log.py".to_string(), c.fichier, c.projet), ("other.py".to_string(), c.autre_fichier, c.projet)]);
    assert!(!c.t.visible_names(c.fichier, &[c.lambda]).iter().any(|(name, _, _)| name == "<lambda>"));
    assert_eq!(c.t.visible_names(c.get_logger_def, &[c.projet]), Vec::new());
    // l'archive et deux archives rendent la même liste
    let path = temp_path("t11_74.rkyv");
    c.t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    assert_eq!(view.visible_names(c.get_logger_def, &[]), expected);
    assert_eq!(view.visible_names(c.get_logger_def, &[c.get_logger_def]), hole);
    assert_eq!(view.visible_names(c.logging, &[]), Vec::new());
    let reloaded = Takalaya::load(&path).unwrap();
    assert_eq!(reloaded.visible_names(c.get_logger_def, &[]), expected); // l'index par calque refait au chargement
    let both = Archives::open(&[&path, &path]).unwrap();
    let g = |node_id: NodeId| compose(1, node_id);
    assert_eq!(both.visible_names(g(c.get_logger_def), &[]), expected.iter().map(|(name, node_id, calque_node_id)| (name.clone(), g(*node_id), g(*calque_node_id))).collect::<Vec<_>>());
    assert_eq!(both.visible_names(g(c.get_logger_def), &[g(c.get_logger_def)]).len(), hole.len());
    assert_eq!(both.visible_names(compose(9, 1), &[]), Vec::new());
    // D143 : dans une version, un `nom_importé` créé par une opération puis dénoté dans la fonction se résout depuis la fonction, et il
    // est dans `version_visible_names` ; la base ne le voit pas avant `fold_into`
    let v = c.t.open_version(None).unwrap();
    let imported = c.t.version_occurrence_in(v, c.get_logger_def, c.nom_type, &[(c.attribut_nom, c.logging)]).unwrap();
    // avant la dénotation : la recherche reste ouverte (pas de règle `puis`) et tombe sur la notion « logging » de la base, pas sur le nœud
    // neuf ; avec une règle `puis` (Python : fichier → natifs), elle rendrait rien — c'est le cas relevé par P1
    assert_eq!(c.t.version_resolve_name(v, "logging", c.get_logger_def).unwrap(), Some(c.logging));
    c.t.version_denote_in_calque(v, c.get_logger_def, "logging", imported).unwrap();
    assert_eq!(c.t.version_resolve_name(v, "logging", c.get_logger_def).unwrap(), Some(imported));
    assert_eq!(c.t.version_resolve_name(v, "logging", c.fichier).unwrap(), Some(c.logging)); // depuis le fichier : lié dans la fonction seulement, donc la notion de la base
    let in_version = c.t.version_visible_names(v, c.get_logger_def, &[]).unwrap();
    assert_eq!(in_version[0], ("logger".to_string(), logger_local, c.get_logger_def));
    assert_eq!(in_version[1], ("logging".to_string(), imported, c.get_logger_def));
    assert_eq!(in_version[2..], expected[1..]);
    assert!(!c.t.visible_names(c.get_logger_def, &[]).iter().any(|(name, _, _)| name == "logging"));
    // un nom de la version qui cache un nom de la base ; l'exclusion à travers la version
    let shadow = c.t.version_occurrence_in(v, c.get_logger_def, c.nom_type, &[(c.attribut_nom, c.get_logger_word)]).unwrap();
    c.t.version_denote_in_calque(v, c.get_logger_def, "getLogger", shadow).unwrap();
    let shadowed = c.t.version_visible_names(v, c.get_logger_def, &[]).unwrap();
    assert!(shadowed.contains(&("getLogger".to_string(), shadow, c.get_logger_def)) && !shadowed.iter().any(|entry| entry.1 == c.get_logger_def));
    assert_eq!(c.t.version_visible_names(v, c.get_logger_def, &[c.get_logger_def]).unwrap(), hole);
    assert!(c.t.version_visible_names(v + 100, c.get_logger_def, &[]).is_err());
    // après la clôture et le pli, la base les voit
    c.t.commit_version(v).unwrap();
    c.t.fold_into(v).unwrap();
    assert_eq!(c.t.resolve_name("logging", c.get_logger_def), Some(imported));
    assert!(c.t.visible_names(c.get_logger_def, &[]).contains(&("logging".to_string(), imported, c.get_logger_def)));
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

// ═══════════════════════════════ T11.75 — D144 : un nœud par son étendue ═══════════════════════════════

#[test]
fn t11_75_nodes_at() {
    let c = code(false);
    let path = temp_path("t11_75.rkyv");
    c.t.save(&path).unwrap();
    let view = ArchivedView::open(&path).unwrap();
    let (file, start, end) = c.t.span(c.affectation).unwrap();
    assert_eq!((file, start, end), (c.fichier, 15, 54));
    assert_eq!(c.t.nodes_at(c.fichier, 15, 54), vec![c.affectation]);
    assert_eq!(c.t.nodes_at(c.fichier, 24, 54), vec![c.appel]);
    assert_eq!(c.t.nodes_at(c.fichier, 15, 21), vec![c.cible]);
    assert_eq!(c.t.nodes_at(c.fichier, 0, 0), Vec::<NodeId>::new());
    assert_eq!(c.t.nodes_at(c.fichier, 15, 55), Vec::<NodeId>::new()); // l'étendue exacte, pas une étendue qui contient
    assert_eq!(c.t.nodes_at(c.autre_fichier, 15, 54), Vec::<NodeId>::new());
    assert_eq!(c.t.nodes_at(c.t.allocated() + 10, 15, 54), Vec::<NodeId>::new());
    let (_, lambda_start, lambda_end) = c.t.span(c.lambda).unwrap();
    assert_eq!(c.t.nodes_at(c.fichier, lambda_start, lambda_end), vec![c.lambda]); // un calque avec une étendue aussi
    // l'archive, puis deux archives, répondent pareil pour chaque étendue de la base
    for node_id in 1..c.t.allocated() {
        if let Some((file_node_id, span_start, span_end)) = c.t.span(node_id) {
            let live = c.t.nodes_at(file_node_id, span_start, span_end);
            assert!(live.contains(&node_id));
            assert_eq!(view.nodes_at(file_node_id, span_start, span_end), live, "{node_id}");
        }
    }
    let both = Archives::open(&[&path, &path]).unwrap();
    assert_eq!(both.nodes_at(compose(1, c.fichier), 24, 54), vec![compose(1, c.appel)]);
    assert_eq!(both.nodes_at(compose(0, c.fichier), 24, 54), vec![c.appel as u64]);
    assert_eq!(both.nodes_at(compose(9, 1), 24, 54), Vec::<u64>::new());
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

// ═══════════════════════════════ T11.73 — perf : le coût des nouvelles lectures sur une vraie base de code ═══════════════════════════════

/// T11.73 — perf (ignoré) : sur `code-stdlib.rkyv` de Cortex (330 Mo, 1,0 M d'ids), en lecture seule : l'ouverture reste ~0 ms ; le
/// temps et la taille de l'index des formes, sa sauvegarde et sa relecture ; la première recherche par mot (construit l'index des mots) et
/// les suivantes ; `in_calque_many` sur 10 000 nœuds. Lancer : `cargo test --release --test archive_lectures -- --ignored --nocapture`.
#[test]
#[ignore]
fn t11_73_perf_code_stdlib() {
    let path = PathBuf::from("../../poc/data/takalaya/code-stdlib.rkyv");
    if !path.exists() {
        println!("T11.73 : {} absent, rien à mesurer", path.display());
        return;
    }
    let started = Instant::now();
    let view = ArchivedView::open(&path).unwrap();
    println!("T11.73 ouverture : {:?} ({} ids, {} octets)", started.elapsed(), view.allocated(), view.file_len());
    let racines: Vec<(String, NodeId)> = view.root_calques().into_iter().map(|r| (view.name(r).unwrap_or("").to_string(), r)).collect();
    let schema = racines.iter().find(|(name, _)| name == "schéma:python").map(|&(_, id)| id).unwrap();
    let projet = racines.iter().find(|(name, _)| name == "stdlib").map(|&(_, id)| id).unwrap();
    let contexte = view.resolve_name_as("vocabulaire", "attribut:contexte", schema, ROLE).unwrap();
    let sorte = view.resolve_name_as("vocabulaire", "attribut:sorte", schema, ROLE).unwrap();
    let fixed = [contexte, sorte];
    let started = Instant::now();
    let index = view.form_index(&fixed);
    let built = started.elapsed();
    println!("T11.73 index des formes : {} composés en {built:?} ({:.0} ns par id)", index.len(), built.as_nanos() as f64 / view.allocated() as f64);
    let index_path = std::env::temp_dir().join(format!("takalaya_t11_73_{}.formes", std::process::id()));
    let started = Instant::now();
    index.save(&index_path).unwrap();
    println!("T11.73 sauvegarde de l'index : {:?}, {} octets", started.elapsed(), std::fs::metadata(&index_path).unwrap().len());
    let started = Instant::now();
    let reopened = FormIndex::open(&index_path).unwrap();
    println!("T11.73 relecture de l'index : {:?} ({} composés)", started.elapsed(), reopened.len());
    assert_eq!(reopened.len(), index.len());
    // les formes les plus fréquentes et une requête
    let mut sample: Vec<NodeId> = (1..view.allocated()).step_by(997).filter(|&n| view.is_compound(n)).collect();
    sample.truncate(1_000);
    let started = Instant::now();
    let mut total = 0usize;
    for &node_id in &sample {
        total += index.nodes_of_form(index.key_of(node_id).unwrap(), Some(20)).len();
    }
    println!("T11.73 nodes_of_form : {:?} par requête ({} requêtes, {} résultats)", started.elapsed() / sample.len() as u32, sample.len(), total);
    let started = Instant::now();
    for &node_id in &sample {
        assert_eq!(view.form_key(node_id, &fixed), index.key_of(node_id));
    }
    println!("T11.73 form_key à la demande : {:?} par composé", started.elapsed() / sample.len() as u32);
    // la recherche par mot : la première construit l'index
    let started = Instant::now();
    let hits = view.search_words("logger", Some(20));
    println!("T11.73 search_words(« logger ») première fois : {:?}, {} résultats, premier {:?}", started.elapsed(), hits.len(), hits.first());
    let started = Instant::now();
    for word in ["logger", "path", "join", "http", "server", "parse", "x", "init", "test", "self"] {
        view.search_words(word, Some(50));
    }
    println!("T11.73 search_words ensuite : {:?} par mot", started.elapsed() / 10);
    // l'appartenance d'une liste
    let nodes: Vec<NodeId> = (1..view.allocated()).step_by(97).take(10_000).collect();
    let started = Instant::now();
    let verdicts = view.in_calque_many(&nodes, projet);
    println!("T11.73 in_calque_many : {:?} pour {} nœuds ({} dedans)", started.elapsed(), nodes.len(), verdicts.iter().filter(|&&v| v).count());
    let started = Instant::now();
    let one_by_one: Vec<bool> = nodes.iter().map(|&n| view.is_in_calque(n, projet)).collect();
    println!("T11.73 is_in_calque un à un : {:?}", started.elapsed());
    assert_eq!(verdicts, one_by_one);
    // parts_ordered sur l'échantillon
    let started = Instant::now();
    for &node_id in &sample {
        view.parts_ordered(node_id);
    }
    println!("T11.73 parts_ordered : {:?} par composé", started.elapsed() / sample.len() as u32);
    // D142 : les noms visibles depuis la fonction `getLogger` de `logging/__init__.py` (la première fois construit l'index par calque)
    let get_logger = view.denotations("getLogger").first().map(|&(_, node_id)| node_id).unwrap();
    let started = Instant::now();
    let visible = view.visible_names(get_logger, &[]);
    println!("T11.73 visible_names(getLogger) première fois : {:?}, {} noms, premiers {:?}", started.elapsed(), visible.len(), &visible[..visible.len().min(3)]);
    let started = Instant::now();
    for &node_id in sample.iter().take(200) {
        view.visible_names(node_id, &[]);
    }
    println!("T11.73 visible_names ensuite : {:?} par nœud", started.elapsed() / 200);
    // D144 : un nœud par son étendue (la première fois construit l'index par fichier)
    let (file_node_id, span_start, span_end) = view.span(get_logger).unwrap();
    let started = Instant::now();
    let found = view.nodes_at(file_node_id, span_start, span_end);
    println!("T11.73 nodes_at première fois : {:?}, {found:?}", started.elapsed());
    assert!(found.contains(&get_logger));
    let started = Instant::now();
    for &node_id in &sample {
        if let Some((f, s, e)) = view.span(node_id) {
            assert!(view.nodes_at(f, s, e).contains(&node_id));
        }
    }
    println!("T11.73 nodes_at ensuite : {:?} par requête", started.elapsed() / sample.len() as u32);
    std::fs::remove_file(&index_path).ok();
}

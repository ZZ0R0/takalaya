//! Les lectures demandées par les tuteurs de Cortex (3 novembre 2026) : D160 (`callers` lit les liens comptés), D161 (`source_of`), D163
//! (`find_in`), D164 (`links_top`), D165 (`name_uses`), D166 (`unread_names`), D167 (`form_place_values_where`), D168 (la forme d'une suite),
//! D169 (la clé de nom souple, les noms dans l'ordre), D170 (le spectre des tests, `reachers`), D171 (la clé des écritures d'une version),
//! D172 (`relation_values`), D173 (`attached_values`), D174 (`structure_parents`). T11.93 à T11.101 ; T11.102 (ignoré) mesure sur
//! `code-cortex.rkyv` et `2wiki-contextes.rkyv`. Chaque lecture est vérifiée sur la base chargée, sur l'archive mappée et, quand elle a un
//! sens dans une version, à travers une version.
#[path = "common/profile.rs"]
mod profile;
#[path = "common/code_fixture.rs"]
mod code_fixture;
use code_fixture::{code, Code};
use profile::FAMILIES;
use std::path::PathBuf;
use std::time::Instant;
use takalaya::archive::ArchivedView;
use takalaya::reserved::{ROLE, TYPE};
use takalaya::tutors::{loose_text, loose_text_key, EventRule, PlaceQuery, UsesQuery};
use takalaya::{NodeId, Takalaya};

/// scratch — le dossier des fichiers de test : `TAKALAYA_SCRATCH` sinon le dossier temporaire ; un sous-dossier par test.
fn scratch(name: &str) -> PathBuf {
    let root = std::env::var_os("TAKALAYA_SCRATCH").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = root.join(format!("takalaya_tuteurs_{}_{}", std::process::id(), &name[..7]));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

/// Le fichier aux accents et aux trois graphies d'un même nom (D161, D169).
const C_PY: &str = "DEFAULT_VALUE = 'é'\ndef g(default_value):\n    return default_value\n";

/// La fixture des tuteurs : la base de code de `code_fixture` (f appelée quatre fois), plus ce que l'analyseur de Cortex écrit et que les
/// tuteurs lisent : les liens `appelle` des appels vers `f`, les renvois `référence` des occurrences vers leurs symboles (le paramètre `x` de
/// f, lu une fois ; la variable `y`, écrite jamais lue ; `g` importé dans `b.py` sous ce nom), le corps de f en deux instructions, un fichier
/// `c.py` aux accents, deux tests qui exécutent `g` et `h`, et un fait de prose (`parent{enfant, pere}`) avec sa provenance.
struct Tutors {
    c: Code,
    appelle: NodeId,
    reference: NodeId,
    importe: NodeId,
    execute: NodeId,
    suivi_de: NodeId,
    corps: NodeId,
    parametre_word: NodeId,
    ecriture: NodeId,
    sym_x: NodeId,
    sym_y: NodeId,
    x_param: NodeId,
    x_read: NodeId,
    y_write: NodeId,
    alias_g: NodeId,
    g_read: NodeId,
    c_py: NodeId,
    literal: NodeId,
    constant: NodeId,
    param_dv: NodeId,
    read_dv: NodeId,
    g_fn: NodeId,
    h_fn: NodeId,
    test_a: NodeId,
    test_b: NodeId,
    appel_in_g: NodeId,
    appel_in_test: NodeId,
    ctx: NodeId,
    ctx_targets: [NodeId; 4],
    prose: (NodeId, NodeId, NodeId, NodeId, NodeId, NodeId, NodeId, NodeId),
}

fn tutors() -> Tutors {
    let mut c = code(false);
    let schema = c.schema;
    let t = &mut c.t;
    for name in ["appelle", "référence", "importe", "exécute", "suivi_de", "enfant", "pere", "pays"] {
        t.declare_role(schema, name).unwrap();
    }
    t.declare_type(schema, "parent").unwrap();
    let ro = |t: &Takalaya, name: &str| t.resolve_name_as("vocabulaire", name, schema, ROLE).unwrap();
    let [appelle, reference, importe, execute, suivi_de, enfant, pere, pays] = ["appelle", "référence", "importe", "exécute", "suivi_de", "enfant", "pere", "pays"].map(|name| ro(t, name));
    let parent_type = t.resolve_name_as("vocabulaire", "parent", schema, TYPE).unwrap();
    let corps = t.general_role(c.corps_1);
    let corps_2 = t.ranked_role(corps, 2).unwrap();
    let fichier_type = t.calque_type(c.a_py).unwrap();
    // D160 : chaque appel de f porte aussi le lien compté `appelle→ f` (ce que l'analyseur écrit)
    for &appel in &c.appels {
        t.accumulate(appel, appelle, c.f_def, 1).unwrap();
    }
    // D165, D166 : le paramètre x de f (déclaré à l'octet 6, lu à l'octet 21), la variable y (écrite, jamais lue)
    let x_read = t.calque_members(c.f_def, Some(c.nom_type))[0];
    let (parametre_word, ecriture) = (t.intern("paramètre").unwrap(), t.intern("écriture").unwrap());
    let sym_x = t.intern_in_calque(c.f_def, "x", None).unwrap();
    let sym_y = t.intern_in_calque(c.f_def, "y", None).unwrap();
    let x_param = t.occurrence_in(c.f_def, c.nom_type, &[(c.attribut_nom, c.x_word), (c.contexte, parametre_word)], c.a_py, 6, 7).unwrap();
    let y_write = t.occurrence_in(c.f_def, c.nom_type, &[(c.attribut_nom, c.y_word), (c.contexte, ecriture)], c.a_py, 14, 15).unwrap();
    for (occurrence, symbol) in [(x_param, sym_x), (x_read, sym_x), (y_write, sym_y)] {
        t.accumulate(occurrence, reference, symbol, 1).unwrap();
    }
    t.accumulate(c.f_def, corps_2, y_write, 1).unwrap();
    // `from a import x as g` dans b.py, puis une lecture de g
    let alias_g = t.intern_in_calque(c.b_py, "g", None).unwrap();
    t.accumulate(alias_g, importe, sym_x, 1).unwrap();
    let g_word = t.intern("g").unwrap();
    let g_read = t.occurrence_in(c.b_py, c.nom_type, &[(c.attribut_nom, g_word), (c.contexte, c.lecture)], c.b_py, 2, 3).unwrap();
    t.accumulate(g_read, reference, alias_g, 1).unwrap();
    // D161, D169 : c.py, aux accents et aux trois graphies
    let c_py = t.create_calque(Some(c.projet), fichier_type, "c.py").unwrap();
    t.set_source(c_py, C_PY).unwrap();
    let quote = C_PY.find('\'').unwrap() as u32;
    let literal = t.occurrence_in(c_py, c.nom_type, &[(c.contexte, c.lecture)], c_py, quote, quote + 4).unwrap();
    let words = ["DEFAULT_VALUE", "default_value"].map(|word| t.intern(word).unwrap());
    let constant = t.occurrence_in(c_py, c.nom_type, &[(c.attribut_nom, words[0]), (c.contexte, ecriture)], c_py, 0, 13).unwrap();
    let param_start = C_PY.find("default_value)").unwrap() as u32;
    let param_dv = t.occurrence_in(c_py, c.nom_type, &[(c.attribut_nom, words[1]), (c.contexte, parametre_word)], c_py, param_start, param_start + 13).unwrap();
    let read_start = C_PY.rfind("default_value").unwrap() as u32;
    let read_dv = t.occurrence_in(c_py, c.nom_type, &[(c.attribut_nom, words[1]), (c.contexte, c.lecture)], c_py, read_start, read_start + 13).unwrap();
    // D170 : g et h dans a.py ; test_a et test_b dans b.py ; test_a appelle g, g appelle f
    let g_fn = t.create_calque(Some(c.a_py), c.fonction_type, "gg").unwrap();
    let h_fn = t.create_calque(Some(c.a_py), c.fonction_type, "h").unwrap();
    let test_a = t.create_calque(Some(c.b_py), c.fonction_type, "test_a").unwrap();
    let test_b = t.create_calque(Some(c.b_py), c.fonction_type, "test_b").unwrap();
    t.accumulate(test_a, execute, g_fn, 3).unwrap();
    t.accumulate(test_b, execute, g_fn, 1).unwrap();
    t.accumulate(test_a, execute, h_fn, 2).unwrap();
    let appel_in_g = t.compound_in(g_fn, c.appel_type, &[(c.fonction_role, c.y_word)], 1).unwrap().0;
    t.accumulate(appel_in_g, appelle, c.f_def, 1).unwrap();
    let appel_in_test = t.compound_in(test_a, c.appel_type, &[(c.fonction_role, g_word)], 1).unwrap().0;
    t.accumulate(appel_in_test, appelle, g_fn, 1).unwrap();
    // D164 : un contexte de succession et quatre méthodes comptées
    let ctx = t.intern("contexte strip").unwrap();
    let ctx_targets = ["split", "lower", "upper", "strip"].map(|word| t.intern(word).unwrap());
    for (&target, count) in ctx_targets.iter().zip([9, 5, 1, 9]) {
        t.accumulate(ctx, suivi_de, target, count).unwrap();
    }
    // D172, D173 : un fait de prose, sa provenance (le fichier b.py fait office d'article), un lien de profil
    let [cleo, anti, egypte] = ["cleopatra iv", "antiochus ix", "egypt"].map(|word| t.intern(word).unwrap());
    let event = t.compound_in(c.projet, parent_type, &[(enfant, cleo), (pere, anti)], 2).unwrap().0;
    t.add_provenance(event, c.b_py);
    t.accumulate(cleo, pays, egypte, 3).unwrap();
    Tutors {
        c,
        appelle,
        reference,
        importe,
        execute,
        suivi_de,
        corps,
        parametre_word,
        ecriture,
        sym_x,
        sym_y,
        x_param,
        x_read,
        y_write,
        alias_g,
        g_read,
        c_py,
        literal,
        constant,
        param_dv,
        read_dv,
        g_fn,
        h_fn,
        test_a,
        test_b,
        appel_in_g,
        appel_in_test,
        ctx,
        ctx_targets,
        prose: (parent_type, enfant, pere, pays, cleo, anti, egypte, event),
    }
}

/// archive — la fixture sauvée puis mappée.
fn archive(t: &Takalaya, name: &str) -> ArchivedView {
    let path = scratch(name);
    t.save(&path).unwrap();
    ArchivedView::open(&path).unwrap()
}

// ═══════════════════════════════ T11.93 — D160, D161, D163 : les défauts ═══════════════════════════════

#[test]
fn t11_93_callers_reads_links_source_of_and_find_in() {
    let mut x = tutors();
    let c = &x.c;
    // D160 : les appels de f par le lien compté `appelle` (avant : `[]`) ; par la partie `fonction` : les quatre composés, comme avant
    let mut expected: Vec<(NodeId, Option<NodeId>)> = c.appels.iter().map(|&appel| (appel, c.t.calque_parent(appel))).collect();
    expected.push((x.appel_in_g, Some(x.g_fn)));
    expected.sort_unstable();
    assert_eq!(c.t.callers(c.f_def, x.appelle), expected);
    let by_part: Vec<NodeId> = c.t.callers(c.f_def, c.fonction_role).into_iter().map(|(appel, _)| appel).collect();
    assert_eq!(by_part, c.appels);
    // la projection D44 (`f →fonction→ appel`, un type du schéma) n'est pas un appelant du type
    assert_eq!(c.t.callers(c.appel_type, c.fonction_role), vec![]);
    // le paramètre x : les occurrences qui le renvoient
    assert_eq!(c.t.callers(x.sym_x, x.reference), vec![(x.x_read, Some(c.f_def)), (x.x_param, Some(c.f_def))].into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>());
    let view = archive(&c.t, "t11_93_tuteurs.rkyv");
    assert_eq!(view.callers(c.f_def, x.appelle), expected, "l'archive rend les mêmes appelants");
    // D161 : le texte d'une fonction, d'un fichier, d'un littéral accentué (tranché en octets), d'une notion (rien)
    assert_eq!(c.t.source_of(c.f_def).as_deref(), Some("def f(x):\n    return x\n"));
    assert_eq!(c.t.source_of(c.a_py).as_deref(), Some(code_fixture::A_PY));
    assert_eq!(c.t.source_of(x.literal).as_deref(), Some("'é'"));
    assert_eq!(c.t.source_of(c.x_word), None);
    assert_eq!(view.source_of(x.literal).as_deref(), Some("'é'"));
    assert_eq!(view.source_of(c.f_def), c.t.source_of(c.f_def));
    assert_eq!(view.source(c.f_def), None, "source() ne rend toujours que le texte d'un fichier");
    // D163 : un composé rangé dans un calque se trouve par find_in, pas par find
    let (_, _, pere, _, cleo, anti, _, event) = x.prose;
    let (parent_type, enfant) = (x.prose.0, x.prose.1);
    assert_eq!(c.t.find(parent_type, &[(enfant, cleo), (pere, anti)]), None);
    assert_eq!(c.t.find_in(c.projet, parent_type, &[(enfant, cleo), (pere, anti)]), Some(event));
    assert_eq!(c.t.find_in(c.a_py, parent_type, &[(enfant, cleo), (pere, anti)]), None);
    assert_eq!(view.find_in(c.projet, parent_type, &[(pere, anti), (enfant, cleo)]), Some(event), "l'ordre des parties ne compte pas");
    // à travers une version : un appel neuf par `appelle` est vu, un appel retiré ne l'est plus
    let t = &mut x.c.t;
    let v = t.open_version(None).unwrap();
    t.version_retire(v, x.appel_in_g).unwrap();
    let reader = t.version_reader(v).unwrap();
    let in_version: Vec<NodeId> = takalaya::tutors::callers_of(&reader, x.c.f_def, x.appelle).into_iter().map(|(appel, _)| appel).collect();
    assert!(!in_version.contains(&x.appel_in_g), "retiré : {in_version:?}");
    assert_eq!(in_version.len(), 4);
}

// ═══════════════════════════════ T11.94 — D164 : les k liens les plus forts ═══════════════════════════════

#[test]
fn t11_94_links_top() {
    let mut x = tutors();
    let stats = FAMILIES.stats;
    let [split, lower, upper, strip] = x.ctx_targets;
    let t = &mut x.c.t;
    assert_eq!(t.links_top(x.ctx, stats, x.suivi_de, Some(2)), vec![(split, 9), (strip, 9)], "à compte égal, l'id le plus petit d'abord");
    assert_eq!(t.links_top(x.ctx, stats, x.suivi_de, None), vec![(split, 9), (strip, 9), (lower, 5), (upper, 1)]);
    assert_eq!(t.links_top(x.ctx, stats, x.suivi_de, Some(0)), vec![]);
    assert_eq!(t.links_top(x.ctx, stats, x.suivi_de, Some(10)).len(), 4);
    assert_eq!(t.links_top(x.ctx, stats, x.appelle, None), vec![]);
    let view = archive(t, "t11_94_tuteurs.rkyv");
    assert_eq!(view.links_top(x.ctx, stats, x.suivi_de, Some(3)), vec![(split, 9), (strip, 9), (lower, 5)]);
    let v = t.open_version(None).unwrap();
    t.version_accumulate(v, x.ctx, x.suivi_de, upper, 10).unwrap();
    assert_eq!(t.version_links_top(v, x.ctx, stats, x.suivi_de, Some(1)).unwrap(), vec![(upper, 11)]);
    assert_eq!(t.links_top(x.ctx, stats, x.suivi_de, Some(1)), vec![(split, 9)], "la base ne voit pas la version");
}

// ═══════════════════════════════ T11.95 — D165, D166 : les usages d'un nom, les noms jamais lus ═══════════════════════════════

#[test]
fn t11_95_name_uses_and_unread_names() {
    let mut x = tutors();
    let c = &x.c;
    let query = UsesQuery { reference_role: x.reference, context_role: c.contexte, ..Default::default() };
    let uses = c.t.name_uses(&[x.sym_x], &query);
    let summary: Vec<(NodeId, NodeId, u32, u32)> = uses.iter().map(|u| (u.occurrence, u.context, u.start, u.line)).collect();
    assert_eq!(summary, vec![(x.x_param, x.parametre_word, 6, 1), (x.x_read, c.lecture, 21, 2)], "dans l'ordre du texte, avec la ligne");
    assert!(uses.iter().all(|u| u.symbol == x.sym_x && u.file == c.a_py));
    // le filtre : dans b.py, rien ; f exclue, rien ; à travers l'import `g`, la lecture de b.py en plus
    assert_eq!(c.t.name_uses(&[x.sym_x], &UsesQuery { within: Some(c.b_py), ..query }), vec![]);
    assert_eq!(c.t.name_uses(&[x.sym_x], &UsesQuery { excluded: &[c.f_def], ..query }), vec![]);
    let through = c.t.name_uses(&[x.sym_x], &UsesQuery { through_roles: &[x.importe], ..query });
    assert_eq!(through.iter().map(|u| u.occurrence).collect::<Vec<_>>(), vec![x.x_param, x.x_read, x.g_read]);
    assert_eq!(through[2].symbol, x.sym_x, "l'usage est rendu sous le symbole demandé");
    // plusieurs symboles : dans l'ordre demandé
    let both = c.t.name_uses(&[x.sym_y, x.sym_x], &query);
    assert_eq!(both.iter().map(|u| u.symbol).collect::<Vec<_>>(), vec![x.sym_y, x.sym_x, x.sym_x]);
    assert_eq!(both[0].context, x.ecriture);
    // D166 : y est écrit, jamais lu ; x est lu
    assert_eq!(c.t.unread_names(c.f_def, &query, &[c.lecture]), vec![("y".to_string(), x.sym_y, 1)]);
    let view = archive(&c.t, "t11_95_tuteurs.rkyv");
    assert_eq!(view.name_uses(&[x.sym_x], &query), uses);
    assert_eq!(view.unread_names(c.f_def, &query, &[c.lecture]), vec![("y".to_string(), x.sym_y, 1)]);
    // dans une version : la seule lecture de x retirée, x devient un nom mort (G7 : l'argument retiré)
    let t = &mut x.c.t;
    let v = t.open_version(None).unwrap();
    t.version_retire(v, x.x_read).unwrap();
    assert_eq!(t.version_name_uses(v, &[x.sym_x], &query).unwrap().len(), 1);
    assert_eq!(t.version_unread_names(v, x.c.f_def, &query, &[x.c.lecture]).unwrap(), vec![("x".to_string(), x.sym_x, 1), ("y".to_string(), x.sym_y, 1)]);
    // une lecture neuve de y écrite par la version : y n'est plus mort
    let y_read = t.version_occurrence_in(v, x.c.f_def, x.c.nom_type, &[(x.c.attribut_nom, x.c.y_word), (x.c.contexte, x.c.lecture)]).unwrap();
    t.version_accumulate(v, y_read, x.reference, x.sym_y, 1).unwrap();
    assert_eq!(t.version_unread_names(v, x.c.f_def, &query, &[x.c.lecture]).unwrap(), vec![("x".to_string(), x.sym_x, 1)]);
    assert_eq!(t.unread_names(x.c.f_def, &query, &[x.c.lecture]), vec![("y".to_string(), x.sym_y, 1)], "la base ne voit pas la version");
    // une version d'archive
    let av = view.open_version(None).unwrap();
    view.version_retire(av, x.x_read).unwrap();
    assert_eq!(view.version_unread_names(av, x.c.f_def, &query, &[x.c.lecture]).unwrap().len(), 2);
    assert_eq!(view.version_name_uses(av, &[x.sym_x], &query).unwrap().len(), 1);
}

// ═══════════════════════════════ T11.96 — D167 : la valeur d'une place, sous conditions ═══════════════════════════════

#[test]
fn t11_96_form_place_values_where() {
    let x = tutors();
    let c = &x.c;
    let fixed = [c.contexte];
    let index = c.t.form_index(&fixed);
    let key = index.key_of(c.appels[0]).unwrap();
    let all = PlaceQuery::default();
    assert_eq!(c.t.form_place_values_where(&index, key, 0, &fixed, None, None, &all), c.t.form_place_values(&index, key, 0, &fixed, None, None), "sans condition : D154");
    assert_eq!(c.t.form_place_values_where(&index, key, 0, &fixed, None, None, &PlaceQuery { conditions: &[(0, c.x_word)], ..all }), (vec![(c.x_word, 4)], 4));
    assert_eq!(c.t.form_place_values_where(&index, key, 0, &fixed, None, None, &PlaceQuery { conditions: &[(0, c.y_word)], ..all }), (vec![], 0));
    assert_eq!(c.t.form_place_values_where(&index, key, 0, &fixed, None, None, &PlaceQuery { within: Some(c.b_py), ..all }), (vec![(c.x_word, 1)], 1));
    assert_eq!(c.t.form_place_values_where(&index, key, 0, &fixed, None, None, &PlaceQuery { excluded: &[c.a_py], ..all }), (vec![(c.x_word, 1)], 1));
    let view = archive(&c.t, "t11_96_tuteurs.rkyv");
    let view_index = view.form_index(&fixed);
    assert_eq!(view.form_place_values_where(&view_index, key, 0, &fixed, Some(1), None, &PlaceQuery { within: Some(c.a_py), ..all }), (vec![(c.x_word, 3)], 3));
}

// ═══════════════════════════════ T11.97 — D168, D169 : la forme d'une suite, la clé souple, les noms dans l'ordre ═══════════════════════════════

#[test]
fn t11_97_sequence_keys_loose_names_named_in_order() {
    let x = tutors();
    let c = &x.c;
    let t = &c.t;
    let fixed = [c.contexte];
    // D168 : deux suites de deux `f(x)` ont la même clé ; une suite d'un seul, non ; l'ordre compte
    let k12 = t.sequence_form_key(&c.appels[0..2], &fixed);
    assert_eq!(k12, t.sequence_form_key(&c.appels[2..4], &fixed));
    assert_ne!(k12, t.sequence_form_key(&c.appels[0..1], &fixed));
    assert_ne!(t.sequence_form_key(&[x.x_read, x.y_write], &fixed), t.sequence_form_key(&[x.y_write, x.x_read], &fixed), "lecture puis écriture ≠ écriture puis lecture");
    // le corps de f : corps#1 = la lecture de x, corps#2 = l'écriture de y
    let (children, keys) = t.body_window_keys(c.f_def, x.corps, 2, &fixed);
    assert_eq!(children, vec![x.x_read, x.y_write]);
    assert_eq!(keys, vec![t.sequence_form_key(&[x.x_read, x.y_write], &fixed)]);
    assert_eq!(t.body_window_keys(c.f_def, x.corps, 3, &fixed).1, Vec::<u64>::new());
    // D169 : la clé souple
    assert_eq!(loose_text("DEFAULT_VALUE"), "defaultvalue");
    assert_eq!(loose_text_key("DefaultValue"), loose_text_key("default-value"));
    assert_eq!(loose_text_key("__"), 0);
    let keys = t.loose_name_keys(&[x.constant, x.param_dv, x.read_dv, c.x_word], &[c.attribut_nom]);
    assert_eq!((keys[0], keys[1], keys[2]), (keys[1], keys[2], keys[0]));
    assert_ne!(keys[0], keys[3]);
    assert_ne!(t.name_keys(&[x.constant], &[c.attribut_nom]), t.name_keys(&[x.param_dv], &[c.attribut_nom]), "name_key les distingue");
    assert_eq!(t.nodes_with_loose_name("DefaultValue", &[c.attribut_nom], x.c_py), vec![x.constant, x.param_dv, x.read_dv]);
    assert_eq!(t.nodes_with_loose_name("DefaultValue", &[c.attribut_nom], c.a_py), Vec::<NodeId>::new());
    // les noms de c.py dans l'ordre du texte (le littéral n'a pas de nom : absent ; le calque c.py porte son nom)
    let ordered = t.named_in_order(x.c_py, &[c.attribut_nom]);
    assert_eq!(ordered.iter().map(|&(node, _, _)| node).collect::<Vec<_>>(), vec![x.constant, x.param_dv, x.read_dv]);
    let view = archive(t, "t11_97_tuteurs.rkyv");
    assert_eq!(view.named_in_order(x.c_py, &[c.attribut_nom]), ordered);
    assert_eq!(view.body_window_keys(c.f_def, x.corps, 1, &fixed), t.body_window_keys(c.f_def, x.corps, 1, &fixed));
    assert_eq!(view.nodes_with_loose_name("default_VALUE", &[c.attribut_nom], x.c_py), vec![x.constant, x.param_dv, x.read_dv]);
}

// ═══════════════════════════════ T11.98 — D170 : le spectre des tests, les tests qui atteignent ═══════════════════════════════

#[test]
fn t11_98_spectrum_and_reachers() {
    let mut x = tutors();
    let c = &x.c;
    let scores = c.t.spectrum_scores(&[x.g_fn, x.h_fn, c.f_def], x.execute, &[x.test_a]);
    let summary: Vec<(NodeId, u32, u32, i32)> = scores.iter().map(|s| (s.node, s.failed, s.passed, (s.ochiai * 1000.0).round() as i32)).collect();
    assert_eq!(summary, vec![(x.h_fn, 1, 0, 1000), (x.g_fn, 1, 1, 707), (c.f_def, 0, 0, 0)]);
    assert!(c.t.spectrum_scores(&[x.g_fn], x.execute, &[]).iter().all(|s| s.ochiai == 0.0), "aucun rouge : aucun score");
    // reachers : f est appelée depuis a.py, b.py et g ; g depuis test_a
    let reached = c.t.reachers(c.f_def, x.appelle, 3, None);
    assert_eq!(reached, vec![(c.a_py, 1), (c.b_py, 1), (x.g_fn, 1), (x.test_a, 2)]);
    assert_eq!(c.t.reachers(c.f_def, x.appelle, 3, Some(x.test_a)), vec![(x.test_a, 2)]);
    assert_eq!(c.t.reachers(c.f_def, x.appelle, 1, Some(x.test_a)), vec![]);
    let view = archive(&c.t, "t11_98_tuteurs.rkyv");
    assert_eq!(view.reachers(c.f_def, x.appelle, 3, None), reached);
    assert_eq!(view.spectrum_scores(&[x.g_fn, x.h_fn, c.f_def], x.execute, &[x.test_a]), scores);
    // la couverture écrite par la tâche, dans sa version : test_b exécute aussi h
    let t = &mut x.c.t;
    let v = t.open_version(None).unwrap();
    t.version_accumulate(v, x.test_b, x.execute, x.h_fn, 1).unwrap();
    let in_version = t.version_spectrum_scores(v, &[x.h_fn], x.execute, &[x.test_a]).unwrap();
    assert_eq!((in_version[0].failed, in_version[0].passed, (in_version[0].ochiai * 1000.0).round() as i32), (1, 1, 707));
    let av = view.open_version(None).unwrap();
    view.version_accumulate(av, x.test_b, x.execute, x.h_fn, 1).unwrap();
    assert_eq!(view.version_spectrum_scores(av, &[x.h_fn], x.execute, &[x.test_a]).unwrap(), in_version);
    let _ = (x.appel_in_test, x.test_b);
}

// ═══════════════════════════════ T11.99 — D171 : la clé des écritures d'une version ═══════════════════════════════

#[test]
fn t11_99_version_write_key() {
    let mut x = tutors();
    let c = &mut x.c;
    let t = &mut c.t;
    let empty = t.open_version(Some(c.a_py)).unwrap();
    let (empty_key, empty_writes) = t.version_write_key(empty).unwrap();
    assert_eq!(empty_writes, 0);
    // deux essais qui écrivent la même chose (un appel neuf f(x), le texte « 1 » d'un littéral neuf), dans deux versions ouvertes ensemble
    let write = |t: &mut Takalaya, v, argument: NodeId, commit: bool| {
        let appel = t.version_occurrence_in(v, c.a_py, c.appel_type, &[(c.fonction_role, c.f_def), (c.argument_1, argument)]).unwrap();
        if commit {
            t.commit_version(v).unwrap();
        }
        let literal = t.version_occurrence_in(v, c.a_py, c.nom_type, &[(c.contexte, c.lecture)]).unwrap();
        t.version_set_text(v, literal, "1").unwrap();
        appel
    };
    let first = t.open_version(Some(c.a_py)).unwrap();
    let second = t.open_version(Some(c.a_py)).unwrap();
    let third = t.open_version(Some(c.a_py)).unwrap();
    let appel_1 = write(t, first, c.arguments[0], false);
    let appel_2 = write(t, second, c.arguments[0], true);
    write(t, third, c.arguments[1], false);
    assert_ne!(appel_1, appel_2, "deux ids neufs différents");
    let (key_1, writes_1) = t.version_write_key(first).unwrap();
    assert!(writes_1 > 0);
    assert_eq!(t.version_write_key(second).unwrap(), (key_1, writes_1), "mêmes écritures, ids neufs et commit différents : même clé");
    assert_ne!(t.version_write_key(third).unwrap().0, key_1, "un autre argument : une autre clé");
    assert_ne!(key_1, empty_key);
    // un texte différent change la clé
    let fourth = t.open_version(Some(c.a_py)).unwrap();
    write(t, fourth, c.arguments[0], false);
    let literal = t.version_occurrence_in(fourth, c.a_py, c.nom_type, &[(c.contexte, c.lecture)]).unwrap();
    t.version_set_text(fourth, literal, "2").unwrap();
    assert_ne!(t.version_write_key(fourth).unwrap().0, key_1);
    // la version d'archive : la même règle
    let view = archive(t, "t11_99_tuteurs.rkyv");
    let (a1, a2) = (view.open_version(Some(c.a_py)).unwrap(), view.open_version(Some(c.a_py)).unwrap());
    for av in [a1, a2] {
        view.version_occurrence_in(av, c.a_py, c.appel_type, &[(c.fonction_role, c.f_def), (c.argument_1, c.arguments[0])]).unwrap();
    }
    assert_eq!(view.version_write_key(a1).unwrap(), view.version_write_key(a2).unwrap());
    assert_eq!(view.version_write_key(view.open_version(None).unwrap()).unwrap().1, 0);
}

// ═══════════════════════════════ T11.100 — D172, D173 : les valeurs d'une relation, les valeurs rattachées ═══════════════════════════════

#[test]
fn t11_100_relation_values_and_attached_values() {
    let x = tutors();
    let c = &x.c;
    let (parent_type, enfant, pere, pays, cleo, anti, egypte, event) = x.prose;
    let rules = [EventRule { head: parent_type, subject_roles: vec![enfant], object_roles: vec![pere] }];
    let values = c.t.relation_values(&[cleo], &[pays], &rules, None);
    let summary: Vec<(NodeId, NodeId, NodeId, NodeId, u32, Vec<NodeId>)> = values.iter().map(|(v, p)| (v.value, v.subject, v.event, v.role, v.count, p.clone())).collect();
    assert_eq!(summary, vec![(egypte, cleo, 0, pays, 3, vec![]), (anti, cleo, event, pere, 2, vec![c.b_py])]);
    // le père n'est pas un sujet de la règle : rien depuis antiochus
    assert_eq!(c.t.relation_values(&[anti], &[], &rules, None), vec![]);
    let view = archive(&c.t, "t11_100_tuteurs.rkyv");
    assert_eq!(view.relation_values(&[cleo], &[pays], &rules, None), values);
    // D173 : depuis cleopatra : le lien de profil et l'autre partie de l'événement ; depuis egypt : le lien entrant
    let attached = c.t.attached_values(&[cleo, egypte], None, None);
    assert_eq!(attached, vec![(cleo, pays, egypte, 3), (cleo, event, anti, 2), (egypte, pays, cleo, 3)]);
    assert_eq!(c.t.attached_values(&[cleo], Some(&[pere]), None), vec![(cleo, event, anti, 2)]);
    assert_eq!(view.attached_values(&[cleo, egypte], None, None), attached);
}

// ═══════════════════════════════ T11.101 — D174 : le parent de place par lots, sur l'archive ═══════════════════════════════

#[test]
fn t11_101_structure_parents_on_the_archive() {
    let x = tutors();
    let t = &x.c.t;
    let every: Vec<NodeId> = (1..t.allocated()).collect();
    let loaded = t.structure_parents(&every);
    assert_eq!(loaded, every.iter().map(|&node_id| t.structure_parent(node_id)).collect::<Vec<_>>());
    let view = archive(t, "t11_101_tuteurs.rkyv");
    assert_eq!(view.structure_parents(&every), loaded, "l'archive rend les mêmes parents que la base");
    let read_line = every.iter().position(|&node_id| node_id == x.x_read).unwrap();
    let corps_1 = x.c.corps_1;
    assert_eq!(loaded[read_line], Some((x.c.f_def, corps_1)));
    let argument_line = every.iter().position(|&node_id| node_id == x.c.arguments[0]).unwrap();
    assert_eq!(loaded[argument_line], Some((x.c.appels[0], x.c.argument_1)));
    let av = view.open_version(None).unwrap();
    assert_eq!(view.version_structure_parents(av, &every).unwrap(), loaded);
    let _ = (x.alias_g, x.test_b);
}

// ═══════════════════════════════ T11.102 — les mesures sur les vraies bases (ignoré) ═══════════════════════════════

/// best — le meilleur de `rounds` tours (µs).
fn best<T>(rounds: usize, mut run: impl FnMut() -> T) -> (f64, T) {
    let mut fastest = f64::MAX;
    let mut last = None;
    for _ in 0..rounds {
        let start = Instant::now();
        let value = run();
        fastest = fastest.min(start.elapsed().as_secs_f64() * 1e6);
        last = Some(value);
    }
    (fastest, last.unwrap())
}

#[test]
#[ignore]
fn t11_102_measures_on_code_cortex_and_2wiki() {
    let bases = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../poc/data/takalaya");
    let view = ArchivedView::open(&bases.join("code-cortex.rkyv")).unwrap();
    // les entrées du schéma par leur nom, parmi les membres des natures `rôle` et `type` (le schéma n'est pas nommé dans la langue des textes)
    let entry = |nature: &str, name: &str| view.members(view.vocabulary_id(nature).unwrap()).into_iter().find(|&node_id| view.name(node_id) == Some(name)).unwrap_or_else(|| panic!("{nature} {name}"));
    let rkyv_role = |name: &str| entry("rôle", name);
    let rkyv_type = |name: &str| entry("type", name);
    let (appelle, reference, contexte, attribut_nom, fonction_role, corps) = (rkyv_role("appelle"), rkyv_role("référence"), rkyv_role("attribut:contexte"), rkyv_role("attribut:nom"), rkyv_role("fonction"), rkyv_role("corps"));
    let (fonction_type, fichier_type) = (rkyv_type("fonction"), rkyv_type("fichier"));
    let stats = view.families().stats;
    let lecture = view.id("lecture").unwrap();
    let all: Vec<NodeId> = (1..view.allocated()).collect();
    let functions: Vec<NodeId> = all.iter().copied().filter(|&node_id| view.calque_type(node_id) == Some(fonction_type)).collect();
    let files: Vec<NodeId> = all.iter().copied().filter(|&node_id| view.calque_type(node_id) == Some(fichier_type)).collect();
    println!("code-cortex : {} ids, {} fonctions, {} fichiers", all.len(), functions.len(), files.len());
    // D160 : la fonction la plus appelée
    let (target, linked) = functions.iter().map(|&f| (f, view.sources_in_family(f, stats, appelle).len())).max_by_key(|&(f, n)| (n, std::cmp::Reverse(f))).unwrap();
    let (micros, callers) = best(7, || view.callers(target, appelle));
    println!("D160 callers({} « {} », appelle) : {} appelants (sources_in_family : {linked}) en {micros:.0} µs ; par la partie `fonction` : {}", target, view.name(target).unwrap_or("?"), callers.len(), view.callers(target, fonction_role).len());
    // D161 : le texte de 2 000 fonctions
    let sample: Vec<NodeId> = functions.iter().copied().take(2000).collect();
    let (micros, texts) = best(5, || sample.iter().map(|&f| view.source_of(f).map(|text| text.len()).unwrap_or(0)).sum::<usize>());
    println!("D161 source_of de {} fonctions : {texts} octets en {micros:.0} µs ; source(f) = {:?}", sample.len(), view.source(target).map(str::len));
    // D165, D166 : les usages des noms de la fonction cible, les noms jamais lus de toutes les fonctions
    let query = UsesQuery { reference_role: reference, context_role: contexte, ..Default::default() };
    let scope: Vec<NodeId> = view.visible_names(target, &[]).into_iter().filter(|&(_, _, scope)| scope == target).map(|(_, node_id, _)| node_id).collect();
    let (micros, uses) = best(7, || view.name_uses(&scope, &query));
    println!("D165 name_uses des {} noms de « {} » : {} usages en {micros:.0} µs", scope.len(), view.name(target).unwrap_or("?"), uses.len());
    let start = Instant::now();
    let (mut unread, mut symbols_seen) = (0usize, 0usize);
    let mut examples: Vec<String> = Vec::new();
    for &f in &functions {
        let dead = view.unread_names(f, &query, &[lecture]);
        symbols_seen += view.visible_names(f, &[]).into_iter().filter(|&(_, _, scope)| scope == f).count();
        if examples.len() < 5 && !dead.is_empty() {
            examples.push(format!("{}::{:?}", view.name(f).unwrap_or("?"), dead.iter().map(|(name, _, n)| format!("{name}×{n}")).collect::<Vec<_>>()));
        }
        unread += dead.len();
    }
    println!("D166 unread_names sur {} fonctions : {unread} noms jamais lus sur {symbols_seen} noms propres, en {:.0} ms ; exemples {examples:?}", functions.len(), start.elapsed().as_secs_f64() * 1e3);
    // D164 : la tranche (comptée, rôle) la plus longue de la base : les 5 plus forts contre la tranche entière triée
    let mut widest: (NodeId, NodeId, usize) = (0, 0, 0);
    for &node_id in &all {
        let mut per_role: std::collections::HashMap<NodeId, usize> = std::collections::HashMap::new();
        for (family, role, _, _) in takalaya::layer::Read::edges_out(&view, node_id) {
            if family == stats {
                *per_role.entry(role).or_insert(0) += 1;
            }
        }
        if let Some((&role, &n)) = per_role.iter().max_by_key(|&(&role, &n)| (n, std::cmp::Reverse(role)))
            && n > widest.2
        {
            widest = (node_id, role, n);
        }
    }
    let (micros, top) = best(7, || view.links_top(widest.0, stats, widest.1, Some(5)));
    let (micros_all, _) = best(7, || {
        let mut links = view.links_in_family(widest.0, stats, widest.1);
        links.sort_unstable_by_key(|&(node_id, count)| (std::cmp::Reverse(count), node_id));
        links.truncate(5);
        links
    });
    println!("D164 links_top(« {} », {}, 5) sur une tranche de {} liens : {:?} en {micros:.1} µs (tri complet : {micros_all:.1} µs)", view.name(widest.0).unwrap_or("?"), view.name(widest.1).unwrap_or("?"), widest.2, top.iter().map(|&(node_id, count)| (view.name(node_id).unwrap_or("?").to_string(), count)).collect::<Vec<_>>());
    // D164, le cas de C0 : un contexte d'ordre 0 à 9 994 liens `suivi_de` (base chargée, comptes pseudo-aléatoires)
    let mut big = Takalaya::new("en", FAMILIES);
    let schema = big.declare_schema("schéma:succession").unwrap();
    big.declare_role(schema, "suivi_de").unwrap();
    let suivi_de = big.resolve_name_as("vocabulaire", "suivi_de", schema, ROLE).unwrap();
    let context = big.intern("contexte ordre 0").unwrap();
    let mut seed: u64 = 20261103;
    for k in 0..9_994u32 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let method = big.intern(&format!("m{k}")).unwrap();
        big.accumulate(context, suivi_de, method, 1 + ((seed >> 33) % 5000) as u32).unwrap();
    }
    let (micros, top) = best(15, || big.links_top(context, FAMILIES.stats, suivi_de, Some(5)));
    let (micros_all, sorted) = best(15, || {
        let mut links = big.links_in_family(context, FAMILIES.stats, suivi_de);
        links.sort_unstable_by_key(|&(node_id, count)| (std::cmp::Reverse(count), node_id));
        links
    });
    assert_eq!(top, sorted[..5].to_vec());
    println!("D164 (C0) links_top(contexte, suivi_de, 5) sur 9 994 liens : {micros:.0} µs ; links_in_family + tri complet : {micros_all:.0} µs");
    // D168 : les fenêtres de deux instructions de tous les corps de fonction, les doublons de forme
    let fixed = [contexte];
    let start = Instant::now();
    let mut windows: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for &f in &functions {
        for key in view.body_window_keys(f, corps, 2, &fixed).1 {
            *windows.entry(key).or_insert(0) += 1;
        }
    }
    let total: usize = windows.values().sum();
    let repeated: usize = windows.values().filter(|&&n| n > 1).sum();
    println!("D168 body_window_keys(2) sur {} fonctions : {total} fenêtres, {} formes, {repeated} fenêtres d'une forme vue au moins deux fois, en {:.0} ms", functions.len(), windows.len(), start.elapsed().as_secs_f64() * 1e3);
    // D169 : la clé souple sur un fichier
    let file = *files.iter().max_by_key(|&&file| view.source(file).map(str::len).unwrap_or(0)).unwrap();
    let (micros, named) = best(3, || view.named_in_order(file, &[attribut_nom]));
    let (micros_loose, loose) = best(3, || view.nodes_with_loose_name("ID", &[attribut_nom], file));
    println!("D169 named_in_order du plus gros fichier « {} » : {} noms en {micros:.0} µs ; nodes_with_loose_name(\"ID\") : {} en {micros_loose:.0} µs", view.name(file).unwrap_or("?"), named.len(), loose.len());
    // D170 : reachers de la fonction cible, à trois crans
    let (micros, reached) = best(5, || view.reachers(target, appelle, 3, None));
    println!("D170 reachers(cible, appelle, 3) : {} calques ({} au cran 1) en {micros:.0} µs", reached.len(), reached.iter().filter(|&&(_, crank)| crank == 1).count());
    // D174 : les parents de 2 000 nœuds
    let nodes: Vec<NodeId> = all.iter().copied().step_by(all.len() / 2000).take(2000).collect();
    let (micros, parents) = best(5, || view.structure_parents(&nodes));
    println!("D174 structure_parents de {} nœuds : {} avec parent en {micros:.0} µs", nodes.len(), parents.iter().filter(|p| p.is_some()).count());
    // D172, D173 : 2Wiki
    let wiki = ArchivedView::open(&bases.join("2wiki-contextes.rkyv")).unwrap();
    let vocabulary = |name: &str| wiki.vocabulary_id("rôle").and_then(|nature| wiki.members(nature).into_iter().find(|&node_id| wiki.name(node_id) == Some(name))).or_else(|| wiki.vocabulary_id(name));
    let (pere, enfant, parent) = (vocabulary("pere"), vocabulary("enfant"), wiki.id("parent"));
    if let (Some(pere), Some(enfant), Some(parent)) = (pere, enfant, parent) {
        let subjects: Vec<NodeId> = ["cleopatra iv", "lothar späth", "christopher nolan"].iter().filter_map(|name| wiki.id(name)).collect();
        let rules = [EventRule { head: parent, subject_roles: vec![enfant], object_roles: vec![pere] }];
        let (micros, values) = best(7, || wiki.relation_values(&subjects, &[], &rules, Some(2000)));
        println!("D172 relation_values({} sujets, father) : {:?} en {micros:.0} µs", subjects.len(), values.iter().map(|(v, p)| (wiki.name(v.value).unwrap_or("?").to_string(), v.count, p.len())).collect::<Vec<_>>());
        let (micros, attached) = best(7, || wiki.attached_values(&subjects, None, Some(400)));
        println!("D173 attached_values({} sujets) : {} valeurs en {micros:.0} µs", subjects.len(), attached.len());
    } else {
        println!("D172 : rôles pere / enfant ou tête parent absents de 2wiki-contextes ({pere:?}, {enfant:?}, {parent:?})");
    }
}

// ═══════════════════════════════ T11.103 — D175 : `FLAG_NEW` d'une version sans ids propres ═══════════════════════════════

#[test]
fn t11_103_flag_new_in_a_version_without_own_ids() {
    use takalaya::lines::{LinesQuery, FLAG_NEW, F_FLAGS};
    let mut x = tutors();
    let c = &mut x.c;
    let t = &mut c.t;
    let v = t.open_version(Some(c.a_py)).unwrap();
    let first = t.version_occurrence_in(v, c.a_py, c.appel_type, &[(c.fonction_role, c.f_def), (c.argument_1, c.arguments[0])]).unwrap();
    let second = t.version_occurrence_in(v, c.a_py, c.nom_type, &[(c.contexte, c.lecture)]).unwrap();
    let lines = t.version_node_lines(v, &[first, second, c.f_def, c.x_word], &LinesQuery::default()).unwrap();
    let flags: Vec<bool> = (0..4).map(|k| lines.line(k)[F_FLAGS] & FLAG_NEW != 0).collect();
    assert_eq!(flags, vec![true, true, false, false], "les deux occurrences neuves sont neuves, f et la notion x non");
}

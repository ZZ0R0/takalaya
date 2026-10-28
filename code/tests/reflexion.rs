//! Étape 11, pas 15 (D109 à D115) : les APIs de l'environnement de réflexion récursive (Cortex `docs/PLAN-REFLEXION.md` §10.10) —
//! T11.50 à T11.58. Les tests jouent l'environnement : une tâche modifie un petit fichier Python dans une version, lit ce qu'elle a écrit,
//! revient en arrière, écrit ses faits dans le calque de la tâche.
#[path = "common/profile.rs"]
mod profile;
use profile::FAMILIES;
use takalaya::reserved::*;
use takalaya::schema::SchemaError;
use takalaya::{NodeId, Takalaya, TakalayaError};

/// Un schéma de test : ses types et ses rôles par leur nom, déclarés à la demande.
struct Schema {
    id: NodeId,
}

impl Schema {
    fn new(t: &mut Takalaya, name: &str) -> Schema {
        Schema { id: t.declare_schema(name).unwrap() }
    }
    fn ty(&self, t: &mut Takalaya, name: &str) -> NodeId {
        t.declare_type(self.id, name).unwrap()
    }
    fn role(&self, t: &mut Takalaya, name: &str) -> NodeId {
        t.declare_role(self.id, name).unwrap()
    }
}

/// Le gabarit d'un type : la règle `rendu` (D87), la notion du gabarit internée.
fn template(t: &mut Takalaya, type_node_id: NodeId, text: &str) {
    let notion = t.intern(text).unwrap();
    t.write_rule(type_node_id, &takalaya::schema::RuleSpec::new(RENDU).value(notion)).unwrap();
}

const SOURCE: &str = "def double(x):\n    return x\n\ndef quadruple(x):\n    return double(double(x))\n";

/// Le petit projet du cas de PLAN-REFLEXION §10.1, écrit comme l'analyseur de Cortex l'écrit : un fichier, deux fonctions, des
/// occurrences avec leur étendue, les liens de structure des calques (`corps#k`, `paramètre#k`, `nom`) et un renvoi (`référence`).
struct Projet {
    t: Takalaya,
    python: NodeId,
    file: NodeId,
    double: NodeId,
    quadruple: NodeId,
    /// `return double(double(x))`, l'appel extérieur, l'appel intérieur, le nom `double` de l'appel intérieur, la lecture de `x`
    returned: NodeId,
    outer: NodeId,
    inner: NodeId,
    inner_name: NodeId,
    read_x: NodeId,
    param_x: NodeId,
    types: Vec<(&'static str, NodeId)>,
    roles: Vec<(String, NodeId)>,
}

impl Projet {
    fn ty(&self, name: &str) -> NodeId {
        self.types.iter().find(|(type_name, _)| *type_name == name).unwrap().1
    }
    fn role(&self, name: &str) -> NodeId {
        self.roles.iter().find(|(role_name, _)| role_name == name).unwrap().1
    }
    fn word(&mut self, text: &str) -> NodeId {
        self.t.intern(text).unwrap()
    }
}

fn projet() -> Projet {
    let mut t = Takalaya::new("en", FAMILIES);
    let python = Schema::new(&mut t, "schéma:python");
    let mut types = Vec::new();
    for name in ["fichier", "fonction", "paramètre", "nom", "renvoi", "appel", "littéral", "argument_nommé"] {
        types.push((name, python.ty(&mut t, name)));
    }
    let mut roles = Vec::new();
    for name in ["corps", "nom", "paramètre", "valeur", "fonction", "argument", "mot_clé", "référence", "attribut:nom", "attribut:contexte", "attribut:texte"] {
        roles.push((name.to_string(), python.role(&mut t, name)));
    }
    for (name, rank) in [("corps", 1), ("corps", 2), ("corps", 3), ("paramètre", 1), ("paramètre", 2), ("argument", 1), ("mot_clé", 1)] {
        let general = roles.iter().find(|(role_name, _)| role_name == name).unwrap().1;
        roles.push((format!("{name}#{rank}"), t.ranked_role(general, rank).unwrap()));
    }
    let mut p = Projet { t, python: python.id, file: 0, double: 0, quadruple: 0, returned: 0, outer: 0, inner: 0, inner_name: 0, read_x: 0, param_x: 0, types, roles };
    let ty = |name: &str| p.ty(name);
    let (fichier, fonction, parametre, nom, renvoi, appel, litteral, argument_nomme) =
        (ty("fichier"), ty("fonction"), ty("paramètre"), ty("nom"), ty("renvoi"), ty("appel"), ty("littéral"), ty("argument_nommé"));
    let r = |name: &str| p.role(name);
    let (r_corps1, r_corps2, r_nom, r_param1, r_valeur, r_fonction, r_arg1, r_reference, r_attr_nom, r_contexte) = (
        r("corps#1"), r("corps#2"), r("nom"), r("paramètre#1"), r("valeur"), r("fonction"), r("argument#1"), r("référence"), r("attribut:nom"),
        r("attribut:contexte"),
    );
    let t = &mut p.t;
    template(t, fichier, "{corps*}");
    template(t, fonction, "{@4}{?←}\\N{;}\\ndef {nom}({paramètre*, }):{corps/    }");
    template(t, parametre, "{nom}");
    template(t, nom, "{attribut:nom}");
    template(t, renvoi, "\\nreturn[ {valeur}]");
    template(t, appel, "{fonction}({argument*, }[, {mot_clé*, }])");
    template(t, litteral, "{attribut:texte}");
    template(t, argument_nomme, "{attribut:nom}={valeur}");
    // les règles de structure, comme `vers_v3` les écrit (D82) : les rôles ordonnés, « une au plus », les cibles (`vers`) ; `référence`
    // est un renvoi : aucune règle ne le vise
    let r_corps = p.role("corps");
    let (r_param, r_argument, r_mot_cle, r_texte) = (p.role("paramètre"), p.role("argument"), p.role("mot_clé"), p.role("attribut:texte"));
    let t = &mut p.t;
    let (ordonne, accepte, vers) = (ORDONNE, ACCEPTE, VERS);
    for (ty, role) in [(fichier, r_corps), (fonction, r_corps), (fonction, r_param), (appel, r_argument), (appel, r_mot_cle)] {
        t.add_rule(ty, ordonne, role).unwrap();
    }
    for (ty, role) in [
        (fonction, r_nom), (parametre, r_nom), (nom, r_attr_nom), (nom, r_contexte), (renvoi, r_valeur), (appel, r_fonction), (litteral, r_texte),
        (argument_nomme, r_attr_nom), (argument_nomme, r_valeur),
    ] {
        t.write_rule(ty, &takalaya::schema::RuleSpec::new(accepte).target(role).at_most(1)).unwrap();
    }
    t.add_rule(r_param, vers, parametre).unwrap();
    t.add_rule(r_mot_cle, vers, argument_nomme).unwrap();
    let file = t.create_calque(None, fichier, "b.py").unwrap();
    t.set_source(file, SOURCE).unwrap();
    t.set_span(file, file, 0, SOURCE.len() as u32).unwrap();
    let at = |text: &str| SOURCE.find(text).unwrap() as u32;
    let double = t.create_calque(Some(file), fonction, "double").unwrap();
    t.set_span(double, file, 0, at("\n\ndef quadruple")).unwrap();
    let quadruple = t.create_calque(Some(file), fonction, "quadruple").unwrap();
    t.set_span(quadruple, file, at("def quadruple"), SOURCE.len() as u32 - 1).unwrap();
    let occurrence = |t: &mut Takalaya, calque: NodeId, name: &str, context: &str, start: u32| {
        let (word, ctx) = (t.intern(name).unwrap(), t.intern(context).unwrap());
        t.occurrence_in(calque, nom, &[(r_attr_nom, word), (r_contexte, ctx)], file, start, start + name.len() as u32).unwrap()
    };
    // double
    let name_double = occurrence(t, double, "double", "définition", 4);
    let name_x1 = occurrence(t, double, "x", "paramètre", 11);
    let param_x1 = t.occurrence_in(double, parametre, &[(r_nom, name_x1)], file, 11, 12).unwrap();
    let read_x1 = occurrence(t, double, "x", "lecture", at("return x") + 7);
    let return_x = t.occurrence_in(double, renvoi, &[(r_valeur, read_x1)], file, at("return x"), at("return x") + 8).unwrap();
    for (role, target) in [(r_nom, name_double), (r_param1, param_x1), (r_corps1, return_x)] {
        t.accumulate(double, role, target, 1).unwrap();
    }
    t.accumulate(read_x1, r_reference, param_x1, 1).unwrap();
    // quadruple : `return double(double(x))`
    let start_q = at("def quadruple");
    let name_quadruple = occurrence(t, quadruple, "quadruple", "définition", start_q + 4);
    let name_x2 = occurrence(t, quadruple, "x", "paramètre", start_q + 14);
    let param_x2 = t.occurrence_in(quadruple, parametre, &[(r_nom, name_x2)], file, start_q + 14, start_q + 15).unwrap();
    let start_return = at("return double");
    let start_outer = start_return + 7;
    let start_inner = start_outer + 7;
    let outer_name = occurrence(t, quadruple, "double", "lecture", start_outer);
    let inner_name = occurrence(t, quadruple, "double", "lecture", start_inner);
    let read_x2 = occurrence(t, quadruple, "x", "lecture", start_inner + 7);
    let inner = t.occurrence_in(quadruple, appel, &[(r_fonction, inner_name), (r_arg1, read_x2)], file, start_inner, start_inner + 9).unwrap();
    let outer = t.occurrence_in(quadruple, appel, &[(r_fonction, outer_name), (r_arg1, inner)], file, start_outer, start_outer + 17).unwrap();
    let returned = t.occurrence_in(quadruple, renvoi, &[(r_valeur, outer)], file, start_return, start_outer + 17).unwrap();
    for (role, target) in [(r_nom, name_quadruple), (r_param1, param_x2), (r_corps1, returned)] {
        t.accumulate(quadruple, role, target, 1).unwrap();
    }
    t.accumulate(read_x2, r_reference, param_x2, 1).unwrap();
    t.accumulate(file, r_corps1, double, 1).unwrap();
    t.accumulate(file, r_corps2, quadruple, 1).unwrap();
    let _ = (litteral, argument_nomme);
    assert_eq!(t.render_source(file, None).unwrap(), SOURCE);
    (p.file, p.double, p.quadruple, p.returned, p.outer, p.inner, p.inner_name, p.read_x, p.param_x) =
        (file, double, quadruple, returned, outer, inner, inner_name, read_x2, param_x2);
    p
}

/// Un appel neuf qui remplace l'appel intérieur `double(x)` : `double(y)` (une lecture neuve de `y` en argument).
fn new_inner_call(p: &mut Projet, v: u32, name: &str) -> (NodeId, NodeId) {
    let (nom, appel) = (p.ty("nom"), p.ty("appel"));
    let (r_attr_nom, r_contexte, r_fonction, r_arg1) = (p.role("attribut:nom"), p.role("attribut:contexte"), p.role("fonction"), p.role("argument#1"));
    let (word, lecture) = (p.word(name), p.word("lecture"));
    let (quadruple, inner_name) = (p.quadruple, p.inner_name);
    let read = p.t.version_occurrence_in(v, quadruple, nom, &[(r_attr_nom, word), (r_contexte, lecture)]).unwrap();
    let call = p.t.version_occurrence_in(v, quadruple, appel, &[(r_fonction, inner_name), (r_arg1, read)]).unwrap();
    (read, call)
}

// ═══════════════════════════════ T11.50 — lire un nœud à travers une version (D109) ═══════════════════════════════

/// T11.50 — ce qu'une version a écrit se lit comme la base : les liens comptés d'un calque (un `corps#3` lié, un `corps#1` délié), la
/// tête et le type d'un composé neuf, le parent, le type, le chemin et le nom d'un calque créé dans la version ; la base ne voit rien.
#[test]
fn t11_50_reading_a_node_through_a_version() {
    let mut p = projet();
    let (file, double, fonction, appel) = (p.file, p.double, p.ty("fonction"), p.ty("appel"));
    let (r_corps1, r_corps3) = (p.role("corps#1"), p.role("corps#3"));
    let v = p.t.open_version(Some(file)).unwrap();
    let triple = p.t.version_create_calque(v, file, fonction, "triple").unwrap();
    p.t.version_accumulate(v, file, r_corps3, triple, 1).unwrap();
    p.t.version_set(v, file, r_corps1, double, 0).unwrap();
    let (read_y, call) = new_inner_call(&mut p, v, "y");
    let t = &p.t;
    // les liens comptés du fichier
    let links = t.version_links_typed(v, file).unwrap();
    assert!(links.contains(&(r_corps3, triple, 1)));
    assert!(!links.iter().any(|&(role, target, _)| role == r_corps1 && target == double));
    assert!(t.links_typed(file).contains(&(r_corps1, double, 1)));
    assert!(!t.links_typed(file).iter().any(|&(_, target, _)| target == triple));
    // le calque neuf
    assert_eq!(t.version_calque_type(v, triple).unwrap(), Some(fonction));
    assert_eq!(t.version_calque_parent(v, triple).unwrap(), Some(file));
    assert_eq!(t.version_calque_path(v, triple).unwrap(), vec![triple, file]);
    assert_eq!(t.version_name(v, triple).unwrap().as_deref(), Some("triple"));
    assert!(t.version_is_calque(v, triple).unwrap());
    assert_eq!((t.calque_type(triple), t.calque_parent(triple), t.calque_path(triple), t.name(triple)), (None, None, vec![triple], None));
    // le composé neuf
    assert_eq!(t.version_head(v, call).unwrap(), Some(appel));
    assert!(t.version_is_compound(v, call).unwrap() && !t.is_compound(call));
    assert!(t.version_exists(v, call).unwrap());
    assert_eq!(t.version_calque_type(v, call).unwrap(), Some(appel));
    assert_eq!(t.version_calque_path(v, read_y).unwrap(), vec![read_y, p.quadruple, file]);
    // un nœud de la base garde son nom à travers la version
    assert_eq!(t.version_name(v, double).unwrap().as_deref(), Some("double"));
    // les renvois à travers la version : `référence` d'une lecture neuve
    let r_reference = p.role("référence");
    let mut p = p;
    p.t.version_accumulate(v, read_y, r_reference, p.param_x, 1).unwrap();
    let stats = FAMILIES.stats;
    assert_eq!(p.t.version_links_in_family(v, read_y, stats, r_reference).unwrap(), vec![(p.param_x, 1)]);
    let readers = p.t.version_sources_in_family(v, p.param_x, stats, r_reference).unwrap();
    assert!(readers.contains(&read_y) && readers.contains(&p.read_x));
    assert!(!p.t.sources_in_family(p.param_x, stats, r_reference).contains(&read_y));
    assert!(matches!(p.t.version_head(v + 7, call), Err(TakalayaError::NoVersion(_))));
}

// ═══════════════════════════════ T11.51 — le parent de structure (D110) ═══════════════════════════════

/// T11.51 — `structure_parent` sur la base et à travers une version : l'appel intérieur dans l'appel extérieur, l'appel dans le
/// `return`, le `return` dans la fonction (`corps#1`), la fonction dans le fichier ; un paramètre lu par un renvoi `référence` a pour
/// parent sa fonction, pas la lecture ; une notion (un mot) n'en a pas. Dans la version, l'appel intérieur remplacé : le neuf est dans
/// l'appel extérieur reconstruit (D78), la lecture neuve dans l'appel neuf, l'ancien n'a plus de parent.
#[test]
fn t11_51_the_structure_parent() {
    let mut p = projet();
    let r = |name: &str| p.role(name);
    let (r_arg1, r_valeur, r_corps1, r_corps2, r_param1, r_fonction) = (r("argument#1"), r("valeur"), r("corps#1"), r("corps#2"), r("paramètre#1"), r("fonction"));
    let (file, quadruple, returned, outer, inner, read_x, param_x, inner_name) =
        (p.file, p.quadruple, p.returned, p.outer, p.inner, p.read_x, p.param_x, p.inner_name);
    let t = &p.t;
    assert_eq!(t.structure_parent(inner), Some((outer, r_arg1)));
    assert_eq!(t.structure_parent(read_x), Some((inner, r_arg1)));
    assert_eq!(t.structure_parent(inner_name), Some((inner, r_fonction)));
    assert_eq!(t.structure_parent(outer), Some((returned, r_valeur)));
    assert_eq!(t.structure_parent(returned), Some((quadruple, r_corps1)));
    assert_eq!(t.structure_parent(param_x), Some((quadruple, r_param1)));
    assert_eq!(t.structure_parent(quadruple), Some((file, r_corps2)));
    assert_eq!(t.structure_parent(file), None);
    assert_eq!(t.structure_parent(t.id("x").unwrap()), None); // un mot : une valeur, pas un nœud de l'arbre
    // dans une version : l'appel intérieur remplacé par `double(y)`
    let v = p.t.open_version(Some(file)).unwrap();
    let (read_y, call) = new_inner_call(&mut p, v, "y");
    p.t.version_replace(v, inner, call).unwrap();
    let t = &p.t;
    assert_eq!(t.render_source(file, Some(v)).unwrap(), SOURCE.replace("double(double(x))", "double(double(y))"));
    let (new_outer, role) = t.version_structure_parent(v, call).unwrap().unwrap();
    assert_eq!(role, r_arg1);
    assert_ne!(new_outer, outer); // l'appel extérieur reconstruit (D78)
    assert_eq!(t.version_head(v, new_outer).unwrap(), Some(p.ty("appel")));
    assert_eq!(t.version_structure_parent(v, read_y).unwrap(), Some((call, r_arg1)));
    let (new_return, role) = t.version_structure_parent(v, new_outer).unwrap().unwrap();
    assert_eq!((t.version_structure_parent(v, new_return).unwrap(), role), (Some((quadruple, r_corps1)), r_valeur));
    assert_eq!(t.version_structure_parent(v, inner).unwrap(), None); // retiré : son parent ne le contient plus
    assert_eq!(t.version_structure_parent(v, inner_name).unwrap(), Some((call, r_fonction))); // partagé par l'ancien et le neuf
    // la base ne voit rien
    assert_eq!(t.structure_parent(inner), Some((outer, r_arg1)));
    assert_eq!(t.structure_parent(call), None);
}

// ═══════════════════════════════ T11.52 — revenir à une étape gardée (D111) ═══════════════════════════════

/// T11.52 — trois étapes gardées (l'appel intérieur remplacé, puis l'extérieur, puis une fonction neuve), une écriture ouverte :
/// `rewind_to(v, 1)` rend le texte de l'étape 1 ; les calques créés et les noms des étapes jetées sont oubliés (la fonction neuve ne
/// se résout plus, et `fold_into` ne la nomme pas) ; une étape au-delà est refusée.
#[test]
fn t11_52_rewind_to_a_kept_step() {
    let mut p = projet();
    let (file, inner, fonction, r_corps3) = (p.file, p.inner, p.ty("fonction"), p.role("corps#3"));
    let v = p.t.open_version(Some(file)).unwrap();
    assert_eq!(p.t.version_step_count(v).unwrap(), 0);
    // étape 1
    let (_, call_y) = new_inner_call(&mut p, v, "y");
    p.t.version_replace(v, inner, call_y).unwrap();
    p.t.commit_version(v).unwrap();
    let step1 = SOURCE.replace("double(double(x))", "double(double(y))");
    // étape 2 : l'appel `double(y)` remplacé par `double(z)`
    let (_, call_z) = new_inner_call(&mut p, v, "z");
    p.t.version_replace(v, call_y, call_z).unwrap();
    p.t.commit_version(v).unwrap();
    assert_eq!(p.t.render_source(file, Some(v)).unwrap(), SOURCE.replace("double(double(x))", "double(double(z))"));
    // étape 3 : une fonction neuve, nommée dans la version
    let triple = p.t.version_create_calque(v, file, fonction, "triple").unwrap();
    p.t.version_accumulate(v, file, r_corps3, triple, 1).unwrap();
    p.t.commit_version(v).unwrap();
    p.t.commit_version(v).unwrap(); // un ouvert vide n'ajoute pas d'étape
    assert_eq!(p.t.version_step_count(v).unwrap(), 3);
    assert_eq!(p.t.version_resolve_name(v, "triple", file).unwrap(), Some(triple));
    // une écriture ouverte
    let (_, call_w) = new_inner_call(&mut p, v, "w");
    p.t.version_replace(v, call_z, call_w).unwrap();
    // retour à l'étape 1
    p.t.rewind_to(v, 1).unwrap();
    assert_eq!(p.t.version_step_count(v).unwrap(), 1);
    assert_eq!(p.t.render_source(file, Some(v)).unwrap(), step1);
    assert_eq!(p.t.version_resolve_name(v, "triple", file).unwrap(), None);
    assert_eq!(p.t.version_calque_type(v, triple).unwrap(), None);
    assert!(matches!(p.t.rewind_to(v, 2), Err(TakalayaError::NoStep { step: 2, steps: 1, .. })));
    // rewind_to(v, nombre d'étapes) = rewind_version : l'ouvert seul
    let (_, call_q) = new_inner_call(&mut p, v, "q");
    p.t.version_replace(v, call_y, call_q).unwrap();
    p.t.rewind_to(v, 1).unwrap();
    assert_eq!(p.t.render_source(file, Some(v)).unwrap(), step1);
    p.t.rewind_to(v, 0).unwrap();
    assert_eq!(p.t.render_source(file, Some(v)).unwrap(), SOURCE);
    // la version, revenue à l'étape 1 puis versée : la base a le texte de l'étape 1, et pas `triple`
    let (_, call_y2) = new_inner_call(&mut p, v, "y");
    p.t.version_replace(v, inner, call_y2).unwrap();
    p.t.commit_version(v).unwrap();
    p.t.fold_into(v).unwrap();
    assert_eq!(p.t.source(file).unwrap(), step1);
    assert_eq!(p.t.resolve_name("triple", file), None);
    let _ = SchemaError::TooMany { head_type: 0, role: 0, at_most: 0, found: 0 };
    let _ = p.python;
}

// ═══════════════════════════════ T11.53 — les ids propres d'une version (D112) ═══════════════════════════════

/// Ce qu'une « tâche » laisse voir : le numéro de sa version, les ids qu'elle a créés, le texte rendu.
#[derive(Debug, PartialEq)]
struct Trace {
    version: u32,
    ids: Vec<NodeId>,
    text: String,
}

/// Une tâche jouée dans une version (à ids propres ou non) sur `b.py`, puis jetée : l'appel intérieur remplacé par `double(<mot>)`, une
/// fonction neuve `triple` liée en `corps#3`, une étape gardée chaque fois.
fn task(p: &mut Projet, own_ids: bool, word: &str) -> Trace {
    let (file, inner, fonction, r_corps3) = (p.file, p.inner, p.ty("fonction"), p.role("corps#3"));
    let v = p.t.open_version_with(Some(file), own_ids).unwrap();
    let (read, call) = new_inner_call(p, v, word);
    p.t.version_replace(v, inner, call).unwrap();
    p.t.commit_version(v).unwrap();
    let triple = p.t.version_create_calque(v, file, fonction, "triple").unwrap();
    p.t.version_accumulate(v, file, r_corps3, triple, 1).unwrap();
    p.t.commit_version(v).unwrap();
    let (outer, _) = p.t.version_structure_parent(v, call).unwrap().unwrap();
    let text = p.t.render_source(file, Some(v)).unwrap();
    p.t.drop_version(v).unwrap();
    Trace { version: v, ids: vec![read, call, outer, triple], text }
}

/// T11.53 — une version à ids propres : la même tâche rend les mêmes ids et le même numéro de version, jouée seule ou après d'autres dans
/// la même façade, sans recharger la base ; une version ordinaire non. Deux versions ouvertes ensemble ont deux plages ; un nœud d'une
/// étape jetée n'existe plus ; `fold_into_ids` renumérote dans la base (le texte, les étendues, le nom d'un calque créé, l'octet de
/// naissance d'une occurrence) ; deux versions versées l'une après l'autre gardent leurs occurrences distinctes ; 127 places.
#[test]
fn t11_53_own_ids_of_a_version() {
    use takalaya::version::{is_version_local, VERSION_IDS_BASE, VERSION_IDS_WIDTH, VERSION_ID_SLOTS};
    // 1. la même tâche, seule (une façade neuve) et après une autre
    let mut alone = projet();
    let first = task(&mut alone, true, "y");
    assert!(first.ids.iter().all(|&id| is_version_local(id) && id < VERSION_IDS_BASE + VERSION_IDS_WIDTH));
    assert!(first.text.contains("return double(double(y))\n\ndef ():")); // `triple` sans lien `nom` : son nom s'écrit vide (T11.33)
    let mut busy = projet();
    let _other = task(&mut busy, true, "mot_neuf_de_b");
    assert_eq!(task(&mut busy, true, "y"), first);
    let allocated = busy.t.allocated();
    assert_eq!(task(&mut busy, true, "y"), first);
    assert_eq!(busy.t.allocated(), allocated, "la tâche rejouée n'a rien pris à la base (ses mots y sont déjà)");
    // une version ordinaire prend les ids de la base : rejouée, d'autres ids
    let mut ordinary = projet();
    let one = task(&mut ordinary, false, "y");
    let two = task(&mut ordinary, false, "y");
    assert_ne!(one.ids, two.ids);
    assert_eq!((one.version, two.version), (0, 0)); // D112 : le numéro d'une version jetée est redonné
    // 2. deux versions ouvertes ensemble : deux plages ; un nœud de l'une n'existe pas dans l'autre
    let mut p = projet();
    let (file, inner) = (p.file, p.inner);
    let tasks_version = p.t.open_version_with(None, true).unwrap();
    let code_version = p.t.open_version_with(Some(file), true).unwrap();
    assert_eq!((tasks_version, code_version), (0, 1));
    let (read_a, _) = new_inner_call(&mut p, tasks_version, "a");
    let (read_b, call_b) = new_inner_call(&mut p, code_version, "b");
    assert_eq!(read_a / VERSION_IDS_WIDTH, VERSION_IDS_BASE / VERSION_IDS_WIDTH);
    assert_eq!(read_b / VERSION_IDS_WIDTH, VERSION_IDS_BASE / VERSION_IDS_WIDTH + 1);
    assert!(!p.t.version_exists(code_version, read_a).unwrap() && !p.t.is_compound(read_b));
    // 3. une étape jetée : ses nœuds n'existent plus ; les ids ne sont pas redonnés dans la version
    p.t.version_replace(code_version, inner, call_b).unwrap();
    p.t.commit_version(code_version).unwrap();
    let (read_c, call_c) = new_inner_call(&mut p, code_version, "c");
    p.t.rewind_to(code_version, 1).unwrap();
    assert!(!p.t.version_exists(code_version, read_c).unwrap() && !p.t.version_exists(code_version, call_c).unwrap());
    let (read_d, call_d) = new_inner_call(&mut p, code_version, "d");
    assert!(read_d > call_c);
    // 4. fold_into_ids : `double(double(d))`, une fonction neuve ; tout est renuméroté dans la base
    p.t.version_replace(code_version, call_b, call_d).unwrap();
    let (fonction, r_corps3) = (p.ty("fonction"), p.role("corps#3"));
    let triple = p.t.version_create_calque(code_version, file, fonction, "triple").unwrap();
    p.t.version_accumulate(code_version, file, r_corps3, triple, 1).unwrap();
    let expected = p.t.render_source(file, Some(code_version)).unwrap();
    let before = p.t.allocated();
    let (merged, table) = p.t.fold_into_ids(code_version).unwrap();
    assert_eq!(merged, 0);
    let base_id = |local: NodeId| table.iter().find(|&&(from, _)| from == local).map(|&(_, to)| to).unwrap();
    assert!(table.iter().all(|&(from, to)| is_version_local(from) && !is_version_local(to) && to >= before));
    assert_eq!(p.t.source(file).unwrap(), expected);
    let text_of = |t: &Takalaya, node: NodeId| {
        let (_, start, end) = t.span(node).unwrap();
        t.source(file).unwrap()[start as usize..end as usize].to_string()
    };
    assert_eq!(text_of(&p.t, base_id(call_d)), "double(d)");
    assert_eq!(text_of(&p.t, base_id(read_d)), "d");
    assert_eq!(p.t.resolve_name("triple", file), Some(base_id(triple)));
    assert_eq!(p.t.calque_parent(base_id(triple)), Some(file));
    assert_eq!(p.t.structure_parent(base_id(read_d)), Some((base_id(call_d), p.role("argument#1"))));
    let octet = p.t.part(base_id(read_d), OCTET).unwrap();
    let birth = p.t.numeric(octet).unwrap();
    assert!(birth < 0.0 && -birth < f64::from(VERSION_IDS_BASE)); // l'octet de naissance renuméroté : un id de la base
    assert!(!p.t.is_compound(call_d)); // l'id de la version ne vaut rien dans la base
    // 5. deux versions versées l'une après l'autre, même place, même occurrence neuve : deux nœuds
    p.t.drop_version(tasks_version).unwrap();
    let quadruple = p.quadruple;
    let (nom, r_attr_nom, r_contexte) = (p.ty("nom"), p.role("attribut:nom"), p.role("attribut:contexte"));
    let (word, lecture) = (p.word("e"), p.word("lecture"));
    let mut folded = Vec::new();
    for _ in 0..2 {
        let v = p.t.open_version_with(Some(file), true).unwrap();
        let e = p.t.version_occurrence_in(v, quadruple, nom, &[(r_attr_nom, word), (r_contexte, lecture)]).unwrap();
        let (_, table) = p.t.fold_into_ids(v).unwrap();
        folded.push((e, table.iter().find(|&&(from, _)| from == e).unwrap().1));
    }
    assert_eq!(folded[0].0, folded[1].0); // la même place, le même id de version
    assert_ne!(folded[0].1, folded[1].1); // deux nœuds dans la base
    // 6. 127 places
    let open: Vec<u32> = (0..VERSION_ID_SLOTS).map(|_| p.t.open_version_with(None, true).unwrap()).collect();
    assert!(matches!(p.t.open_version_with(None, true), Err(TakalayaError::NoIdSlot(127))));
    p.t.open_version(None).unwrap(); // une version ordinaire s'ouvre encore
    p.t.drop_version(open[40]).unwrap();
    assert_eq!(p.t.open_version_with(None, true).unwrap(), open[40]);
}

// ═══════════════════════════════ T11.54 — les règles du schéma sur un lien (D114) ═══════════════════════════════

/// T11.54 — un lien écrit dans une version est vérifié par les règles du schéma, comme une partie d'un composé neuf : rang exigé,
/// cible du bon type (`vers`), rôle de structure non accepté, borne haute ; un renvoi (`référence`) et un rôle hors du schéma passent ;
/// un refus n'écrit rien ; délier ne se vérifie pas ; une règle écrite dans la version change le verdict dans la version seulement.
#[test]
fn t11_54_rules_on_a_link() {
    let mut p = projet();
    let r = |name: &str| p.role(name);
    let (r_param, r_param2, r_corps1, r_fonction, r_mot_cle1, r_nom, r_attr_nom, r_contexte, r_valeur, r_texte, r_reference) = (
        r("paramètre"), r("paramètre#2"), r("corps#1"), r("fonction"), r("mot_clé#1"), r("nom"), r("attribut:nom"), r("attribut:contexte"),
        r("valeur"), r("attribut:texte"), r("référence"),
    );
    let (nom, parametre, appel, litteral, argument_nomme) = (p.ty("nom"), p.ty("paramètre"), p.ty("appel"), p.ty("littéral"), p.ty("argument_nommé"));
    let (file, double, quadruple, returned, inner, param_x) = (p.file, p.double, p.quadruple, p.returned, p.inner, p.param_x);
    let (inner_name, r_arg1) = (p.inner_name, p.role("argument#1"));
    let words: Vec<NodeId> = ["strict", "paramètre", "False", "lecture"].iter().map(|w| p.t.intern(w).unwrap()).collect();
    let t = &mut p.t;
    let v = t.open_version(Some(file)).unwrap();
    let schema_error = |error: SchemaError| Err(TakalayaError::Schema(error));
    // un paramètre neuf de `double` : `paramètre#2` passe ; sans rang, refusé ; vers un `return`, refusé
    let name_strict = t.version_occurrence_in(v, double, nom, &[(r_attr_nom, words[0]), (r_contexte, words[1])]).unwrap();
    let strict = t.version_occurrence_in(v, double, parametre, &[(r_nom, name_strict)]).unwrap();
    let fonction = p_ty(t, "fonction");
    assert_eq!(t.version_accumulate(v, double, r_param, strict, 1), schema_error(SchemaError::RankRequired { head_type: fonction, role: r_param }));
    assert_eq!(t.version_accumulate(v, double, r_param2, returned, 1), schema_error(SchemaError::WrongTarget { role: r_param, target: returned }));
    let before = t.version_links_typed(v, double).unwrap();
    t.version_accumulate(v, double, r_param2, strict, 1).unwrap();
    assert!(t.version_links_typed(v, double).unwrap().contains(&(r_param2, strict, 1)));
    // sur le calque : `mot_clé` est un rôle de structure que `fonction` n'accepte pas ; un second `nom` dépasse « au plus 1 »
    let false_ = t.version_occurrence_in(v, quadruple, litteral, &[(r_texte, words[2])]).unwrap();
    let keyword = t.version_occurrence_in(v, quadruple, argument_nomme, &[(r_attr_nom, words[0]), (r_valeur, false_)]).unwrap();
    assert_eq!(t.version_accumulate(v, double, r_mot_cle1, keyword, 1), schema_error(SchemaError::RoleNotAccepted { head_type: fonction, role: p_role(t, "mot_clé") }));
    assert_eq!(t.version_set(v, double, r_nom, name_strict, 1), schema_error(SchemaError::TooMany { head_type: fonction, role: r_nom, at_most: 1, found: 2 }));
    // sur un composé (D120) : ses parties sont son squelette — un lien de structure est refusé, même accepté par son type (un mot-clé
    // vers un `argument_nommé`) ; on crée l'appel neuf puis `version_replace` ; une cible hors `vers` est refusée d'abord
    assert_eq!(t.version_accumulate(v, inner, r_mot_cle1, returned, 1), schema_error(SchemaError::WrongTarget { role: p_role(t, "mot_clé"), target: returned }));
    assert_eq!(t.version_accumulate(v, inner, r_mot_cle1, keyword, 1), schema_error(SchemaError::PartOfACompound { compound: inner, role: r_mot_cle1 }));
    assert_eq!(t.version_accumulate(v, inner, r_corps1, returned, 1), schema_error(SchemaError::PartOfACompound { compound: inner, role: r_corps1 }));
    assert_eq!(t.version_set(v, inner, r_fonction, double, 1), schema_error(SchemaError::PartOfACompound { compound: inner, role: r_fonction }));
    let read_strict_arg = t.version_occurrence_in(v, quadruple, nom, &[(r_attr_nom, words[0]), (r_contexte, words[3])]).unwrap();
    let new_inner = t.version_occurrence_in(v, quadruple, appel, &[(r_fonction, inner_name), (r_arg1, read_strict_arg), (r_mot_cle1, keyword)]).unwrap();
    t.version_replace(v, inner, new_inner).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), SOURCE.replace("double(x):", "double(x, strict):").replace("double(double(x))", "double(double(strict, strict=False))"));
    // un renvoi et un rôle hors du schéma passent
    let read_strict = t.version_occurrence_in(v, quadruple, nom, &[(r_attr_nom, words[0]), (r_contexte, words[3])]).unwrap();
    t.version_accumulate(v, read_strict, r_reference, param_x, 1).unwrap();
    let assoc = t.role("assoc").unwrap();
    t.version_accumulate(v, double, assoc, quadruple, 1).unwrap();
    // délier ne se vérifie pas (même avec le rôle général) ; les refus n'ont rien écrit
    t.version_set(v, double, r_param, strict, 0).unwrap();
    let after: Vec<_> = t.version_links_typed(v, double).unwrap().into_iter().filter(|&(role, _, _)| role != assoc && role != r_param2).collect();
    assert_eq!(after, before);
    assert!(!t.version_links_typed(v, inner).unwrap().iter().any(|&(role, _, _)| role == r_corps1 || role == r_fonction));
    // une règle écrite dans une version (posée sur toute la base : le schéma est hors de `b.py`) : `fonction` y accepte `mot_clé` ; la
    // version de `b.py`, non
    let mot_cle = p_role(t, "mot_clé");
    let w = t.open_version(None).unwrap();
    t.version_write_rule(w, fonction, &takalaya::schema::RuleSpec::new(ORDONNE).target(mot_cle)).unwrap();
    let false_w = t.version_occurrence_in(w, quadruple, litteral, &[(r_texte, words[2])]).unwrap();
    let keyword_w = t.version_occurrence_in(w, quadruple, argument_nomme, &[(r_attr_nom, words[0]), (r_valeur, false_w)]).unwrap();
    t.version_accumulate(w, double, r_mot_cle1, keyword_w, 1).unwrap();
    assert_eq!(t.version_accumulate(v, double, r_mot_cle1, keyword, 1), schema_error(SchemaError::RoleNotAccepted { head_type: fonction, role: mot_cle }));
    // la base n'est pas vérifiée (D114 : l'analyseur l'écrit, l'aller-retour le contrôle ; le modèle écrit dans une version)
    t.accumulate(inner, r_corps1, returned, 1).unwrap();
}

/// T11.58 — D120 : une projection n'est pas une partie. Un calque partie d'un composé reçoit `calque →rôle→ tête` (la projection d'un
/// composé, D44) : une lambda en valeur d'une affectation a `valeur→ affectation`. Le lien `valeur` que la version lui donne ensuite est le
/// premier : « au plus 1 » ne compte pas la projection (le rendu la saute aussi). Avant D120 : `TooMany { found: 2 }` (98 fichiers du jeu
/// de modifications de CommitPackFT, des lambdas et des compréhensions).
#[test]
fn t11_58_a_projection_is_not_a_part() {
    let mut p = projet();
    let (renvoi, r_valeur, file, quadruple, read_x) = (p.ty("renvoi"), p.role("valeur"), p.file, p.quadruple, p.read_x);
    let t = &mut p.t;
    let v = t.open_version(Some(file)).unwrap();
    let corps_lambda = t.version_create_calque(v, quadruple, renvoi, "<lambda>").unwrap();         // un calque qui accepte une valeur
    t.version_occurrence_in(v, quadruple, renvoi, &[(r_valeur, corps_lambda)]).unwrap();           // il est la valeur d'un composé
    assert!(t.version_links_typed(v, corps_lambda).unwrap().contains(&(r_valeur, renvoi, 1)));    // la projection
    t.version_accumulate(v, corps_lambda, r_valeur, read_x, 1).unwrap();
    assert_eq!(t.version_accumulate(v, corps_lambda, r_valeur, quadruple, 1),
        Err(TakalayaError::Schema(SchemaError::TooMany { head_type: renvoi, role: r_valeur, at_most: 1, found: 2 })));
}

/// Le type d'un nom de `schéma:python` (la fixture le déclare ; `declare_type` rend le même nœud).
fn p_ty(t: &mut Takalaya, name: &str) -> NodeId {
    let schema = t.declare_schema("schéma:python").unwrap();
    t.declare_type(schema, name).unwrap()
}

/// Le rôle d'un nom de `schéma:python`.
fn p_role(t: &mut Takalaya, name: &str) -> NodeId {
    let schema = t.declare_schema("schéma:python").unwrap();
    t.declare_role(schema, name).unwrap()
}

// ═══════════════════════════════ T11.55 — un fait d'un autre schéma dans un calque (D115) ═══════════════════════════════

/// T11.55 — `schéma:réflexion` importe `schéma:exécution` : le fait `résultat_de_test{nom_du_test, verdict}` (type, rôles et gabarit
/// d'exécution) s'écrit dans le calque d'une tâche, dans la base comme dans une version, sans redéclarer ses rôles ; avant l'import, il est
/// refusé ; l'import a un sens (un calque d'exécution ne reçoit pas un rôle de réflexion) et n'est pas transitif.
#[test]
fn t11_55_a_fact_of_another_schema() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let reflexion = Schema::new(&mut t, "schéma:réflexion");
    let execution = Schema::new(&mut t, "schéma:exécution");
    let autre = Schema::new(&mut t, "schéma:autre");
    let (taches, tache, but) = (reflexion.ty(&mut t, "tâches"), reflexion.ty(&mut t, "tâche"), reflexion.role(&mut t, "but"));
    let (resultat, journal) = (execution.ty(&mut t, "résultat_de_test"), execution.ty(&mut t, "journal"));
    let (nom_du_test, verdict) = (execution.role(&mut t, "nom_du_test"), execution.role(&mut t, "verdict"));
    let lointain = autre.role(&mut t, "lointain");
    template(&mut t, resultat, "{nom_du_test} : {verdict}");
    let tous = t.create_calque(None, taches, "réflexion:tâches").unwrap();
    let tache_1 = t.create_calque(Some(tous), tache, "tâche:1").unwrap();
    let (nom, ok) = (t.intern("test_double").unwrap(), t.intern("ok").unwrap());
    let parts = [(nom_du_test, nom), (verdict, ok)];
    let refused = |calque, role| Err(TakalayaError::Schema(SchemaError::RoleNotAllowed { calque, role, calque_type: tache }));
    assert_eq!(t.compound_in(tache_1, resultat, &parts, 1).map(|_| ()), refused(tache_1, nom_du_test));
    assert!(matches!(t.import_schema(reflexion.id, tache), Err(TakalayaError::NotASchema(_))));
    t.import_schema(reflexion.id, execution.id).unwrap();
    let (fait, _) = t.compound_in(tache_1, resultat, &parts, 1).unwrap();
    assert_eq!(t.render_rules(fait, None).unwrap(), "test_double : ok");
    // dans une version posée sur le calque des tâches : le même fait, un autre test
    let v = t.open_version(Some(tous)).unwrap();
    let tache_2 = t.version_create_calque(v, tous, tache, "tâche:2").unwrap();
    let echec = t.intern("échec").unwrap();
    let (fait_2, _) = t.version_compound_in(v, tache_2, resultat, &[(nom_du_test, nom), (verdict, echec)], 1).unwrap();
    assert_eq!(t.render_rules(fait_2, Some(v)).unwrap(), "test_double : échec");
    // le sens de l'import : un calque d'exécution ne reçoit pas le rôle `but` de réflexion
    let journal_1 = t.create_calque(None, journal, "journal:1").unwrap();
    assert_eq!(
        t.compound_in(journal_1, resultat, &[(but, nom)], 1).map(|_| ()),
        Err(TakalayaError::Schema(SchemaError::RoleNotAllowed { calque: journal_1, role: but, calque_type: journal }))
    );
    // pas transitif : exécution importe autre ; réflexion n'emploie pas pour autant les rôles d'autre
    t.import_schema(execution.id, autre.id).unwrap();
    assert_eq!(t.compound_in(tache_1, resultat, &[(lointain, nom)], 1).map(|_| ()), refused(tache_1, lointain));
    // la portée suit l'import (D65) : depuis réflexion, le nom `verdict` désigne le rôle d'exécution
    assert_eq!(t.resolve_name_as("vocabulaire", "verdict", reflexion.id, ROLE), Some(verdict));
}

// ═══════════════════════════════ T11.56 — les sous-tâches dans une seule version (D113) ═══════════════════════════════

/// T11.56 — le besoin d'une version posée sur une version, joué avec une seule version et `rewind_to` : la racine garde son essai
/// (l'appel intérieur remplacé) ; la sous-tâche 1 garde le sien (l'appel extérieur) ; la sous-tâche 2 garde deux essais puis échoue :
/// `rewind_to` au repère pris à son ouverture rend exactement l'état d'après la sous-tâche 1 ; ce que la sous-tâche 2 voyait (le travail
/// de la racine et de la sous-tâche 1) est celui de la version, sans versement.
#[test]
fn t11_56_sub_tasks_in_one_version() {
    let mut p = projet();
    let (file, inner, outer) = (p.file, p.inner, p.outer);
    let v = p.t.open_version_with(Some(file), true).unwrap();
    // la racine
    let (_, call_y) = new_inner_call(&mut p, v, "y");
    p.t.version_replace(v, inner, call_y).unwrap();
    p.t.commit_version(v).unwrap();
    // la sous-tâche 1 : l'appel extérieur (reconstruit par la racine, D78) devient `double(double(y))` lu par un autre nom
    let rebuilt_outer = p.t.version_structure_parent(v, call_y).unwrap().unwrap().0;
    assert_ne!(rebuilt_outer, outer);
    let mark_1 = p.t.version_step_count(v).unwrap();
    let (_, call_z) = new_inner_call(&mut p, v, "z");
    p.t.version_replace(v, call_y, call_z).unwrap();
    p.t.commit_version(v).unwrap();
    let after_1 = p.t.render_source(file, Some(v)).unwrap();
    assert_eq!(after_1, SOURCE.replace("double(double(x))", "double(double(z))"));
    // la sous-tâche 2 : deux essais gardés, puis l'échec
    let mark_2 = p.t.version_step_count(v).unwrap();
    assert_eq!((mark_1, mark_2), (1, 2));
    let mut current = call_z;
    for word in ["u", "w"] {
        let (_, call) = new_inner_call(&mut p, v, word);
        p.t.version_replace(v, current, call).unwrap();
        p.t.commit_version(v).unwrap();
        current = call;
    }
    assert_eq!(p.t.render_source(file, Some(v)).unwrap(), SOURCE.replace("double(double(x))", "double(double(w))"));
    p.t.rewind_to(v, mark_2).unwrap();
    assert_eq!(p.t.render_source(file, Some(v)).unwrap(), after_1);
    // l'échec de la sous-tâche 1 aurait ramené à l'essai de la racine
    p.t.rewind_to(v, mark_1).unwrap();
    assert_eq!(p.t.render_source(file, Some(v)).unwrap(), SOURCE.replace("double(double(x))", "double(double(y))"));
}

// ═══════════════════════════════ T11.57 — les sorties d'un nœud en un appel (D116) ═══════════════════════════════

/// Le calcul naïf des sorties : la définition, sans le miroir — chaque composé de la liste `all` lu un par un.
fn naive_exits(
    node: NodeId,
    links: Vec<(NodeId, NodeId, u32)>,
    all: &[NodeId],
    head: &dyn Fn(NodeId) -> Option<NodeId>,
    parts: &dyn Fn(NodeId) -> Vec<(NodeId, NodeId)>,
    count: &dyn Fn(NodeId) -> u32,
) -> takalaya::exits::Exits {
    use std::collections::BTreeMap;
    let mut by_role: BTreeMap<NodeId, (u32, u32)> = BTreeMap::new();
    for (role, _, n) in links.into_iter().filter(|&(_, _, n)| n > 0) {
        let e = by_role.entry(role).or_default();
        e.0 += 1;
        e.1 += n;
    }
    let mut events: BTreeMap<(NodeId, NodeId, NodeId), (u32, u32)> = BTreeMap::new();
    for &c in all {
        let (Some(h), n) = (head(c), count(c)) else { continue };
        if n == 0 {
            continue;
        }
        let ps = parts(c);
        let mut pairs = std::collections::BTreeSet::new();
        for &(r, p) in &ps {
            for &(o, q) in &ps {
                if p == node && q != node && ![DANS, OCTET].contains(&r) && ![DANS, OCTET].contains(&o) {
                    pairs.insert((r, o));
                }
            }
        }
        for (r, o) in pairs {
            let e = events.entry((h, r, o)).or_default();
            e.0 += 1;
            e.1 += n;
        }
    }
    takalaya::exits::Exits {
        links: by_role.into_iter().map(|(role, (targets, count))| takalaya::exits::LinkExit { role, targets, count }).collect(),
        events: events
            .into_iter()
            .map(|((head, role, other_role), (compounds, count))| takalaya::exits::EventExit { head, role, other_role, compounds, count })
            .collect(),
    }
}

/// T11.57 — `exits` (la base), `version_exits` (une version qui ajoute des faits et des liens, en retire), l'archive : égales, nœud
/// par nœud, au calcul naïf qui lit chaque composé un par un ; un composé à compte 0 et un lien à 0 ne sont pas des sorties ; `limit`.
#[test]
fn t11_57_exits_of_a_node() {
    let mut t = Takalaya::new("fr", FAMILIES);
    let notions: Vec<NodeId> = (0..60).map(|i| t.intern(&format!("n{i}")).unwrap()).collect();
    let roles: Vec<NodeId> = ["agent", "patient", "lieu", "date", "assoc", "father"].iter().map(|r| t.role(r).unwrap()).collect();
    let heads: Vec<NodeId> = ["born", "direct", "marry", "win"].iter().map(|h| t.intern(h).unwrap()).collect();
    let mut seed: u64 = 7;
    let mut next = |m: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as usize) % m
    };
    let mut compounds = Vec::new();
    for _ in 0..600 {
        let (a, b, c) = (next(60), next(60), next(60));
        let mut parts = vec![(roles[next(4)], notions[a]), (roles[next(4)], notions[b])];
        if next(3) == 0 {
            parts.push((roles[next(4)], notions[c]));
        }
        parts.sort_unstable();
        parts.dedup_by_key(|p| p.0);
        if let Ok((id, _)) = t.compound(heads[next(4)], &parts, 1 + next(3) as u32) {
            compounds.push(id);
        }
        let (s, d) = (next(60), next(60));
        if s != d {
            t.accumulate(notions[s], roles[4 + next(2)], notions[d], 1 + next(4) as u32).unwrap();
        }
    }
    t.set_compound_count(compounds[3], 0).unwrap();
    let (s0, d0) = (notions[1], notions[2]);
    t.accumulate(s0, roles[5], d0, 2).unwrap();
    t.replace(s0, roles[5], d0, 0).unwrap();
    compounds.sort_unstable();
    compounds.dedup();
    let base_compounds: Vec<NodeId> = (1..t.allocated()).filter(|&n| t.is_compound(n)).collect();
    for &n in &notions {
        let naive = naive_exits(n, t.links_typed(n), &base_compounds, &|c| t.head(c), &|c| t.parts(c), &|c| t.compound_count(c).unwrap_or(0));
        assert_eq!(t.exits(n, None), naive, "base, n{n}");
    }
    let (events, links): (usize, usize) = notions.iter().map(|&n| t.exits(n, None)).fold((0, 0), |(e, l), x| (e + x.events.len(), l + x.links.len()));
    assert!(events > 300 && links > 100, "{events} sorties par événement, {links} par lien");
    let busy = *notions.iter().max_by_key(|&&n| t.occurrences_all(n).len()).unwrap();
    let limited = t.exits(busy, Some(3));
    assert!(limited.events.iter().map(|e| e.compounds).sum::<u32>() <= 3 * 4);
    // une version : des faits ajoutés, un retiré, un lien ajouté, un retiré
    let journal_type = t.intern("journal").unwrap();
    let journal = t.create_calque(None, journal_type, "faits").unwrap();
    let v = t.open_version(None).unwrap();
    let mut created = Vec::new();
    for k in 0..40 {
        let parts = [(roles[0], notions[k % 60]), (roles[1], notions[(k * 7 + 3) % 60])];
        let (id, _) = t.version_compound_in(v, journal, heads[k % 4], &parts, 1).unwrap_or((0, false));
        if id != 0 {
            created.push(id);
        }
    }
    t.version_retire(v, compounds[10]).unwrap();
    t.version_accumulate(v, notions[4], roles[4], notions[9], 5).unwrap();
    let (r, target, _) = t.links_typed(notions[5]).into_iter().find(|&(_, _, n)| n > 0).unwrap();
    t.version_set(v, notions[5], r, target, 0).unwrap();
    let mut all: Vec<NodeId> = base_compounds.iter().copied().chain(created.iter().copied()).collect();
    all.sort_unstable();
    all.dedup();
    for &n in &notions {
        let links = t.version_links_typed(v, n).unwrap();
        let naive = naive_exits(n, links, &all, &|c| t.version_head(v, c).unwrap(), &|c| t.version_parts(v, c).unwrap(), &|c| t.version_compound_count(v, c).unwrap().unwrap_or(0));
        assert_eq!(t.version_exits(v, n, None).unwrap(), naive, "version, n{n}");
    }
    assert_ne!(t.version_exits(v, notions[4], None).unwrap(), t.exits(notions[4], None));
    // l'archive : les mêmes sorties que la base, sans charger
    t.drop_version(v).unwrap();
    let path = std::env::temp_dir().join("takalaya_t11_57.rkyv");
    t.save(&path).unwrap();
    let archive = takalaya::archive::ArchivedView::open(&path).unwrap();
    for &n in &notions {
        assert_eq!(archive.exits(n, None), t.exits(n, None), "archive, n{n}");
    }
    std::fs::remove_file(&path).unwrap();
}

// ═══════════════════════════════ T11.67 — les parties qu'un calque vise, rangées au-dessus de lui (D135) ═══════════════════════════════

const SOURCE_RANGEES: &str = "class A:\n    pass\n\n@deco\ndef f(x) -> int:\n    return x\n\nclass C(A):\n    pass\n";

/// T11.67 — le fichier écrit comme l'analyseur de Cortex l'écrit : le nom de `def f`, son annotation de retour `int`, son décorateur
/// `deco`, les noms de `class A` et `class C` et la base `A` de `C` sont rangés dans le FICHIER (leurs noms se résolvent dans la portée
/// englobante) ; la fonction ou la classe les vise par un lien de structure (`nom`, `retour`, `décorateur#1`, `base#1`). Leur parent est
/// la fonction ou la classe, avec ce rôle (D135). Un renvoi d'un calque (`C →hérite→ A`, aucune règle `accepte` ne vise `hérite`) n'est
/// pas un parent : `A` reste dans le fichier (`corps#1`), sans étendue pour départager. Un type du schéma visé par la projection d'un
/// calque (`calque →valeur→ tête`, D120) n'a pas de parent. À travers une version : un décorateur neuf a pour parent la fonction ;
/// l'annotation déliée n'en a plus.
#[test]
fn t11_67_parts_a_calque_aims_at_ranged_above_it() {
    let mut t = Takalaya::new("en", FAMILIES);
    let python = Schema::new(&mut t, "schéma:python");
    let ty = |t: &mut Takalaya, name: &str| python.ty(t, name);
    let (fichier, fonction, classe, nom, renvoi, parametre) =
        (ty(&mut t, "fichier"), ty(&mut t, "fonction"), ty(&mut t, "classe"), ty(&mut t, "nom"), ty(&mut t, "renvoi"), ty(&mut t, "paramètre"));
    let role = |t: &mut Takalaya, name: &str| python.role(t, name);
    let (r_corps, r_nom, r_param, r_retour, r_deco, r_base, r_valeur) = (
        role(&mut t, "corps"), role(&mut t, "nom"), role(&mut t, "paramètre"), role(&mut t, "retour"), role(&mut t, "décorateur"),
        role(&mut t, "base"), role(&mut t, "valeur"),
    );
    let (r_reference, r_herite, r_attr_nom, r_contexte) =
        (role(&mut t, "référence"), role(&mut t, "hérite"), role(&mut t, "attribut:nom"), role(&mut t, "attribut:contexte"));
    let rank = |t: &mut Takalaya, general: NodeId, k: u32| t.ranked_role(general, k).unwrap();
    let (r_corps1, r_corps2, r_corps3, r_param1) = (rank(&mut t, r_corps, 1), rank(&mut t, r_corps, 2), rank(&mut t, r_corps, 3), rank(&mut t, r_param, 1));
    let (r_deco1, r_deco2, r_base1) = (rank(&mut t, r_deco, 1), rank(&mut t, r_deco, 2), rank(&mut t, r_base, 1));
    // les règles de structure, comme `vers_v3` les écrit ; `référence` et `hérite` sont des renvois : aucune règle ne les vise
    for (ty, role) in [(fichier, r_corps), (fonction, r_corps), (fonction, r_param), (fonction, r_deco), (classe, r_corps), (classe, r_base), (classe, r_deco)] {
        t.add_rule(ty, ORDONNE, role).unwrap();
    }
    for (ty, role) in [(fonction, r_nom), (fonction, r_retour), (classe, r_nom), (parametre, r_nom), (nom, r_attr_nom), (nom, r_contexte), (renvoi, r_valeur)] {
        t.write_rule(ty, &takalaya::schema::RuleSpec::new(ACCEPTE).target(role).at_most(1)).unwrap();
    }
    let at = |text: &str| SOURCE_RANGEES.find(text).unwrap() as u32;
    let file = t.create_calque(None, fichier, "m.py").unwrap();
    t.set_source(file, SOURCE_RANGEES).unwrap();
    t.set_span(file, file, 0, SOURCE_RANGEES.len() as u32).unwrap();
    let a = t.create_calque(Some(file), classe, "A").unwrap();
    let f = t.create_calque(Some(file), fonction, "f").unwrap();
    let c = t.create_calque(Some(file), classe, "C").unwrap();
    let occurrence = |t: &mut Takalaya, calque: NodeId, name: &str, context: &str, start: u32| {
        let (word, ctx) = (t.intern(name).unwrap(), t.intern(context).unwrap());
        t.occurrence_in(calque, nom, &[(r_attr_nom, word), (r_contexte, ctx)], file, start, start + name.len() as u32).unwrap()
    };
    // rangés dans le fichier : les noms des définitions, le décorateur, l'annotation de retour, la base
    let name_a = occurrence(&mut t, file, "A", "définition", at("A:"));
    let deco = occurrence(&mut t, file, "deco", "lecture", at("deco"));
    let name_f = occurrence(&mut t, file, "f", "définition", at("f(x)"));
    let int = occurrence(&mut t, file, "int", "lecture", at("int"));
    let name_c = occurrence(&mut t, file, "C", "définition", at("C(A)"));
    let read_a = occurrence(&mut t, file, "A", "lecture", at("A):"));
    // rangés dans f : le paramètre, le `return x`
    let name_x = occurrence(&mut t, f, "x", "paramètre", at("x)"));
    let param_x = t.occurrence_in(f, parametre, &[(r_nom, name_x)], file, at("x)"), at("x)") + 1).unwrap();
    let read_x = occurrence(&mut t, f, "x", "lecture", at("return x") + 7);
    let returned = t.occurrence_in(f, renvoi, &[(r_valeur, read_x)], file, at("return x"), at("return x") + 8).unwrap();
    for (source, role, target) in [
        (file, r_corps1, a), (file, r_corps2, f), (file, r_corps3, c), (a, r_nom, name_a), (f, r_nom, name_f), (f, r_deco1, deco),
        (f, r_param1, param_x), (f, r_retour, int), (f, r_corps1, returned), (c, r_nom, name_c), (c, r_base1, read_a),
        (read_x, r_reference, param_x), (c, r_herite, a),
    ] {
        t.accumulate(source, role, target, 1).unwrap();
    }
    // la projection d'un calque partie d'un composé (D120) : le calque vise la tête par le rôle de la partie
    t.accumulate(f, r_valeur, renvoi, 1).unwrap();
    // rangés au-dessus, visés par un rôle de structure : la fonction, la classe
    assert_eq!(t.structure_parent(name_f), Some((f, r_nom)));
    assert_eq!(t.structure_parent(int), Some((f, r_retour)));
    assert_eq!(t.structure_parent(deco), Some((f, r_deco1)));
    assert_eq!(t.structure_parent(name_a), Some((a, r_nom)));
    assert_eq!(t.structure_parent(name_c), Some((c, r_nom)));
    assert_eq!(t.structure_parent(read_a), Some((c, r_base1)));
    // inchangés (D110) : rangés dans le calque qui les vise, ou parties d'un composé
    assert_eq!(t.structure_parent(param_x), Some((f, r_param1)));
    assert_eq!(t.structure_parent(returned), Some((f, r_corps1)));
    assert_eq!(t.structure_parent(read_x), Some((returned, r_valeur)));
    assert_eq!(t.structure_parent(f), Some((file, r_corps2)));
    // un renvoi d'un calque n'est pas un parent : sans étendue pour départager, `C →hérite→ A` retenu rendrait rien
    assert_eq!((t.span(a), t.structure_parent(a)), (None, Some((file, r_corps1))));
    // un type du schéma visé par la projection n'est pas un nœud de l'arbre du texte (ni composé ni calque)
    assert_eq!(t.structure_parent(renvoi), None);
    assert_eq!(t.structure_parent(name_x), Some((param_x, r_nom)));
    // à travers une version : un décorateur neuf, rangé dans le fichier, lié en `décorateur#2` ; l'annotation de retour déliée
    let v = t.open_version(Some(file)).unwrap();
    let (word, ctx) = (t.intern("cache").unwrap(), t.intern("lecture").unwrap());
    let deco2 = t.version_occurrence_in(v, file, nom, &[(r_attr_nom, word), (r_contexte, ctx)]).unwrap();
    t.version_accumulate(v, f, r_deco2, deco2, 1).unwrap();
    t.version_set(v, f, r_retour, int, 0).unwrap();
    assert_eq!(t.version_structure_parent(v, deco2).unwrap(), Some((f, r_deco2)));
    assert_eq!(t.version_structure_parent(v, int).unwrap(), None);
    assert_eq!(t.version_structure_parent(v, name_f).unwrap(), Some((f, r_nom)));
    assert_eq!((t.structure_parent(deco2), t.structure_parent(int)), (None, Some((f, r_retour)))); // la base ne voit rien
}

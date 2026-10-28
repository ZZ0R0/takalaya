//! Étape 11, pas 15 (D109 à D115) : les APIs de l'environnement de réflexion récursive (Cortex `docs/PLAN-REFLEXION.md` §10.10) —
//! T11.50 à T11.56. Les tests jouent l'environnement : une tâche modifie un petit fichier Python dans une version, lit ce qu'elle a écrit,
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

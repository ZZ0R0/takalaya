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
    // sur un composé : `corps` est un rôle de structure qu'`appel` n'accepte pas ; un second `fonction` dépasse « au plus 1 »
    assert_eq!(t.version_accumulate(v, inner, r_corps1, returned, 1), schema_error(SchemaError::RoleNotAccepted { head_type: appel, role: p_role(t, "corps") }));
    assert_eq!(t.version_set(v, inner, r_fonction, double, 1), schema_error(SchemaError::TooMany { head_type: appel, role: r_fonction, at_most: 1, found: 2 }));
    // un mot-clé : vers un `argument_nommé`, il passe (sa règle de rendu est l'affaire du rendu) ; vers un `return`, refusé
    let false_ = t.version_occurrence_in(v, quadruple, litteral, &[(r_texte, words[2])]).unwrap();
    let keyword = t.version_occurrence_in(v, quadruple, argument_nomme, &[(r_attr_nom, words[0]), (r_valeur, false_)]).unwrap();
    assert_eq!(t.version_accumulate(v, inner, r_mot_cle1, returned, 1), schema_error(SchemaError::WrongTarget { role: p_role(t, "mot_clé"), target: returned }));
    t.version_accumulate(v, inner, r_mot_cle1, keyword, 1).unwrap();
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
    // une règle écrite dans une version (posée sur toute la base : le schéma est hors de `b.py`) : `appel` y accepte `corps` ; la
    // version de `b.py`, non
    let corps = p_role(t, "corps");
    let w = t.open_version(None).unwrap();
    t.version_write_rule(w, appel, &takalaya::schema::RuleSpec::new(ORDONNE).target(corps)).unwrap();
    t.version_accumulate(w, inner, r_corps1, returned, 1).unwrap();
    assert_eq!(t.version_accumulate(v, inner, r_corps1, returned, 1), schema_error(SchemaError::RoleNotAccepted { head_type: appel, role: corps }));
    // la base n'est pas vérifiée (D114 : l'analyseur l'écrit, l'aller-retour le contrôle ; le modèle écrit dans une version)
    t.accumulate(inner, r_corps1, returned, 1).unwrap();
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

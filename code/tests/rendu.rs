//! Étape 11, pas 13 (D87 à D91) : le rendu par les règles — T11.30 à T11.33 ; pas 14 (D106 à D108) : T11.40 à T11.42.
//! Les tests jouent Cortex : ils écrivent un schéma et ses gabarits par l'API seule (aucune ligne de Rust propre à JSON, à XML ou à
//! Python), puis lisent le texte que takalaya rend.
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
    fn ranked(&self, t: &mut Takalaya, name: &str, rank: u32) -> NodeId {
        let general = self.role(t, name);
        t.ranked_role(general, rank).unwrap()
    }
}

/// Le gabarit d'un type : la règle `rendu` (D87), la notion du gabarit internée.
fn template(t: &mut Takalaya, type_node_id: NodeId, text: &str) -> Result<NodeId, TakalayaError> {
    let notion = t.intern(text).unwrap();
    t.write_rule(type_node_id, &takalaya::schema::RuleSpec::new(RENDU).value(notion))
}

// ═══════════════════════════════ T11.30 — deux schémas non Python, écrits par leurs seules règles ═══════════════════════════════

/// T11.30 — l'extensibilité : un document JSON et un document XML, écrits par les gabarits de leur schéma, sans texte source ;
/// aucune ligne de Rust ne connaît JSON ni XML.
#[test]
fn t11_30_json_and_xml_by_their_rules_only() {
    let mut t = Takalaya::new("en", FAMILIES);
    assert_eq!(t.vocabulary_id("rendu"), Some(RENDU));
    // JSON
    let json = Schema::new(&mut t, "schéma:json");
    let (document, objet, paire, tableau, chaine, nombre) =
        (json.ty(&mut t, "document"), json.ty(&mut t, "objet"), json.ty(&mut t, "paire"), json.ty(&mut t, "tableau"), json.ty(&mut t, "chaîne"), json.ty(&mut t, "nombre"));
    let (cle, valeur, texte) = (json.role(&mut t, "clé"), json.role(&mut t, "valeur"), json.role(&mut t, "attribut:texte"));
    json.role(&mut t, "membre");
    json.role(&mut t, "élément");
    template(&mut t, objet, "\\{{membre*, }\\}").unwrap();
    template(&mut t, paire, "{clé}: {valeur}").unwrap();
    template(&mut t, tableau, "\\[{élément*, }\\]").unwrap();
    template(&mut t, chaine, "\"{attribut:texte}\"").unwrap();
    template(&mut t, nombre, "{attribut:texte}").unwrap();
    let doc = t.create_calque(None, document, "config.json").unwrap();
    let leaf = |t: &mut Takalaya, head: NodeId, text: &str| {
        let word = t.intern(text).unwrap();
        t.compound_in(doc, head, &[(texte, word)], 1).unwrap().0
    };
    let (nom, cortex, tailles, n12, n24) = (leaf(&mut t, chaine, "nom"), leaf(&mut t, chaine, "cortex"), leaf(&mut t, chaine, "tailles"), leaf(&mut t, nombre, "12"), leaf(&mut t, nombre, "24"));
    let (element1, element2) = (json.ranked(&mut t, "élément", 1), json.ranked(&mut t, "élément", 2));
    let liste = t.compound_in(doc, tableau, &[(element1, n12), (element2, n24)], 1).unwrap().0;
    let paire1 = t.compound_in(doc, paire, &[(cle, nom), (valeur, cortex)], 1).unwrap().0;
    let paire2 = t.compound_in(doc, paire, &[(cle, tailles), (valeur, liste)], 1).unwrap().0;
    let (membre1, membre2) = (json.ranked(&mut t, "membre", 1), json.ranked(&mut t, "membre", 2));
    let racine = t.compound_in(doc, objet, &[(membre2, paire2), (membre1, paire1)], 1).unwrap().0;
    assert_eq!(t.render_rules(racine, None).unwrap(), r#"{"nom": "cortex", "tailles": [12, 24]}"#);
    // XML : un bloc indenté, une condition (élément vide ou non), un sous-gabarit par attribut
    let xml = Schema::new(&mut t, "schéma:xml");
    let (fichier_xml, element, attribut, texte_xml) = (xml.ty(&mut t, "fichier"), xml.ty(&mut t, "élément"), xml.ty(&mut t, "attribut"), xml.ty(&mut t, "texte"));
    let (nom_xml, valeur_xml, contenu) = (xml.role(&mut t, "attribut:nom"), xml.role(&mut t, "attribut:valeur"), xml.role(&mut t, "attribut:texte"));
    xml.role(&mut t, "enfant");
    xml.role(&mut t, "attr");
    template(&mut t, element, "\\n<{attribut:nom}{attr% {.}}{?enfant}>{enfant/  }\\n</{attribut:nom}>{:}/>{;}").unwrap();
    template(&mut t, attribut, "{attribut:nom}=\"{attribut:valeur}\"").unwrap();
    template(&mut t, texte_xml, "\\n{attribut:texte}").unwrap();
    let page = t.create_calque(None, fichier_xml, "page.xml").unwrap();
    let word = |t: &mut Takalaya, text: &str| t.intern(text).unwrap();
    let (w_lang, w_fr, w_p, w_br, w_body, w_bonjour) = (word(&mut t, "lang"), word(&mut t, "fr"), word(&mut t, "p"), word(&mut t, "br"), word(&mut t, "body"), word(&mut t, "Bonjour"));
    let lang = t.compound_in(page, attribut, &[(nom_xml, w_lang), (valeur_xml, w_fr)], 1).unwrap().0;
    let bonjour = t.compound_in(page, texte_xml, &[(contenu, w_bonjour)], 1).unwrap().0;
    let (enfant1, enfant2, attr1) = (xml.ranked(&mut t, "enfant", 1), xml.ranked(&mut t, "enfant", 2), xml.ranked(&mut t, "attr", 1));
    let p = t.compound_in(page, element, &[(nom_xml, w_p), (enfant1, bonjour)], 1).unwrap().0;
    let br = t.compound_in(page, element, &[(nom_xml, w_br)], 1).unwrap().0;
    let body = t.compound_in(page, element, &[(nom_xml, w_body), (attr1, lang), (enfant1, p), (enfant2, br)], 1).unwrap().0;
    assert_eq!(t.render_rules(body, None).unwrap(), "<body lang=\"fr\">\n  <p>\n    Bonjour\n  </p>\n  <br/>\n</body>");
}

// ═══════════════════════════════ T11.31 — priorités, héritage, refus ═══════════════════════════════

/// T11.31 — les parenthèses viennent des priorités (la règle d'`ast.unparse`), un sous-type sans gabarit s'écrit comme son parent
/// (D81), un gabarit illisible ou un second gabarit sont refusés sans rien écrire, un gabarit retiré se remplace.
#[test]
fn t11_31_precedence_inheritance_and_refusals() {
    let mut t = Takalaya::new("en", FAMILIES);
    let calc = Schema::new(&mut t, "schéma:calcul");
    let (feuille, somme, produit, nombre, entier) = (calc.ty(&mut t, "feuille"), calc.ty(&mut t, "somme"), calc.ty(&mut t, "produit"), calc.ty(&mut t, "nombre"), calc.ty(&mut t, "entier"));
    let (gauche, droite, texte) = (calc.role(&mut t, "gauche"), calc.role(&mut t, "droite"), calc.role(&mut t, "attribut:texte"));
    template(&mut t, somme, "{#13}{gauche@#} + {droite@#+1}").unwrap();
    template(&mut t, produit, "{#14}{gauche@#} * {droite@#+1}").unwrap();
    let rule_nombre = template(&mut t, nombre, "{attribut:texte}").unwrap();
    t.inherit(entier, nombre).unwrap(); // `entier` n'a pas de gabarit : celui de `nombre`
    let c = t.create_calque(None, feuille, "f").unwrap();
    let n = |t: &mut Takalaya, text: &str| {
        let word = t.intern(text).unwrap();
        t.compound_in(c, entier, &[(texte, word)], 1).unwrap().0
    };
    let (un, deux, trois) = (n(&mut t, "1"), n(&mut t, "2"), n(&mut t, "3"));
    let un_plus_deux = t.compound_in(c, somme, &[(gauche, un), (droite, deux)], 1).unwrap().0;
    let fois = t.compound_in(c, produit, &[(gauche, un_plus_deux), (droite, trois)], 1).unwrap().0;
    assert_eq!(t.render_rules(fois, None).unwrap(), "(1 + 2) * 3");
    let deux_fois_trois = t.compound_in(c, produit, &[(gauche, deux), (droite, trois)], 1).unwrap().0;
    let plus = t.compound_in(c, somme, &[(gauche, un), (droite, deux_fois_trois)], 1).unwrap().0;
    assert_eq!(t.render_rules(plus, None).unwrap(), "1 + 2 * 3");
    let deux_plus_trois = t.compound_in(c, somme, &[(gauche, deux), (droite, trois)], 1).unwrap().0;
    let droite_somme = t.compound_in(c, somme, &[(gauche, un), (droite, deux_plus_trois)], 1).unwrap().0;
    assert_eq!(t.render_rules(droite_somme, None).unwrap(), "1 + (2 + 3)");
    // les refus : un rôle inconnu, une syntaxe cassée, un second gabarit ; rien n'est écrit
    let allocated = t.allocated();
    let bad = t.intern("{valuer}").unwrap();
    let allocated_after_word = t.allocated();
    assert!(matches!(t.write_rule(somme, &takalaya::schema::RuleSpec::new(RENDU).value(bad)), Err(TakalayaError::Schema(SchemaError::BadTemplate { .. }))));
    assert!(matches!(template(&mut t, produit, "{gauche"), Err(TakalayaError::Schema(SchemaError::BadTemplate { .. }))));
    assert!(matches!(template(&mut t, nombre, "<{attribut:texte}>"), Err(TakalayaError::Schema(SchemaError::TemplateTaken { rule, .. })) if rule == rule_nombre));
    assert!(allocated_after_word >= allocated);
    assert_eq!(t.rules_of(nombre), vec![rule_nombre]);
    // retiré, puis remplacé : le nouveau gabarit vaut pour le sous-type
    t.retire_rule(rule_nombre).unwrap();
    template(&mut t, nombre, "<{attribut:texte}>").unwrap();
    assert_eq!(t.render_rules(fois, None).unwrap(), "(<1> + <2>) * <3>");
    assert_eq!(t.render_rules(c, None).unwrap(), "f"); // un nœud sans gabarit s'écrit par son nom
    let sans_gabarit = t.compound_in(c, feuille, &[(gauche, un)], 1).unwrap().0;
    assert!(matches!(t.render_rules(sans_gabarit, None), Err(TakalayaError::NoText(_)))); // ni gabarit ni nom : à écrire par Cortex
}

// ═══════════════════════════════ T11.32, T11.33 — le rendu d'une version sur un vrai texte ═══════════════════════════════

/// Un petit fichier Python écrit comme l'analyseur de Cortex l'écrit (calques, occurrences avec étendue, liens de structure), avec
/// les gabarits de `schéma:python` pour les six types qu'il emploie.
struct Mini {
    t: Takalaya,
    file: NodeId,
    function: NodeId,
    returned: NodeId,
    types: [NodeId; 5], // nom, paramètre, renvoi, littéral, fonction
    roles: Vec<(String, NodeId)>,
}

impl Mini {
    fn role(&self, name: &str) -> NodeId {
        self.roles.iter().find(|(role_name, _)| role_name == name).unwrap().1
    }
}

const SOURCE: &str = "def f(a: int) -> bool:\n    return a\n";

fn mini() -> Mini {
    let mut t = Takalaya::new("en", FAMILIES);
    let python = Schema::new(&mut t, "schéma:python");
    let (fichier, fonction, parametre, nom, renvoi, litteral) =
        (python.ty(&mut t, "fichier"), python.ty(&mut t, "fonction"), python.ty(&mut t, "paramètre"), python.ty(&mut t, "nom"), python.ty(&mut t, "renvoi"), python.ty(&mut t, "littéral"));
    let mut roles = Vec::new();
    for name in ["corps", "nom", "paramètre", "retour", "annotation", "défaut", "valeur", "attribut:nom", "attribut:texte", "attribut:contexte"] {
        roles.push((name.to_string(), python.role(&mut t, name)));
    }
    for (name, rank) in [("corps", 1), ("corps", 2), ("paramètre", 1), ("paramètre", 2)] {
        roles.push((format!("{name}#{rank}"), python.ranked(&mut t, name, rank)));
    }
    template(&mut t, fichier, "{corps*}").unwrap();
    template(&mut t, fonction, "{@4}{?←}\\N{;}\\ndef {nom}({paramètre*, })[ -> {retour}]:{corps/    }").unwrap();
    template(&mut t, parametre, "{nom}[: {annotation}][={défaut}]").unwrap();
    template(&mut t, nom, "{attribut:nom}").unwrap();
    template(&mut t, renvoi, "\\nreturn[ {valeur}]").unwrap();
    template(&mut t, litteral, "{attribut:texte}").unwrap();
    let mut mini = Mini { t, file: 0, function: 0, returned: 0, types: [nom, parametre, renvoi, litteral, fonction], roles };
    let r = |name: &str| mini.role(name);
    let (r_corps1, r_nom, r_param1, r_retour, r_annotation, r_valeur, r_attr_nom, r_contexte) =
        (r("corps#1"), r("nom"), r("paramètre#1"), r("retour"), r("annotation"), r("valeur"), r("attribut:nom"), r("attribut:contexte"));
    let t = &mut mini.t;
    let file = t.create_calque(None, fichier, "m.py").unwrap();
    t.set_source(file, SOURCE).unwrap();
    t.set_span(file, file, 0, SOURCE.len() as u32).unwrap();
    let function = t.create_calque(Some(file), fonction, "f").unwrap();
    let at = |text: &str| SOURCE.find(text).unwrap() as u32;
    t.set_span(function, file, 0, SOURCE.len() as u32 - 1).unwrap();
    let occurrence = |t: &mut Takalaya, name: &str, context: &str, start: u32| {
        let (word, ctx) = (t.intern(name).unwrap(), t.intern(context).unwrap());
        t.occurrence_in(function, nom, &[(r_attr_nom, word), (r_contexte, ctx)], file, start, start + name.len() as u32).unwrap()
    };
    let name_f = occurrence(t, "f", "définition", 4);
    let name_a = occurrence(t, "a", "paramètre", 6);
    let int = occurrence(t, "int", "lecture", at("int"));
    let bool_ = occurrence(t, "bool", "lecture", at("bool"));
    let read_a = occurrence(t, "a", "lecture", at("return a") + 7);
    let param = t.occurrence_in(function, parametre, &[(r_nom, name_a), (r_annotation, int)], file, 6, 12).unwrap();
    let returned = t.occurrence_in(function, renvoi, &[(r_valeur, read_a)], file, at("return a"), at("return a") + 8).unwrap();
    for (role, target) in [(r_nom, name_f), (r_param1, param), (r_retour, bool_), (r_corps1, returned)] {
        t.accumulate(function, role, target, 1).unwrap();
    }
    t.accumulate(file, r_corps1, function, 1).unwrap();
    mini.file = file;
    mini.function = function;
    mini.returned = returned;
    mini
}

/// T11.32 — le fichier écrit par ses seules règles ; sans version, `render_source` rend le texte ; dans une version, un paramètre neuf
/// et une instruction neuve (D91 : occurrences neuves) : `render_source` ne change que ce qu'il faut (D89) ; `rewind_version` rend le
/// texte d'origine ; `fold_into` donne à chaque nœud neuf l'étendue de son texte (D90).
#[test]
fn t11_32_a_version_adds_a_parameter_and_a_statement() {
    let mut m = mini();
    let [nom, parametre, renvoi, litteral, _] = m.types;
    let (file, function, returned) = (m.file, m.function, m.returned);
    assert_eq!(m.t.render_rules(file, None).unwrap(), "def f(a: int) -> bool:\n    return a");
    assert_eq!(m.t.render_source(file, None).unwrap(), SOURCE);
    let (r_nom, r_annotation, r_defaut, r_valeur, r_attr_nom, r_contexte, r_texte) =
        (m.role("nom"), m.role("annotation"), m.role("défaut"), m.role("valeur"), m.role("attribut:nom"), m.role("attribut:contexte"), m.role("attribut:texte"));
    let (r_param2, r_corps1, r_corps2) = (m.role("paramètre#2"), m.role("corps#1"), m.role("corps#2"));
    let t = &mut m.t;
    let v = t.open_version(Some(file)).unwrap();
    let words: Vec<NodeId> = ["strict", "paramètre", "bool", "lecture", "False"].iter().map(|w| t.intern(w).unwrap()).collect();
    let strict = t.version_occurrence_in(v, function, nom, &[(r_attr_nom, words[0]), (r_contexte, words[1])]).unwrap();
    let boolean = t.version_occurrence_in(v, function, nom, &[(r_attr_nom, words[2]), (r_contexte, words[3])]).unwrap();
    let false_ = t.version_occurrence_in(v, function, litteral, &[(r_texte, words[4])]).unwrap();
    let param = t.version_occurrence_in(v, function, parametre, &[(r_nom, strict), (r_annotation, boolean), (r_defaut, false_)]).unwrap();
    assert_eq!(t.render_rules(param, Some(v)).unwrap(), "strict: bool=False");
    t.version_accumulate(v, function, r_param2, param, 1).unwrap();
    // une instruction neuve en tête du corps : l'ancienne passe au rang 2
    let read_strict = t.version_occurrence_in(v, function, nom, &[(r_attr_nom, words[0]), (r_contexte, words[3])]).unwrap();
    let new_return = t.version_occurrence_in(v, function, renvoi, &[(r_valeur, read_strict)]).unwrap();
    t.version_set(v, function, r_corps1, returned, 0).unwrap();
    t.version_accumulate(v, function, r_corps1, new_return, 1).unwrap();
    t.version_accumulate(v, function, r_corps2, returned, 1).unwrap();
    let expected = "def f(a: int, strict: bool=False) -> bool:\n    return strict\n    return a\n";
    assert_eq!(t.render_source(file, Some(v)).unwrap(), expected);
    assert_eq!(t.render_source(file, None).unwrap(), SOURCE); // la base ne voit rien
    assert_eq!(t.render_node(function, Some(v)).unwrap(), expected.trim_end());
    // deux occurrences neuves de même forme (`strict` lu deux fois) seraient deux nœuds
    let again = t.version_occurrence_in(v, function, nom, &[(r_attr_nom, words[0]), (r_contexte, words[3])]).unwrap();
    assert_ne!(again, read_strict);
    t.commit_version(v).unwrap();
    // rewind d'un ouvert vide ne défait pas le gelé ; une seconde version, jetée, laisse la base
    let w = t.open_version(Some(file)).unwrap();
    t.version_set(w, function, r_corps1, returned, 0).unwrap();
    assert_eq!(t.render_source(file, Some(w)).unwrap(), "def f(a: int) -> bool:\n");
    t.rewind_version(w).unwrap();
    assert_eq!(t.render_source(file, Some(w)).unwrap(), SOURCE);
    t.drop_version(w).unwrap();
    t.fold_into(v).unwrap();
    assert_eq!(t.render_source(file, None).unwrap(), expected);
    let text_of = |t: &Takalaya, node: NodeId| {
        let (span_file, start, end) = t.span(node).unwrap();
        assert_eq!(span_file, file);
        t.source(file).unwrap()[start as usize..end as usize].to_string()
    };
    assert_eq!(text_of(t, param), "strict: bool=False");
    assert_eq!(text_of(t, strict), "strict");
    assert_eq!(text_of(t, false_), "False");
    assert_eq!(text_of(t, new_return), "return strict");
    assert_eq!(text_of(t, read_strict), "strict");
    assert_eq!(text_of(t, returned), "return a");
    assert_eq!(text_of(t, function), expected.trim_end());
    assert_eq!(text_of(t, file), expected);
    assert_eq!(t.resolve_name("f", file), Some(function));
    let _ = r_valeur;
}

/// T11.33 — après `fold_into`, une seconde version modifie un nœud né dans la première (son étendue est juste) ; une fonction neuve
/// (`version_create_calque`) s'ajoute au fichier, nommée à `fold_into` ; un remplacement par un composé de même type sans texte est
/// réécrit au plus près (le texte d'origine du parent gardé).
#[test]
fn t11_33_chained_versions_and_a_new_function() {
    let mut m = mini();
    let [nom, _, renvoi, litteral, fonction] = m.types;
    let (file, function, returned) = (m.file, m.function, m.returned);
    let (r_nom, r_valeur, r_attr_nom, r_contexte, r_texte, r_corps1, r_corps2) =
        (m.role("nom"), m.role("valeur"), m.role("attribut:nom"), m.role("attribut:contexte"), m.role("attribut:texte"), m.role("corps#1"), m.role("corps#2"));
    let t = &mut m.t;
    // 1. une fonction neuve après f : `def g():\n    return 0`
    let v = t.open_version(Some(file)).unwrap();
    let g = t.version_create_calque(v, file, fonction, "g").unwrap();
    let (w_g, w_def, w_zero) = (t.intern("g").unwrap(), t.intern("définition").unwrap(), t.intern("0").unwrap());
    let name_g = t.version_occurrence_in(v, g, nom, &[(r_attr_nom, w_g), (r_contexte, w_def)]).unwrap();
    let zero = t.version_occurrence_in(v, g, litteral, &[(r_texte, w_zero)]).unwrap();
    let return_zero = t.version_occurrence_in(v, g, renvoi, &[(r_valeur, zero)]).unwrap();
    t.version_accumulate(v, g, r_nom, name_g, 1).unwrap();
    t.version_accumulate(v, g, r_corps1, return_zero, 1).unwrap();
    t.version_accumulate(v, file, r_corps2, g, 1).unwrap();
    let expected = "def f(a: int) -> bool:\n    return a\n\ndef g():\n    return 0\n";
    assert_eq!(t.render_source(file, Some(v)).unwrap(), expected);
    assert_ne!(t.resolve_name("g", file), Some(g)); // le nom du calque attend fold_into (la portée n'est pas versionnée)
    t.fold_into(v).unwrap();
    assert_eq!(t.source(file).unwrap(), expected);
    assert_eq!(t.resolve_name("g", file), Some(g));
    let span_text = |t: &Takalaya, node: NodeId| {
        let (_, start, end) = t.span(node).unwrap();
        t.source(file).unwrap()[start as usize..end as usize].to_string()
    };
    assert_eq!(span_text(t, g), "def g():\n    return 0");
    assert_eq!(span_text(t, zero), "0");
    // 2. une seconde version sur un nœud né dans la première : `0` → `1`
    let v2 = t.open_version(Some(file)).unwrap();
    let un = t.intern("1").unwrap();
    t.version_replace(v2, zero, un).unwrap();
    assert_eq!(t.render_source(file, Some(v2)).unwrap(), expected.replace("return 0", "return 1"));
    t.rewind_version(v2).unwrap();
    assert_eq!(t.render_source(file, Some(v2)).unwrap(), expected);
    // 3. le `return a` remplacé par un `return a` dont la valeur est un composé neuf de même type (un autre nom lu) : réécrit au
    //    plus près, les blancs d'origine gardés
    let (w_b, w_lecture) = (t.intern("b").unwrap(), t.intern("lecture").unwrap());
    let read_b = t.version_occurrence_in(v2, function, nom, &[(r_attr_nom, w_b), (r_contexte, w_lecture)]).unwrap();
    let return_b = t.version_compound_in(v2, function, renvoi, &[(r_valeur, read_b)], 1).unwrap().0;
    t.version_replace(v2, returned, return_b).unwrap();
    assert_eq!(t.render_source(file, Some(v2)).unwrap(), expected.replace("return a", "return b"));
    t.drop_version(v2).unwrap();
    let _ = (r_nom, r_corps1);
}

// ═══════════════════════════════ T11.40 — la condition sur le voisin lui-même (D106) ═══════════════════════════════

/// T11.40 — un terme sans chemin désigne le sujet lui-même : `{?←~vide}` lit le type du voisin précédent, `{?←!}` son absence. La
/// ligne vide qu'une définition met devant elle n'est écrite que si elle a un voisin précédent qui n'est ni une ligne vide ni une note
/// (le cas de `schéma:python` : les lignes vides et les commentaires sont des nœuds du bloc, Cortex PLAN-AGENT §11.7).
#[test]
fn t11_40_condition_on_the_neighbour_itself() {
    let mut t = Takalaya::new("en", FAMILIES);
    let s = Schema::new(&mut t, "schéma:bloc");
    let (bloc, instr, def, vide, note) = (s.ty(&mut t, "bloc"), s.ty(&mut t, "instr"), s.ty(&mut t, "déf"), s.ty(&mut t, "vide"), s.ty(&mut t, "note"));
    let (texte, lignes) = (s.role(&mut t, "attribut:texte"), s.role(&mut t, "attribut:lignes"));
    s.role(&mut t, "élément");
    template(&mut t, bloc, "{élément*}").unwrap();
    template(&mut t, instr, "\\n{attribut:texte}").unwrap();
    template(&mut t, def, "{?←~vide|←~note|←!}{:}\\N{;}\\ndef {attribut:texte}").unwrap();
    template(&mut t, vide, "{attribut:lignes×\n}").unwrap();
    template(&mut t, note, "\\n# {attribut:texte}").unwrap();
    let c = t.create_calque(None, bloc, "b").unwrap();
    let noeud = |t: &mut Takalaya, head: NodeId, role: NodeId, value: &str| {
        let word = if role == lignes { t.number(value).unwrap() } else { t.intern(value).unwrap() };
        t.compound_in(c, head, &[(role, word)], 1).unwrap().0
    };
    let x = noeud(&mut t, instr, texte, "x = 1");
    let f = noeud(&mut t, def, texte, "f");
    let (deux, zero) = (noeud(&mut t, vide, lignes, "2"), noeud(&mut t, vide, lignes, "0"));
    let c_note = noeud(&mut t, note, texte, "aide");
    let rendre = |t: &mut Takalaya, elements: &[NodeId]| {
        let parts: Vec<(NodeId, NodeId)> = elements.iter().enumerate().map(|(k, &e)| (s.ranked(t, "élément", k as u32 + 1), e)).collect();
        let b = t.compound_in(c, bloc, &parts, 1).unwrap().0;
        t.render_rules(b, None).unwrap()
    };
    assert_eq!(rendre(&mut t, &[x, f]), "x = 1\n\ndef f"); // un voisin qui est une instruction : la ligne vide de la règle
    assert_eq!(rendre(&mut t, &[f, x]), "def f\nx = 1"); // premier du bloc : pas de ligne vide
    assert_eq!(rendre(&mut t, &[x, deux, f]), "x = 1\n\n\ndef f"); // les lignes vides sont celles du nœud
    assert_eq!(rendre(&mut t, &[x, c_note, f]), "x = 1\n# aide\ndef f"); // une note juste au-dessus : collée
    assert_eq!(rendre(&mut t, &[x, zero, f]), "x = 1\ndef f"); // « aucune ligne vide ici » : un nœud de zéro ligne
    // D107 : un nœud écrit seul perd UN saut de ligne de tête (celui de sa première instruction), pas les lignes vides du début
    assert_eq!(rendre(&mut t, &[deux, x]), "\n\nx = 1");
}

// ═══════════════════════════════ T11.41 — un nœud fait de blancs garde son texte (D107) ═══════════════════════════════

/// T11.41 — les lignes vides d'un bloc sont un nœud dont l'étendue est leur texte (`\n\n`) : une instruction neuve insérée après elles,
/// le nœud déplacé ailleurs, puis consolidé : jamais de blancs doublés ni perdus ; après `fold_into`, son étendue est encore son texte.
#[test]
fn t11_41_a_node_made_of_blanks_keeps_its_text() {
    let mut t = Takalaya::new("en", FAMILIES);
    let s = Schema::new(&mut t, "schéma:bloc");
    let (fichier, instr, vide) = (s.ty(&mut t, "fichier"), s.ty(&mut t, "instr"), s.ty(&mut t, "vide"));
    let (texte, lignes) = (s.role(&mut t, "attribut:texte"), s.role(&mut t, "attribut:lignes"));
    let corps: Vec<NodeId> = (1..=4).map(|rank| s.ranked(&mut t, "corps", rank)).collect();
    template(&mut t, fichier, "{corps*}\\N").unwrap();
    template(&mut t, instr, "\\n{attribut:texte}").unwrap();
    template(&mut t, vide, "{attribut:lignes×\n}").unwrap();
    let source = "x = 1\n\n\ny = 2\n";
    let file = t.create_calque(None, fichier, "m.py").unwrap();
    t.set_source(file, source).unwrap();
    t.set_span(file, file, 0, source.len() as u32).unwrap();
    let (w_x, w_y, w_z, deux) = (t.intern("x = 1").unwrap(), t.intern("y = 2").unwrap(), t.intern("z = 3").unwrap(), t.number("2").unwrap());
    let x = t.occurrence_in(file, instr, &[(texte, w_x)], file, 0, 5).unwrap();
    let blancs = t.occurrence_in(file, vide, &[(lignes, deux)], file, 5, 7).unwrap(); // « \n\n » : la fin de la ligne de x, la ligne vide
    let y = t.occurrence_in(file, instr, &[(texte, w_y)], file, 8, 13).unwrap();
    for (rank, node) in [(0, x), (1, blancs), (2, y)] {
        t.accumulate(file, corps[rank], node, 1).unwrap();
    }
    assert_eq!(t.render_rules(file, None).unwrap(), source);
    // une instruction neuve après les lignes vides
    let v = t.open_version(Some(file)).unwrap();
    let z = t.version_occurrence_in(v, file, instr, &[(texte, w_z)]).unwrap();
    t.version_set(v, file, corps[2], y, 0).unwrap();
    t.version_accumulate(v, file, corps[2], z, 1).unwrap();
    t.version_accumulate(v, file, corps[3], y, 1).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "x = 1\n\n\nz = 3\ny = 2\n");
    t.fold_into(v).unwrap();
    let (_, debut, fin) = t.span(blancs).unwrap();
    assert_eq!((debut, fin), (5, 7));
    // les lignes vides déplacées après z, dans une seconde version : leur texte va avec elles
    let v = t.open_version(Some(file)).unwrap();
    t.version_set(v, file, corps[1], blancs, 0).unwrap();
    t.version_set(v, file, corps[2], z, 0).unwrap();
    t.version_accumulate(v, file, corps[1], z, 1).unwrap();
    t.version_accumulate(v, file, corps[2], blancs, 1).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "x = 1\nz = 3\n\n\ny = 2\n");
    t.fold_into(v).unwrap();
    let texte_neuf = t.render_source(file, None).unwrap();
    assert_eq!(texte_neuf, "x = 1\nz = 3\n\n\ny = 2\n");
    let (_, debut, fin) = t.span(blancs).unwrap();
    assert_eq!(&texte_neuf[debut as usize..fin as usize], "\n\n"); // l'étendue est encore le texte des lignes vides
    // lier puis délier dans la même étape d'une version : rien ne reste (`version_set` est un compte exact, D107)
    let v = t.open_version(Some(file)).unwrap();
    let w = t.version_occurrence_in(v, file, instr, &[(texte, w_y)]).unwrap();
    t.version_accumulate(v, file, corps[3], w, 1).unwrap();
    t.version_set(v, file, corps[3], w, 0).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), texte_neuf);
}

// ═══════════════════════════════ T11.42 — les noms d'une version (D108) ═══════════════════════════════

/// T11.42 — une variable neuve dénotée dans une version se résout à travers elle (pas dans la base avant `fold_into`, puis dans la
/// base) ; `rewind_version` l'oublie ; un calque déplacé (une méthode sortie de sa classe) a son `dans→` et son nom dans le nouveau
/// parent ; refus : un nom pris, un parent descendant du calque.
#[test]
fn t11_42_the_names_of_a_version() {
    let mut t = Takalaya::new("en", FAMILIES);
    let s = Schema::new(&mut t, "schéma:mini");
    let (fichier, classe, fonction, variable) = (s.ty(&mut t, "fichier"), s.ty(&mut t, "classe"), s.ty(&mut t, "fonction"), s.ty(&mut t, "variable"));
    let nom = s.role(&mut t, "attribut:nom");
    let file = t.create_calque(None, fichier, "m.py").unwrap();
    let c = t.create_calque(Some(file), classe, "C").unwrap();
    let m = t.create_calque(Some(c), fonction, "normaliser").unwrap();
    let f = t.create_calque(Some(file), fonction, "f").unwrap();
    let interne = t.create_calque(Some(c), fonction, "interne").unwrap();
    // une variable neuve dans f
    let v = t.open_version(Some(file)).unwrap();
    let w_total = t.intern("total").unwrap();
    let total = t.version_occurrence_in(v, f, variable, &[(nom, w_total)]).unwrap();
    t.version_denote_in_calque(v, f, "total", total).unwrap();
    assert_eq!(t.version_resolve_name(v, "total", f).unwrap(), Some(total));
    assert_ne!(t.resolve_name("total", f), Some(total)); // la base ne voit pas la variable (le mot « total » seulement)
    let autre = t.version_occurrence_in(v, f, variable, &[(nom, w_total)]).unwrap();
    assert!(matches!(t.version_denote_in_calque(v, f, "total", autre), Err(TakalayaError::Symbol(_)))); // le nom est pris
    t.commit_version(v).unwrap();
    // la méthode sortie de sa classe
    t.version_move_calque(v, m, file, None).unwrap();
    assert_eq!(t.version_resolve_name(v, "normaliser", file).unwrap(), Some(m));
    assert_eq!(t.version_resolve_name(v, "normaliser", c).unwrap(), Some(m)); // vue depuis la classe : dans le fichier
    assert_ne!(t.resolve_name("normaliser", file), Some(m));
    assert!(t.version_move_calque(v, c, interne, None).is_err()); // un parent descendant du calque : refusé
    t.rewind_version(v).unwrap(); // l'étape du déplacement oubliée, la variable reste
    assert_ne!(t.version_resolve_name(v, "normaliser", file).unwrap(), Some(m));
    assert_eq!(t.version_resolve_name(v, "total", f).unwrap(), Some(total));
    t.version_move_calque(v, m, file, None).unwrap();
    let g = t.version_create_calque(v, file, fonction, "g").unwrap(); // une fonction neuve : son nom se résout à travers la version
    assert_eq!(t.version_resolve_name(v, "g", f).unwrap(), Some(g));
    t.fold_into(v).unwrap();
    assert_eq!(t.resolve_name("total", f), Some(total));
    assert_eq!(t.calque_parent(m), Some(file));
    assert_eq!(t.resolve_name("normaliser", file), Some(m));
    assert_eq!(t.resolve_name("normaliser", c), Some(m)); // la classe ne le porte plus : trouvé dans le fichier
    assert!(!t.calque_members(c, None).contains(&m));
}

// ═══════════════════════════════ T11.59 — la réécriture au plus près garde la forme de la source (D121) ═══════════════════════════════

/// T11.59 — une fonction dont les paramètres sont écrits un par ligne reçoit un paramètre de plus dans une version : le séparateur écrit
/// est celui de la source (`,\n    `, avec la virgule finale gardée), pas celui du gabarit (`, `) ; une instruction rangée dans une
/// fonction neuve prend l'indentation de son nouveau bloc, pas celle de son ancienne place ; une fonction sur plusieurs lignes rangée
/// dans une fonction neuve est réindentée ligne à ligne (D122).
#[test]
fn t11_59_the_near_rewrite_keeps_the_source_form() {
    const MULTI: &str = "def f(\n    a,\n    b,\n):\n    return a\n";
    let mut t = Takalaya::new("en", FAMILIES);
    let python = Schema::new(&mut t, "schéma:python");
    let (fichier, fonction, parametre, nom, renvoi) =
        (python.ty(&mut t, "fichier"), python.ty(&mut t, "fonction"), python.ty(&mut t, "paramètre"), python.ty(&mut t, "nom"), python.ty(&mut t, "renvoi"));
    let (r_corps, r_nom, r_param, r_valeur, r_attr_nom, r_contexte) = (python.role(&mut t, "corps"), python.role(&mut t, "nom"),
        python.role(&mut t, "paramètre"), python.role(&mut t, "valeur"), python.role(&mut t, "attribut:nom"), python.role(&mut t, "attribut:contexte"));
    let _ = (r_corps, r_param);
    let (r_corps1, r_param1, r_param2, r_param3) = (python.ranked(&mut t, "corps", 1), python.ranked(&mut t, "paramètre", 1),
        python.ranked(&mut t, "paramètre", 2), python.ranked(&mut t, "paramètre", 3));
    template(&mut t, fichier, "{corps*}").unwrap();
    template(&mut t, fonction, "{@4}{?←}\\N{;}\\ndef {nom}({paramètre*, }):{corps/    }").unwrap();
    template(&mut t, parametre, "{nom}").unwrap();
    template(&mut t, nom, "{attribut:nom}").unwrap();
    template(&mut t, renvoi, "\\nreturn[ {valeur}]").unwrap();
    let file = t.create_calque(None, fichier, "m.py").unwrap();
    t.set_source(file, MULTI).unwrap();
    t.set_span(file, file, 0, MULTI.len() as u32).unwrap();
    let function = t.create_calque(Some(file), fonction, "f").unwrap();
    t.set_span(function, file, 0, MULTI.len() as u32 - 1).unwrap();
    let at = |text: &str| MULTI.find(text).unwrap() as u32;
    let occurrence = |t: &mut Takalaya, calque: NodeId, name: &str, context: &str, start: u32| {
        let (word, ctx) = (t.intern(name).unwrap(), t.intern(context).unwrap());
        t.occurrence_in(calque, nom, &[(r_attr_nom, word), (r_contexte, ctx)], file, start, start + name.len() as u32).unwrap()
    };
    let name_f = occurrence(&mut t, function, "f", "définition", 4);
    let name_a = occurrence(&mut t, function, "a", "paramètre", at("a,"));
    let name_b = occurrence(&mut t, function, "b", "paramètre", at("b,"));
    let param_a = t.occurrence_in(function, parametre, &[(r_nom, name_a)], file, at("a,"), at("a,") + 1).unwrap();
    let param_b = t.occurrence_in(function, parametre, &[(r_nom, name_b)], file, at("b,"), at("b,") + 1).unwrap();
    let read_a = occurrence(&mut t, function, "a", "lecture", at("return a") + 7);
    let returned = t.occurrence_in(function, renvoi, &[(r_valeur, read_a)], file, at("return a"), at("return a") + 8).unwrap();
    for (role, target) in [(r_nom, name_f), (r_param1, param_a), (r_param2, param_b), (r_corps1, returned)] {
        t.accumulate(function, role, target, 1).unwrap();
    }
    t.accumulate(file, r_corps1, function, 1).unwrap();
    assert_eq!(t.render_source(file, None).unwrap(), MULTI);
    // un paramètre de plus : le séparateur de la source
    let v = t.open_version(Some(file)).unwrap();
    let (word_c, word_p) = (t.intern("c").unwrap(), t.intern("paramètre").unwrap());
    let name_c = t.version_occurrence_in(v, function, nom, &[(r_attr_nom, word_c), (r_contexte, word_p)]).unwrap();
    let param_c = t.version_occurrence_in(v, function, parametre, &[(r_nom, name_c)]).unwrap();
    t.version_accumulate(v, function, r_param3, param_c, 1).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "def f(\n    a,\n    b,\n    c,\n):\n    return a\n");
    t.drop_version(v).unwrap();
    // le `return a` rangé dans une fonction neuve `g` imbriquée dans `f` : l'indentation de son nouveau bloc (8 espaces), pas l'ancienne (4)
    let w = t.open_version(Some(file)).unwrap();
    let g = t.version_create_calque(w, function, fonction, "g").unwrap();
    let word_g = t.intern("g").unwrap();
    let word_def = t.intern("définition").unwrap();
    let name_g = t.version_occurrence_in(w, g, nom, &[(r_attr_nom, word_g), (r_contexte, word_def)]).unwrap();
    t.version_accumulate(w, g, r_nom, name_g, 1).unwrap();
    t.version_set(w, function, r_corps1, returned, 0).unwrap();
    t.version_accumulate(w, function, r_corps1, g, 1).unwrap();
    t.version_accumulate(w, g, r_corps1, returned, 1).unwrap();
    assert_eq!(t.render_source(file, Some(w)).unwrap(), "def f(\n    a,\n    b,\n):\n    def g():\n        return a\n");
    t.drop_version(w).unwrap();
    // D122 : `f` entière (sur plusieurs lignes) rangée dans une fonction neuve `h` du fichier : chacune de ses lignes suit
    let x = t.open_version(Some(file)).unwrap();
    let h = t.version_create_calque(x, file, fonction, "h").unwrap();
    let word_h = t.intern("h").unwrap();
    let name_h = t.version_occurrence_in(x, h, nom, &[(r_attr_nom, word_h), (r_contexte, word_def)]).unwrap();
    t.version_accumulate(x, h, r_nom, name_h, 1).unwrap();
    t.version_set(x, file, r_corps1, function, 0).unwrap();
    t.version_accumulate(x, file, r_corps1, h, 1).unwrap();
    t.version_accumulate(x, h, r_corps1, function, 1).unwrap();
    assert_eq!(t.render_source(file, Some(x)).unwrap(), "def h():\n    def f(\n        a,\n        b,\n    ):\n        return a\n");
}

/// T11.60 — D123 : un calque renommé dans une version : le nom neuf le désigne à travers la version (la base garde l'ancien) ; refusé
/// s'il est pris dans le parent ; après `fold_into`, la portée et `name` suivent.
#[test]
fn t11_60_a_calque_renamed_in_a_version() {
    let mut m = mini();
    let (file, function) = (m.file, m.function);
    let t = &mut m.t;
    let v = t.open_version(Some(file)).unwrap();
    t.version_rename_calque(v, function, "g").unwrap();
    assert_eq!(t.version_resolve_name(v, "g", file).unwrap(), Some(function));
    assert_eq!(t.version_name(v, function).unwrap().as_deref(), Some("g"));
    assert_eq!(t.resolve_name("f", file), Some(function));                                   // la base ne voit rien
    let fonction = t.calque_type(function).unwrap();
    let other = t.version_create_calque(v, file, fonction, "h").unwrap();
    assert!(matches!(t.version_rename_calque(v, other, "g"), Err(TakalayaError::Symbol(_))));
    t.fold_into(v).unwrap();
    assert_eq!(t.resolve_name("g", file), Some(function));
    assert_eq!(t.name(function), Some("g"));
}

// ═══════════════════════════════ T11.61 — les blancs d'une partie retirée ou remplacée (D125) ═══════════════════════════════

/// T11.61 — D125 : (1) les lignes vides retirées devant une définition (dont la règle met une ligne vide quand son voisin n'est pas
/// une ligne vide) : la définition garde un saut de ligne et la ligne vide de sa règle, au lieu de `x = 1def b` ; (2) des lignes vides
/// remplacées par d'autres (`lignes: 2` → `1`) : le texte de la neuve, pas celui de l'ancienne ; (3) une instruction existante rangée
/// dans une définition neuve écrite par sa règle, après une instruction neuve : ses blancs de tête écrits.
#[test]
fn t11_61_the_blanks_of_a_removed_or_replaced_part() {
    let mut t = Takalaya::new("en", FAMILIES);
    let s = Schema::new(&mut t, "schéma:bloc");
    let (fichier, instr, vide, def) = (s.ty(&mut t, "fichier"), s.ty(&mut t, "instr"), s.ty(&mut t, "vide"), s.ty(&mut t, "déf"));
    let (texte, lignes) = (s.role(&mut t, "attribut:texte"), s.role(&mut t, "attribut:lignes"));
    let corps: Vec<NodeId> = (1..=4).map(|rank| s.ranked(&mut t, "corps", rank)).collect();
    template(&mut t, fichier, "{corps*}\\N").unwrap();
    template(&mut t, instr, "\\n{attribut:texte}").unwrap();
    template(&mut t, vide, "{attribut:lignes×\n}").unwrap();
    template(&mut t, def, "{?←~vide|←!}{:}\\N{;}\\n{attribut:texte}:{corps/    }").unwrap();
    let source = "x = 1\n\n\ndef b:\n    pass\n";
    let file = t.create_calque(None, fichier, "m.py").unwrap();
    t.set_source(file, source).unwrap();
    t.set_span(file, file, 0, source.len() as u32).unwrap();
    let (w_x, w_b, w_pass, w_z, deux, un) =
        (t.intern("x = 1").unwrap(), t.intern("def b").unwrap(), t.intern("pass").unwrap(), t.intern("z = 3").unwrap(), t.number("2").unwrap(), t.number("1").unwrap());
    let x = t.occurrence_in(file, instr, &[(texte, w_x)], file, 0, 5).unwrap();
    let blancs = t.occurrence_in(file, vide, &[(lignes, deux)], file, 5, 7).unwrap();
    let b = t.create_calque(Some(file), def, "b").unwrap();
    t.set_span(b, file, 8, source.len() as u32 - 1).unwrap();
    t.accumulate(b, texte, w_b, 1).unwrap();
    let pass = t.occurrence_in(b, instr, &[(texte, w_pass)], file, 19, 23).unwrap();
    t.accumulate(b, corps[0], pass, 1).unwrap();
    for (rank, node) in [(0, x), (1, blancs), (2, b)] {
        t.accumulate(file, corps[rank], node, 1).unwrap();
    }
    assert_eq!(t.render_source(file, None).unwrap(), source);
    // (1) les lignes vides retirées : la règle de la définition remet sa ligne vide
    let v = t.open_version(Some(file)).unwrap();
    t.version_set(v, file, corps[1], blancs, 0).unwrap();
    t.version_set(v, file, corps[2], b, 0).unwrap();
    t.version_accumulate(v, file, corps[1], b, 1).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "x = 1\n\ndef b:\n    pass\n");
    t.drop_version(v).unwrap();
    // (2) deux lignes vides remplacées par une
    let v = t.open_version(Some(file)).unwrap();
    let une = t.version_occurrence_in(v, file, vide, &[(lignes, un)]).unwrap();
    t.version_replace(v, blancs, une).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "x = 1\n\ndef b:\n    pass\n");
    t.drop_version(v).unwrap();
    // (3) `x = 1` rangé dans une définition neuve `c`, après une instruction neuve `z = 3`
    let v = t.open_version(Some(file)).unwrap();
    let c = t.version_create_calque(v, file, def, "c").unwrap();
    let w_c = t.intern("def c").unwrap();
    t.version_accumulate(v, c, texte, w_c, 1).unwrap();
    let z = t.version_occurrence_in(v, c, instr, &[(texte, w_z)]).unwrap();
    t.version_set(v, file, corps[0], x, 0).unwrap();
    t.version_accumulate(v, file, corps[0], c, 1).unwrap();
    t.version_accumulate(v, c, corps[0], z, 1).unwrap();
    t.version_accumulate(v, c, corps[1], x, 1).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "def c:\n    z = 3\n    x = 1\n\n\ndef b:\n    pass\n");
}

// ═══════════════════════════════ T11.62 — un nœud recopié dans un autre contexte (D126) ═══════════════════════════════

/// T11.62 — D126 : un `si` écrit `elif` dans le `sinon` de son parent (son étendue commence à `elif`) : (1) devenu une instruction du
/// fichier, il s'écrit `if` ; (2) rangé dans un bloc `else:` (le parent marqué `sinon_bloc`), il s'écrit `if`, à l'indentation du bloc,
/// ses lignes réindentées ; (3) un paramètre écrit `*, b` comme premier mot-clé seul, qui ne l'est plus : `b`.
#[test]
fn t11_62_a_node_copied_in_another_context() {
    let mut t = Takalaya::new("en", FAMILIES);
    let s = Schema::new(&mut t, "schéma:bloc");
    let (fichier, instr, si, fonction, parametre) =
        (s.ty(&mut t, "fichier"), s.ty(&mut t, "instr"), s.ty(&mut t, "si"), s.ty(&mut t, "fonction"), s.ty(&mut t, "paramètre"));
    let (texte, condition, bloc, sorte) = (s.role(&mut t, "attribut:texte"), s.role(&mut t, "attribut:condition"), s.role(&mut t, "attribut:sinon_bloc"), s.role(&mut t, "attribut:sorte"));
    s.role(&mut t, "sinon");
    s.role(&mut t, "paramètre");
    let corps: Vec<NodeId> = (1..=2).map(|rank| s.ranked(&mut t, "corps", rank)).collect();
    let sinon1 = s.ranked(&mut t, "sinon", 1);
    let params: Vec<NodeId> = (1..=3).map(|rank| s.ranked(&mut t, "paramètre", rank)).collect();
    template(&mut t, fichier, "{corps*}\\N").unwrap();
    template(&mut t, instr, "\\n{attribut:texte}").unwrap();
    template(&mut t, si, "\\n{?»elif}elif{:}if{;} {attribut:condition}:{corps/    }{?sinon~si&!attribut:sinon_bloc}{sinon»elif*}{:}[\\nelse:{sinon/    }]{;}").unwrap();
    template(&mut t, fonction, "\\ndef f({paramètre*, }):{corps/    }").unwrap();
    template(&mut t, parametre, "{?attribut:sorte=kw&←attribut:sorte≠kw}*, {;}{attribut:texte}").unwrap();
    let source = "if t:\n    a\nelif s:\n    b\ndef f(x, *, k):\n    pass\n";
    let at = |text: &str| source.find(text).unwrap() as u32;
    let file = t.create_calque(None, fichier, "m.py").unwrap();
    t.set_source(file, source).unwrap();
    t.set_span(file, file, 0, source.len() as u32).unwrap();
    let word = |t: &mut Takalaya, text: &str| t.intern(text).unwrap();
    let (w_t, w_s, w_a, w_b) = (word(&mut t, "t"), word(&mut t, "s"), word(&mut t, "a"), word(&mut t, "b"));
    let a = t.occurrence_in(file, instr, &[(texte, w_a)], file, at("a\n"), at("a\n") + 1).unwrap();
    let b = t.occurrence_in(file, instr, &[(texte, w_b)], file, at("b\n"), at("b\n") + 1).unwrap();
    let interieur = t.occurrence_in(file, si, &[(condition, w_s), (corps[0], b)], file, at("elif"), at("b\n") + 1).unwrap();
    let exterieur = t.occurrence_in(file, si, &[(condition, w_t), (corps[0], a), (sinon1, interieur)], file, 0, at("b\n") + 1).unwrap();
    t.accumulate(file, corps[0], exterieur, 1).unwrap();
    let f = t.create_calque(Some(file), fonction, "f").unwrap();
    t.set_span(f, file, at("def"), source.len() as u32 - 1).unwrap();
    let (w_x, w_k, w_pass, pos, kw) = (word(&mut t, "x"), word(&mut t, "k"), word(&mut t, "pass"), word(&mut t, "pos"), word(&mut t, "kw"));
    let px = t.occurrence_in(f, parametre, &[(texte, w_x), (sorte, pos)], file, at("x,"), at("x,") + 1).unwrap();
    let pk = t.occurrence_in(f, parametre, &[(texte, w_k), (sorte, kw)], file, at("*, k"), at("*, k") + 4).unwrap();
    let pass = t.occurrence_in(f, instr, &[(texte, w_pass)], file, at("pass"), at("pass") + 4).unwrap();
    for (role, node) in [(params[0], px), (params[1], pk), (corps[0], pass)] {
        t.accumulate(f, role, node, 1).unwrap();
    }
    t.accumulate(file, corps[1], f, 1).unwrap();
    assert_eq!(t.render_source(file, None).unwrap(), source);
    // (1) le `elif s` devient l'instruction du fichier
    let v = t.open_version(Some(file)).unwrap();
    t.version_set(v, file, corps[0], exterieur, 0).unwrap();
    t.version_accumulate(v, file, corps[0], interieur, 1).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "if s:\n    b\ndef f(x, *, k):\n    pass\n");
    t.drop_version(v).unwrap();
    // (2) le parent écrit son `sinon` dans un bloc `else:`
    let v = t.open_version(Some(file)).unwrap();
    let vrai = t.intern("True").unwrap();
    let neuf = t.version_occurrence_in(v, file, si, &[(condition, w_t), (corps[0], a), (sinon1, interieur), (bloc, vrai)]).unwrap();
    t.version_replace(v, exterieur, neuf).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "if t:\n    a\nelse:\n    if s:\n        b\ndef f(x, *, k):\n    pass\n");
    t.drop_version(v).unwrap();
    // (3) un mot-clé seul neuf `j` avant `k` : `*, j, k`
    let v = t.open_version(Some(file)).unwrap();
    let w_j = word(&mut t, "j");
    let pj = t.version_occurrence_in(v, f, parametre, &[(texte, w_j), (sorte, kw)]).unwrap();
    t.version_set(v, f, params[1], pk, 0).unwrap();
    t.version_accumulate(v, f, params[1], pj, 1).unwrap();
    t.version_accumulate(v, f, params[2], pk, 1).unwrap();
    assert_eq!(t.render_source(file, Some(v)).unwrap(), "if t:\n    a\nelif s:\n    b\ndef f(x, *, j, k):\n    pass\n");
}

// ═══════════════════════════════ T11.63 — une liste neuve coupée à une largeur (D131) ═══════════════════════════════

/// T11.63 — D131 : un tableau écrit par ses seules règles, sur une ligne s'il tient dans la largeur (`{?≤N}`), sinon son contenu sur
/// une ligne à lui (un pas plus loin), sinon un élément par ligne (`{R¶PAS¶SÉP}`) ; ou rempli, chaque ligne continuée sous la colonne
/// notée (`{⇤}`, `{R⇥SÉP}`) ; `{?≤}` lit la largeur de la plus longue ligne du texte source du fichier, `{?≤N+}` la plus grande des
/// deux.
#[test]
fn t11_63_a_new_list_cut_at_a_width() {
    let mut t = Takalaya::new("en", FAMILIES);
    let s = Schema::new(&mut t, "schéma:tableaux");
    let (document, tableau, nombre, rempli) = (s.ty(&mut t, "document"), s.ty(&mut t, "tableau"), s.ty(&mut t, "nombre"), s.ty(&mut t, "rempli"));
    let texte = s.role(&mut t, "attribut:texte");
    s.role(&mut t, "élément");
    let elements: Vec<NodeId> = (1..=6).map(|rank| s.ranked(&mut t, "élément", rank)).collect();
    template(&mut t, nombre, "{attribut:texte}").unwrap();
    template(&mut t, tableau, "{?≤20}\\[{élément*, }\\]{:}{?≤20}\\[\\n    {élément*, }\\n\\]{:}\\[{élément¶    ¶,},\\n\\]{;}{;}").unwrap();
    template(&mut t, rempli, "{?≤20}\\[{élément*, }\\]{:}\\[{⇤}{élément⇥, }\\]{;}").unwrap();
    let doc = t.create_calque(None, document, "d.json").unwrap();
    let liste = |t: &mut Takalaya, head: NodeId, valeurs: &[&str]| {
        let parts: Vec<(NodeId, NodeId)> = valeurs.iter().enumerate().map(|(index, valeur)| {
            let word = t.intern(valeur).unwrap();
            (elements[index], t.compound_in(doc, nombre, &[(texte, word)], 1).unwrap().0)
        }).collect();
        t.compound_in(doc, head, &parts, 1).unwrap().0
    };
    let court = liste(&mut t, tableau, &["1", "2", "3"]);
    assert_eq!(t.render_rules(court, None).unwrap(), "[1, 2, 3]");
    // le contenu sur une ligne à lui : `nom_long = [10, 20, 30]` (24 colonnes) ne tient pas, `    10, 20, 30` (14) tient
    let affectation = s.ty(&mut t, "affectation");
    let valeur = s.role(&mut t, "valeur");
    template(&mut t, affectation, "nom_long = {valeur}").unwrap();
    let moyen = liste(&mut t, tableau, &["10", "20", "30"]);
    let affecte = t.compound_in(doc, affectation, &[(valeur, moyen)], 1).unwrap().0;
    assert_eq!(t.render_rules(affecte, None).unwrap(), "nom_long = [\n    10, 20, 30\n]");
    let long = liste(&mut t, tableau, &["100000", "200000", "300000"]);
    assert_eq!(t.render_rules(long, None).unwrap(), "[\n    100000,\n    200000,\n    300000,\n]");
    let plein = liste(&mut t, rempli, &["1000", "2000", "3000", "4000", "5000", "6000"]);
    assert_eq!(t.render_rules(plein, None).unwrap(), "[1000, 2000, 3000,\n 4000, 5000, 6000]");
    // `{?≤}` : la largeur de la plus longue ligne du fichier source (ici 40) ; `{?≤N+}` : au moins N
    let (fichier, ligne) = (s.ty(&mut t, "fichier"), s.ty(&mut t, "ligne"));
    s.role(&mut t, "corps");
    let corps1 = s.ranked(&mut t, "corps", 1);
    template(&mut t, fichier, "{corps*}").unwrap();
    template(&mut t, ligne, "{?≤}\\[{élément*, }\\]{:}\\[{élément¶  ¶,}\\n\\]{;}").unwrap();
    let source = "x".repeat(40) + "\n";
    let file = t.create_calque(None, fichier, "f.txt").unwrap();
    t.set_source(file, &source).unwrap();
    t.set_span(file, file, 0, source.len() as u32).unwrap();
    let parts: Vec<(NodeId, NodeId)> = ["aaaaaaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbbbbbbbbbbb"].iter().enumerate().map(|(index, valeur)| {
        let word = t.intern(valeur).unwrap();
        (elements[index], t.compound_in(file, nombre, &[(texte, word)], 1).unwrap().0)
    }).collect();
    let neuf = t.compound_in(file, ligne, &parts, 1).unwrap().0;
    t.accumulate(file, corps1, neuf, 1).unwrap();
    assert_eq!(t.render_rules(file, None).unwrap(), "[\n  aaaaaaaaaaaaaaaaaaaa,\n  bbbbbbbbbbbbbbbbbbbbbbbbb\n]"); // 47 > 40
    let au_moins = s.ty(&mut t, "ligne_au_moins");
    template(&mut t, au_moins, "{?≤50+}\\[{élément*, }\\]{:}\\[{élément¶  ¶,}\\n\\]{;}").unwrap();
    let neuf_large = t.compound_in(file, au_moins, &parts, 1).unwrap().0;
    assert_eq!(t.render_rules(neuf_large, None).unwrap(), "[aaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbb]"); // 47 ≤ max(50, 40)
}

// ═══════════════════════════════ T11.64 — le rendu lu dans l'archive (D133) ═══════════════════════════════

/// T11.64 — la base à deux calques de Cortex en petit : le fichier Python de `mini` (un texte source, des étendues) et un calque de
/// faits (`conversation` → `tour 1`) dont le type a un gabarit ; un fait cite la fonction du fichier. Sauvée puis ouverte par mmap :
/// pour CHAQUE id, `ArchivedView::render_rules` et `render_node` rendent ce que la base chargée rend (le texte, ou la même erreur).
#[test]
fn t11_64_render_on_the_archive_equals_the_loaded_base() {
    let mut m = mini();
    let function = m.function;
    let t = &mut m.t;
    let faits = Schema::new(t, "schéma:conversation");
    let (conversation, tour, fait, resultat) = (faits.ty(t, "conversation"), faits.ty(t, "tour"), faits.ty(t, "fait"), faits.ty(t, "résultat_de_test"));
    let (sujet, valeur, test, verdict) = (faits.role(t, "sujet"), faits.role(t, "valeur"), faits.role(t, "test"), faits.role(t, "verdict"));
    template(t, fait, "{sujet} = {valeur}").unwrap();
    template(t, resultat, "{test} : {verdict}[ ({valeur})]").unwrap();
    let calque_conversation = t.create_calque(None, conversation, "conversation").unwrap();
    let tour1 = t.create_calque(Some(calque_conversation), tour, "tour 1").unwrap();
    let (soeur, paule, reussi) = (t.intern("my sister").unwrap(), t.intern("Paule").unwrap(), t.intern("réussi").unwrap());
    let ecrit = t.compound_in(tour1, fait, &[(sujet, soeur), (valeur, paule)], 1).unwrap().0;
    let verdict_f = t.compound_in(tour1, resultat, &[(test, function), (verdict, reussi)], 1).unwrap().0;
    let sans_gabarit = t.compound_in(tour1, conversation, &[(sujet, paule)], 1).unwrap().0;
    assert_eq!(t.render_rules(ecrit, None).unwrap(), "my sister = Paule");
    let dir = std::env::temp_dir().join(format!("takalaya_t11_64_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("deux_calques.rkyv");
    t.save(&path).unwrap();
    let view = takalaya::archive::ArchivedView::open(&path).unwrap();
    assert_eq!(view.render_rules(ecrit).unwrap(), "my sister = Paule");
    assert_eq!(view.render_rules(verdict_f).unwrap(), t.render_rules(verdict_f, None).unwrap());
    assert!(matches!(view.render_rules(sans_gabarit), Err(TakalayaError::NoText(_))));
    assert_eq!(view.render_rules(m.file).unwrap(), "def f(a: int) -> bool:\n    return a"); // le fichier par ses seules règles
    assert_eq!(view.render_node(m.returned).unwrap(), "return a");                          // un nœud existant : son texte source
    let (mut texts, mut errors) = (0, 0);
    for node_id in 1..t.allocated() {
        let (loaded, archived) = (t.render_rules(node_id, None), view.render_rules(node_id));
        assert_eq!(format!("{loaded:?}"), format!("{archived:?}"), "render_rules #{node_id}");
        let (loaded_node, archived_node) = (t.render_node(node_id, None), view.render_node(node_id));
        assert_eq!(format!("{loaded_node:?}"), format!("{archived_node:?}"), "render_node #{node_id}");
        if loaded.is_ok() { texts += 1 } else { errors += 1 }
    }
    assert!(texts > 30 && errors > 0, "{texts} textes, {errors} refus");
    std::fs::remove_dir_all(&dir).ok();
}

/// T11.66 — sur un fichier réel (ignoré ; le chemin par `TAKALAYA_BASE_REELLE`, la base à deux calques de Cortex,
/// `poc/data/calques/code-et-tests.rkyv`) : pour chaque id, `render_rules` lu dans l'archive = lu dans la base chargée ; `root_calques`
/// = le parcours de tous les ids, sur les deux ; les temps de chaque lecture.
/// Exemple : `TAKALAYA_BASE_REELLE=…/code-et-tests.rkyv cargo test --release --test rendu -- --ignored --nocapture t11_66`.
#[test]
#[ignore]
fn t11_66_render_and_roots_on_a_real_file() {
    let Ok(real) = std::env::var("TAKALAYA_BASE_REELLE") else {
        println!("TAKALAYA_BASE_REELLE absent : rien à faire");
        return;
    };
    let path = std::path::Path::new(&real);
    let started = std::time::Instant::now();
    let t = Takalaya::load(path).unwrap();
    let load_time = started.elapsed();
    let started = std::time::Instant::now();
    let view = takalaya::archive::ArchivedView::open(path).unwrap();
    let open_time = started.elapsed();
    // les racines
    let started = std::time::Instant::now();
    let brute: Vec<NodeId> = (1..t.allocated()).filter(|&node_id| t.is(node_id, CALQUE) && t.calque_parent(node_id).is_none()).collect();
    let brute_time = started.elapsed();
    let started = std::time::Instant::now();
    let roots = t.root_calques();
    let roots_time = started.elapsed();
    let started = std::time::Instant::now();
    let archived_roots = view.root_calques();
    let archived_roots_time = started.elapsed();
    assert_eq!(roots, brute);
    assert_eq!(archived_roots, roots);
    let names: Vec<&str> = roots.iter().map(|&node_id| t.name(node_id).unwrap_or("?")).collect();
    println!("T11.66 {} ids ; chargement {load_time:?}, ouverture {open_time:?}", t.allocated());
    println!("T11.66 racines : {} ({names:?}) ; root_calques base {roots_time:?}, archive {archived_roots_time:?} ; parcours des ids {brute_time:?}", roots.len());
    // le rendu : chaque id, sur les deux
    let (mut texts, mut errors) = (0usize, 0usize);
    let (mut loaded_time, mut archived_time) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    let (mut fact_lines, mut fact_loaded, mut fact_archived) = (0usize, std::time::Duration::ZERO, std::time::Duration::ZERO);
    for node_id in 1..t.allocated() {
        let started = std::time::Instant::now();
        let loaded = t.render_rules(node_id, None);
        let loaded_elapsed = started.elapsed();
        let started = std::time::Instant::now();
        let archived = view.render_rules(node_id);
        let archived_elapsed = started.elapsed();
        loaded_time += loaded_elapsed;
        archived_time += archived_elapsed;
        assert_eq!(format!("{loaded:?}"), format!("{archived:?}"), "render_rules #{node_id}");
        match loaded {
            Ok(text) => {
                texts += 1;
                // une ligne de fait : un composé rendu sur une seule ligne, hors d'un fichier source
                if t.is_compound(node_id) && t.span(node_id).is_none() && !text.contains('\n') {
                    fact_lines += 1;
                    fact_loaded += loaded_elapsed;
                    fact_archived += archived_elapsed;
                }
            }
            Err(_) => errors += 1,
        }
    }
    println!(
        "T11.66 render_rules sur {} ids : {texts} textes, {errors} refus, identiques ; base {loaded_time:?}, archive {archived_time:?}",
        t.allocated() - 1
    );
    if fact_lines > 0 {
        println!(
            "T11.66 lignes de faits (composés sans étendue, une ligne) : {fact_lines} ; par ligne : base {:?}, archive {:?}",
            fact_loaded / fact_lines as u32,
            fact_archived / fact_lines as u32
        );
    }
}

//! La fixture des tests du plan de fusion F1 (T11.76 à T11.80) : une base de code comme l'analyseur Python de Cortex l'écrit — le cas du
//! plan (une fonction et ses appelants dans plusieurs fichiers), en petit.
#![allow(dead_code)]
use super::profile::FAMILIES;
use takalaya::reserved::{ROLE, TYPE};
use takalaya::{NodeId, Takalaya};

/// Une base de code comme l'analyseur Python l'écrit : un projet, deux fichiers, la fonction `f` (un calque) appelée trois fois dans
/// `a.py` et une fois dans `b.py` — le cas du plan (une fonction et ses appelants dans plusieurs fichiers), en petit.
#[allow(dead_code)]
pub struct Code {
    pub t: Takalaya,
    pub schema: NodeId,
    pub projet: NodeId,
    pub a_py: NodeId,
    pub b_py: NodeId,
    pub f_def: NodeId,
    pub appels: Vec<NodeId>,
    pub arguments: Vec<NodeId>,
    pub appel_type: NodeId,
    pub nom_type: NodeId,
    pub fonction_type: NodeId,
    pub attribut_nom: NodeId,
    pub contexte: NodeId,
    pub fonction_role: NodeId,
    pub argument_1: NodeId,
    pub corps_1: NodeId,
    pub lecture: NodeId,
    pub x_word: NodeId,
    pub y_word: NodeId,
}

pub const A_PY: &str = "def f(x):\n    return x\nf(x)\nf(x)\nf(x)\n";
pub const B_PY: &str = "f(x)\n";

pub fn code(reversed: bool) -> Code {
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
    let (lecture, x_word, y_word) = (t.intern("lecture").unwrap(), t.intern("x").unwrap(), t.intern("y").unwrap());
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
    Code { t, schema, projet, a_py, b_py, f_def, appels, arguments, appel_type, nom_type, fonction_type, attribut_nom, contexte, fonction_role, argument_1, corps_1, lecture, x_word, y_word }
}


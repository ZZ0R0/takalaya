//! Le pont PyO3 (étape 10, pas 3 — avancé après l'étape 5 par D59) : une classe Python `Takalaya` qui enveloppe LA FAÇADE,
//! jamais `Memory`. Tout traverse le pont par ids (D56) : Cortex résout ses mots (`intern`, `role`, `vocabulary_id`), puis écrit
//! et lit par ids ; `name(id)` et `render(id)` à la demande, pour afficher. Chaque méthode traduit les types Python (un
//! `list[tuple[int, int]]` devient un `Vec<(u32, u32)>` sans aide) et délègue à `self.0` : aucune logique ici.
//!
//! Expose toute la façade : les étapes 1 à 5, 7, 8, 9, 10 (PMI vivant, familles libres) et 11 (les calques imbriqués, D73 : calques,
//! portée, rang, schémas et règles, versions, étendues et rendu, comptes par sous-arbre ; `Archive` en a les lectures).
//!
//! D60 : deux classes de LECTURE SEULE sur des bases sauvées, sans les charger : `Archive` (une base, `Archive.open(chemin)`, les
//! mêmes noms de méthodes que `Takalaya`, des ids `int` 32 bits) et `Archives` (plusieurs bases lues comme une seule,
//! `Archives.open([chemins])`, des ids `int` 64 bits `base << 40 | id`, le vocabulaire accordé par le nom). `Takalaya.save` reste la
//! seule écriture sur le disque.
use crate::archive::{ArchivedView, Archives};
use crate::lines::{GlobalLinesQuery, LinesQuery};
use crate::memory::Skeleton;
use crate::schema::{Prose, Rule, RuleSpec};
use crate::walk::{self, Cursors, Frontier, Operation, Ordering3, Tree, Verdict};
use crate::{Families, Takalaya, TakalayaError};
use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyValueError};
use pyo3::prelude::*;
use pyo3::buffer::PyBuffer;
use pyo3::types::{PyBytes, PyString, PyTuple};
use std::collections::HashMap;
use std::path::Path;

create_exception!(takalaya, TakalayaException, PyException); // PAS « MemoryError » : ce nom existe déjà en Python

impl From<TakalayaError> for PyErr {
    /// from — À quoi ça sert : faire du `?` sur une erreur de la façade une exception Python. Exemple : `intern("")` lève
    /// `TakalayaError` avec le message « nom vide ». Ce qu'elle fait : rend `TakalayaException::new_err(error.to_string())`.
    fn from(error: TakalayaError) -> PyErr {
        TakalayaException::new_err(error.to_string())
    }
}

/// Un chemin de preuve aplati pour Python : (arêtes (source, rôle, cible), score, polarité : vrai = « oui »).
type PyPath = (Vec<(u32, u32, u32)>, f32, bool);
/// La réponse de `fill` aplatie pour Python : (verdict « yes » / « no » / « unknown », masse des oui, masse des non, chemins).
type PyAnswer = (&'static str, f32, f32, Vec<PyPath>);

/// Une règle lue (D85), aplatie pour Python : un dictionnaire `{"id", "calque", "sorte", "cible", "au_moins", "au_plus", "pour",
/// "compte"}` ; une partie absente vaut `None`.
type PyRule = HashMap<&'static str, Option<u32>>;

/// rule_to_py — À quoi ça sert : une `Rule` en dictionnaire Python. Exemple : `{"id": 950, "calque": 900, "sorte": 24, "cible": 900,
/// "au_moins": None, "au_plus": None, "pour": None, "compte": 1}`. Ce qu'elle fait : un champ par clé.
fn rule_to_py(rule: Rule) -> PyRule {
    HashMap::from([
        ("id", Some(rule.id)),
        ("calque", Some(rule.anchor)),
        ("sorte", Some(rule.spec.sort)),
        ("cible", rule.spec.target),
        ("au_moins", rule.spec.at_least),
        ("au_plus", rule.spec.at_most),
        ("pour", rule.spec.value),
        ("compte", Some(rule.count)),
    ])
}

/// spec_of — Ce qu'elle fait : les arguments Python d'une règle en `RuleSpec`.
fn spec_of(sort: u32, target: Option<u32>, at_least: Option<u32>, at_most: Option<u32>, value: Option<u32>) -> RuleSpec {
    RuleSpec { sort, target, at_least, at_most, value }
}

/// prose_to_py — À quoi ça sert : les ids de la prose (D84) en dictionnaire, par leurs noms : `p["polarité"]`, `p["non"]`.
/// Ce qu'elle fait : un nom par champ de `Prose`.
fn prose_to_py(prose: Prose) -> HashMap<&'static str, u32> {
    HashMap::from([
        ("schéma", prose.schema),
        ("is_a", prose.is_a),
        ("polarité", prose.polarite),
        ("modalité", prose.modalite),
        ("temps", prose.temps),
        ("aspect", prose.aspect),
        ("quant", prose.quant),
        ("valeur", prose.valeur),
        ("cmp", prose.cmp),
        ("contexte", prose.contexte),
        ("tête", prose.tete),
        ("attribut", prose.attribut),
        ("événement", prose.evenement),
        ("groupe", prose.groupe),
        ("quantité", prose.quantite),
        ("individu", prose.individu),
        ("motif", prose.motif),
        ("langue", prose.langue),
        ("verbe", prose.verbe),
        ("nom", prose.nom),
        ("unité", prose.unite),
        ("non", prose.non),
        ("possible", prose.possible),
        ("obligatoire", prose.obligatoire),
        ("souhaitable", prose.souhaitable),
        ("passé", prose.passe),
        ("futur", prose.futur),
        ("en_cours", prose.en_cours),
        ("tous", prose.tous),
        ("certains", prose.certains),
        ("aucun", prose.aucun),
        ("la_plupart", prose.la_plupart),
        ("=", prose.egal),
        (">", prose.sup),
        ("<", prose.inf),
        ("~", prose.environ),
        (">=", prose.sup_egal),
        ("<=", prose.inf_egal),
        ("supérieur", prose.superieur),
        ("inférieur", prose.inferieur),
        ("axe", prose.axe),
    ])
}

/// La classe Python : la façade, dans une struct-tuple.
/// Un événement de `event_batch` (D101) : (verbe, parties, document de provenance ou rien).
type BatchEvent = (u32, Vec<(u32, u32)>, Option<u32>);
/// Ce que `event_batch` rend pour un événement : (l'id ou rien, vrai si le composé est neuf, le message d'un refus).
type BatchEventResult = (Option<u32>, bool, Option<String>);

/// Ce que `write_batch` rend (D129) : (l'id de chaque opération ou rien, les refus (index, message), le nombre d'événements neufs).
type PyBatchResults = (Vec<Option<u32>>, Vec<(usize, String)>, usize);

/// Un nom d'un lot lu depuis Python (D129), ses textes rangés dans l'arène du lot (début, fin) : la forme `Name` de `batch.rs` sans
/// emprunt (l'écriture se fait GIL relâché, sur des textes recopiés une fois).
enum RawName {
    Id(u32),
    Word(usize, usize),
    Role(usize, usize),
    Number(usize, usize),
    In(usize, usize, usize, usize),
    Quantity(Box<RawName>, Box<RawName>, Option<Box<RawName>>),
    Earlier(usize),
    Cached(usize, usize, Box<RawName>),
}

/// Une opération d'un lot lue depuis Python (D129).
enum RawOp {
    Resolve(RawName),
    Accumulate(RawName, RawName, RawName, u32),
    Event(RawName, Vec<(RawName, RawName)>, Option<RawName>),
}

/// arena_text — Ce qu'elle fait : recopie une chaîne Python dans l'arène, rend (début, fin).
fn arena_text(item: &Bound<'_, PyAny>, arena: &mut String) -> PyResult<(usize, usize)> {
    let text = item.cast::<PyString>()?.to_str()?;
    let start = arena.len();
    arena.push_str(text);
    Ok((start, arena.len()))
}

/// raw_name — À quoi ça sert (D129) : lire un nom d'un lot. Exemple : `"army"` (un mot ; en position de rôle, un nom de rôle) ; `57`
/// (un id) ; `("role", "agent")`, `("word", "agent")`, `("number", "18770513")`, `("in", "doc", "Fame")`, `("quantity", date, ("number",
/// "18770513"))` (un comparateur en quatrième), `("ref", 0)` (l'id rendu par l'opération 0 du lot), `("cache", "d:1877-05-13", nom)` (le
/// nom gardé dans le cache de la session sous cette clé : résolu la première fois seulement).
/// Ce qu'elle fait : une chaîne, un entier, ou un tuple dont le premier élément dit la sorte ; autre chose lève `ValueError`.
fn raw_name(item: &Bound<'_, PyAny>, role_position: bool, arena: &mut String) -> PyResult<RawName> {
    if item.cast::<PyString>().is_ok() {
        let (start, end) = arena_text(item, arena)?;
        return Ok(if role_position { RawName::Role(start, end) } else { RawName::Word(start, end) });
    }
    if let Ok(tuple) = item.cast::<PyTuple>() {
        let tag_item = tuple.get_item(0)?;
        let tag = tag_item.cast::<PyString>()?.to_str()?;
        let text_of = |index: usize, arena: &mut String| -> PyResult<(usize, usize)> { arena_text(&tuple.get_item(index)?, arena) };
        return match (tag, tuple.len()) {
            ("word", 2) => text_of(1, arena).map(|(start, end)| RawName::Word(start, end)),
            ("role", 2) => text_of(1, arena).map(|(start, end)| RawName::Role(start, end)),
            ("number", 2) => text_of(1, arena).map(|(start, end)| RawName::Number(start, end)),
            ("in", 3) => {
                let (lang_start, lang_end) = text_of(1, arena)?;
                let (start, end) = text_of(2, arena)?;
                Ok(RawName::In(lang_start, lang_end, start, end))
            }
            ("quantity", 3) | ("quantity", 4) => {
                let unit = raw_name(&tuple.get_item(1)?, false, arena)?;
                let number = raw_name(&tuple.get_item(2)?, false, arena)?;
                let comparator = if tuple.len() == 4 { Some(Box::new(raw_name(&tuple.get_item(3)?, false, arena)?)) } else { None };
                Ok(RawName::Quantity(Box::new(unit), Box::new(number), comparator))
            }
            ("ref", 2) => Ok(RawName::Earlier(tuple.get_item(1)?.extract()?)),
            ("cache", 3) => {
                let (start, end) = text_of(1, arena)?;
                Ok(RawName::Cached(start, end, Box::new(raw_name(&tuple.get_item(2)?, role_position, arena)?)))
            }
            _ => Err(PyValueError::new_err(format!("nom de lot inconnu : {tuple}"))),
        };
    }
    Ok(RawName::Id(item.extract()?))
}

/// raw_op — Ce qu'elle fait (D129) : lit une opération d'un lot : `("resolve", nom)`, `("accumulate", source, rôle, cible, compte)`,
/// `("event", verbe, [(rôle, valeur), …], document ou None)` ; autre chose lève `ValueError`.
fn raw_op(item: &Bound<'_, PyAny>, arena: &mut String) -> PyResult<RawOp> {
    let tuple = item.cast::<PyTuple>()?;
    let tag_item = tuple.get_item(0)?;
    let tag = tag_item.cast::<PyString>()?.to_str()?;
    match (tag, tuple.len()) {
        ("resolve", 2) => Ok(RawOp::Resolve(raw_name(&tuple.get_item(1)?, false, arena)?)),
        ("accumulate", 5) => Ok(RawOp::Accumulate(
            raw_name(&tuple.get_item(1)?, false, arena)?,
            raw_name(&tuple.get_item(2)?, true, arena)?,
            raw_name(&tuple.get_item(3)?, false, arena)?,
            tuple.get_item(4)?.extract()?,
        )),
        ("event", 4) => {
            let verb = raw_name(&tuple.get_item(1)?, false, arena)?;
            let mut parts = Vec::new();
            for part in tuple.get_item(2)?.try_iter()? {
                let part = part?;
                let pair = part.cast::<PyTuple>()?;
                if pair.len() != 2 {
                    return Err(PyValueError::new_err(format!("une partie est un couple (rôle, valeur) : {pair}")));
                }
                parts.push((raw_name(&pair.get_item(0)?, true, arena)?, raw_name(&pair.get_item(1)?, false, arena)?));
            }
            let doc_item = tuple.get_item(3)?;
            let doc = if doc_item.is_none() { None } else { Some(raw_name(&doc_item, false, arena)?) };
            Ok(RawOp::Event(verb, parts, doc))
        }
        _ => Err(PyValueError::new_err(format!("opération de lot inconnue : {tuple}"))),
    }
}

impl RawName {
    /// named — Ce qu'elle fait : le `Name` de `batch.rs`, ses textes empruntés à l'arène.
    fn named<'a>(&self, arena: &'a str) -> crate::batch::Name<'a> {
        use crate::batch::Name;
        match self {
            RawName::Id(node_id) => Name::Id(*node_id),
            RawName::Word(start, end) => Name::Word(&arena[*start..*end]),
            RawName::Role(start, end) => Name::Role(&arena[*start..*end]),
            RawName::Number(start, end) => Name::Number(&arena[*start..*end]),
            RawName::In(lang_start, lang_end, start, end) => Name::In(&arena[*lang_start..*lang_end], &arena[*start..*end]),
            RawName::Quantity(unit, number, comparator) => Name::Quantity(
                Box::new(unit.named(arena)),
                Box::new(number.named(arena)),
                comparator.as_ref().map(|comparator| Box::new(comparator.named(arena))),
            ),
            RawName::Earlier(index) => Name::Earlier(*index),
            RawName::Cached(start, end, inner) => Name::Cached(&arena[*start..*end], Box::new(inner.named(arena))),
        }
    }
}

impl RawOp {
    /// named — Ce qu'elle fait : la `BatchOp` de `batch.rs`, ses textes empruntés à l'arène.
    fn named<'a>(&self, arena: &'a str) -> crate::batch::BatchOp<'a> {
        use crate::batch::BatchOp;
        match self {
            RawOp::Resolve(name) => BatchOp::Resolve(name.named(arena)),
            RawOp::Accumulate(source, role, target, count) => BatchOp::Accumulate(source.named(arena), role.named(arena), target.named(arena), *count),
            RawOp::Event(verb, parts, doc) => BatchOp::Event(
                verb.named(arena),
                parts.iter().map(|(role, value)| (role.named(arena), value.named(arena))).collect(),
                doc.as_ref().map(|doc| doc.named(arena)),
            ),
        }
    }
}

/// Les sorties d'un nœud (D116) en Python : `(liens, événements)`, `liens = [(rôle, cibles, compte)]`, `événements = [(tête, rôle,
/// autre_rôle, composés, compte)]`.
type PyExits = (Vec<(u32, u32, u32)>, Vec<(u32, u32, u32, u32, u32)>);

/// py_exits — Ce qu'elle fait : la traduction de `Exits` en tuples.
fn py_exits(exits: crate::exits::Exits) -> PyExits {
    (
        exits.links.into_iter().map(|link| (link.role, link.targets, link.count)).collect(),
        exits.events.into_iter().map(|event| (event.head, event.role, event.other_role, event.compounds, event.count)).collect(),
    )
}

/// matrix_of — À quoi ça sert (D147) : la matrice que Python donne à `vectors_set` : tout objet qui expose le protocole tampon en
/// `float32` (`numpy.ndarray` de dtype float32, `array.array("f")`, `bytes` vus par `memoryview(...).cast("f")`), aplatie ligne par
/// ligne. Exemple : `numpy.zeros((2, 128), dtype=numpy.float32)` → 256 valeurs. Ce qu'elle fait : `PyBuffer<f32>::to_vec`.
fn matrix_of(py: Python<'_>, matrix: &PyBuffer<f32>) -> PyResult<Vec<f32>> {
    matrix.to_vec(py)
}

/// vectors_to_py — Ce qu'elle fait (D147) : une matrice `N × d` de f32 en `bytes` petit-boutiens (à relire par
/// `numpy.frombuffer(octets, dtype=numpy.float32).reshape(N, d)`), et le masque de présence en `list[bool]`.
fn vectors_to_py<'py>(py: Python<'py>, (matrix, mask): (Vec<f32>, Vec<bool>)) -> (Bound<'py, PyBytes>, Vec<bool>) {
    let mut bytes = Vec::with_capacity(matrix.len() * 4);
    for value in matrix {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    (PyBytes::new(py, &bytes), mask)
}

/// lines_to_py — Ce qu'elle fait (D150) : les trois tableaux de `NodeLines::pack` / `GlobalNodeLines::pack` en trois `bytes`.
/// Les quatre `bytes` de `node_lines` (D150, D157) : lignes, attributs, offsets, entrantes par rôle.
type PyLines<'py> = (Bound<'py, PyBytes>, Bound<'py, PyBytes>, Bound<'py, PyBytes>, Bound<'py, PyBytes>);

/// lines_to_py — Ce qu'elle fait (D150, D157) : les quatre tableaux de `NodeLines::pack` en quatre `bytes` Python.
fn lines_to_py<'py>(py: Python<'py>, (lines, attributes, offsets, incoming): (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>)) -> PyLines<'py> {
    (PyBytes::new(py, &lines), PyBytes::new(py, &attributes), PyBytes::new(py, &offsets), PyBytes::new(py, &incoming))
}

/// pairs_to_py — Ce qu'elle fait (D151) : des paires `u32` en `bytes` (deux `uint32` par paire, `reshape(-1, 2)`).
fn pairs_to_py<'py>(py: Python<'py>, pairs: &[(u32, u32)]) -> Bound<'py, PyBytes> {
    let mut bytes = Vec::with_capacity(pairs.len() * 8);
    for &(a, b) in pairs {
        bytes.extend_from_slice(&a.to_le_bytes());
        bytes.extend_from_slice(&b.to_le_bytes());
    }
    PyBytes::new(py, &bytes)
}

/// operation_to_py — Ce qu'elle fait (D149) : une opération du journal d'une version sur archive en dictionnaire Python : `{"op": "occurrence_in",
/// "node": 2000017, "calque": 56, "head": 61, "parts": [(70, 90), (71, 91)]}`, `{"op": "denote_in_calque", "calque": …, "text": "y", "node": …}`,
/// `{"op": "set_text", …}`, `{"op": "replace", "old": …, "new": …}`, `{"op": "accumulate" | "set", "source", "role", "target", "count"}`,
/// `{"op": "fact", …}`, `{"op": "retire", "compound": …}`, `{"op": "create_calque", "node", "parent", "type", "name"}`,
/// `{"op": "compound_in", "node", "calque", "head", "parts", "count", "created"}`.
fn operation_to_py<'py>(py: Python<'py>, operation: &crate::archive_version::Operation) -> PyResult<Bound<'py, pyo3::types::PyDict>> {
    use crate::archive_version::Operation as Op;
    let dict = pyo3::types::PyDict::new(py);
    match operation {
        Op::CompoundIn { node, calque, head, parts, count, created } => {
            dict.set_item("op", "compound_in")?;
            dict.set_item("node", node)?;
            dict.set_item("calque", calque)?;
            dict.set_item("head", head)?;
            dict.set_item("parts", parts.clone())?;
            dict.set_item("count", count)?;
            dict.set_item("created", created)?;
        }
        Op::OccurrenceIn { node, calque, head, parts } => {
            dict.set_item("op", "occurrence_in")?;
            dict.set_item("node", node)?;
            dict.set_item("calque", calque)?;
            dict.set_item("head", head)?;
            dict.set_item("parts", parts.clone())?;
        }
        Op::Accumulate { source, role, target, count } | Op::Set { source, role, target, count } => {
            dict.set_item("op", if matches!(operation, Op::Accumulate { .. }) { "accumulate" } else { "set" })?;
            dict.set_item("source", source)?;
            dict.set_item("role", role)?;
            dict.set_item("target", target)?;
            dict.set_item("count", count)?;
        }
        Op::Fact { source, role, target } => {
            dict.set_item("op", "fact")?;
            dict.set_item("source", source)?;
            dict.set_item("role", role)?;
            dict.set_item("target", target)?;
        }
        Op::Retire { compound } => {
            dict.set_item("op", "retire")?;
            dict.set_item("compound", compound)?;
        }
        Op::Replace { old, new } => {
            dict.set_item("op", "replace")?;
            dict.set_item("old", old)?;
            dict.set_item("new", new)?;
        }
        Op::SetText { node, text } => {
            dict.set_item("op", "set_text")?;
            dict.set_item("node", node)?;
            dict.set_item("text", text)?;
        }
        Op::CreateCalque { node, parent, type_node, name } => {
            dict.set_item("op", "create_calque")?;
            dict.set_item("node", node)?;
            dict.set_item("parent", parent)?;
            dict.set_item("type", type_node)?;
            dict.set_item("name", name)?;
        }
        Op::DenoteInCalque { calque, text, node } => {
            dict.set_item("op", "denote_in_calque")?;
            dict.set_item("calque", calque)?;
            dict.set_item("text", text)?;
            dict.set_item("node", node)?;
        }
    }
    Ok(dict)
}

#[pyclass(name = "Takalaya")]
pub struct PyTakalaya(Takalaya);

/// Une base sauvée, mappée en mémoire, lue en place (D60) : `Archive.open(chemin)`. Lecture seule : aucune méthode n'écrit.
#[pyclass(name = "Archive")]
pub struct PyArchive(ArchivedView);

/// Plusieurs bases sauvées lues comme une seule (D60) : `Archives.open([chemins])`. Les ids sont des `int` 64 bits `base << 40 | id`.
#[pyclass(name = "Archives")]
pub struct PyArchives(Archives);

/// Une frontière de recherche (étape 5), opaque côté Python : on la crée par `Frontier.start(node)`, on la fait avancer par
/// `Takalaya.step`, on la lit par `partials()` et `parents()`.
#[pyclass(name = "Frontier", skip_from_py_object)]
#[derive(Clone)]
pub struct PyFrontier(Frontier);

/// Un plan en arbre (étape 5) : le nœud et ses sous-étapes.
#[pyclass(name = "Tree", skip_from_py_object)]
#[derive(Clone)]
pub struct PyTree {
    #[pyo3(get)]
    pub node: u32,
    #[pyo3(get)]
    pub children: Vec<PyTree>,
}

impl PyTree {
    /// from_tree — Ce qu'elle fait : copie récursivement un `walk::Tree` dans la forme Python.
    fn from_tree(tree: &Tree) -> PyTree {
        PyTree { node: tree.node, children: tree.children.iter().map(PyTree::from_tree).collect() }
    }
}

/// ordering_name — Ce qu'elle fait : le nom Python d'un `Ordering3` : « greater », « less », « equal », « unknown ».
fn ordering_name(ordering: Ordering3) -> &'static str {
    match ordering {
        Ordering3::Greater => "greater",
        Ordering3::Less => "less",
        Ordering3::Equal => "equal",
        Ordering3::Unknown => "unknown",
    }
}

/// verdict_name — Ce qu'elle fait : le nom Python d'un `Verdict` : « yes », « no », « unknown ».
fn verdict_name(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Yes => "yes",
        Verdict::No => "no",
        Verdict::Unknown => "unknown",
    }
}

#[pymethods]
impl PyFrontier {
    /// start — Exemple : `Frontier.start(lynx)`. Ce qu'elle fait : `Frontier::start(node)`. À quoi ça sert : `walk::Frontier::start`.
    #[staticmethod]
    fn start(node: u32) -> PyFrontier {
        PyFrontier(Frontier::start(node))
    }
    /// partials — Exemple : `[(cat, 1, 3.42, [8]), (wolf, 1, 3.14, [8])]`. Ce qu'elle fait : chaque partiel en (nœud, profondeur,
    /// score, motif). À quoi ça sert : lire la frontière depuis Python.
    fn partials(&self) -> Vec<(u32, u32, f32, Vec<u32>)> {
        self.0.partials.iter().map(|partial| (partial.node, partial.depth, partial.score, partial.motif.clone())).collect()
    }
    /// parents — Exemple : `{cat: lynx, wolf: lynx}`. Ce qu'elle fait : copie la table `parent`. À quoi ça sert : la trace.
    fn parents(&self) -> HashMap<u32, u32> {
        self.0.parent.iter().map(|(&node, &parent)| (node, parent)).collect()
    }
    fn __len__(&self) -> usize {
        self.0.partials.len()
    }
}

/// Une règle passée à `add_rules` (D119) : (ancre, sorte, cible, au_moins, au_plus, pour).
type PyRuleArgs = (u32, u32, Option<u32>, Option<u32>, Option<u32>, Option<u32>);

#[pymethods]
impl PyTakalaya {
    /// new — À quoi ça sert : créer une base depuis Python, avec sa langue et ses familles, nommées (D55, D58).
    /// Exemple : `Takalaya("fr", structure=0, stats=1, nature=2, derived=3)` ; `Takalaya("fr", 0, 1, 2, 3)` est refusé : le `*`
    /// de la signature rend les quatre familles nommées et obligatoires, on ne peut pas les intervertir.
    /// Ce qu'elle fait : rend `PyTakalaya(Takalaya::new(lang_name, Families { structure, stats, nature, derived }))`.
    #[new]
    #[pyo3(signature = (lang_name, *, structure, stats, nature, derived))]
    fn new(lang_name: &str, structure: u8, stats: u8, nature: u8, derived: u8) -> Self {
        PyTakalaya(Takalaya::new(lang_name, Families { structure, stats, nature, derived }))
    }
    /// families — À quoi ça sert : relire les familles de la base. Exemple : rend `{"structure": 0, "stats": 1, "nature": 2,
    /// "derived": 3}`. Ce qu'elle fait : `let families = self.0.families();` puis les quatre paires (nom, numéro) collectées dans une
    /// `HashMap`.
    fn families(&self) -> HashMap<&'static str, u8> {
        let families = self.0.families();
        [("structure", families.structure), ("stats", families.stats), ("nature", families.nature), ("derived", families.derived)]
            .into_iter()
            .collect()
    }
    /// text_lang — Exemple : « fr ». Ce qu'elle fait : `self.0.text_lang().to_string()`. À quoi ça sert : la façade.
    fn text_lang(&self) -> String {
        self.0.text_lang().to_string()
    }

    // ── 1. résoudre : le seul endroit où une chaîne entre ──
    /// intern — Exemple : `m.intern("math")` rend un entier. Ce qu'elle fait : `Ok(self.0.intern(text)?)` : le `?` convertit
    /// l'erreur en exception. À quoi ça sert : la façade.
    fn intern(&mut self, text: &str) -> PyResult<u32> {
        Ok(self.0.intern(text)?)
    }
    /// id — Exemple : `m.id("inconnu")` rend `None`. Ce qu'elle fait : `self.0.id(text)`. À quoi ça sert : la façade.
    fn id(&self, text: &str) -> Option<u32> {
        self.0.id(text)
    }
    /// role — Exemple : `m.role("agent")`. Ce qu'elle fait : `Ok(self.0.role(name)?)`. À quoi ça sert : la façade.
    fn role(&mut self, name: &str) -> PyResult<u32> {
        Ok(self.0.role(name)?)
    }
    /// vocabulary_id — Exemple : `m.vocabulary_id("assoc")` rend 2. Ce qu'elle fait : `self.0.vocabulary_id(name)`. À quoi ça sert : la façade.
    fn vocabulary_id(&self, name: &str) -> Option<u32> {
        self.0.vocabulary_id(name)
    }
    /// number — Exemple : `m.number("20")` rend l'id de la notion « 20 » ; `m.number("abc")` lève `TakalayaError`. Ce qu'elle fait :
    /// `Ok(self.0.number(text)?)`. À quoi ça sert : la façade (étape 4).
    fn number(&mut self, text: &str) -> PyResult<u32> {
        Ok(self.0.number(text)?)
    }
    /// lang — Exemple : `m.lang("fr")` rend 1. Ce qu'elle fait : `self.0.lang(lang_name)`. À quoi ça sert : la façade (étape 4).
    fn lang(&mut self, lang_name: &str) -> u16 {
        self.0.lang(lang_name)
    }
    /// intern_in — Exemple : `m.intern_in("en", "cat")`. Ce qu'elle fait : `Ok(self.0.intern_in(lang_name, text)?)`. À quoi ça sert : la façade (étape 7).
    fn intern_in(&mut self, lang_name: &str, text: &str) -> PyResult<u32> {
        Ok(self.0.intern_in(lang_name, text)?)
    }
    /// candidates — Exemple : `m.candidates("fr", "army")` rend `[(army, 1)]`. Ce qu'elle fait : `self.0.candidates(…).to_vec()` :
    /// Python veut une liste, pas une tranche empruntée. À quoi ça sert : la façade (étape 7).
    fn candidates(&self, lang_name: &str, text: &str) -> Vec<(u32, u32)> {
        self.0.candidates(lang_name, text).to_vec()
    }
    /// name_in — Exemple : `m.name_in(chat, "en")` rend « cat » après un `denote`. Ce qu'elle fait : `self.0.name_in(…).map(str::to_string)`.
    /// À quoi ça sert : la façade (étape 7).
    fn name_in(&self, node_id: u32, lang_name: &str) -> Option<String> {
        self.0.name_in(node_id, lang_name).map(str::to_string)
    }
    /// denote — Exemple : `m.denote("en", "cat", chat, 10)`. Ce qu'elle fait : `Ok(self.0.denote(…)?)`. À quoi ça sert : la façade (étape 7).
    fn denote(&mut self, lang_name: &str, text: &str, node_id: u32, count: u32) -> PyResult<()> {
        Ok(self.0.denote(lang_name, text, node_id, count)?)
    }
    /// nearest — Exemple : `m.nearest("fr", "chattes", 2)` rend `[("chatte", 1), ("chats", 2)]`. Ce qu'elle fait : copie les textes.
    /// À quoi ça sert : la façade (étape 7).
    fn nearest(&self, lang_name: &str, text: &str, max_distance: usize) -> Vec<(String, usize)> {
        self.0.nearest(lang_name, text, max_distance).into_iter().map(|(word, distance)| (word.to_string(), distance)).collect()
    }
    /// add_form — Exemple : `m.add_form("fr", "chats", "chat", [(0, 1)])`. Ce qu'elle fait : `Ok(self.0.add_form(…)?)`. À quoi ça sert : la façade (étape 7).
    fn add_form(&mut self, lang_name: &str, text: &str, lemma_text: &str, traits: Vec<(u8, u8)>) -> PyResult<()> {
        Ok(self.0.add_form(lang_name, text, lemma_text, &traits)?)
    }
    /// lemma_of — Exemple : `m.lemma_of("fr", "chats")` rend `[("chat", [(0, 1)])]`. Ce qu'elle fait : copie les textes. À quoi ça sert : la façade (étape 7).
    fn lemma_of(&self, lang_name: &str, text: &str) -> Vec<(String, Vec<(u8, u8)>)> {
        self.0.lemma_of(lang_name, text).into_iter().map(|(lemma, traits)| (lemma.to_string(), traits)).collect()
    }
    /// form_of — Exemple : `m.form_of("fr", "chat", [(0, 1)])` rend « chats ». Ce qu'elle fait : `self.0.form_of(…).map(str::to_string)`.
    /// À quoi ça sert : la façade (étape 7).
    fn form_of(&self, lang_name: &str, lemma_text: &str, traits: Vec<(u8, u8)>) -> Option<String> {
        self.0.form_of(lang_name, lemma_text, &traits).map(str::to_string)
    }
    /// sounds_like — Exemple : `m.sounds_like(ver)` rend `[verre, vert]`. Ce qu'elle fait : `self.0.sounds_like(node)`. À quoi ça sert : la façade (étape 7).
    fn sounds_like(&self, node_id: u32) -> Vec<u32> {
        self.0.sounds_like(node_id)
    }
    /// to_text_in — Exemple : `m.to_text_in("en")`. Ce qu'elle fait : `self.0.to_text_in(lang_name)`. À quoi ça sert : la façade (étape 7).
    fn to_text_in(&self, lang_name: &str) -> String {
        self.0.to_text_in(lang_name)
    }
    /// name — Exemple : `m.name(science)` rend « science ». Ce qu'elle fait : `self.0.name(node_id).map(str::to_string)` : Python veut
    /// une `String`. À quoi ça sert : la façade.
    fn name(&self, node_id: u32) -> Option<String> {
        self.0.name(node_id).map(str::to_string)
    }
    /// render — Exemple : `m.render(e)` rend « build{agent: army, patient: dam} ». Ce qu'elle fait : `self.0.render(node_id)`.
    /// À quoi ça sert : la façade.
    fn render(&self, node_id: u32) -> String {
        self.0.render(node_id)
    }

    // ── 2. écrire, par ids ──
    /// accumulate — Exemple : `m.accumulate(math, assoc, science, 2)`. Ce qu'elle fait : `Ok(self.0.accumulate(source, role, target,
    /// count)?)`. À quoi ça sert : la façade.
    fn accumulate(&mut self, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.accumulate(source, role, target, count)?)
    }
    /// replace — Exemple : `m.replace(math, assoc, science, 10)`. Ce qu'elle fait : `Ok(self.0.replace(…)?)`. À quoi ça sert : la façade.
    fn replace(&mut self, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.replace(source, role, target, count)?)
    }
    /// compound — Exemple : `m.compound(build, [(agent, army)], 1)` rend `(e, True)` la première fois, `(e, False)` ensuite.
    /// Ce qu'elle fait : `Ok(self.0.compound(head, &parts, count)?)`. À quoi ça sert : la façade.
    fn compound(&mut self, head: u32, parts: Vec<(u32, u32)>, count: u32) -> PyResult<(u32, bool)> {
        Ok(self.0.compound(head, &parts, count)?)
    }
    /// event — Exemple : `m.event(build, [(agent, army), (patient, dam)])`. Ce qu'elle fait : `Ok(self.0.event(verb, &parts)?)`.
    /// À quoi ça sert : la façade.
    fn event(&mut self, verb: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        Ok(self.0.event(verb, &parts)?)
    }
    /// event_batch — À quoi ça sert (D101) : l'écrivain de l'ingestion de Cortex en un appel par document au lieu de quatre par événement
    /// (`allocated`, `event`, `allocated`, `add_provenance`).
    /// Exemple : `m.event_batch([(build, [(agent, army)], doc), (eat, [(agent, cat)], None)])` rend `[(e1, True, None), (e2, True, None)]` ;
    /// un événement refusé rend `(None, False, "message du refus")` et les suivants sont écrits.
    /// Ce qu'elle fait : pour chaque (verbe, parties, document) dans l'ordre : `allocated()` avant, `event(verbe, parties)` ; écrit :
    /// l'id, vrai si `allocated()` a bougé (un composé neuf), la provenance si un document est donné ; refusé : rien, le message. Les
    /// mêmes écritures, dans le même ordre, que les appels un à un : la même base.
    fn event_batch(&mut self, events: Vec<BatchEvent>) -> Vec<BatchEventResult> {
        events
            .into_iter()
            .map(|(verb, parts, doc)| {
                let allocated_before = self.0.allocated();
                match self.0.event(verb, &parts) {
                    Ok(event_node_id) => {
                        if let Some(doc_node_id) = doc {
                            self.0.add_provenance(event_node_id, doc_node_id);
                        }
                        (Some(event_node_id), self.0.allocated() != allocated_before, None)
                    }
                    Err(error) => (None, false, Some(error.to_string())),
                }
            })
            .collect()
    }
    /// accumulate_batch — À quoi ça sert (D101) : les liens de profil d'un document en un appel (`accumulate` un à un : un appel par lien).
    /// Exemple : `m.accumulate_batch([(army, agent, build, 1), (cat, agent, cat, 1)])` rend `[None, "lien réflexif"]` : le premier est
    /// écrit, le second refusé, comme par `accumulate`. Ce qu'elle fait : `accumulate(source, rôle, cible, compte)` pour chaque lien, dans
    /// l'ordre ; rend, par lien, rien s'il est écrit, sinon le message du refus.
    fn accumulate_batch(&mut self, links: Vec<(u32, u32, u32, u32)>) -> Vec<Option<String>> {
        links
            .into_iter()
            .map(|(source, role, target, count)| self.0.accumulate(source, role, target, count).err().map(|error| error.to_string()))
            .collect()
    }
    /// write_batch — À quoi ça sert (D129) : un document entier en un appel, ses mots neufs compris, avec les ids et les octets des appels
    /// un à un dans le même ordre (`Takalaya::write_batch`).
    /// Exemple : `m.write_batch([("resolve", ("in", "doc", "Fame")), ("accumulate", "fame", "alias", "fame (1936 film)", 1),
    /// ("event", "direct", [("agent", "charles brabin"), ("moment", ("quantity", date, ("number", "1936")))], ("ref", 0))])` rend
    /// `([d, None, e], [], 1)` ; un lien réflexif rend `(…, [(1, "lien réflexif")], …)` et les suivants sont écrits ; une date donnée
    /// en `("cache", "d:1936", ("quantity", date, ("number", "1936")))` n'appelle `quantity` qu'à la première rencontre de sa clé.
    /// Ce qu'elle fait : lit tout le lot (une erreur de forme lève `ValueError` avant toute écriture), recopie ses textes dans une
    /// arène, écrit GIL relâché, rend (l'id de chaque opération ou rien, les refus (index, message), le nombre d'événements neufs).
    fn write_batch(&mut self, py: Python<'_>, ops: &Bound<'_, PyAny>) -> PyResult<PyBatchResults> {
        let mut arena = String::new();
        let mut raw_ops: Vec<RawOp> = Vec::new();
        for item in ops.try_iter()? {
            raw_ops.push(raw_op(&item?, &mut arena)?);
        }
        let named: Vec<crate::batch::BatchOp<'_>> = raw_ops.iter().map(|op| op.named(&arena)).collect();
        let results = py.detach(|| self.0.write_batch(&named));
        let mut ids = Vec::with_capacity(results.len());
        let mut refusals = Vec::new();
        let mut new_events = 0;
        for (index, result) in results.into_iter().enumerate() {
            ids.push(result.id());
            match result {
                crate::batch::BatchResult::Event { new: true, .. } => new_events += 1,
                crate::batch::BatchResult::Refused(error) => refusals.push((index, error.to_string())),
                _ => {}
            }
        }
        Ok((ids, refusals, new_events))
    }
    /// group — Exemple : `m.group(mouse, [(attribut, blue)])`. Ce qu'elle fait : `Ok(self.0.group(noun, &parts)?)`. À quoi ça sert : la façade.
    fn group(&mut self, noun: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        Ok(self.0.group(noun, &parts)?)
    }
    /// quantity — Exemple : `m.quantity(kg, m.number("20"), None)` rend `kg{valeur: 20}`. Ce qu'elle fait :
    /// `Ok(self.0.quantity(unit, number, cmp)?)`. À quoi ça sert : la façade (étape 4).
    #[pyo3(signature = (unit, number, cmp=None))]
    fn quantity(&mut self, unit: u32, number: u32, cmp: Option<u32>) -> PyResult<u32> {
        Ok(self.0.quantity(unit, number, cmp)?)
    }
    /// sleep — Exemple : `m.sleep()` recalcule les PMI. Ce qu'elle fait : `self.0.sleep()`, le GIL relâché (D99 : les autres fils
    /// Python tournent pendant le calcul). À quoi ça sert : la façade.
    fn sleep(&mut self, py: Python<'_>) {
        py.detach(|| self.0.sleep())
    }
    /// add_trait — Exemple : `m.add_trait(e, m.lang("fr"), 0, 1)`. Ce qu'elle fait : `self.0.add_trait(…)`. À quoi ça sert : la façade (étape 4).
    fn add_trait(&mut self, node: u32, lang: u16, trait_id: u8, category: u8) {
        self.0.add_trait(node, lang, trait_id, category)
    }
    /// mark_seen — Exemple : `m.mark_seen(e, 1000)`. Ce qu'elle fait : `self.0.mark_seen(compound, day)`. À quoi ça sert : la façade (étape 4).
    fn mark_seen(&mut self, compound: u32, day: u32) {
        self.0.mark_seen(compound, day)
    }
    /// add_provenance — Exemple : `m.add_provenance(e, m.intern("corpus/astro.txt"))`. Ce qu'elle fait : `self.0.add_provenance(…)`.
    /// À quoi ça sert : la façade (étape 4).
    fn add_provenance(&mut self, compound: u32, doc: u32) {
        self.0.add_provenance(compound, doc)
    }
    /// set_surface — Exemple : `m.set_surface(e, "fr", "Le chat mange la souris.")`. Ce qu'elle fait : `self.0.set_surface(…)`.
    /// À quoi ça sert : la façade (étape 4).
    fn set_surface(&mut self, compound: u32, lang_name: &str, text: &str) {
        self.0.set_surface(compound, lang_name, text)
    }
    /// set_motif — Exemple : `m.set_motif([similaire, agent], None, 0.8)`. Ce qu'elle fait : `self.0.set_motif(&roles, head, confidence)`.
    /// À quoi ça sert : la façade (étape 5).
    #[pyo3(signature = (roles, head, confidence))]
    fn set_motif(&mut self, roles: Vec<u32>, head: Option<u32>, confidence: f32) {
        self.0.set_motif(&roles, head, confidence)
    }
    /// link_derived — Exemple : `m.link_derived(renard, similaire, chat, 0.82)`. Ce qu'elle fait : `Ok(self.0.link_derived(…)?)`.
    /// À quoi ça sert : la façade (étape 5).
    fn link_derived(&mut self, source: u32, role: u32, target: u32, confidence: f32) -> PyResult<()> {
        Ok(self.0.link_derived(source, role, target, confidence)?)
    }

    /// accumulate_in_family — Exemple : `m.accumulate_in_family(rapport, 4, cite, army, 2)` ; une famille déclarée lève `TakalayaError`.
    /// Ce qu'elle fait : `Ok(self.0.accumulate_in_family(…)?)`. À quoi ça sert : la façade (étape 10, familles libres).
    fn accumulate_in_family(&mut self, source: u32, family: u8, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.accumulate_in_family(source, family, role, target, count)?)
    }
    /// replace_in_family — Exemple : `m.replace_in_family(rapport, 4, cite, army, 1)`. Ce qu'elle fait : `Ok(self.0.replace_in_family(…)?)`.
    /// À quoi ça sert : la façade (étape 10).
    fn replace_in_family(&mut self, source: u32, family: u8, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.replace_in_family(source, family, role, target, count)?)
    }
    /// enable_live_pmi — Exemple : `m.sleep(); m.enable_live_pmi()`. Ce qu'elle fait : `self.0.enable_live_pmi()`. À quoi ça sert : la façade (étape 10).
    fn enable_live_pmi(&mut self) {
        self.0.enable_live_pmi()
    }
    /// night — Exemple : `m.night()` rend « NightReport { aliases: 0, … } ». Ce qu'elle fait : `format!("{:?}", self.0.night())`, le GIL
    /// relâché pendant la nuit (D99).
    /// À quoi ça sert : la façade (étape 8).
    fn night(&mut self, py: Python<'_>) -> String {
        format!("{:?}", py.detach(|| self.0.night()))
    }
    /// compute_aliases — Exemple : `m.compute_aliases(0.9)` rend le nombre d'alias trouvés. Ce qu'elle fait : `self.0.compute_aliases(threshold)`.
    /// À quoi ça sert : la façade (étape 8).
    fn compute_aliases(&mut self, py: Python<'_>, threshold: f32) -> usize {
        py.detach(|| self.0.compute_aliases(threshold))
    }

    // ── 3. lire, par ids ──
    /// resolve — Exemple : `m.resolve(voiture)` rend auto le jour d'un alias. Ce qu'elle fait : `self.0.resolve(node_id)`. À quoi ça sert : la façade (étape 8).
    fn resolve(&self, node_id: u32) -> u32 {
        self.0.resolve(node_id)
    }
    /// weight_in_family — Exemple : `m.weight_in_family(rapport, 4, cite, army)` rend 2. Ce qu'elle fait : `self.0.weight_in_family(…)`.
    /// À quoi ça sert : la façade (étape 10).
    fn weight_in_family(&self, source: u32, family: u8, role: u32, target: u32) -> Option<u32> {
        self.0.weight_in_family(source, family, role, target)
    }
    /// links_in_family — Exemple : `m.links_in_family(rapport, 4, cite)` rend `[(army, 2)]`. Ce qu'elle fait : `self.0.links_in_family(…)`.
    /// À quoi ça sert : la façade (étape 10).
    fn links_in_family(&self, source: u32, family: u8, role: u32) -> Vec<(u32, u32)> {
        self.0.links_in_family(source, family, role)
    }
    /// sources_in_family — Exemple : `m.sources_in_family(army, 4, cite)` rend `[rapport]`. Ce qu'elle fait : `self.0.sources_in_family(…)`.
    /// À quoi ça sert : la façade (étape 10).
    fn sources_in_family(&self, target: u32, family: u8, role: u32) -> Vec<u32> {
        self.0.sources_in_family(target, family, role)
    }
    /// z_alpha — Exemple : `m.z_alpha()` rend `(entretenu, recompté)`. Ce qu'elle fait : `self.0.z_alpha()`. À quoi ça sert : la façade (étape 10).
    fn z_alpha(&self) -> (f64, f64) {
        self.0.z_alpha()
    }
    /// weight — Exemple : `m.weight(math, assoc, science)` rend 5. Ce qu'elle fait : `self.0.weight(source, role, target)`. À quoi ça sert : la façade.
    fn weight(&self, source: u32, role: u32, target: u32) -> Option<u32> {
        self.0.weight(source, role, target)
    }
    /// weight_all — Exemple : `m.weight_all(math, calcul)` rend 3. Ce qu'elle fait : `self.0.weight_all(source, target)`. À quoi ça sert : la façade.
    fn weight_all(&self, source: u32, target: u32) -> Option<u32> {
        self.0.weight_all(source, target)
    }
    /// pmi — Exemple : `m.pmi(math, assoc, science)` après `sleep()`. Ce qu'elle fait : `self.0.pmi(source, role, target)`. À quoi ça sert : la façade.
    fn pmi(&self, source: u32, role: u32, target: u32) -> Option<f32> {
        self.0.pmi(source, role, target)
    }
    /// links — Exemple : `m.links(army, agent)` rend `[(build, 1)]`. Ce qu'elle fait : `self.0.links(source, role)`. À quoi ça sert : la façade.
    fn links(&self, source: u32, role: u32) -> Vec<(u32, u32)> {
        self.0.links(source, role)
    }
    /// links_all — Exemple : `m.links_all(math)` rend `[(science, 5)]`. Ce qu'elle fait : `self.0.links_all(source)`. À quoi ça sert : la façade.
    fn links_all(&self, source: u32) -> Vec<(u32, u32)> {
        self.0.links_all(source)
    }
    /// links_typed — Exemple : `m.links_typed(army)` rend `[(agent, build, 3), (patient, destroy, 1)]`. Ce qu'elle fait :
    /// `self.0.links_typed(source)`. À quoi ça sert : la façade (les actions du marcheur).
    fn links_typed(&self, source: u32) -> Vec<(u32, u32, u32)> {
        self.0.links_typed(source)
    }
    /// roles — Exemple : `m.roles()` rend les ids des rôles, croissants. Ce qu'elle fait : `self.0.roles()`. À quoi ça sert : la façade.
    fn roles(&self) -> Vec<u32> {
        self.0.roles()
    }
    /// part — Exemple : `m.part(e, agent)` rend `army`. Ce qu'elle fait : `self.0.part(compound, role)`. À quoi ça sert : la façade.
    fn part(&self, compound: u32, role: u32) -> Option<u32> {
        self.0.part(compound, role)
    }
    /// links_pmi — Exemple : `m.links_pmi(water)` rend `[(oxygen, 3.1), …]` après `sleep()`. Ce qu'elle fait : `self.0.links_pmi(source)`.
    /// À quoi ça sert : la façade (les plongements de Cortex).
    fn links_pmi(&self, source: u32) -> Vec<(u32, f32)> {
        self.0.links_pmi(source)
    }
    /// links_lmi — Exemple : `m.links_lmi(water)` rend `[(oxygen, 41.2), …]` après `sleep()`. Ce qu'elle fait : `self.0.links_lmi(source)`.
    /// À quoi ça sert : la façade.
    fn links_lmi(&self, source: u32) -> Vec<(u32, f32)> {
        self.0.links_lmi(source)
    }
    /// sources_all — Exemple : `m.sources_all(eat)` rend `[(cat, 6), (mouse, 6)]` ; `m.sources_all(eat, 1)` rend `[(cat, 6)]`.
    /// Ce qu'elle fait : `self.0.sources_all(target)`, ou `self.0.sources_all_top(target, limit)` avec une limite (D95 : le début de la
    /// même liste, sans trier ni convertir le reste). À quoi ça sert : la façade.
    #[pyo3(signature = (target, limit=None))]
    fn sources_all(&self, target: u32, limit: Option<usize>) -> Vec<(u32, u32)> {
        match limit {
            Some(limit) => self.0.sources_all_top(target, limit),
            None => self.0.sources_all(target),
        }
    }
    /// occurrences_all — Exemple : `m.occurrences_all(cat)` rend `[e]`. Ce qu'elle fait : `self.0.occurrences_all(node)`. À quoi ça sert : la façade.
    fn occurrences_all(&self, node: u32) -> Vec<u32> {
        self.0.occurrences_all(node)
    }
    /// exits — Exemple (D116) : `liens, evenements = m.exits(xawery)` ; `(director, patient, agent, 3, 3)` dans `evenements` : xawery est
    /// le patient de trois `director{agent: …}` ; `m.exits(n, v)` : à travers la version `v` ; `limit` : au plus ce nombre de composés.
    /// Ce qu'elle fait : la façade.
    #[pyo3(signature = (node, version=None, limit=None))]
    fn exits(&self, node: u32, version: Option<u32>, limit: Option<usize>) -> PyResult<PyExits> {
        Ok(py_exits(match version {
            Some(version) => self.0.version_exits(version, node, limit)?,
            None => self.0.exits(node, limit),
        }))
    }
    /// neighbors — Exemple (D148) : `m.neighbors([f], incoming=True)` rend `[(source, rôle, cible, famille)]` : les arêtes sortantes de
    /// `f` puis les entrantes (les `appel{fonction: f}`) ; `families=[S]` ne garde qu'une famille ; `limit` borne par nœud et par sens ;
    /// `version=v` lit à travers la version. Ce qu'elle fait : la façade (`neighbors_of`).
    /// `within=calque` (D152) ne garde que les arêtes dont l'autre bout est dans le sous-arbre de ce calque ; `incoming_limit=k` (D153) au
    /// plus k entrantes par nœud (les k premières par clé), `incoming_counts` dit combien il y en avait.
    #[pyo3(signature = (nodes, families=None, limit=None, incoming=false, version=None, within=None, incoming_limit=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn neighbors(&self, nodes: Vec<u32>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, version: Option<u32>, within: Option<u32>, incoming_limit: Option<usize>) -> PyResult<Vec<(u32, u32, u32, u8)>> {
        Ok(match version {
            Some(version) => self.0.version_neighbors_filtered(version, &nodes, families.as_deref(), limit, incoming, within, incoming_limit)?,
            None => self.0.neighbors_filtered(&nodes, families.as_deref(), limit, incoming, within, incoming_limit),
        })
    }
    /// neighbors_packed — Exemple (D148) : les mêmes arêtes en `bytes` : 16 octets par arête, quatre `uint32` (source, rôle, cible,
    /// famille), à relire par `numpy.frombuffer(b, dtype=numpy.uint32).reshape(-1, 4)`. Ce qu'elle fait : `neighbors` puis `pack`.
    #[pyo3(signature = (nodes, families=None, limit=None, incoming=false, version=None, within=None, incoming_limit=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn neighbors_packed<'py>(&self, py: Python<'py>, nodes: Vec<u32>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, version: Option<u32>, within: Option<u32>, incoming_limit: Option<usize>) -> PyResult<Bound<'py, PyBytes>> {
        let neighbors = self.neighbors(nodes, families, limit, incoming, version, within, incoming_limit)?;
        Ok(PyBytes::new(py, &crate::neighbors::pack(&neighbors)))
    }
    /// incoming_counts — Exemple (D153) : `m.incoming_counts([f, len], families=[S])` rend `[5, 48213]` : le nombre d'entrées de la table
    /// entrante de chaque nœud (toutes familles si rien), sans la parcourir ; comparé aux arêtes rendues sous `incoming_limit`, il dit s'il y a
    /// eu coupe. Ce qu'elle fait : la façade.
    #[pyo3(signature = (nodes, families=None, version=None))]
    fn incoming_counts(&self, nodes: Vec<u32>, families: Option<Vec<u8>>, version: Option<u32>) -> PyResult<Vec<usize>> {
        Ok(match version {
            Some(version) => self.0.version_incoming_counts(version, &nodes, families.as_deref())?,
            None => self.0.incoming_counts(&nodes, families.as_deref()),
        })
    }
    /// node_lines — À quoi ça sert (D150, D157) : la ligne de chaque nœud en un appel : `(lignes, attributs, offsets, entrantes)`, quatre `bytes`
    /// `uint32` ; `incoming_roles=[appelle]` (D157) : `frombuffer(entrantes).reshape(-1, K)` = le nombre d'arêtes entrantes de chaque rôle demandé
    /// (le nombre d'appelants d'une fonction), vide sans rôle ; `version=v` lève aussi les drapeaux 64 neuf, 128 remplacé, 256 écrit par la version :
    /// `numpy.frombuffer(lignes, dtype=numpy.uint32).reshape(-1, 14)` — colonnes : id, type, drapeaux (1 existe, 2 calque, 4 composé,
    /// 8 étendue, 16 profondeur ancrée, 32 retiré), parent, rôle (général), rang, profondeur, calque, nombre de parties, degré entrant, nœud du
    /// nom, fichier, début, fin ; `frombuffer(attributs).reshape(-1, 2)` : (rôle, valeur) ; `frombuffer(offsets)` : N + 1, les attributs du nœud
    /// k sont les paires `offsets[k]:offsets[k+1]`. `structure_roles` : les rôles qui font une partie (rien = tout rôle non réservé hors
    /// attributs) ; `attribute_roles` : les attributs rendus ; `name_roles` : les rôles dont la valeur est le nom, par priorité ; `depth_type` :
    /// le type depuis lequel la profondeur se compte (`fichier`). Exemple : `m.node_lines([f, appel], structure_roles=[fonction, argument,
    /// corps], attribute_roles=[nom, contexte], name_roles=[nom], depth_type=fichier)`. Ce qu'elle fait : la façade, ou la version.
    #[pyo3(signature = (nodes, structure_roles=None, attribute_roles=None, name_roles=None, depth_type=None, version=None, incoming_roles=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn node_lines<'py>(&self, py: Python<'py>, nodes: Vec<u32>, structure_roles: Option<Vec<u32>>, attribute_roles: Option<Vec<u32>>, name_roles: Option<Vec<u32>>, depth_type: Option<u32>, version: Option<u32>, incoming_roles: Option<Vec<u32>>) -> PyResult<PyLines<'py>> {
        let (attribute_roles, name_roles, incoming_roles) = (attribute_roles.unwrap_or_default(), name_roles.unwrap_or_default(), incoming_roles.unwrap_or_default());
        let query = LinesQuery { incoming_roles: &incoming_roles, structure_roles: structure_roles.as_deref(), attribute_roles: &attribute_roles, name_roles: &name_roles, depth_type };
        let lines = match version {
            Some(version) => self.0.version_node_lines(version, &nodes, &query)?,
            None => self.0.node_lines(&nodes, &query),
        };
        Ok(lines_to_py(py, lines.pack()))
    }
    /// names — Exemple (D150) : `m.names([f, appel, x])` rend `["f", None, "x"]` : le nom de chaque nœud (celui de la colonne « nœud du nom »
    /// de `node_lines`), en un appel ; `version=v` (D155) : les noms que la version voit (un calque créé, un nœud renommé, un texte posé).
    /// Ce qu'elle fait : `name` pour chaque id, ou `version_node_names`.
    #[pyo3(signature = (nodes, version=None))]
    fn names(&self, nodes: Vec<u32>, version: Option<u32>) -> PyResult<Vec<Option<String>>> {
        Ok(match version {
            Some(version) => self.0.version_node_names(version, &nodes)?,
            None => nodes.iter().map(|&node_id| self.0.name(node_id).map(str::to_string)).collect(),
        })
    }
    /// version_names — Ce qu'elle fait (D155) : `names(nodes, version=v)`.
    fn version_names(&self, version: u32, nodes: Vec<u32>) -> PyResult<Vec<Option<String>>> {
        Ok(self.0.version_node_names(version, &nodes)?)
    }
    /// name_keys — Exemple (D151) : `m.name_keys([arg, f], name_roles=[nom])` : la clé « même nom / même texte » de chaque nœud (l'empreinte du
    /// texte de sa valeur de nom, sinon de son nom ; 0 sans nom) : deux nœuds de même clé portent le même nom ; `version=v` (D156) : un nœud neuf
    /// de la version a la clé de son texte, la même qu'un nœud de la base de même nom. Ce qu'elle fait : la façade, ou la version.
    #[pyo3(signature = (nodes, name_roles=None, version=None))]
    fn name_keys(&self, nodes: Vec<u32>, name_roles: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<u64>> {
        let name_roles = name_roles.unwrap_or_default();
        Ok(match version {
            Some(version) => self.0.version_name_keys(version, &nodes, &name_roles)?,
            None => self.0.name_keys(&nodes, &name_roles),
        })
    }
    /// version_name_keys — Ce qu'elle fait (D156) : `name_keys(nodes, name_roles, version=v)`.
    #[pyo3(signature = (version, nodes, name_roles=None))]
    fn version_name_keys(&self, version: u32, nodes: Vec<u32>, name_roles: Option<Vec<u32>>) -> PyResult<Vec<u64>> {
        Ok(self.0.version_name_keys(version, &nodes, &name_roles.unwrap_or_default())?)
    }
    /// name_key_of_text — Exemple (D156) : `tk.Takalaya.name_key_of_text("version")` rend la clé que `name_keys` donne à tout nœud dont le nom ou le
    /// texte est « version » : le texte d'une note ou d'une valeur locale se relie ainsi aux nœuds du calque sans passer par un id. Ce qu'elle
    /// fait : `lines::text_key`.
    #[staticmethod]
    fn name_key_of_text(text: &str) -> u64 {
        crate::lines::text_key(text)
    }
    /// short_texts — Exemple (D157) : `m.short_texts([f, appel, x], width=60)` rend `["def f(x):", "f(x)", "x"]` : la première ligne du texte
    /// de chaque nœud dans son fichier source, coupée à `width` caractères (« … » en dernier), sinon son nom ; `version=v` : un nœud neuf a le
    /// texte que la version lui a posé. Ce qu'elle fait : la façade (`lines::short_texts`).
    #[pyo3(signature = (nodes, width=60, version=None))]
    fn short_texts(&self, nodes: Vec<u32>, width: usize, version: Option<u32>) -> PyResult<Vec<Option<String>>> {
        Ok(match version {
            Some(version) => self.0.version_short_texts(version, &nodes, width)?,
            None => self.0.short_texts(&nodes, width),
        })
    }
    /// version_neighbors — Ce qu'elle fait (D155) : `neighbors(nodes, …, version=v)` sous le nom qu'`Archive` lui donne : les faits écrits dans la
    /// version (une `note{cible: X}`) sont des arêtes entrantes de `X`, les parties d'un fait ses arêtes sortantes.
    #[pyo3(signature = (version, nodes, families=None, limit=None, incoming=false, within=None, incoming_limit=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn version_neighbors(&self, version: u32, nodes: Vec<u32>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, within: Option<u32>, incoming_limit: Option<usize>) -> PyResult<Vec<(u32, u32, u32, u8)>> {
        Ok(self.0.version_neighbors_filtered(version, &nodes, families.as_deref(), limit, incoming, within, incoming_limit)?)
    }
    /// version_neighbors_packed — Ce qu'elle fait (D155) : `version_neighbors` en `bytes` (16 octets par arête).
    #[pyo3(signature = (version, nodes, families=None, limit=None, incoming=false, within=None, incoming_limit=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn version_neighbors_packed<'py>(&self, py: Python<'py>, version: u32, nodes: Vec<u32>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, within: Option<u32>, incoming_limit: Option<usize>) -> PyResult<Bound<'py, PyBytes>> {
        let neighbors = self.0.version_neighbors_filtered(version, &nodes, families.as_deref(), limit, incoming, within, incoming_limit)?;
        Ok(PyBytes::new(py, &crate::neighbors::pack(&neighbors)))
    }
    /// version_node_lines — Ce qu'elle fait (D155) : `node_lines(nodes, …, version=v)`.
    #[pyo3(signature = (version, nodes, structure_roles=None, attribute_roles=None, name_roles=None, depth_type=None, incoming_roles=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn version_node_lines<'py>(&self, py: Python<'py>, version: u32, nodes: Vec<u32>, structure_roles: Option<Vec<u32>>, attribute_roles: Option<Vec<u32>>, name_roles: Option<Vec<u32>>, depth_type: Option<u32>, incoming_roles: Option<Vec<u32>>) -> PyResult<PyLines<'py>> {
        self.node_lines(py, nodes, structure_roles, attribute_roles, name_roles, depth_type, Some(version), incoming_roles)
    }
    /// version_incoming_counts — Ce qu'elle fait (D155) : `incoming_counts(nodes, families, version=v)`.
    #[pyo3(signature = (version, nodes, families=None))]
    fn version_incoming_counts(&self, version: u32, nodes: Vec<u32>, families: Option<Vec<u8>>) -> PyResult<Vec<usize>> {
        Ok(self.0.version_incoming_counts(version, &nodes, families.as_deref())?)
    }
    /// fork_version — Exemple (D158) : `w = m.fork_version(v)` : une version qui voit tout ce que `v` a écrit jusqu'ici et continue seule (ids
    /// propres si `v` en a) ; ce que `w` écrit ensuite, `v` ne le voit pas, et réciproquement. Ce qu'elle fait : la façade.
    fn fork_version(&mut self, version: u32) -> PyResult<u32> {
        Ok(self.0.fork_version(version)?)
    }
    /// version_parts_alive — Exemple (D159) : `m.version_parts_alive(tâche, note)` rend `[(cible, X, True), (valeur, « 1 », True)]`, et
    /// `(cible, X, False)` quand `X`, né dans la version du code, a été rembobiné. Ce qu'elle fait : la façade.
    fn version_parts_alive(&self, version: u32, node: u32) -> PyResult<Vec<(u32, u32, bool)>> {
        Ok(self.0.version_parts_alive(version, node)?)
    }
    /// version_dead_parts — Exemple (D159) : `m.version_dead_parts(tâche, notes)` rend `[(fait, rôle, cible)]` pour chaque partie dont la cible
    /// n'existe plus. Ce qu'elle fait : la façade.
    fn version_dead_parts(&self, version: u32, nodes: Vec<u32>) -> PyResult<Vec<(u32, u32, u32)>> {
        Ok(self.0.version_dead_parts(version, &nodes)?)
    }
    /// same_name_edges — Exemple (D151) : `m.same_name_edges([valeur_du_but], noeuds_du_fichier, name_roles=[nom, texte])` rend `[(a, b), …]` :
    /// pour chaque a de A, les b de B qui portent le même nom ou le même texte ; `version=v` lit à travers la version. Ce qu'elle fait : la façade.
    #[pyo3(signature = (nodes_a, nodes_b, name_roles=None, version=None))]
    fn same_name_edges(&self, nodes_a: Vec<u32>, nodes_b: Vec<u32>, name_roles: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<(u32, u32)>> {
        let name_roles = name_roles.unwrap_or_default();
        Ok(match version {
            Some(version) => self.0.version_same_name_edges(version, &nodes_a, &nodes_b, &name_roles)?,
            None => self.0.same_name_edges(&nodes_a, &nodes_b, &name_roles),
        })
    }
    /// same_name_edges_packed — Ce qu'elle fait (D151) : les mêmes paires en `bytes` (deux `uint32` par paire, `reshape(-1, 2)`).
    #[pyo3(signature = (nodes_a, nodes_b, name_roles=None, version=None))]
    fn same_name_edges_packed<'py>(&self, py: Python<'py>, nodes_a: Vec<u32>, nodes_b: Vec<u32>, name_roles: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Bound<'py, PyBytes>> {
        Ok(pairs_to_py(py, &self.same_name_edges(nodes_a, nodes_b, name_roles, version)?))
    }
    /// nodes_with_name — Exemple (D151) : `m.nodes_with_name("version", name_roles=[nom], within=fichier)` rend les nœuds du fichier qui portent
    /// ce nom (les occurrences dont `attribut:nom` est « version », la variable `version` liée dans une portée), triés ; `version=v` (D156) : les
    /// nœuds que la version a créés ou nommés sous ce texte en plus. Ce qu'elle fait : la façade, ou la version.
    #[pyo3(signature = (text, name_roles=None, within=None, version=None))]
    fn nodes_with_name(&self, text: &str, name_roles: Option<Vec<u32>>, within: Option<u32>, version: Option<u32>) -> PyResult<Vec<u32>> {
        let name_roles = name_roles.unwrap_or_default();
        Ok(match version {
            Some(version) => self.0.version_nodes_with_name(version, text, &name_roles, within)?,
            None => self.0.nodes_with_name(text, &name_roles, within),
        })
    }
    /// version_nodes_with_name — Ce qu'elle fait (D156) : `nodes_with_name(text, name_roles, within, version=v)`.
    #[pyo3(signature = (version, text, name_roles=None, within=None))]
    fn version_nodes_with_name(&self, version: u32, text: &str, name_roles: Option<Vec<u32>>, within: Option<u32>) -> PyResult<Vec<u32>> {
        Ok(self.0.version_nodes_with_name(version, text, &name_roles.unwrap_or_default(), within)?)
    }
    /// form_place_values — Exemple (D154) : `m.form_place_values(index, key, 0, [contexte], k=5, sample=2000)` rend `([(self, 196), (os, 12)…],
    /// 2000)` : les k feuilles les plus fréquentes à cette place parmi les composés de cette forme (les `sample` premiers par id, tous si rien), et
    /// le nombre de composés lus. Ce qu'elle fait : la façade, avec l'index donné.
    #[pyo3(signature = (index, key, place, fixed_roles, k=None, sample=None))]
    fn form_place_values(&self, index: &PyFormIndex, key: u64, place: usize, fixed_roles: Vec<u32>, k: Option<usize>, sample: Option<usize>) -> (Vec<(u32, u32)>, usize) {
        self.0.form_place_values(&index.0, key, place, &fixed_roles, k, sample)
    }
    /// vector_dimension — Exemple (D147) : `m.vector_dimension()` rend 128, ou `None` sur une base sans vecteurs. Ce qu'elle fait : la façade.
    fn vector_dimension(&self) -> Option<u32> {
        self.0.vector_dimension()
    }
    /// vectors_count — Ce qu'elle fait (D147) : le nombre de nœuds qui ont un vecteur de base.
    fn vectors_count(&self) -> usize {
        self.0.vectors_count()
    }
    /// vector_has — Ce qu'elle fait (D147) : vrai si ce nœud a un vecteur de base.
    fn vector_has(&self, node: u32) -> bool {
        self.0.vector_has(node)
    }
    /// vectors_set — Exemple (D147) : `m.vectors_set([a, b], numpy.ones((2, 128), dtype=numpy.float32))` ; la première écriture fixe d ;
    /// `matrix` est tout tampon `float32` de `len(nodes) × d` valeurs ; `version=v` pose des vecteurs d'ACTIVATION dans la version (ils
    /// masquent la base pour qui lit à travers `v`, suivent `rewind_version`, disparaissent au `fold_into`). Refus : `TakalayaError`
    /// (forme, dimension, nœud inconnu). Ce qu'elle fait : la façade.
    #[pyo3(signature = (nodes, matrix, version=None))]
    fn vectors_set(&mut self, py: Python<'_>, nodes: Vec<u32>, matrix: PyBuffer<f32>, version: Option<u32>) -> PyResult<()> {
        let values = matrix_of(py, &matrix)?;
        match version {
            Some(version) => self.0.version_vectors_set(version, &nodes, &values)?,
            None => self.0.vectors_set(&nodes, &values)?,
        }
        Ok(())
    }
    /// vectors_get — Exemple (D147) : `octets, masque = m.vectors_get([a, b, c])` ; `numpy.frombuffer(octets, dtype=numpy.float32).reshape(3,
    /// m.vector_dimension())` ; `masque == [True, True, False]` si `c` n'a pas de vecteur (sa ligne est à zéro) ; sans vecteurs, `octets`
    /// est vide. `version=v` : l'activation si la version l'a, sinon la base. Ce qu'elle fait : la façade, f16 → f32.
    #[pyo3(signature = (nodes, version=None))]
    fn vectors_get<'py>(&self, py: Python<'py>, nodes: Vec<u32>, version: Option<u32>) -> PyResult<(Bound<'py, PyBytes>, Vec<bool>)> {
        Ok(vectors_to_py(py, match version {
            Some(version) => self.0.version_vectors_get(version, &nodes)?,
            None => self.0.vectors_get(&nodes),
        }))
    }
    /// vectors_remove — Ce qu'elle fait (D147) : retire le vecteur de base d'un nœud.
    fn vectors_remove(&mut self, node: u32) {
        self.0.vectors_remove(node)
    }
    /// version_vector_dimension — Ce qu'elle fait (D147) : la dimension vue par la version (la base, sinon celle fixée par la version).
    fn version_vector_dimension(&self, version: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_vector_dimension(version)?)
    }
    /// closests — Exemple : `m.closests(math)[0]` vaut `(physique, 4/3 + 0.75)` ; `m.closests(math, 5)` rend les 5 premiers.
    /// Ce qu'elle fait : `self.0.closests(source)`, ou `self.0.closests_top(source, k)` avec `k` (D95 : les mêmes premiers, sans
    /// construire la liste entière). À quoi ça sert : la façade.
    #[pyo3(signature = (source, k=None))]
    fn closests(&self, source: u32, k: Option<usize>) -> Vec<(u32, f32)> {
        match k {
            Some(k) => self.0.closests_top(source, k),
            None => self.0.closests(source),
        }
    }
    /// matching — Exemple : `m.matching(build, [(patient, dam)], [], [])` rend `[e]`. Ce qu'elle fait :
    /// `self.0.matching(head, &parts, &forbidden, &natures)`. À quoi ça sert : la façade.
    #[pyo3(signature = (head, parts, forbidden, natures))]
    fn matching(&self, head: Option<u32>, parts: Vec<(u32, u32)>, forbidden: Vec<(u32, u32)>, natures: Vec<u32>) -> Vec<u32> {
        self.0.matching(head, &parts, &forbidden, &natures)
    }
    /// find — Exemple : `m.find(build, [(agent, army), (patient, dam)])` rend `e` ou `None`. Ce qu'elle fait : `self.0.find(head, &parts)`.
    /// À quoi ça sert : la façade.
    fn find(&self, head: u32, parts: Vec<(u32, u32)>) -> Option<u32> {
        self.0.find(head, &parts)
    }
    /// is — PIÈGE : `is` est un mot-clé Python : la méthode est exposée sous `has_nature`. Exemple : `m.has_nature(build, verbe)` est
    /// vrai après un `event`. Ce qu'elle fait : `self.0.is(node_id, nature)`. À quoi ça sert : la façade.
    #[pyo3(name = "has_nature")]
    fn is(&self, node_id: u32, nature: u32) -> bool {
        self.0.is(node_id, nature)
    }
    /// members — Exemple : `m.members(m.vocabulary_id("verbe"))`. Ce qu'elle fait : `self.0.members(nature)`. À quoi ça sert : la façade.
    fn members(&self, nature: u32) -> Vec<u32> {
        self.0.members(nature)
    }
    /// compound_count — Exemple : `m.compound_count(e)` rend 1. Ce qu'elle fait : `self.0.compound_count(compound)`. À quoi ça sert : la façade.
    fn compound_count(&self, compound: u32) -> Option<u32> {
        self.0.compound_count(compound)
    }
    /// set_compound_count — Exemple : `m.set_compound_count(e, 0)` puis `m.compound_count(e)` rend 0. Ce qu'elle fait :
    /// `Ok(self.0.set_compound_count(compound, count)?)`. À quoi ça sert : la façade (l'éditabilité).
    fn set_compound_count(&mut self, compound: u32, count: u32) -> PyResult<()> {
        Ok(self.0.set_compound_count(compound, count)?)
    }
    /// is_compound — Exemple : vrai pour `e`, faux pour `army`. Ce qu'elle fait : `self.0.is_compound(node)`. À quoi ça sert : la façade.
    fn is_compound(&self, node: u32) -> bool {
        self.0.is_compound(node)
    }
    /// head — Exemple : `m.head(e)` rend `build`. Ce qu'elle fait : `self.0.head(compound)`. À quoi ça sert : la façade.
    fn head(&self, compound: u32) -> Option<u32> {
        self.0.head(compound)
    }
    /// parts — Exemple : `m.parts(e)` rend `[(agent, army), (patient, dam)]`. Ce qu'elle fait : `self.0.parts(compound)`. À quoi ça sert : la façade.
    fn parts(&self, compound: u32) -> Vec<(u32, u32)> {
        self.0.parts(compound)
    }
    /// occurrences — Exemple : `m.occurrences(army, agent)` rend `[e]`. Ce qu'elle fait : `self.0.occurrences(node, role)`. À quoi ça sert : la façade.
    fn occurrences(&self, node: u32, role: u32) -> Vec<u32> {
        self.0.occurrences(node, role)
    }
    /// top_level — Exemple : `m.top_level(build)` rend les événements de premier plan de ce verbe. Ce qu'elle fait : `self.0.top_level(verb)`.
    /// À quoi ça sert : la façade.
    fn top_level(&self, verb: u32) -> Vec<u32> {
        self.0.top_level(verb)
    }
    /// depth — Exemple : 0 pour un fait de premier plan. Ce qu'elle fait : `self.0.depth(compound)`. À quoi ça sert : la façade.
    fn depth(&self, compound: u32) -> Option<usize> {
        self.0.depth(compound)
    }
    /// detours — Ce qu'elle fait : `self.0.detours(compound)`. À quoi ça sert : la façade (étape 3).
    fn detours(&self, compound: u32) -> Vec<(u32, u32)> {
        self.0.detours(compound)
    }
    /// is_negated / modality / tense / aspect / quantifier — les lecteurs de portée (étape 4). Ce qu'elles font : déléguer.
    fn is_negated(&self, compound: u32) -> bool {
        self.0.is_negated(compound)
    }
    fn modality(&self, compound: u32) -> Option<u32> {
        self.0.modality(compound)
    }
    fn tense(&self, compound: u32) -> Option<u32> {
        self.0.tense(compound)
    }
    fn aspect(&self, compound: u32) -> Option<u32> {
        self.0.aspect(compound)
    }
    fn quantifier(&self, group: u32) -> Option<u32> {
        self.0.quantifier(group)
    }
    /// numeric — Exemple : `m.numeric(m.number("20"))` rend 20.0. Ce qu'elle fait : `self.0.numeric(node)`. À quoi ça sert : la façade (étape 4).
    fn numeric(&self, node: u32) -> Option<f64> {
        self.0.numeric(node)
    }
    /// quantities — Exemple : `[(20.0, kg, None, 3), (25.0, kg, None, 1)]`. Ce qu'elle fait : `self.0.quantities(source, role)`.
    /// À quoi ça sert : la façade (étape 4).
    fn quantities(&self, source: u32, role: u32) -> Vec<(f64, u32, Option<u32>, u32)> {
        self.0.quantities(source, role)
    }
    /// mean_quantity — Exemple : `(21.25, kg)`. Ce qu'elle fait : `self.0.mean_quantity(source, role)`. À quoi ça sert : la façade (étape 4).
    fn mean_quantity(&self, source: u32, role: u32) -> Option<(f64, u32)> {
        self.0.mean_quantity(source, role)
    }
    /// traits — Exemple : `{1: 10, 0: 3}`. Ce qu'elle fait : copie l'histogramme dans un dict. À quoi ça sert : la façade (étape 4).
    fn traits(&self, node: u32, lang: u16, trait_id: u8) -> Option<HashMap<u8, u32>> {
        self.0.traits(node, lang, trait_id).map(|histogram| histogram.iter().map(|(&category, &count)| (category, count)).collect())
    }
    /// seen — Exemple : `(1000, 1000)`. Ce qu'elle fait : `self.0.seen(compound)`. À quoi ça sert : la façade (étape 4).
    fn seen(&self, compound: u32) -> Option<(u32, u32)> {
        self.0.seen(compound)
    }
    /// weight_recent — Exemple : `m.weight_recent(e, 9100, 365)`. Ce qu'elle fait : `self.0.weight_recent(…)`. À quoi ça sert : la façade (étape 4).
    fn weight_recent(&self, compound: u32, now_day: u32, half_life_days: u32) -> Option<f32> {
        self.0.weight_recent(compound, now_day, half_life_days)
    }
    /// provenance — Exemple : les ids des documents. Ce qu'elle fait : `self.0.provenance(compound).to_vec()`. À quoi ça sert : la façade (étape 4).
    fn provenance(&self, compound: u32) -> Vec<u32> {
        self.0.provenance(compound).to_vec()
    }
    /// surface — Exemple : « Le chat mange la souris. ». Ce qu'elle fait : `self.0.surface(compound, lang_name).map(str::to_string)`.
    /// À quoi ça sert : la façade (étape 4).
    fn surface(&self, compound: u32, lang_name: &str) -> Option<String> {
        self.0.surface(compound, lang_name).map(str::to_string)
    }
    /// motifs — Exemple : `[([8, 58], None, 0.8)]`. Ce qu'elle fait : `self.0.motifs()`. À quoi ça sert : la façade (étape 5).
    fn motifs(&self) -> Vec<(Vec<u32>, Option<u32>, f32)> {
        self.0.motifs()
    }
    /// derived — Exemple : `[(chat, 0.82)]`. Ce qu'elle fait : `self.0.derived(source, role)`. À quoi ça sert : la façade (étape 5).
    fn derived(&self, source: u32, role: u32) -> Vec<(u32, f32)> {
        self.0.derived(source, role)
    }
    /// confidence — Ce qu'elle fait : `self.0.confidence(node)`. À quoi ça sert : la façade (étape 5).
    fn confidence(&self, node: u32) -> Option<f32> {
        self.0.confidence(node)
    }
    /// notion_count — Exemple : 4 après les quatre mots de T10.3. Ce qu'elle fait : `self.0.notion_count()`. À quoi ça sert : la façade.
    fn notion_count(&self) -> usize {
        self.0.notion_count()
    }
    /// global_links_count — Exemple : 4 dans T10.3. Ce qu'elle fait : `self.0.global_links_count()`. À quoi ça sert : la façade.
    fn global_links_count(&self) -> usize {
        self.0.global_links_count()
    }
    /// role_count — Ce qu'elle fait : `self.0.role_count()`. À quoi ça sert : la façade.
    fn role_count(&self) -> usize {
        self.0.role_count()
    }
    /// allocated — Ce qu'elle fait : `self.0.allocated()`. À quoi ça sert : la façade.
    fn allocated(&self) -> u32 {
        self.0.allocated()
    }
    /// to_text — Exemple : contient « math\n ». Ce qu'elle fait : `self.0.to_text()`. À quoi ça sert : la façade.
    fn to_text(&self) -> String {
        self.0.to_text()
    }
    /// save — Exemple : `m.save("/tmp/base.rkyv")`. Ce qu'elle fait : `Ok(self.0.save(Path::new(path))?)`, le GIL relâché (D99).
    /// À quoi ça sert : la façade.
    fn save(&self, py: Python<'_>, path: &str) -> PyResult<()> {
        Ok(py.detach(|| self.0.save(Path::new(path)))?)
    }
    /// neighborhood_json — Exemple : `m.neighborhood_json(n42, 2, 500)` rend `{"nodes":[…],"edges":[…]}`. Ce qu'elle fait :
    /// `self.0.to_json(&self.0.neighborhood(start, hops, max_nodes))`. À quoi ça sert : la façade (étape 9).
    fn neighborhood_json(&self, start: u32, hops: usize, max_nodes: usize) -> String {
        self.0.to_json(&self.0.neighborhood(start, hops, max_nodes))
    }
    /// trace_json — Exemple : `m.trace_json(f, hunt)` rend `{"steps":[…],"edges":[…],"motif":[…],"score":…}`. Ce qu'elle fait :
    /// `self.0.trace_to_json(&frontier.0, node)`. À quoi ça sert : la façade (étape 9).
    fn trace_json(&self, frontier: &PyFrontier, node: u32) -> String {
        self.0.trace_to_json(&frontier.0, node)
    }
    /// export_snapshot — Exemple : `m.export_snapshot("/tmp/snap.rkyv")`. Ce qu'elle fait : `Ok(self.0.export_snapshot(Path::new(path))?)`.
    /// À quoi ça sert : la façade (étape 9).
    fn export_snapshot(&self, py: Python<'_>, path: &str) -> PyResult<()> {
        Ok(py.detach(|| self.0.export_snapshot(Path::new(path)))?)
    }
    /// import_snapshot — Exemple : `Takalaya.import_snapshot("/tmp/snap.rkyv")` : une méthode de la classe. Ce qu'elle fait :
    /// `Ok(PyTakalaya(Takalaya::import_snapshot(Path::new(path))?))`. À quoi ça sert : la façade (étape 9).
    #[staticmethod]
    fn import_snapshot(py: Python<'_>, path: &str) -> PyResult<Self> {
        Ok(PyTakalaya(py.detach(|| Takalaya::import_snapshot(Path::new(path)))?))
    }
    /// load — Exemple : `Takalaya.load("/tmp/base.rkyv")` : une méthode de la classe, pas d'un objet (`#[staticmethod]`). Ce qu'elle
    /// fait : `Ok(PyTakalaya(Takalaya::load(Path::new(path))?))`, le GIL relâché pendant la lecture et la désérialisation (D99).
    /// À quoi ça sert : la façade.
    #[staticmethod]
    fn load(py: Python<'_>, path: &str) -> PyResult<Self> {
        Ok(PyTakalaya(py.detach(|| Takalaya::load(Path::new(path)))?))
    }

    // ── 4. le parcours (étape 5) : les primitives de walk.rs, lues sur la base ; la politique reste en Python ──
    /// step — Exemple : `m.step(Frontier.start(lynx), "closest", 2, width=10, max_depth=3, threshold=0.0)` ; puis
    /// `m.step(f, "follow", agent, …)` ; `"follow"` sans argument suit tous les rôles ; `"diffuse"` n'en prend pas.
    /// Ce qu'elle fait : traduit le nom de l'opération en `walk::Operation` par `parse_operation` (une opération inconnue lève
    /// `ValueError`), puis rend `walk::step(self.0.memory(), &frontier.0, &operation, &cursors)`.
    #[pyo3(signature = (frontier, operation, argument=None, *, width, max_depth, threshold))]
    fn step(
        &self,
        frontier: &PyFrontier,
        operation: &str,
        argument: Option<u32>,
        width: usize,
        max_depth: u32,
        threshold: f32,
    ) -> PyResult<PyFrontier> {
        let operation = parse_operation(operation, argument)?;
        let cursors = Cursors { width, max_depth, threshold };
        Ok(PyFrontier(walk::step(self.0.memory(), &frontier.0, &operation, &cursors)))
    }
    /// trace — Exemple : `m.trace(f, hunt)` rend `[lynx, cat, hunt]`. Ce qu'elle fait : `walk::trace(&frontier.0, node)`.
    fn trace(&self, frontier: &PyFrontier, node: u32) -> Vec<u32> {
        walk::trace(&frontier.0, node)
    }
    /// trace_roles — Exemple : `[(lynx, similaire, cat), (cat, agent, hunt)]`. Ce qu'elle fait : `walk::trace_roles(…)`.
    fn trace_roles(&self, frontier: &PyFrontier, node: u32) -> Vec<(u32, u32, u32)> {
        walk::trace_roles(self.0.memory(), &frontier.0, node)
    }
    /// proximity — Exemple : `m.proximity(paris, [capital, france])` vaut 11. Ce qu'elle fait : `walk::proximity(…)`.
    fn proximity(&self, node: u32, region: Vec<u32>) -> f32 {
        walk::proximity(self.0.memory(), node, &region)
    }
    /// compare — Exemple : `m.compare(lynx, cheetah, weight, 3)` rend « less ». Ce qu'elle fait : le nom de `walk::compare(…)`.
    fn compare(&self, left: u32, right: u32, axis: u32, max_depth: u32) -> &'static str {
        ordering_name(walk::compare(self.0.memory(), left, right, axis, max_depth))
    }
    /// plan — Exemple : `m.plan(mean_col, [requires, sequence], 4).children[0].node` vaut `read_rows`. Ce qu'elle fait : copie
    /// `walk::plan(…)` dans un `Tree` Python.
    fn plan(&self, goal: u32, roles: Vec<u32>, max_depth: u32) -> PyTree {
        PyTree::from_tree(&walk::plan(self.0.memory(), goal, &roles, max_depth))
    }
    /// fill — Exemple : `m.fill(manger, [(agent, renard), (patient, souris)], width=10, max_depth=3, threshold=0.0)` rend
    /// `("yes", 1234.5, 0.0, [([(renard, 8, chat), (e, 1, manger)], 300.0, True), …])` : le verdict, la masse des oui, celle des non,
    /// et les chemins (arêtes, score, polarité). Ce qu'elle fait : `fill_answer` sur la base : la question par `Skeleton::canonical` sur
    /// la disposition de la base, `walk::fill`, la réponse aplatie.
    #[pyo3(signature = (head, parts, *, width, max_depth, threshold))]
    fn fill(
        &self,
        head: u32,
        parts: Vec<(u32, u32)>,
        width: usize,
        max_depth: u32,
        threshold: f32,
    ) -> PyAnswer {
        fill_answer(self.0.memory(), head, &parts, Cursors { width, max_depth, threshold })
    }

    // ════ étape 11 (V3, D73) : les calques, la portée, le rang, les schémas, les versions, les étendues, les comptes par sous-arbre ════
    // Chaque méthode délègue à la façade du même nom (D63 à D72) ; une `SchemaError` devient une `TakalayaError` dont le message nomme
    // la règle. Les ids sont des `int` ; un calque absent est `None`.

    /// create_calque — Exemple : `m.create_calque(None, projet, "poc")`, puis `m.create_calque(poc, fichier, "dates.py")`. Ce qu'elle
    /// fait : `Ok(self.0.create_calque(parent, type_node, name)?)`.
    #[pyo3(signature = (parent, type_node, name))]
    fn create_calque(&mut self, parent: Option<u32>, type_node: u32, name: &str) -> PyResult<u32> {
        Ok(self.0.create_calque(parent, type_node, name)?)
    }
    /// put_in — Exemple : `m.put_in(b, calcul, variable)`. Ce qu'elle fait : `self.0.put_in(…)?`.
    #[pyo3(signature = (node, calque, type_node=None))]
    fn put_in(&mut self, node: u32, calque: u32, type_node: Option<u32>) -> PyResult<()> {
        Ok(self.0.put_in(node, calque, type_node)?)
    }
    /// compound_in — Exemple : `m.compound_in(est_date, retour, [(valeur, n0)], 1)` rend `(id, True)`. Ce qu'elle fait : la façade.
    fn compound_in(&mut self, calque: u32, head: u32, parts: Vec<(u32, u32)>, count: u32) -> PyResult<(u32, bool)> {
        Ok(self.0.compound_in(calque, head, &parts, count)?)
    }
    /// event_in — Exemple : `m.event_in(article, born, [(agent, john)])`. Ce qu'elle fait : la façade.
    fn event_in(&mut self, calque: u32, verb: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        Ok(self.0.event_in(calque, verb, &parts)?)
    }
    /// calque_parent — Exemple : `m.calque_parent(est_date)` rend l'id de `dates.py`. Ce qu'elle fait : la façade.
    fn calque_parent(&self, node: u32) -> Option<u32> {
        self.0.calque_parent(node)
    }
    /// calque_path — Exemple : `[est_date, dates, poc]`. Ce qu'elle fait : la façade.
    fn calque_path(&self, node: u32) -> Vec<u32> {
        self.0.calque_path(node)
    }
    /// calque_members — Exemple : `m.calque_members(dates, fonction_type)`. Ce qu'elle fait : la façade.
    #[pyo3(signature = (calque, type_node=None))]
    fn calque_members(&self, calque: u32, type_node: Option<u32>) -> Vec<u32> {
        self.0.calque_members(calque, type_node)
    }
    /// calque_type — Ce qu'elle fait : la façade.
    fn calque_type(&self, node: u32) -> Option<u32> {
        self.0.calque_type(node)
    }
    /// root_calques — Exemple (D134) : `m.root_calques()` rend les calques sans parent (le projet, `résultats pytest`, les schémas),
    /// triés par id, sans parcourir les ids. Ce qu'elle fait : la façade.
    fn root_calques(&self) -> Vec<u32> {
        self.0.root_calques()
    }
    /// is_in_calque — Ce qu'elle fait : la façade.
    fn is_in_calque(&self, node: u32, calque: u32) -> bool {
        self.0.is_in_calque(node, calque)
    }
    /// callers — Exemple : `m.callers(est_date, fonction)` rend `[(appel, ecrire_operation)]`. Ce qu'elle fait : la façade.
    fn callers(&self, target: u32, role: u32) -> Vec<(u32, Option<u32>)> {
        self.0.callers(target, role)
    }
    /// intern_in_calque — Exemple : `m.intern_in_calque(calcul, "b", variable)`. Ce qu'elle fait : la façade.
    #[pyo3(signature = (calque, text, type_node=None))]
    fn intern_in_calque(&mut self, calque: u32, text: &str, type_node: Option<u32>) -> PyResult<u32> {
        Ok(self.0.intern_in_calque(calque, text, type_node)?)
    }
    /// denote_in_calque — Ce qu'elle fait : la façade ; un nom déjà pris dans ce calque lève `TakalayaError`.
    fn denote_in_calque(&mut self, calque: u32, text: &str, node: u32) -> PyResult<()> {
        Ok(self.0.denote_in_calque(calque, text, node)?)
    }
    /// import_calque — Exemple : `m.import_calque(vers, dates)`. Ce qu'elle fait : la façade.
    fn import_calque(&mut self, calque: u32, imported: u32) -> PyResult<()> {
        Ok(self.0.import_calque(calque, imported)?)
    }
    /// import_schema — Exemple (D115) : `m.import_schema(réflexion, exécution)` : un calque de tâche reçoit `résultat_de_test` avec les
    /// rôles d'exécution. Ce qu'elle fait : la façade.
    fn import_schema(&mut self, schema: u32, imported: u32) -> PyResult<()> {
        Ok(self.0.import_schema(schema, imported)?)
    }
    /// resolve_name — Exemple : `m.resolve_name("FORME_DATE", est_date)`. Ce qu'elle fait : la façade (le nom n'est pas `resolve`,
    /// qui est l'alias du jour, D49).
    fn resolve_name(&self, text: &str, from_calque: u32) -> Option<u32> {
        self.0.resolve_name(text, from_calque)
    }
    /// resolve_name_in — Exemple : `m.resolve_name_in("vocabulaire", "valeur", python)`. Ce qu'elle fait : la façade ; un nom porté
    /// par un type et un rôle du même schéma lève `TakalayaError` (D76 : `resolve_name_as` dit la nature).
    fn resolve_name_in(&self, lang_name: &str, text: &str, from_calque: u32) -> PyResult<Option<u32>> {
        Ok(self.0.resolve_name_in(lang_name, text, from_calque)?)
    }
    /// resolve_name_as — Exemple (D76) : `m.resolve_name_as("vocabulaire", "paramètre", python, m.vocabulary_id("type"))`. Ce qu'elle
    /// fait : la façade.
    fn resolve_name_as(&self, lang_name: &str, text: &str, from_calque: u32, nature: u32) -> Option<u32> {
        self.0.resolve_name_as(lang_name, text, from_calque, nature)
    }
    /// schema_type — Exemple (D76) : `m.schema_type(python, "paramètre")` rend le type, `m.schema_role(python, "paramètre")` le rôle :
    /// deux nœuds. Ce qu'elle fait : la façade.
    fn schema_type(&self, schema: u32, name: &str) -> Option<u32> {
        self.0.schema_type(schema, name)
    }
    /// schema_role — Ce qu'elle fait : la façade.
    fn schema_role(&self, schema: u32, name: &str) -> Option<u32> {
        self.0.schema_role(schema, name)
    }
    /// schema_members — Exemple : `m.schema_members(python, m.vocabulary_id("rôle"))`. Ce qu'elle fait : la façade.
    fn schema_members(&self, schema: u32, nature: u32) -> Vec<u32> {
        self.0.schema_members(schema, nature)
    }
    /// denotations — Exemple : `m.denotations("b")` rend `[(calcul, b1), (double, b2)]`. Ce qu'elle fait : la façade.
    fn denotations(&self, text: &str) -> Vec<(u32, u32)> {
        self.0.denotations(text)
    }
    /// ranked_role — Exemple : `m.ranked_role(argument, 2)` rend `argument#2`. Ce qu'elle fait : la façade.
    fn ranked_role(&mut self, role: u32, rank: u32) -> PyResult<u32> {
        Ok(self.0.ranked_role(role, rank)?)
    }
    /// general_role — Ce qu'elle fait : la façade.
    fn general_role(&self, role: u32) -> u32 {
        self.0.general_role(role)
    }
    /// ranks_of — Ce qu'elle fait : la façade.
    fn ranks_of(&self, role: u32) -> Vec<u32> {
        self.0.ranks_of(role)
    }
    /// matching_any — Exemple : `m.matching_any([affecter], [([cible], [b1, b2])], [])`. Ce qu'elle fait : la façade.
    fn matching_any(&self, heads: Vec<u32>, parts: Vec<(Vec<u32>, Vec<u32>)>, forbidden: Vec<(u32, u32)>) -> Vec<u32> {
        self.0.matching_any(&heads, &parts, &forbidden)
    }
    /// declare_schema — Exemple : `m.declare_schema("schéma:python")`. Ce qu'elle fait : la façade.
    fn declare_schema(&mut self, name: &str) -> PyResult<u32> {
        Ok(self.0.declare_schema(name)?)
    }
    /// declare_type — Ce qu'elle fait : la façade.
    fn declare_type(&mut self, schema: u32, name: &str) -> PyResult<u32> {
        Ok(self.0.declare_type(schema, name)?)
    }
    /// declare_role — Ce qu'elle fait : la façade (le conteneur : un schéma, ou un type pour un rôle propre à ce type, D80).
    fn declare_role(&mut self, schema: u32, name: &str) -> PyResult<u32> {
        Ok(self.0.declare_role(schema, name)?)
    }
    /// declare_value — Exemple : `m.declare_value(cuisson, "four")`. Ce qu'elle fait : la façade (D80).
    fn declare_value(&mut self, container: u32, name: &str) -> PyResult<u32> {
        Ok(self.0.declare_value(container, name)?)
    }
    /// inherit — Exemple : `m.inherit(methode, fonction)`. Ce qu'elle fait : la façade (D81).
    fn inherit(&mut self, entry: u32, parent: u32) -> PyResult<()> {
        Ok(self.0.inherit(entry, parent)?)
    }
    /// adopt_in_schema — Exemple : `m.adopt_in_schema(prose, agent)`. Ce qu'elle fait : la façade.
    fn adopt_in_schema(&mut self, schema: u32, node: u32) -> PyResult<()> {
        Ok(self.0.adopt_in_schema(schema, node)?)
    }
    /// add_rule — À quoi ça sert (D79) : écrire une règle-nœud rangée dans le calque d'une entrée ; rend son id.
    /// Exemple : `m.add_rule(recette, m.vocabulary_id("accepte"), temps_de_cuisson, au_plus=3)` ; `m.add_rule(statut,
    /// m.vocabulary_id("office"), m.vocabulary_id("office:négation"), pour=annulee)`. Ce qu'elle fait : `write_rule`.
    #[pyo3(signature = (anchor, sort, target=None, au_moins=None, au_plus=None, pour=None))]
    fn add_rule(&mut self, anchor: u32, sort: u32, target: Option<u32>, au_moins: Option<u32>, au_plus: Option<u32>, pour: Option<u32>) -> PyResult<u32> {
        Ok(self.0.write_rule(anchor, &spec_of(sort, target, au_moins, au_plus, pour))?)
    }
    /// add_rules — À quoi ça sert (D119) : les règles d'un schéma en un appel (`add_rule` une à une : un appel au pont par règle, 3 238
    /// pour `schéma:python`, déclaré dans chaque base du jeu de modifications de Cortex).
    /// Exemple : `m.add_rules([(appel, accepte, fonction, None, 1, None), (paramètre, ordonné, défaut, None, None, None)])` rend les deux
    /// ids, comme deux `add_rule`. Ce qu'elle fait : `write_rule` pour chaque règle (ancre, sorte, cible, au_moins, au_plus, pour), dans
    /// l'ordre ; au premier refus, l'erreur (les règles d'avant sont écrites, comme par des appels un à un).
    fn add_rules(&mut self, rules: Vec<PyRuleArgs>) -> PyResult<Vec<u32>> {
        let mut ids = Vec::with_capacity(rules.len());
        for (anchor, sort, target, au_moins, au_plus, pour) in rules {
            ids.push(self.0.write_rule(anchor, &spec_of(sort, target, au_moins, au_plus, pour))?);
        }
        Ok(ids)
    }
    /// rules_of — Ce qu'elle fait : la façade (les règles actives rangées dans le calque, par id).
    fn rules_of(&self, anchor: u32) -> Vec<u32> {
        self.0.rules_of(anchor)
    }
    /// rule — Exemple : `m.rule(r)["au_plus"]` rend 3. Ce qu'elle fait : la façade, en dictionnaire.
    fn rule(&self, rule: u32) -> Option<PyRule> {
        self.0.rule(rule).map(rule_to_py)
    }
    /// effective_rules — Ce qu'elle fait : la façade (D81 : l'héritage compris), en dictionnaires.
    fn effective_rules(&self, node: u32) -> Vec<PyRule> {
        self.0.effective_rules(node).into_iter().map(rule_to_py).collect()
    }
    /// retire_rule — Ce qu'elle fait : la façade.
    fn retire_rule(&mut self, rule: u32) -> PyResult<()> {
        Ok(self.0.retire_rule(rule)?)
    }
    /// modify_rule — Exemple : `m.modify_rule(r, au_plus=4)` rend l'id neuf. Ce qu'elle fait : la façade.
    #[pyo3(signature = (rule, au_moins=None, au_plus=None))]
    fn modify_rule(&mut self, rule: u32, au_moins: Option<u32>, au_plus: Option<u32>) -> PyResult<u32> {
        Ok(self.0.modify_rule(rule, au_moins, au_plus)?)
    }
    /// declare_office — Exemple : `m.declare_office(statut, m.vocabulary_id("office:négation"), annulee)`. Ce qu'elle fait : la façade.
    #[pyo3(signature = (role, office, pour=None))]
    fn declare_office(&mut self, role: u32, office: u32, pour: Option<u32>) -> PyResult<u32> {
        Ok(self.0.declare_office(role, office, pour)?)
    }
    /// offices — Exemple : `m.offices(m.vocabulary_id("office:négation"))` rend `[(r, polarité, non), (r2, statut, annulée)]`. Ce qu'elle
    /// fait : la façade.
    fn offices(&self, office: u32) -> Vec<(u32, u32, Option<u32>)> {
        self.0.offices(office)
    }
    /// missing_members — Ce qu'elle fait : la façade (D82 : la borne basse d'une règle `contient`).
    fn missing_members(&self, calque: u32) -> Vec<(u32, u32, u32)> {
        self.0.missing_members(calque)
    }
    /// set_calque_type — Ce qu'elle fait : la façade.
    fn set_calque_type(&mut self, calque: u32, type_: u32) -> PyResult<()> {
        Ok(self.0.set_calque_type(calque, type_)?)
    }
    /// takes_closed_values — Ce qu'elle fait : la façade (le rôle a des règles `parmi`).
    fn takes_closed_values(&self, role: u32) -> bool {
        self.0.takes_closed_values(role)
    }
    /// prose — Exemple : `p = m.prose()` ; `p["polarité"]`. Ce qu'elle fait : la façade (crée `schéma:prose` s'il manque), en dictionnaire.
    fn prose(&mut self) -> PyResult<HashMap<&'static str, u32>> {
        Ok(prose_to_py(self.0.prose()?))
    }
    /// version_write_rule — Ce qu'elle fait : la façade (D85).
    #[pyo3(signature = (version, anchor, sort, target=None, au_moins=None, au_plus=None, pour=None))]
    #[allow(clippy::too_many_arguments)]
    fn version_write_rule(&mut self, version: u32, anchor: u32, sort: u32, target: Option<u32>, au_moins: Option<u32>, au_plus: Option<u32>, pour: Option<u32>) -> PyResult<u32> {
        Ok(self.0.version_write_rule(version, anchor, &spec_of(sort, target, au_moins, au_plus, pour))?)
    }
    /// version_retire_rule — Ce qu'elle fait : la façade.
    fn version_retire_rule(&mut self, version: u32, rule: u32) -> PyResult<()> {
        Ok(self.0.version_retire_rule(version, rule)?)
    }
    /// version_modify_rule — Ce qu'elle fait : la façade.
    #[pyo3(signature = (version, rule, au_moins=None, au_plus=None))]
    fn version_modify_rule(&mut self, version: u32, rule: u32, au_moins: Option<u32>, au_plus: Option<u32>) -> PyResult<u32> {
        Ok(self.0.version_modify_rule(version, rule, au_moins, au_plus)?)
    }
    /// version_rules_of — Ce qu'elle fait : la façade.
    fn version_rules_of(&self, version: u32, anchor: u32) -> PyResult<Vec<u32>> {
        Ok(self.0.version_rules_of(version, anchor)?)
    }
    /// prose_schema — Ce qu'elle fait : la façade.
    fn prose_schema(&mut self) -> PyResult<u32> {
        Ok(self.0.prose_schema()?)
    }
    /// calque_schema — Ce qu'elle fait : la façade.
    fn calque_schema(&self, calque: u32) -> Option<u32> {
        self.0.calque_schema(calque)
    }
    /// open_version — Exemple : `v = m.open_version(dates)` ; `m.open_version(None)` : toute la base ; `m.open_version(projet,
    /// own_ids=True)` (D112) : les nœuds neufs ont des ids propres à la version (2³¹ et au-delà), les mêmes d'une tâche à l'autre sans
    /// recharger la base ; `fold_into_ids` les renumérote. Ce qu'elle fait : `open_version_with`.
    #[pyo3(signature = (calque=None, own_ids=false))]
    fn open_version(&mut self, calque: Option<u32>, own_ids: bool) -> PyResult<u32> {
        Ok(self.0.open_version_with(calque, own_ids)?)
    }
    /// version_has_own_ids — Ce qu'elle fait (D112) : la façade.
    fn version_has_own_ids(&self, version: u32) -> PyResult<bool> {
        Ok(self.0.version_has_own_ids(version)?)
    }
    /// fold_into_ids — Exemple (D112) : `fusions, table = m.fold_into_ids(v)` ; `dict(table)[paramètre_neuf]` est son id dans la base.
    /// Ce qu'elle fait : la façade.
    fn fold_into_ids(&mut self, version: u32) -> PyResult<(usize, Vec<(u32, u32)>)> {
        Ok(self.0.fold_into_ids(version)?)
    }
    /// version_accumulate — Ce qu'elle fait : la façade ; hors du sous-arbre, lève `TakalayaError`.
    fn version_accumulate(&mut self, version: u32, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.version_accumulate(version, source, role, target, count)?)
    }
    /// version_set — Ce qu'elle fait : la façade.
    fn version_set(&mut self, version: u32, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.version_set(version, source, role, target, count)?)
    }
    /// version_fact — Ce qu'elle fait : la façade.
    fn version_fact(&mut self, version: u32, source: u32, role: u32, target: u32) -> PyResult<()> {
        Ok(self.0.version_fact(version, source, role, target)?)
    }
    /// version_compound_in — Ce qu'elle fait : la façade.
    fn version_compound_in(&mut self, version: u32, calque: u32, head: u32, parts: Vec<(u32, u32)>, count: u32) -> PyResult<(u32, bool)> {
        Ok(self.0.version_compound_in(version, calque, head, &parts, count)?)
    }
    /// version_replace — Exemple : `m.version_replace(v, motif1, motif2)`. Ce qu'elle fait : la façade (D78 : les composés qui
    /// contenaient l'ancien sont reconstruits jusqu'au calque).
    fn version_replace(&mut self, version: u32, old: u32, new: u32) -> PyResult<()> {
        Ok(self.0.version_replace(version, old, new)?)
    }
    /// version_span — Exemple (D78) : `m.version_span(v, return_neuf)` rend l'étendue du `return` qu'il remplace. Ce qu'elle fait : la
    /// façade.
    fn version_span(&self, version: u32, node: u32) -> PyResult<Option<(u32, u32, u32)>> {
        Ok(self.0.version_span(version, node)?)
    }
    /// version_set_text — Exemple : `m.version_set_text(v, nombre1, "nombre")` (D74 : le texte d'une occurrence neuve de la version).
    /// Ce qu'elle fait : la façade.
    fn version_set_text(&mut self, version: u32, node: u32, text: &str) -> PyResult<()> {
        Ok(self.0.version_set_text(version, node, text)?)
    }
    /// occurrence_in — Exemple : `m.occurrence_in(est_annee, nom, [(nom_du_nom, n)], dates, 10412, 10413)` rend l'id de cette
    /// occurrence (D74 : la partie `octet` la sépare des autres occurrences de la même forme). Ce qu'elle fait : la façade.
    fn occurrence_in(&mut self, calque: u32, head: u32, parts: Vec<(u32, u32)>, file_calque: u32, start: u32, end: u32) -> PyResult<u32> {
        Ok(self.0.occurrence_in(calque, head, &parts, file_calque, start, end)?)
    }
    /// commit_version — Ce qu'elle fait : la façade.
    fn commit_version(&mut self, version: u32) -> PyResult<()> {
        Ok(self.0.commit_version(version)?)
    }
    /// rewind_version — Ce qu'elle fait : la façade.
    fn rewind_version(&mut self, version: u32) -> PyResult<()> {
        Ok(self.0.rewind_version(version)?)
    }
    /// drop_version — Ce qu'elle fait : la façade.
    fn drop_version(&mut self, version: u32) -> PyResult<()> {
        Ok(self.0.drop_version(version)?)
    }
    /// fold_into — Exemple : `m.fold_into(v)` rend le nombre de composés réunis ; `m.fold_into(v, keep_vectors=True)` écrit en plus les
    /// vecteurs d'activation de la version dans les vecteurs de base (D147). Ce qu'elle fait : la façade (`fold_into_with`).
    #[pyo3(signature = (version, keep_vectors=false))]
    fn fold_into(&mut self, version: u32, keep_vectors: bool) -> PyResult<usize> {
        Ok(self.0.fold_into_with(version, keep_vectors)?.0)
    }
    /// version_weight — Ce qu'elle fait : la façade.
    fn version_weight(&self, version: u32, source: u32, role: u32, target: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_weight(version, source, role, target)?)
    }
    /// version_matching — Ce qu'elle fait : la façade.
    fn version_matching(&self, version: u32, head: Option<u32>, parts: Vec<(u32, u32)>) -> PyResult<Vec<u32>> {
        Ok(self.0.version_matching(version, head, &parts)?)
    }
    /// version_calque_members — Ce qu'elle fait : la façade.
    #[pyo3(signature = (version, calque, type_node=None))]
    fn version_calque_members(&self, version: u32, calque: u32, type_node: Option<u32>) -> PyResult<Vec<u32>> {
        Ok(self.0.version_calque_members(version, calque, type_node)?)
    }
    /// set_source — Ce qu'elle fait : la façade.
    fn set_source(&mut self, file_calque: u32, text: &str) -> PyResult<()> {
        Ok(self.0.set_source(file_calque, text)?)
    }
    /// source — Ce qu'elle fait : la façade.
    fn source(&self, file_calque: u32) -> Option<String> {
        self.0.source(file_calque).map(str::to_string)
    }
    /// set_span — Ce qu'elle fait : la façade.
    fn set_span(&mut self, node: u32, file_calque: u32, start: u32, end: u32) -> PyResult<()> {
        Ok(self.0.set_span(node, file_calque, start, end)?)
    }
    /// span — Exemple : `(dates, 13, 35)`. Ce qu'elle fait : la façade.
    fn span(&self, node: u32) -> Option<(u32, u32, u32)> {
        self.0.span(node)
    }
    /// span_line — Ce qu'elle fait : la façade.
    fn span_line(&self, node: u32) -> Option<u32> {
        self.0.span_line(node)
    }
    /// render_source — Exemple : `m.render_source(dates, v)` ; `m.render_source(dates)` : sans version. Ce qu'elle fait : la façade.
    #[pyo3(signature = (file_calque, version=None))]
    fn render_source(&self, file_calque: u32, version: Option<u32>) -> PyResult<String> {
        Ok(self.0.render_source(file_calque, version)?)
    }
    /// render_rules — Exemple (D89) : `m.render_rules(dates)` rend `dates.py` écrit par les seuls gabarits ; `m.render_rules(p, v)` rend
    /// `strict: bool=False`. Ce qu'elle fait : la façade.
    #[pyo3(signature = (node, version=None))]
    fn render_rules(&self, node: u32, version: Option<u32>) -> PyResult<String> {
        Ok(self.0.render_rules(node, version)?)
    }
    /// render_node — Exemple (D89) : `m.render_node(est_date, v)` rend la fonction telle que la version la voit. Ce qu'elle fait : la
    /// façade.
    #[pyo3(signature = (node, version=None))]
    fn render_node(&self, node: u32, version: Option<u32>) -> PyResult<String> {
        Ok(self.0.render_node(node, version)?)
    }
    /// version_create_calque — Exemple (D91) : `m.version_create_calque(v, dates, fonction, "g")`. Ce qu'elle fait : la façade.
    fn version_create_calque(&mut self, version: u32, parent: u32, type_node: u32, name: &str) -> PyResult<u32> {
        Ok(self.0.version_create_calque(version, parent, type_node, name)?)
    }
    /// version_resolve_name — Exemple (D108) : `m.version_resolve_name(v, "total", est_date)` : la variable neuve que la version a
    /// dénotée. Ce qu'elle fait : la façade.
    fn version_resolve_name(&self, version: u32, text: &str, from_node: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_resolve_name(version, text, from_node)?)
    }
    /// version_denote_in_calque — Exemple (D108) : `m.version_denote_in_calque(v, est_date, "total", variable)`. Ce qu'elle fait : la
    /// façade.
    fn version_denote_in_calque(&mut self, version: u32, calque: u32, text: &str, node: u32) -> PyResult<()> {
        Ok(self.0.version_denote_in_calque(version, calque, text, node)?)
    }
    /// version_move_calque — Exemple (D108) : `m.version_move_calque(v, normaliser, dates)` : la méthode sortie de sa classe ;
    /// `new_name` : son nom dans le nouveau parent. Ce
    /// qu'elle fait : la façade.
    #[pyo3(signature = (version, calque, new_parent, new_name=None))]
    fn version_move_calque(&mut self, version: u32, calque: u32, new_parent: u32, new_name: Option<&str>) -> PyResult<()> {
        Ok(self.0.version_move_calque(version, calque, new_parent, new_name)?)
    }
    /// version_rename_calque — Exemple (D123) : `m.version_rename_calque(v, decode_bag, "print_bag")`. Ce qu'elle fait : la façade.
    fn version_rename_calque(&mut self, version: u32, calque: u32, new_name: &str) -> PyResult<()> {
        Ok(self.0.version_rename_calque(version, calque, new_name)?)
    }
    /// version_occurrence_in — Exemple (D91) : `m.version_occurrence_in(v, est_date, nom, [(attr_nom, strict)])` : une occurrence neuve,
    /// distincte de toute autre. Ce qu'elle fait : la façade.
    fn version_occurrence_in(&mut self, version: u32, calque: u32, head: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        Ok(self.0.version_occurrence_in(version, calque, head, &parts)?)
    }
    /// version_parts — Exemple : `m.version_parts(v, fait)` : les parties d'un composé écrit dans la version. Ce qu'elle fait : la façade.
    fn version_parts(&self, version: u32, compound: u32) -> PyResult<Vec<(u32, u32)>> {
        Ok(self.0.version_parts(version, compound)?)
    }
    /// version_compound_count — Exemple (D91) : `m.version_compound_count(v, fait)` rend 0 pour un fait retiré dans la version. Ce
    /// qu'elle fait : la façade.
    fn version_compound_count(&self, version: u32, compound: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_compound_count(version, compound)?)
    }
    /// version_retire — Exemple (D91) : `m.version_retire(v, fait)` : le composé ne vaut plus dans la version. Ce qu'elle fait : la
    /// façade.
    fn version_retire(&mut self, version: u32, compound: u32) -> PyResult<()> {
        Ok(self.0.version_retire(version, compound)?)
    }
    /// version_links_typed — Exemple (D109) : `m.version_links_typed(v, double)` contient `(paramètre#2, p, 1)` après le lien neuf.
    /// Ce qu'elle fait : la façade.
    fn version_links_typed(&self, version: u32, source: u32) -> PyResult<Vec<(u32, u32, u32)>> {
        Ok(self.0.version_links_typed(version, source)?)
    }
    /// version_links_in_family — Ce qu'elle fait (D109) : la façade.
    fn version_links_in_family(&self, version: u32, source: u32, family: u8, role: u32) -> PyResult<Vec<(u32, u32)>> {
        Ok(self.0.version_links_in_family(version, source, family, role)?)
    }
    /// version_sources_in_family — Ce qu'elle fait (D109) : la façade.
    fn version_sources_in_family(&self, version: u32, target: u32, family: u8, role: u32) -> PyResult<Vec<u32>> {
        Ok(self.0.version_sources_in_family(version, target, family, role)?)
    }
    /// version_head — Exemple (D109) : `m.version_head(v, argument_neuf)` rend `argument_nommé`. Ce qu'elle fait : la façade.
    fn version_head(&self, version: u32, compound: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_head(version, compound)?)
    }
    /// version_is_compound — Ce qu'elle fait (D109) : la façade.
    fn version_is_compound(&self, version: u32, node: u32) -> PyResult<bool> {
        Ok(self.0.version_is_compound(version, node)?)
    }
    /// version_exists — Ce qu'elle fait (D109) : la façade.
    fn version_exists(&self, version: u32, node: u32) -> PyResult<bool> {
        Ok(self.0.version_exists(version, node)?)
    }
    /// version_calque_parent — Ce qu'elle fait (D109) : la façade.
    fn version_calque_parent(&self, version: u32, node: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_calque_parent(version, node)?)
    }
    /// version_calque_path — Exemple (D109) : `m.version_calque_path(v, argument_neuf)` rend `[argument_neuf, f, m.py, projet]`. Ce
    /// qu'elle fait : la façade.
    fn version_calque_path(&self, version: u32, node: u32) -> PyResult<Vec<u32>> {
        Ok(self.0.version_calque_path(version, node)?)
    }
    /// version_calque_type — Ce qu'elle fait (D109) : la façade.
    fn version_calque_type(&self, version: u32, node: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_calque_type(version, node)?)
    }
    /// version_is_calque — Ce qu'elle fait (D109) : la façade.
    fn version_is_calque(&self, version: u32, node: u32) -> PyResult<bool> {
        Ok(self.0.version_is_calque(version, node)?)
    }
    /// version_name — Exemple (D109) : `m.version_name(v, g)` rend « g » pour un calque créé dans la version. Ce qu'elle fait : la façade.
    fn version_name(&self, version: u32, node: u32) -> PyResult<Option<String>> {
        Ok(self.0.version_name(version, node)?)
    }
    /// structure_parent — Exemple (D110) : `m.structure_parent(appel_intérieur)` rend `(appel_extérieur, argument#1)` ;
    /// `m.structure_parent(n, v)` : à travers la version `v`. Ce qu'elle fait : la façade.
    #[pyo3(signature = (node, version=None))]
    fn structure_parent(&self, node: u32, version: Option<u32>) -> PyResult<Option<(u32, u32)>> {
        match version {
            Some(version) => Ok(self.0.version_structure_parent(version, node)?),
            None => Ok(self.0.structure_parent(node)),
        }
    }
    /// version_step_count — Ce qu'elle fait (D111) : la façade.
    fn version_step_count(&self, version: u32) -> PyResult<usize> {
        Ok(self.0.version_step_count(version)?)
    }
    /// rewind_to — Exemple (D111) : `k = m.version_step_count(v)` à l'ouverture d'une sous-tâche, `m.rewind_to(v, k)` à son échec. Ce
    /// qu'elle fait : la façade.
    fn rewind_to(&mut self, version: u32, step: usize) -> PyResult<()> {
        Ok(self.0.rewind_to(version, step)?)
    }
    /// subtree_weight — Ce qu'elle fait : la façade.
    fn subtree_weight(&self, calque: u32, source: u32, role: u32, target: u32) -> Option<u32> {
        self.0.subtree_weight(calque, source, role, target)
    }
    /// compute_subtree_counts — Ce qu'elle fait : la façade.
    fn compute_subtree_counts(&mut self) -> usize {
        self.0.compute_subtree_counts()
    }
    // ════ D138 à D141 (1er novembre 2026) : les formes, les mots, l'ordre du texte, l'appartenance d'une liste ════
    /// parts_ordered — Exemple (D140) : `m.parts_ordered(affectation)` rend `[(cible#1, nom), (valeur, appel), (dans, log.py), (octet,
    /// 84)]` : l'ordre du texte, puis les parties sans étendue dans l'ordre des clés. Ce qu'elle fait : la façade.
    fn parts_ordered(&self, compound: u32) -> Vec<(u32, u32)> {
        self.0.parts_ordered(compound)
    }
    /// form_key — Exemple (D138) : `m.form_key(appel, [contexte])` : la clé de forme (64 bits) ; `None` pour une notion ou un calque.
    /// `fixed_roles` : les rôles dont la valeur entre dans la forme. Ce qu'elle fait : la façade.
    fn form_key(&self, compound: u32, fixed_roles: Vec<u32>) -> Option<u64> {
        self.0.form_key(compound, &fixed_roles)
    }
    /// form_leaves — Exemple (D138) : `[logging, getLogger, name]` : les feuilles libres, dans l'ordre du texte. Ce qu'elle fait : la façade.
    fn form_leaves(&self, compound: u32, fixed_roles: Vec<u32>) -> Vec<u32> {
        self.0.form_leaves(compound, &fixed_roles)
    }
    /// form_index — Exemple (D138) : `m.form_index([contexte])` rend un `FormIndex` de tous les composés. Ce qu'elle fait : la façade.
    fn form_index(&self, fixed_roles: Vec<u32>) -> PyFormIndex {
        PyFormIndex(self.0.form_index(&fixed_roles))
    }
    /// in_calque_many — Exemple (D141) : `m.in_calque_many([a, b], poc)` rend `[True, False]`. Ce qu'elle fait : la façade.
    fn in_calque_many(&self, nodes: Vec<u32>, calque: u32) -> Vec<bool> {
        self.0.in_calque_many(&nodes, calque)
    }
    /// search_words — Exemple (D139) : `m.search_words("logger", 10)` rend `[(calque ou None, nœud, nom), …]` : les nœuds dont un nom
    /// contient le mot (« getLogger », « logger_name »…), les noms courts d'abord. Ce qu'elle fait : la façade.
    #[pyo3(signature = (word, limit=None))]
    fn search_words(&self, word: &str, limit: Option<usize>) -> Vec<(Option<u32>, u32, String)> {
        self.0.search_words(word, limit)
    }
    /// visible_names — Exemple (D142) : `m.visible_names(getLogger)` rend `[(nom, nœud, calque), …]` : tous les noms visibles depuis le
    /// nœud, dans l'ordre de `resolve_name` (le plus proche d'abord ; un nom vu cache les suivants) ; `excluded` : des sous-arbres ignorés
    /// (D146 : le trou). Ce qu'elle fait : la façade.
    #[pyo3(signature = (from_node, excluded=None))]
    fn visible_names(&self, from_node: u32, excluded: Option<Vec<u32>>) -> Vec<(String, u32, u32)> {
        self.0.visible_names(from_node, &excluded.unwrap_or_default())
    }
    /// version_visible_names — Exemple (D142) : `m.version_visible_names(v, getLogger)` : les noms visibles à travers la version (ceux
    /// qu'elle a dénotés compris). Ce qu'elle fait : la façade.
    #[pyo3(signature = (version, from_node, excluded=None))]
    fn version_visible_names(&self, version: u32, from_node: u32, excluded: Option<Vec<u32>>) -> PyResult<Vec<(String, u32, u32)>> {
        Ok(self.0.version_visible_names(version, from_node, &excluded.unwrap_or_default())?)
    }
    /// nodes_at — Exemple (D144) : `m.nodes_at(log_py, 84, 123)` rend `[affectation]` : les nœuds de cette étendue exacte, par id
    /// croissant. Ce qu'elle fait : la façade.
    fn nodes_at(&self, file_calque: u32, start: u32, end: u32) -> Vec<u32> {
        self.0.nodes_at(file_calque, start, end)
    }


    // ════ D160 à D174 : les lectures des tuteurs (`tutors.rs`) ════

    /// source_of — Exemple (D161) : `m.source_of(fonction)` rend le texte de la fonction (la tranche d'OCTETS de son étendue dans le texte
    /// du fichier) ; `m.source_of(fichier)` tout le fichier ; une notion `None`. `source(calque)` ne rend toujours que le texte d'un fichier.
    fn source_of(&self, node: u32) -> Option<String> {
        self.0.source_of(node)
    }
    /// find_in — Exemple (D163) : `m.find_in(calque, contexte, [(sorte, a), (avant, strip)])` rend le composé rangé par `compound_in(calque, …)`
    /// (la partie `dans` est ajoutée) ; `find` sans elle rend `None`.
    fn find_in(&self, calque: u32, head: u32, parts: Vec<(u32, u32)>) -> Option<u32> {
        self.0.find_in(calque, head, &parts)
    }
    /// links_top — Exemple (D164) : `m.links_top(contexte, stats, suivi_de, 5)` rend les 5 liens les plus forts, triés par compte décroissant
    /// puis id ; `version=v` : à travers la version.
    #[pyo3(signature = (source, family, role, k=None, version=None))]
    fn links_top(&self, source: u32, family: u8, role: u32, k: Option<usize>, version: Option<u32>) -> PyResult<Vec<(u32, u32)>> {
        Ok(match version {
            Some(version) => self.0.version_links_top(version, source, family, role, k)?,
            None => self.0.links_top(source, family, role, k),
        })
    }
    /// name_uses — Exemple (D165) : `m.name_uses([param_texte], référence, attribut_contexte)` rend `[(symbole, occurrence, contexte, fichier,
    /// octet, ligne), …]` : chaque occurrence qui renvoie au symbole (par `référence`), son contexte (la notion « lecture », « écriture »…), sa
    /// ligne ; `through_roles=[importe]` : aussi par les noms importés sous un autre nom ; `within` / `excluded` : le filtre de sous-arbres ;
    /// `version=v` : à travers la version (un composé retiré n'est plus un usage).
    #[pyo3(signature = (symbols, reference_role, context_role, through_roles=None, within=None, excluded=None, version=None))]
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn name_uses(&self, symbols: Vec<u32>, reference_role: u32, context_role: u32, through_roles: Option<Vec<u32>>, within: Option<u32>, excluded: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<(u32, u32, u32, u32, u32, u32)>> {
        let (through_roles, excluded) = (through_roles.unwrap_or_default(), excluded.unwrap_or_default());
        let query = crate::tutors::UsesQuery { reference_role, context_role, through_roles: &through_roles, within, excluded: &excluded };
        let uses = match version {
            Some(version) => self.0.version_name_uses(version, &symbols, &query)?,
            None => self.0.name_uses(&symbols, &query),
        };
        Ok(uses.into_iter().map(|u| (u.symbol, u.occurrence, u.context, u.file, u.start, u.line)).collect())
    }
    /// unread_names — Exemple (D166) : `m.unread_names(fonction, référence, attribut_contexte, [lecture])` rend `[("y", symbole, 1)]` : les noms
    /// de la portée propre du calque qui ont des usages et aucun en lecture (le nom mort) ; `version=v` : après le retrait de la seule lecture de
    /// `x`, `x` y entre.
    #[pyo3(signature = (calque, reference_role, context_role, read_contexts, through_roles=None, excluded=None, version=None))]
    #[allow(clippy::too_many_arguments)]
    fn unread_names(&self, calque: u32, reference_role: u32, context_role: u32, read_contexts: Vec<u32>, through_roles: Option<Vec<u32>>, excluded: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<(String, u32, usize)>> {
        let (through_roles, excluded) = (through_roles.unwrap_or_default(), excluded.unwrap_or_default());
        let query = crate::tutors::UsesQuery { reference_role, context_role, through_roles: &through_roles, within: None, excluded: &excluded };
        Ok(match version {
            Some(version) => self.0.version_unread_names(version, calque, &query, &read_contexts)?,
            None => self.0.unread_names(calque, &query, &read_contexts),
        })
    }
    /// form_place_values_where — Exemple (D167) : `m.form_place_values_where(index, clé, 2, [contexte], conditions=[(0, open)], excluded=[dev,
    /// test])` : les feuilles les plus fréquentes à la place 2 des composés de cette forme dont la feuille 0 est `open`, hors des sous-arbres
    /// exclus ; `within=fichier` : dans un fichier. Rend (valeurs, nombre de composés retenus).
    #[pyo3(signature = (index, key, place, fixed_roles, k=None, sample=None, conditions=None, within=None, excluded=None))]
    #[allow(clippy::too_many_arguments)]
    fn form_place_values_where(&self, index: &PyFormIndex, key: u64, place: usize, fixed_roles: Vec<u32>, k: Option<usize>, sample: Option<usize>, conditions: Option<Vec<(usize, u32)>>, within: Option<u32>, excluded: Option<Vec<u32>>) -> (Vec<(u32, u32)>, usize) {
        let (conditions, excluded) = (conditions.unwrap_or_default(), excluded.unwrap_or_default());
        let query = crate::tutors::PlaceQuery { conditions: &conditions, within, excluded: &excluded };
        self.0.form_place_values_where(&index.0, key, place, &fixed_roles, k, sample, &query)
    }
    /// sequence_form_key — Exemple (D168) : `m.sequence_form_key([instr_1, instr_2], [contexte])` : la forme d'une suite d'instructions sœurs ;
    /// deux branches de même forme ont la même clé.
    #[pyo3(signature = (nodes, fixed_roles=None))]
    fn sequence_form_key(&self, nodes: Vec<u32>, fixed_roles: Option<Vec<u32>>) -> u64 {
        self.0.sequence_form_key(&nodes, &fixed_roles.unwrap_or_default())
    }
    /// body_window_keys — Exemple (D168) : `m.body_window_keys(fonction, corps, 2, [contexte])` rend `([instr_1, instr_2, instr_3], [clé(1, 2),
    /// clé(2, 3)])` : les enfants du corps dans l'ordre des rangs, et la clé de chaque fenêtre de `width` instructions.
    #[pyo3(signature = (parent, body_role, width, fixed_roles=None))]
    fn body_window_keys(&self, parent: u32, body_role: u32, width: usize, fixed_roles: Option<Vec<u32>>) -> (Vec<u32>, Vec<u64>) {
        self.0.body_window_keys(parent, body_role, width, &fixed_roles.unwrap_or_default())
    }
    /// loose_name_keys — Exemple (D169) : `DefaultValue`, `default_value`, `DEFAULT_VALUE` → la même clé (minuscules, lettres et chiffres).
    #[pyo3(signature = (nodes, name_roles=None))]
    fn loose_name_keys(&self, nodes: Vec<u32>, name_roles: Option<Vec<u32>>) -> Vec<u64> {
        self.0.loose_name_keys(&nodes, &name_roles.unwrap_or_default())
    }
    /// loose_key_of_text — Ce qu'elle fait (D169) : la clé souple d'un texte (`tutors::loose_text_key`).
    #[staticmethod]
    fn loose_key_of_text(text: &str) -> u64 {
        crate::tutors::loose_text_key(text)
    }
    /// nodes_with_loose_name — Exemple (D169) : `m.nodes_with_loose_name("DefaultValue", fichier, [attribut_nom])` rend les nœuds du fichier
    /// nommés `DEFAULT_VALUE`, `default_value`…
    #[pyo3(signature = (text, within, name_roles=None))]
    fn nodes_with_loose_name(&self, text: &str, within: u32, name_roles: Option<Vec<u32>>) -> Vec<u32> {
        self.0.nodes_with_loose_name(text, &name_roles.unwrap_or_default(), within)
    }
    /// named_in_order — Exemple (D169) : `m.named_in_order(fonction, [attribut_nom])` rend `[(nœud, porteur du nom, octet), …]` dans l'ordre du
    /// texte : la suite des identifiants d'une fonction.
    #[pyo3(signature = (calque, name_roles=None))]
    fn named_in_order(&self, calque: u32, name_roles: Option<Vec<u32>>) -> Vec<(u32, u32, u32)> {
        self.0.named_in_order(calque, &name_roles.unwrap_or_default())
    }
    /// spectrum_scores — Exemple (D170) : `m.spectrum_scores([g, h], exécute, [test_a])` rend `[(h, 1, 0, 1.0), (g, 1, 1, 0.707)]` : (nœud,
    /// tests rouges qui l'exécutent, tests verts, score d'Ochiai), la couverture lue dans les liens `test →exécute→ nœud` ; `version=v` : la
    /// couverture écrite dans la version de la tâche.
    #[pyo3(signature = (nodes, role, failing, version=None))]
    fn spectrum_scores(&self, nodes: Vec<u32>, role: u32, failing: Vec<u32>, version: Option<u32>) -> PyResult<Vec<(u32, u32, u32, f32)>> {
        let scores = match version {
            Some(version) => self.0.version_spectrum_scores(version, &nodes, role, &failing)?,
            None => self.0.spectrum_scores(&nodes, role, &failing),
        };
        Ok(scores.into_iter().map(|s| (s.node, s.failed, s.passed, s.ochiai)).collect())
    }
    /// reachers — Exemple (D170) : `m.reachers(f, appelle, 3, within=tests)` rend `[(test_g, 2)]` : les calques qui atteignent `f` par des
    /// appels, avec le cran.
    #[pyo3(signature = (target, role, depth, within=None))]
    fn reachers(&self, target: u32, role: u32, depth: usize, within: Option<u32>) -> Vec<(u32, u32)> {
        self.0.reachers(target, role, depth, within)
    }
    /// version_write_key — Exemple (D171) : `m.version_write_key(v)` rend `(clé, nombre d'écritures)` : deux essais qui écrivent la même chose
    /// ont la même clé, quels que soient leurs ids neufs.
    fn version_write_key(&self, version: u32) -> PyResult<(u64, usize)> {
        Ok(self.0.version_write_key(version)?)
    }
    /// relation_values — Exemple (D172) : `m.relation_values([cleo], [pays], [(parent, [enfant], [pere])])` rend `[(egypt, cleo, None, pays, 3,
    /// []), (antiochus, cleo, événement, pere, 2, [article])]` : (valeur, sujet, événement ou None pour un lien, rôle, compte, provenance).
    #[pyo3(signature = (subjects, link_roles, events, limit=None))]
    #[allow(clippy::type_complexity)]
    fn relation_values(&self, subjects: Vec<u32>, link_roles: Vec<u32>, events: Vec<(u32, Vec<u32>, Vec<u32>)>, limit: Option<usize>) -> Vec<(u32, u32, Option<u32>, u32, u32, Vec<u32>)> {
        let rules: Vec<crate::tutors::EventRule> = events.into_iter().map(|(head, subject_roles, object_roles)| crate::tutors::EventRule { head, subject_roles, object_roles }).collect();
        self.0
            .relation_values(&subjects, &link_roles, &rules, limit)
            .into_iter()
            .map(|(value, provenance)| (value.value, value.subject, (value.event != 0).then_some(value.event), value.role, value.count, provenance))
            .collect()
    }
    /// attached_values — Exemple (D173) : `m.attached_values([cleo])` rend `[(cleo, pays, egypt, 3), (cleo, événement, antiochus, 2)]` :
    /// (depuis, via — le rôle d'un lien ou l'id de l'événement —, vers, compte).
    #[pyo3(signature = (nodes, roles=None, limit=None))]
    fn attached_values(&self, nodes: Vec<u32>, roles: Option<Vec<u32>>, limit: Option<usize>) -> Vec<(u32, u32, u32, u32)> {
        self.0.attached_values(&nodes, roles.as_deref(), limit)
    }
    /// structure_parents — Exemple (D174) : `m.structure_parents([lecture, argument])` rend `[(fonction, corps#1), (appel, argument#1)]`.
    fn structure_parents(&self, nodes: Vec<u32>) -> Vec<Option<(u32, u32)>> {
        self.0.structure_parents(&nodes)
    }
}

/// parse_operation — Ce qu'elle fait : traduit (nom, argument) en `walk::Operation` ; une opération inconnue lève `ValueError`.
fn parse_operation(operation: &str, argument: Option<u32>) -> PyResult<Operation> {
    Ok(match (operation, argument) {
        ("follow", role) => Operation::Follow(role),
        ("closest", Some(keep)) => Operation::Closest(keep as usize),
        ("diffuse", None) => Operation::Diffuse,
        ("compare", Some(axis)) => Operation::Compare(axis),
        _ => return Err(PyValueError::new_err(format!("opération inconnue : {operation} {argument:?}"))),
    })
}

/// fill_answer — Ce qu'elle fait : `walk::fill` sur n'importe quelle lecture (`Read`), la réponse aplatie pour Python.
fn fill_answer<R: crate::layer::Read + ?Sized>(memory: &R, head: u32, parts: &[(u32, u32)], cursors: Cursors) -> PyAnswer {
    let question = Skeleton::canonical(&memory.layout(), head, parts);
    let answer = walk::fill(memory, &question, &cursors);
    let paths = answer.paths.into_iter().map(|path| (path.edges, path.score, path.polarity)).collect();
    (verdict_name(answer.verdict), answer.yes, answer.no, paths)
}

#[pymethods]
impl PyArchive {
    /// open — Exemple : `Archive.open("/data/wikipedia-p4.rkyv")` : une méthode de la classe ; un fichier absent ou illisible lève
    /// `TakalayaError`. Ce qu'elle fait : `Ok(PyArchive(ArchivedView::open(Path::new(path))?))`.
    #[staticmethod]
    fn open(path: &str) -> PyResult<Self> {
        Ok(PyArchive(ArchivedView::open(Path::new(path))?))
    }
    /// check — Exemple : `Archive.check(chemin)` valide tous les octets d'un fichier ; lève `TakalayaError` s'il est corrompu.
    #[staticmethod]
    fn check(path: &str) -> PyResult<()> {
        Ok(ArchivedView::check(Path::new(path))?)
    }
    /// file_len — Exemple : 730 000 000 pour une part de Wikipédia. Ce qu'elle fait : `self.0.file_len()`.
    fn file_len(&self) -> usize {
        self.0.file_len()
    }
    fn families(&self) -> HashMap<&'static str, u8> {
        let families = self.0.families();
        [("structure", families.structure), ("stats", families.stats), ("nature", families.nature), ("derived", families.derived)].into_iter().collect()
    }
    fn text_lang(&self) -> String {
        self.0.text_lang().to_string()
    }
    // ── résoudre, sans rien créer ──
    fn id(&self, text: &str) -> Option<u32> {
        self.0.id(text)
    }
    fn vocabulary_id(&self, name: &str) -> Option<u32> {
        self.0.vocabulary_id(name)
    }
    /// role — Exemple : `a.role("agent")` rend l'id du rôle, ou `None` : l'archive ne crée rien (`Takalaya.role` crée).
    fn role(&self, name: &str) -> Option<u32> {
        self.0.role(name)
    }
    fn candidates(&self, lang_name: &str, text: &str) -> Vec<(u32, u32)> {
        self.0.candidates(lang_name, text)
    }
    fn name(&self, node_id: u32) -> Option<String> {
        self.0.name(node_id).map(str::to_string)
    }
    fn name_in(&self, node_id: u32, lang_name: &str) -> Option<String> {
        self.0.name_in(node_id, lang_name).map(str::to_string)
    }
    fn render(&self, node_id: u32) -> String {
        self.0.render(node_id)
    }
    // ── lire, par ids : les mêmes noms et les mêmes tris que `Takalaya` ──
    fn weight(&self, source: u32, role: u32, target: u32) -> Option<u32> {
        self.0.weight(source, role, target)
    }
    fn weight_all(&self, source: u32, target: u32) -> Option<u32> {
        self.0.weight_all(source, target)
    }
    fn weight_in_family(&self, source: u32, family: u8, role: u32, target: u32) -> Option<u32> {
        self.0.weight_in_family(source, family, role, target)
    }
    fn pmi(&self, source: u32, role: u32, target: u32) -> Option<f32> {
        self.0.pmi(source, role, target)
    }
    fn links(&self, source: u32, role: u32) -> Vec<(u32, u32)> {
        self.0.links(source, role)
    }
    fn links_in_family(&self, source: u32, family: u8, role: u32) -> Vec<(u32, u32)> {
        self.0.links_in_family(source, family, role)
    }
    fn links_all(&self, source: u32) -> Vec<(u32, u32)> {
        self.0.links_all(source)
    }
    fn links_typed(&self, source: u32) -> Vec<(u32, u32, u32)> {
        self.0.links_typed(source)
    }
    fn links_pmi(&self, source: u32) -> Vec<(u32, f32)> {
        self.0.links_pmi(source)
    }
    fn links_lmi(&self, source: u32) -> Vec<(u32, f32)> {
        self.0.links_lmi(source)
    }
    #[pyo3(signature = (target, limit=None))]
    fn sources_all(&self, target: u32, limit: Option<usize>) -> Vec<(u32, u32)> {
        match limit {
            Some(limit) => self.0.sources_all_top(target, limit),
            None => self.0.sources_all(target),
        }
    }
    fn sources_in_family(&self, target: u32, family: u8, role: u32) -> Vec<u32> {
        self.0.sources_in_family(target, family, role)
    }
    #[pyo3(signature = (source, k=None))]
    fn closests(&self, source: u32, k: Option<usize>) -> Vec<(u32, f32)> {
        match k {
            Some(k) => self.0.closests_top(source, k),
            None => self.0.closests(source),
        }
    }
    fn derived(&self, source: u32, role: u32) -> Vec<(u32, f32)> {
        self.0.derived(source, role)
    }
    fn roles(&self) -> Vec<u32> {
        self.0.roles()
    }
    fn role_count(&self) -> usize {
        self.0.role_count()
    }
    fn members(&self, nature: u32) -> Vec<u32> {
        self.0.members(nature)
    }
    #[pyo3(name = "has_nature")]
    fn is(&self, node_id: u32, nature: u32) -> bool {
        self.0.is(node_id, nature)
    }
    fn is_compound(&self, node: u32) -> bool {
        self.0.is_compound(node)
    }
    fn head(&self, compound: u32) -> Option<u32> {
        self.0.head(compound)
    }
    fn parts(&self, compound: u32) -> Vec<(u32, u32)> {
        self.0.parts(compound)
    }
    fn part(&self, compound: u32, role: u32) -> Option<u32> {
        self.0.part(compound, role)
    }
    fn compound_count(&self, compound: u32) -> Option<u32> {
        self.0.compound_count(compound)
    }
    fn occurrences(&self, node: u32, role: u32) -> Vec<u32> {
        self.0.occurrences(node, role)
    }
    fn occurrences_all(&self, node: u32) -> Vec<u32> {
        self.0.occurrences_all(node)
    }
    /// exits — Ce qu'elle fait (D116) : les sorties d'un nœud lues dans l'archive, sans la charger.
    #[pyo3(signature = (node, limit=None))]
    fn exits(&self, node: u32, limit: Option<usize>) -> PyExits {
        py_exits(self.0.exits(node, limit))
    }
    /// neighbors — Ce qu'elle fait (D148) : le voisinage par lots lu dans le fichier mappé (voir `Takalaya.neighbors`).
    #[pyo3(signature = (nodes, families=None, limit=None, incoming=false, within=None, incoming_limit=None))]
    fn neighbors(&self, nodes: Vec<u32>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, within: Option<u32>, incoming_limit: Option<usize>) -> Vec<(u32, u32, u32, u8)> {
        self.0.neighbors_filtered(&nodes, families.as_deref(), limit, incoming, within, incoming_limit)
    }
    /// neighbors_packed — Ce qu'elle fait (D148) : les mêmes arêtes en `bytes` (quatre `uint32` par arête) ; `within` (D152) et `incoming_limit`
    /// (D153) comme sur `Takalaya`.
    #[pyo3(signature = (nodes, families=None, limit=None, incoming=false, within=None, incoming_limit=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn neighbors_packed<'py>(&self, py: Python<'py>, nodes: Vec<u32>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, within: Option<u32>, incoming_limit: Option<usize>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &crate::neighbors::pack(&self.0.neighbors_filtered(&nodes, families.as_deref(), limit, incoming, within, incoming_limit)))
    }
    /// incoming_counts — Ce qu'elle fait (D153) : le nombre d'entrées de la table entrante de chaque nœud (une recherche dichotomique par tranche).
    #[pyo3(signature = (nodes, families=None, version=None))]
    fn incoming_counts(&self, nodes: Vec<u32>, families: Option<Vec<u8>>, version: Option<u32>) -> PyResult<Vec<usize>> {
        Ok(match version {
            Some(version) => self.0.version_incoming_counts(version, &nodes, families.as_deref())?,
            None => self.0.incoming_counts(&nodes, families.as_deref()),
        })
    }
    /// node_lines — Ce qu'elle fait (D150) : les lignes de nœuds lues dans le fichier mappé (`(lignes, attributs, offsets)`, voir `Takalaya.node_lines`) ;
    /// `version=v` : à travers une version posée sur l'archive (D149).
    #[pyo3(signature = (nodes, structure_roles=None, attribute_roles=None, name_roles=None, depth_type=None, version=None, incoming_roles=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn node_lines<'py>(&self, py: Python<'py>, nodes: Vec<u32>, structure_roles: Option<Vec<u32>>, attribute_roles: Option<Vec<u32>>, name_roles: Option<Vec<u32>>, depth_type: Option<u32>, version: Option<u32>, incoming_roles: Option<Vec<u32>>) -> PyResult<PyLines<'py>> {
        let (attribute_roles, name_roles, incoming_roles) = (attribute_roles.unwrap_or_default(), name_roles.unwrap_or_default(), incoming_roles.unwrap_or_default());
        let query = LinesQuery { incoming_roles: &incoming_roles, structure_roles: structure_roles.as_deref(), attribute_roles: &attribute_roles, name_roles: &name_roles, depth_type };
        let lines = match version {
            Some(version) => self.0.version_node_lines(version, &nodes, &query)?,
            None => self.0.node_lines(&nodes, &query),
        };
        Ok(lines_to_py(py, lines.pack()))
    }
    /// names — Ce qu'elle fait (D150, D155) : le nom de chaque nœud, en un appel ; `version=v` : les noms que la version sur l'archive voit.
    #[pyo3(signature = (nodes, version=None))]
    fn names(&self, nodes: Vec<u32>, version: Option<u32>) -> PyResult<Vec<Option<String>>> {
        Ok(match version {
            Some(version) => self.0.version_node_names(version, &nodes)?,
            None => nodes.iter().map(|&node_id| self.0.name(node_id).map(str::to_string)).collect(),
        })
    }
    /// name_keys — Ce qu'elle fait (D151, D156) : la clé « même nom / même texte » de chaque nœud ; `version=v` : les noms vus par la version.
    #[pyo3(signature = (nodes, name_roles=None, version=None))]
    fn name_keys(&self, nodes: Vec<u32>, name_roles: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<u64>> {
        let name_roles = name_roles.unwrap_or_default();
        Ok(match version {
            Some(version) => self.0.version_name_keys(version, &nodes, &name_roles)?,
            None => self.0.name_keys(&nodes, &name_roles),
        })
    }
    /// same_name_edges — Ce qu'elle fait (D151) : les paires (a, b) de même nom ou même texte ; `version=v` à travers une version sur l'archive.
    #[pyo3(signature = (nodes_a, nodes_b, name_roles=None, version=None))]
    fn same_name_edges(&self, nodes_a: Vec<u32>, nodes_b: Vec<u32>, name_roles: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<(u32, u32)>> {
        let name_roles = name_roles.unwrap_or_default();
        Ok(match version {
            Some(version) => self.0.version_same_name_edges(version, &nodes_a, &nodes_b, &name_roles)?,
            None => self.0.same_name_edges(&nodes_a, &nodes_b, &name_roles),
        })
    }
    /// same_name_edges_packed — Ce qu'elle fait (D151) : les mêmes paires en `bytes` (deux `uint32` par paire).
    #[pyo3(signature = (nodes_a, nodes_b, name_roles=None, version=None))]
    fn same_name_edges_packed<'py>(&self, py: Python<'py>, nodes_a: Vec<u32>, nodes_b: Vec<u32>, name_roles: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Bound<'py, PyBytes>> {
        Ok(pairs_to_py(py, &self.same_name_edges(nodes_a, nodes_b, name_roles, version)?))
    }
    /// nodes_with_name — Ce qu'elle fait (D151, D156) : les nœuds qui portent ce texte, dans le sous-arbre donné ; `version=v` : ceux que la version
    /// a créés ou nommés sous ce texte en plus.
    #[pyo3(signature = (text, name_roles=None, within=None, version=None))]
    fn nodes_with_name(&self, text: &str, name_roles: Option<Vec<u32>>, within: Option<u32>, version: Option<u32>) -> PyResult<Vec<u32>> {
        let name_roles = name_roles.unwrap_or_default();
        Ok(match version {
            Some(version) => self.0.version_nodes_with_name(version, text, &name_roles, within)?,
            None => self.0.nodes_with_name(text, &name_roles, within),
        })
    }
    /// short_texts — Ce qu'elle fait (D157) : la première ligne du texte de chaque nœud dans le fichier mappé, coupée à `width` ; sinon son nom ;
    /// `version=v` : un nœud neuf a le texte que la version lui a posé.
    #[pyo3(signature = (nodes, width=60, version=None))]
    fn short_texts(&self, nodes: Vec<u32>, width: usize, version: Option<u32>) -> PyResult<Vec<Option<String>>> {
        Ok(match version {
            Some(version) => self.0.version_short_texts(version, &nodes, width)?,
            None => self.0.short_texts(&nodes, width),
        })
    }
    /// name_key_of_text — Ce qu'elle fait (D156) : la clé « même nom / même texte » d'un texte donné (`Takalaya.name_key_of_text`).
    #[staticmethod]
    fn name_key_of_text(text: &str) -> u64 {
        crate::lines::text_key(text)
    }
    /// form_place_values — Ce qu'elle fait (D154) : les k feuilles les plus fréquentes à une place d'une forme, avec un `FormIndex` de cette base.
    #[pyo3(signature = (index, key, place, fixed_roles, k=None, sample=None))]
    fn form_place_values(&self, index: &PyFormIndex, key: u64, place: usize, fixed_roles: Vec<u32>, k: Option<usize>, sample: Option<usize>) -> (Vec<(u32, u32)>, usize) {
        self.0.form_place_values(&index.0, key, place, &fixed_roles, k, sample)
    }
    /// vectors_path — Exemple (D147) : `"…/code-stdlib.rkyv.vecteurs"`. Ce qu'elle fait : le chemin du fichier de vecteurs de l'archive.
    fn vectors_path(&self) -> String {
        self.0.vectors_path().display().to_string()
    }
    /// vectors_check — Ce qu'elle fait (D147) : lève `TakalayaError` si le fichier de vecteurs est absent ou illisible.
    fn vectors_check(&self) -> PyResult<()> {
        Ok(self.0.vectors_check()?)
    }
    /// vector_dimension — Ce qu'elle fait (D147) : d, lu dans l'en-tête du fichier de vecteurs ; `None` sans fichier.
    fn vector_dimension(&self) -> Option<u32> {
        self.0.vector_dimension()
    }
    /// vectors_count — Ce qu'elle fait (D147) : le nombre de lignes présentes.
    fn vectors_count(&self) -> usize {
        self.0.vectors_count()
    }
    /// vector_has — Ce qu'elle fait (D147) : vrai si ce nœud a une ligne.
    fn vector_has(&self, node: u32) -> bool {
        self.0.vector_has(node)
    }
    /// vectors_set — Exemple (D147) : `a.vectors_set(ids, matrice_float32)` écrit dans `<base>.rkyv.vecteurs`, en place (le fichier est créé
    /// à la première écriture, une ligne par id de la base) ; le `.rkyv` ne bouge pas. Ce qu'elle fait : l'archive (GIL relâché).
    fn vectors_set(&self, py: Python<'_>, nodes: Vec<u32>, matrix: PyBuffer<f32>) -> PyResult<()> {
        let values = matrix_of(py, &matrix)?;
        Ok(py.detach(|| self.0.vectors_set(&nodes, &values))?)
    }
    /// vectors_get — Exemple (D147) : `octets, masque = a.vectors_get(ids)` (voir `Takalaya.vectors_get`). Ce qu'elle fait : le fichier mappé.
    fn vectors_get<'py>(&self, py: Python<'py>, nodes: Vec<u32>) -> (Bound<'py, PyBytes>, Vec<bool>) {
        vectors_to_py(py, self.0.vectors_get(&nodes))
    }
    // ════ D149 : les versions posées sur l'archive (les mêmes noms que sur `Takalaya` ; `fold_into` n'existe pas : `version_operations`) ════

    /// open_version — Exemple (D149) : `v = a.open_version(log_py)` : une version posée sur un calque de l'archive, sans charger la base ;
    /// `a.open_version(None)` : sur toute l'archive. Ce qu'elle fait : l'archive.
    #[pyo3(signature = (calque=None))]
    fn open_version(&self, calque: Option<u32>) -> PyResult<u32> {
        Ok(self.0.open_version(calque)?)
    }
    fn open_versions(&self) -> Vec<u32> {
        self.0.open_versions()
    }
    fn version_calque(&self, version: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_calque(version)?)
    }
    fn drop_version(&self, version: u32) -> PyResult<()> {
        Ok(self.0.drop_version(version)?)
    }
    fn commit_version(&self, version: u32) -> PyResult<()> {
        Ok(self.0.commit_version(version)?)
    }
    fn rewind_version(&self, version: u32) -> PyResult<()> {
        Ok(self.0.rewind_version(version)?)
    }
    fn version_step_count(&self, version: u32) -> PyResult<usize> {
        Ok(self.0.version_step_count(version)?)
    }
    fn rewind_to(&self, version: u32, step: usize) -> PyResult<()> {
        Ok(self.0.rewind_to(version, step)?)
    }
    /// version_operations — Exemple (D149) : `a.version_operations(v)` rend la liste des écritures de la version, dans l'ordre, chacune un
    /// dictionnaire (`{"op": "occurrence_in", "node": …, "calque": …, "head": …, "parts": […]}`…) : ce que Cortex rejoue sur la base chargée
    /// pour garder le travail (l'archive est en lecture seule). Ce qu'elle fait : le journal, en dictionnaires.
    fn version_operations<'py>(&self, py: Python<'py>, version: u32) -> PyResult<Vec<Bound<'py, pyo3::types::PyDict>>> {
        self.0.version_operations(version)?.iter().map(|operation| operation_to_py(py, operation)).collect()
    }
    fn version_compound_in(&self, version: u32, calque: u32, head: u32, parts: Vec<(u32, u32)>, count: u32) -> PyResult<(u32, bool)> {
        Ok(self.0.version_compound_in(version, calque, head, &parts, count)?)
    }
    /// version_occurrence_in — Exemple (D149) : `a.version_occurrence_in(v, f, nom, [(attribut_nom, y), (contexte, lecture)])` rend un id
    /// au-delà de ceux de l'archive. Ce qu'elle fait : l'archive.
    fn version_occurrence_in(&self, version: u32, calque: u32, head: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        Ok(self.0.version_occurrence_in(version, calque, head, &parts)?)
    }
    fn version_accumulate(&self, version: u32, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.version_accumulate(version, source, role, target, count)?)
    }
    fn version_set(&self, version: u32, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        Ok(self.0.version_set(version, source, role, target, count)?)
    }
    fn version_fact(&self, version: u32, source: u32, role: u32, target: u32) -> PyResult<()> {
        Ok(self.0.version_fact(version, source, role, target)?)
    }
    fn version_retire(&self, version: u32, compound: u32) -> PyResult<()> {
        Ok(self.0.version_retire(version, compound)?)
    }
    fn version_replace(&self, version: u32, old: u32, new: u32) -> PyResult<()> {
        Ok(self.0.version_replace(version, old, new)?)
    }
    fn version_set_text(&self, version: u32, node: u32, text: &str) -> PyResult<()> {
        Ok(self.0.version_set_text(version, node, text)?)
    }
    fn version_create_calque(&self, version: u32, parent: u32, type_node: u32, name: &str) -> PyResult<u32> {
        Ok(self.0.version_create_calque(version, parent, type_node, name)?)
    }
    fn version_denote_in_calque(&self, version: u32, calque: u32, text: &str, node: u32) -> PyResult<()> {
        Ok(self.0.version_denote_in_calque(version, calque, text, node)?)
    }
    fn version_exists(&self, version: u32, node: u32) -> PyResult<bool> {
        Ok(self.0.version_exists(version, node)?)
    }
    fn version_is_compound(&self, version: u32, node: u32) -> PyResult<bool> {
        Ok(self.0.version_is_compound(version, node)?)
    }
    fn version_head(&self, version: u32, compound: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_head(version, compound)?)
    }
    fn version_parts(&self, version: u32, compound: u32) -> PyResult<Vec<(u32, u32)>> {
        Ok(self.0.version_parts(version, compound)?)
    }
    fn version_compound_count(&self, version: u32, compound: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_compound_count(version, compound)?)
    }
    fn version_numeric(&self, version: u32, node: u32) -> PyResult<Option<f64>> {
        Ok(self.0.version_numeric(version, node)?)
    }
    fn version_weight(&self, version: u32, source: u32, role: u32, target: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_weight(version, source, role, target)?)
    }
    fn version_links_typed(&self, version: u32, source: u32) -> PyResult<Vec<(u32, u32, u32)>> {
        Ok(self.0.version_links_typed(version, source)?)
    }
    fn version_links_in_family(&self, version: u32, source: u32, family: u8, role: u32) -> PyResult<Vec<(u32, u32)>> {
        Ok(self.0.version_links_in_family(version, source, family, role)?)
    }
    fn version_sources_in_family(&self, version: u32, target: u32, family: u8, role: u32) -> PyResult<Vec<u32>> {
        Ok(self.0.version_sources_in_family(version, target, family, role)?)
    }
    fn version_matching(&self, version: u32, head: Option<u32>, parts: Vec<(u32, u32)>) -> PyResult<Vec<u32>> {
        Ok(self.0.version_matching(version, head, &parts)?)
    }
    fn version_is_calque(&self, version: u32, node: u32) -> PyResult<bool> {
        Ok(self.0.version_is_calque(version, node)?)
    }
    fn version_calque_parent(&self, version: u32, node: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_calque_parent(version, node)?)
    }
    fn version_calque_path(&self, version: u32, node: u32) -> PyResult<Vec<u32>> {
        Ok(self.0.version_calque_path(version, node)?)
    }
    fn version_calque_type(&self, version: u32, node: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_calque_type(version, node)?)
    }
    #[pyo3(signature = (version, calque, type_node=None))]
    fn version_calque_members(&self, version: u32, calque: u32, type_node: Option<u32>) -> PyResult<Vec<u32>> {
        Ok(self.0.version_calque_members(version, calque, type_node)?)
    }
    fn version_name(&self, version: u32, node: u32) -> PyResult<Option<String>> {
        Ok(self.0.version_name(version, node)?)
    }
    fn version_span(&self, version: u32, node: u32) -> PyResult<Option<(u32, u32, u32)>> {
        Ok(self.0.version_span(version, node)?)
    }
    fn version_resolve_name(&self, version: u32, text: &str, from_node: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_resolve_name(version, text, from_node)?)
    }
    #[pyo3(signature = (version, from_node, excluded=None))]
    fn version_visible_names(&self, version: u32, from_node: u32, excluded: Option<Vec<u32>>) -> PyResult<Vec<(String, u32, u32)>> {
        Ok(self.0.version_visible_names(version, from_node, excluded.as_deref().unwrap_or(&[]))?)
    }
    #[pyo3(signature = (version, node, limit=None))]
    fn version_exits(&self, version: u32, node: u32, limit: Option<usize>) -> PyResult<PyExits> {
        Ok(py_exits(self.0.version_exits(version, node, limit)?))
    }
    #[pyo3(signature = (version, nodes, families=None, limit=None, incoming=false, within=None, incoming_limit=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn version_neighbors(&self, version: u32, nodes: Vec<u32>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, within: Option<u32>, incoming_limit: Option<usize>) -> PyResult<Vec<(u32, u32, u32, u8)>> {
        Ok(self.0.version_neighbors_filtered(version, &nodes, families.as_deref(), limit, incoming, within, incoming_limit)?)
    }
    /// render_node — Exemple (D133, D149) : `a.render_node(n)` : le texte d'un nœud tel que l'archive le garde ; `a.render_node(n, v)` : tel
    /// que la version `v` le voit (ses remplacements, ses textes). Ce qu'elle fait : l'archive.
    #[pyo3(signature = (node, version=None))]
    fn render_node(&self, node: u32, version: Option<u32>) -> PyResult<String> {
        Ok(match version {
            Some(version) => self.0.version_render_node(version, node)?,
            None => self.0.render_node(node)?,
        })
    }
    /// render_source — Exemple (D149) : `a.render_source(fichier, v)` : le texte du fichier tel que la version le voit ; sans version, le
    /// texte de l'archive. Ce qu'elle fait : l'archive.
    #[pyo3(signature = (file_calque, version=None))]
    fn render_source(&self, file_calque: u32, version: Option<u32>) -> PyResult<String> {
        Ok(match version {
            Some(version) => self.0.version_render_source(version, file_calque)?,
            None => self.0.render_source(file_calque)?,
        })
    }
    fn version_vector_dimension(&self, version: u32) -> PyResult<Option<u32>> {
        Ok(self.0.version_vector_dimension(version)?)
    }
    /// version_vectors_set — Ce qu'elle fait (D147 b, D149) : les vecteurs d'activation de la version posée sur l'archive.
    fn version_vectors_set(&self, py: Python<'_>, version: u32, nodes: Vec<u32>, matrix: PyBuffer<f32>) -> PyResult<()> {
        let values = matrix_of(py, &matrix)?;
        Ok(self.0.version_vectors_set(version, &nodes, &values)?)
    }
    /// version_vectors_get — Ce qu'elle fait (D147 b, D149) : l'activation si la version l'a, sinon le fichier de vecteurs de l'archive.
    fn version_vectors_get<'py>(&self, py: Python<'py>, version: u32, nodes: Vec<u32>) -> PyResult<(Bound<'py, PyBytes>, Vec<bool>)> {
        Ok(vectors_to_py(py, self.0.version_vectors_get(version, &nodes)?))
    }
    fn find(&self, head: u32, parts: Vec<(u32, u32)>) -> Option<u32> {
        self.0.find(head, &parts)
    }
    #[pyo3(signature = (head, parts, forbidden, natures))]
    fn matching(&self, head: Option<u32>, parts: Vec<(u32, u32)>, forbidden: Vec<(u32, u32)>, natures: Vec<u32>) -> Vec<u32> {
        self.0.matching(head, &parts, &forbidden, &natures)
    }
    fn top_level(&self, verb: u32) -> Vec<u32> {
        self.0.top_level(verb)
    }
    fn depth(&self, compound: u32) -> Option<usize> {
        self.0.depth(compound)
    }
    fn is_negated(&self, compound: u32) -> bool {
        self.0.is_negated(compound)
    }
    fn modality(&self, compound: u32) -> Option<u32> {
        self.0.modality(compound)
    }
    fn tense(&self, compound: u32) -> Option<u32> {
        self.0.tense(compound)
    }
    fn aspect(&self, compound: u32) -> Option<u32> {
        self.0.aspect(compound)
    }
    fn quantifier(&self, group: u32) -> Option<u32> {
        self.0.quantifier(group)
    }
    fn numeric(&self, node: u32) -> Option<f64> {
        self.0.numeric(node)
    }
    fn quantities(&self, source: u32, role: u32) -> Vec<(f64, u32, Option<u32>, u32)> {
        self.0.quantities(source, role)
    }
    fn provenance(&self, compound: u32) -> Vec<u32> {
        self.0.provenance(compound)
    }
    fn seen(&self, compound: u32) -> Option<(u32, u32)> {
        self.0.seen(compound)
    }
    fn surface(&self, compound: u32, lang_name: &str) -> Option<String> {
        self.0.surface(compound, lang_name).map(str::to_string)
    }
    fn confidence(&self, node: u32) -> Option<f32> {
        self.0.confidence(node)
    }
    fn motifs(&self) -> Vec<(Vec<u32>, Option<u32>, f32)> {
        self.0.motifs()
    }
    fn notion_count(&self) -> usize {
        self.0.notion_count()
    }
    fn allocated(&self) -> u32 {
        self.0.allocated()
    }
    // ── le parcours (étape 5) sur l'archive : le même `walk.rs`, par le trait `Read` ──
    #[pyo3(signature = (frontier, operation, argument=None, *, width, max_depth, threshold))]
    fn step(&self, frontier: &PyFrontier, operation: &str, argument: Option<u32>, width: usize, max_depth: u32, threshold: f32) -> PyResult<PyFrontier> {
        let operation = parse_operation(operation, argument)?;
        Ok(PyFrontier(walk::step(&self.0, &frontier.0, &operation, &Cursors { width, max_depth, threshold })))
    }
    fn trace(&self, frontier: &PyFrontier, node: u32) -> Vec<u32> {
        walk::trace(&frontier.0, node)
    }
    fn trace_roles(&self, frontier: &PyFrontier, node: u32) -> Vec<(u32, u32, u32)> {
        walk::trace_roles(&self.0, &frontier.0, node)
    }
    fn proximity(&self, node: u32, region: Vec<u32>) -> f32 {
        walk::proximity(&self.0, node, &region)
    }
    fn compare(&self, left: u32, right: u32, axis: u32, max_depth: u32) -> &'static str {
        ordering_name(walk::compare(&self.0, left, right, axis, max_depth))
    }
    fn plan(&self, goal: u32, roles: Vec<u32>, max_depth: u32) -> PyTree {
        PyTree::from_tree(&walk::plan(&self.0, goal, &roles, max_depth))
    }
    #[pyo3(signature = (head, parts, *, width, max_depth, threshold))]
    fn fill(&self, head: u32, parts: Vec<(u32, u32)>, width: usize, max_depth: u32, threshold: f32) -> PyAnswer {
        fill_answer(&self.0, head, &parts, Cursors { width, max_depth, threshold })
    }

    // ════ étape 11 (D73) : les lectures de calque sur l'archive, aux noms de la façade ════
    fn calque_parent(&self, node: u32) -> Option<u32> {
        self.0.calque_parent(node)
    }
    fn calque_path(&self, node: u32) -> Vec<u32> {
        self.0.calque_path(node)
    }
    #[pyo3(signature = (calque, type_node=None))]
    fn calque_members(&self, calque: u32, type_node: Option<u32>) -> Vec<u32> {
        self.0.calque_members(calque, type_node)
    }
    fn calque_type(&self, node: u32) -> Option<u32> {
        self.0.calque_type(node)
    }
    /// root_calques — Ce qu'elle fait (D134) : les calques sans parent, triés par id, lus dans le fichier.
    fn root_calques(&self) -> Vec<u32> {
        self.0.root_calques()
    }
    /// rules_of / rule / effective_rules / offices — Ce qu'elles font (D79, D83) : les lectures de l'archive, les mêmes noms que `Takalaya`.
    fn rules_of(&self, anchor: u32) -> Vec<u32> {
        self.0.rules_of(anchor)
    }
    fn rule(&self, rule: u32) -> Option<PyRule> {
        self.0.rule(rule).map(rule_to_py)
    }
    fn effective_rules(&self, node: u32) -> Vec<PyRule> {
        self.0.effective_rules(node).into_iter().map(rule_to_py).collect()
    }
    fn offices(&self, office: u32) -> Vec<(u32, u32, Option<u32>)> {
        self.0.offices(office)
    }
    fn calque_schema(&self, calque: u32) -> Option<u32> {
        self.0.calque_schema(calque)
    }
    fn resolve_name(&self, text: &str, from_calque: u32) -> Option<u32> {
        self.0.resolve_name(text, from_calque)
    }
    fn resolve_name_in(&self, lang_name: &str, text: &str, from_calque: u32) -> PyResult<Option<u32>> {
        Ok(self.0.resolve_name_in(lang_name, text, from_calque)?)
    }
    fn resolve_name_as(&self, lang_name: &str, text: &str, from_calque: u32, nature: u32) -> Option<u32> {
        self.0.resolve_name_as(lang_name, text, from_calque, nature)
    }
    fn denotations(&self, text: &str) -> Vec<(u32, u32)> {
        self.0.denotations(text)
    }
    fn callers(&self, target: u32, role: u32) -> Vec<(u32, Option<u32>)> {
        self.0.callers(target, role)
    }
    fn ranks_of(&self, role: u32) -> Vec<u32> {
        self.0.ranks_of(role)
    }
    fn span(&self, node: u32) -> Option<(u32, u32, u32)> {
        self.0.span(node)
    }
    fn span_line(&self, node: u32) -> Option<u32> {
        self.0.span_line(node)
    }
    fn source(&self, file_calque: u32) -> Option<String> {
        self.0.source(file_calque).map(str::to_string)
    }
    /// render_rules — Exemple (D133) : `a.render_rules(fait)` rend la ligne du fait par le gabarit de son type, la même que
    /// `Takalaya.load(chemin).render_rules(fait)`, sans charger la base. `version` : la même signature que `Takalaya.render_rules` ;
    /// une archive n'a pas de version, un numéro lève `TakalayaError` (`NoVersion`). Ce qu'elle fait : la façade.
    #[pyo3(signature = (node, version=None))]
    fn render_rules(&self, node: u32, version: Option<u32>) -> PyResult<String> {
        if let Some(version) = version {
            return Err(TakalayaError::NoVersion(version).into());
        }
        Ok(self.0.render_rules(node)?)
    }
    fn subtree_weight(&self, calque: u32, source: u32, role: u32, target: u32) -> Option<u32> {
        self.0.subtree_weight(calque, source, role, target)
    }

    // ════ D138 à D141 : les mêmes lectures sur le fichier ════
    /// is_in_calque — Exemple (D141) : `a.is_in_calque(appel, stdlib)` vrai ; transitif par `dans`. Ce qu'elle fait : la façade archivée.
    fn is_in_calque(&self, node: u32, calque: u32) -> bool {
        self.0.is_in_calque(node, calque)
    }
    fn in_calque_many(&self, nodes: Vec<u32>, calque: u32) -> Vec<bool> {
        self.0.in_calque_many(&nodes, calque)
    }
    fn parts_ordered(&self, compound: u32) -> Vec<(u32, u32)> {
        self.0.parts_ordered(compound)
    }
    fn form_key(&self, compound: u32, fixed_roles: Vec<u32>) -> Option<u64> {
        self.0.form_key(compound, &fixed_roles)
    }
    fn form_leaves(&self, compound: u32, fixed_roles: Vec<u32>) -> Vec<u32> {
        self.0.form_leaves(compound, &fixed_roles)
    }
    /// form_index — Exemple (D138) : sur `code-stdlib.rkyv`, 797 859 composés en 0,66 s, sans charger la base ; le GIL est relâché.
    fn form_index(&self, py: Python<'_>, fixed_roles: Vec<u32>) -> PyFormIndex {
        py.detach(|| PyFormIndex(self.0.form_index(&fixed_roles)))
    }
    #[pyo3(signature = (word, limit=None))]
    fn search_words(&self, word: &str, limit: Option<usize>) -> Vec<(Option<u32>, u32, String)> {
        self.0.search_words(word, limit)
    }
    #[pyo3(signature = (from_node, excluded=None))]
    fn visible_names(&self, from_node: u32, excluded: Option<Vec<u32>>) -> Vec<(String, u32, u32)> {
        self.0.visible_names(from_node, &excluded.unwrap_or_default())
    }
    fn nodes_at(&self, file_calque: u32, start: u32, end: u32) -> Vec<u32> {
        self.0.nodes_at(file_calque, start, end)
    }

    // ════ D160 à D174 : les lectures des tuteurs (`tutors.rs`) ════

    /// source_of — Exemple (D161) : `m.source_of(fonction)` rend le texte de la fonction (la tranche d'OCTETS de son étendue dans le texte
    /// du fichier) ; `m.source_of(fichier)` tout le fichier ; une notion `None`. `source(calque)` ne rend toujours que le texte d'un fichier.
    fn source_of(&self, node: u32) -> Option<String> {
        self.0.source_of(node)
    }
    /// find_in — Exemple (D163) : `m.find_in(calque, contexte, [(sorte, a), (avant, strip)])` rend le composé rangé par `compound_in(calque, …)`
    /// (la partie `dans` est ajoutée) ; `find` sans elle rend `None`.
    fn find_in(&self, calque: u32, head: u32, parts: Vec<(u32, u32)>) -> Option<u32> {
        self.0.find_in(calque, head, &parts)
    }
    /// links_top — Exemple (D164) : `a.links_top(contexte, stats, suivi_de, 5)` rend les 5 liens les plus forts, `[(split, 120), (lower, 82)…]`,
    /// triés par compte décroissant puis id. Ce qu'elle fait : la façade.
    #[pyo3(signature = (source, family, role, k=None))]
    fn links_top(&self, source: u32, family: u8, role: u32, k: Option<usize>) -> Vec<(u32, u32)> {
        self.0.links_top(source, family, role, k)
    }
    /// name_uses — Exemple (D165) : `m.name_uses([param_texte], référence, attribut_contexte)` rend `[(symbole, occurrence, contexte, fichier,
    /// octet, ligne), …]` : chaque occurrence qui renvoie au symbole (par `référence`), son contexte (la notion « lecture », « écriture »…), sa
    /// ligne ; `through_roles=[importe]` : aussi par les noms importés sous un autre nom ; `within` / `excluded` : le filtre de sous-arbres ;
    /// `version=v` : à travers la version (un composé retiré n'est plus un usage).
    #[pyo3(signature = (symbols, reference_role, context_role, through_roles=None, within=None, excluded=None, version=None))]
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn name_uses(&self, symbols: Vec<u32>, reference_role: u32, context_role: u32, through_roles: Option<Vec<u32>>, within: Option<u32>, excluded: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<(u32, u32, u32, u32, u32, u32)>> {
        let (through_roles, excluded) = (through_roles.unwrap_or_default(), excluded.unwrap_or_default());
        let query = crate::tutors::UsesQuery { reference_role, context_role, through_roles: &through_roles, within, excluded: &excluded };
        let uses = match version {
            Some(version) => self.0.version_name_uses(version, &symbols, &query)?,
            None => self.0.name_uses(&symbols, &query),
        };
        Ok(uses.into_iter().map(|u| (u.symbol, u.occurrence, u.context, u.file, u.start, u.line)).collect())
    }
    /// unread_names — Exemple (D166) : `m.unread_names(fonction, référence, attribut_contexte, [lecture])` rend `[("y", symbole, 1)]` : les noms
    /// de la portée propre du calque qui ont des usages et aucun en lecture (le nom mort) ; `version=v` : après le retrait de la seule lecture de
    /// `x`, `x` y entre.
    #[pyo3(signature = (calque, reference_role, context_role, read_contexts, through_roles=None, excluded=None, version=None))]
    #[allow(clippy::too_many_arguments)]
    fn unread_names(&self, calque: u32, reference_role: u32, context_role: u32, read_contexts: Vec<u32>, through_roles: Option<Vec<u32>>, excluded: Option<Vec<u32>>, version: Option<u32>) -> PyResult<Vec<(String, u32, usize)>> {
        let (through_roles, excluded) = (through_roles.unwrap_or_default(), excluded.unwrap_or_default());
        let query = crate::tutors::UsesQuery { reference_role, context_role, through_roles: &through_roles, within: None, excluded: &excluded };
        Ok(match version {
            Some(version) => self.0.version_unread_names(version, calque, &query, &read_contexts)?,
            None => self.0.unread_names(calque, &query, &read_contexts),
        })
    }
    /// form_place_values_where — Exemple (D167) : `m.form_place_values_where(index, clé, 2, [contexte], conditions=[(0, open)], excluded=[dev,
    /// test])` : les feuilles les plus fréquentes à la place 2 des composés de cette forme dont la feuille 0 est `open`, hors des sous-arbres
    /// exclus ; `within=fichier` : dans un fichier. Rend (valeurs, nombre de composés retenus).
    #[pyo3(signature = (index, key, place, fixed_roles, k=None, sample=None, conditions=None, within=None, excluded=None))]
    #[allow(clippy::too_many_arguments)]
    fn form_place_values_where(&self, index: &PyFormIndex, key: u64, place: usize, fixed_roles: Vec<u32>, k: Option<usize>, sample: Option<usize>, conditions: Option<Vec<(usize, u32)>>, within: Option<u32>, excluded: Option<Vec<u32>>) -> (Vec<(u32, u32)>, usize) {
        let (conditions, excluded) = (conditions.unwrap_or_default(), excluded.unwrap_or_default());
        let query = crate::tutors::PlaceQuery { conditions: &conditions, within, excluded: &excluded };
        self.0.form_place_values_where(&index.0, key, place, &fixed_roles, k, sample, &query)
    }
    /// sequence_form_key — Exemple (D168) : `m.sequence_form_key([instr_1, instr_2], [contexte])` : la forme d'une suite d'instructions sœurs ;
    /// deux branches de même forme ont la même clé.
    #[pyo3(signature = (nodes, fixed_roles=None))]
    fn sequence_form_key(&self, nodes: Vec<u32>, fixed_roles: Option<Vec<u32>>) -> u64 {
        self.0.sequence_form_key(&nodes, &fixed_roles.unwrap_or_default())
    }
    /// body_window_keys — Exemple (D168) : `m.body_window_keys(fonction, corps, 2, [contexte])` rend `([instr_1, instr_2, instr_3], [clé(1, 2),
    /// clé(2, 3)])` : les enfants du corps dans l'ordre des rangs, et la clé de chaque fenêtre de `width` instructions.
    #[pyo3(signature = (parent, body_role, width, fixed_roles=None))]
    fn body_window_keys(&self, parent: u32, body_role: u32, width: usize, fixed_roles: Option<Vec<u32>>) -> (Vec<u32>, Vec<u64>) {
        self.0.body_window_keys(parent, body_role, width, &fixed_roles.unwrap_or_default())
    }
    /// loose_name_keys — Exemple (D169) : `DefaultValue`, `default_value`, `DEFAULT_VALUE` → la même clé (minuscules, lettres et chiffres).
    #[pyo3(signature = (nodes, name_roles=None))]
    fn loose_name_keys(&self, nodes: Vec<u32>, name_roles: Option<Vec<u32>>) -> Vec<u64> {
        self.0.loose_name_keys(&nodes, &name_roles.unwrap_or_default())
    }
    /// loose_key_of_text — Ce qu'elle fait (D169) : la clé souple d'un texte (`tutors::loose_text_key`).
    #[staticmethod]
    fn loose_key_of_text(text: &str) -> u64 {
        crate::tutors::loose_text_key(text)
    }
    /// nodes_with_loose_name — Exemple (D169) : `m.nodes_with_loose_name("DefaultValue", fichier, [attribut_nom])` rend les nœuds du fichier
    /// nommés `DEFAULT_VALUE`, `default_value`…
    #[pyo3(signature = (text, within, name_roles=None))]
    fn nodes_with_loose_name(&self, text: &str, within: u32, name_roles: Option<Vec<u32>>) -> Vec<u32> {
        self.0.nodes_with_loose_name(text, &name_roles.unwrap_or_default(), within)
    }
    /// named_in_order — Exemple (D169) : `m.named_in_order(fonction, [attribut_nom])` rend `[(nœud, porteur du nom, octet), …]` dans l'ordre du
    /// texte : la suite des identifiants d'une fonction.
    #[pyo3(signature = (calque, name_roles=None))]
    fn named_in_order(&self, calque: u32, name_roles: Option<Vec<u32>>) -> Vec<(u32, u32, u32)> {
        self.0.named_in_order(calque, &name_roles.unwrap_or_default())
    }
    /// spectrum_scores — Exemple (D170) : `m.spectrum_scores([g, h], exécute, [test_a])` rend `[(h, 1, 0, 1.0), (g, 1, 1, 0.707)]` : (nœud,
    /// tests rouges qui l'exécutent, tests verts, score d'Ochiai), la couverture lue dans les liens `test →exécute→ nœud` ; `version=v` : la
    /// couverture écrite dans la version de la tâche.
    #[pyo3(signature = (nodes, role, failing, version=None))]
    fn spectrum_scores(&self, nodes: Vec<u32>, role: u32, failing: Vec<u32>, version: Option<u32>) -> PyResult<Vec<(u32, u32, u32, f32)>> {
        let scores = match version {
            Some(version) => self.0.version_spectrum_scores(version, &nodes, role, &failing)?,
            None => self.0.spectrum_scores(&nodes, role, &failing),
        };
        Ok(scores.into_iter().map(|s| (s.node, s.failed, s.passed, s.ochiai)).collect())
    }
    /// reachers — Exemple (D170) : `m.reachers(f, appelle, 3, within=tests)` rend `[(test_g, 2)]` : les calques qui atteignent `f` par des
    /// appels, avec le cran.
    #[pyo3(signature = (target, role, depth, within=None))]
    fn reachers(&self, target: u32, role: u32, depth: usize, within: Option<u32>) -> Vec<(u32, u32)> {
        self.0.reachers(target, role, depth, within)
    }
    /// version_write_key — Exemple (D171) : `m.version_write_key(v)` rend `(clé, nombre d'écritures)` : deux essais qui écrivent la même chose
    /// ont la même clé, quels que soient leurs ids neufs.
    fn version_write_key(&self, version: u32) -> PyResult<(u64, usize)> {
        Ok(self.0.version_write_key(version)?)
    }
    /// relation_values — Exemple (D172) : `m.relation_values([cleo], [pays], [(parent, [enfant], [pere])])` rend `[(egypt, cleo, None, pays, 3,
    /// []), (antiochus, cleo, événement, pere, 2, [article])]` : (valeur, sujet, événement ou None pour un lien, rôle, compte, provenance).
    #[pyo3(signature = (subjects, link_roles, events, limit=None))]
    #[allow(clippy::type_complexity)]
    fn relation_values(&self, subjects: Vec<u32>, link_roles: Vec<u32>, events: Vec<(u32, Vec<u32>, Vec<u32>)>, limit: Option<usize>) -> Vec<(u32, u32, Option<u32>, u32, u32, Vec<u32>)> {
        let rules: Vec<crate::tutors::EventRule> = events.into_iter().map(|(head, subject_roles, object_roles)| crate::tutors::EventRule { head, subject_roles, object_roles }).collect();
        self.0
            .relation_values(&subjects, &link_roles, &rules, limit)
            .into_iter()
            .map(|(value, provenance)| (value.value, value.subject, (value.event != 0).then_some(value.event), value.role, value.count, provenance))
            .collect()
    }
    /// attached_values — Exemple (D173) : `m.attached_values([cleo])` rend `[(cleo, pays, egypt, 3), (cleo, événement, antiochus, 2)]` :
    /// (depuis, via — le rôle d'un lien ou l'id de l'événement —, vers, compte).
    #[pyo3(signature = (nodes, roles=None, limit=None))]
    fn attached_values(&self, nodes: Vec<u32>, roles: Option<Vec<u32>>, limit: Option<usize>) -> Vec<(u32, u32, u32, u32)> {
        self.0.attached_values(&nodes, roles.as_deref(), limit)
    }
    /// structure_parents — Exemple (D174) : `a.structure_parents([lecture, argument])` rend `[(fonction, corps#1), (appel, argument#1)]` : le
    /// parent de place de chaque nœud (D110), par lots, sur l'archive ; `version=v` : à travers une version d'archive.
    #[pyo3(signature = (nodes, version=None))]
    fn structure_parents(&self, nodes: Vec<u32>, version: Option<u32>) -> PyResult<Vec<Option<(u32, u32)>>> {
        Ok(match version {
            Some(version) => self.0.version_structure_parents(version, &nodes)?,
            None => self.0.structure_parents(&nodes),
        })
    }
}

#[pymethods]
impl PyArchives {
    /// open — Exemple : `Archives.open(["p0.rkyv", "p1.rkyv"])` : une méthode de la classe ; une liste vide ou un fichier illisible lève
    /// `TakalayaError`. Ce qu'elle fait : `Ok(PyArchives(Archives::open(&paths)?))`.
    #[staticmethod]
    fn open(paths: Vec<String>) -> PyResult<Self> {
        Ok(PyArchives(Archives::open(&paths)?))
    }
    /// compose / decompose — Exemple : `Archives.compose(3, 57) == 3 << 40 | 57` ; `Archives.decompose(3 << 40 | 57) == (3, 57)`.
    #[staticmethod]
    fn compose(base: usize, node_id: u32) -> u64 {
        crate::archive::compose(base, node_id)
    }
    #[staticmethod]
    fn decompose(global_id: u64) -> (usize, u32) {
        crate::archive::decompose(global_id)
    }
    fn base_count(&self) -> usize {
        self.0.base_count()
    }
    fn allocated_in(&self, base: usize) -> Option<u32> {
        self.0.allocated_in(base)
    }
    fn families(&self) -> HashMap<&'static str, u8> {
        let families = self.0.families();
        [("structure", families.structure), ("stats", families.stats), ("nature", families.nature), ("derived", families.derived)].into_iter().collect()
    }
    fn text_lang(&self) -> String {
        self.0.text_lang().to_string()
    }
    // ── résoudre ──
    fn id(&self, text: &str) -> Option<u64> {
        self.0.id(text)
    }
    fn ids(&self, text: &str) -> Vec<u64> {
        self.0.ids(text)
    }
    fn twins(&self, node_id: u64) -> Vec<u64> {
        self.0.twins(node_id)
    }
    fn vocabulary_id(&self, name: &str) -> Option<u64> {
        self.0.vocabulary_id(name)
    }
    fn role(&self, name: &str) -> Option<u64> {
        self.0.role(name)
    }
    fn name(&self, node_id: u64) -> Option<String> {
        self.0.name(node_id).map(str::to_string)
    }
    fn name_in(&self, node_id: u64, lang_name: &str) -> Option<String> {
        self.0.name_in(node_id, lang_name).map(str::to_string)
    }
    fn render(&self, node_id: u64) -> String {
        self.0.render(node_id)
    }
    /// render_rules — Exemple (D133) : `a.render_rules(Archives.compose(1, fait))` rend la ligne du fait, écrite par les gabarits de
    /// la base 1. `version` : comme `Archive.render_rules`. Ce qu'elle fait : la façade.
    #[pyo3(signature = (node, version=None))]
    fn render_rules(&self, node: u64, version: Option<u32>) -> PyResult<String> {
        if let Some(version) = version {
            return Err(TakalayaError::NoVersion(version).into());
        }
        Ok(self.0.render_rules(node)?)
    }
    /// root_calques — Ce qu'elle fait (D134) : les calques sans parent de chaque base, en ids globaux, triés.
    fn root_calques(&self) -> Vec<u64> {
        self.0.root_calques()
    }
    // ── lire, par ids globaux ──
    fn roles(&self) -> Vec<u64> {
        self.0.roles()
    }
    fn members(&self, nature: u64) -> Vec<u64> {
        self.0.members(nature)
    }
    #[pyo3(name = "has_nature")]
    fn is(&self, node_id: u64, nature: u64) -> bool {
        self.0.is(node_id, nature)
    }
    fn is_compound(&self, node: u64) -> bool {
        self.0.is_compound(node)
    }
    fn head(&self, compound: u64) -> Option<u64> {
        self.0.head(compound)
    }
    fn parts(&self, compound: u64) -> Vec<(u64, u64)> {
        self.0.parts(compound)
    }
    fn part(&self, compound: u64, role: u64) -> Option<u64> {
        self.0.part(compound, role)
    }
    fn compound_count(&self, compound: u64) -> Option<u32> {
        self.0.compound_count(compound)
    }
    fn numeric(&self, node: u64) -> Option<f64> {
        self.0.numeric(node)
    }
    fn provenance(&self, compound: u64) -> Vec<u64> {
        self.0.provenance(compound)
    }
    fn occurrences(&self, node: u64, role: u64) -> Vec<u64> {
        self.0.occurrences(node, role)
    }
    fn occurrences_all(&self, node: u64) -> Vec<u64> {
        self.0.occurrences_all(node)
    }
    fn links_typed(&self, source: u64) -> Vec<(u64, u64, u32)> {
        self.0.links_typed(source)
    }
    fn links(&self, source: u64, role: u64) -> Vec<(u64, u32)> {
        self.0.links(source, role)
    }
    fn links_all(&self, source: u64) -> Vec<(u64, u32)> {
        self.0.links_all(source)
    }
    #[pyo3(signature = (target, limit=None))]
    fn sources_all(&self, target: u64, limit: Option<usize>) -> Vec<(u64, u32)> {
        match limit {
            Some(limit) => self.0.sources_all_top(target, limit),
            None => self.0.sources_all(target),
        }
    }
    fn links_pmi(&self, source: u64) -> Vec<(u64, f32)> {
        self.0.links_pmi(source)
    }
    fn links_lmi(&self, source: u64) -> Vec<(u64, f32)> {
        self.0.links_lmi(source)
    }
    #[pyo3(signature = (source, k=None))]
    fn closests(&self, source: u64, k: Option<usize>) -> Vec<(u64, f32)> {
        match k {
            Some(k) => self.0.closests_top(source, k),
            None => self.0.closests(source),
        }
    }
    /// neighbors — Ce qu'elle fait (D148) : le voisinage par lots en ids globaux (les rôles du vocabulaire accordés par le nom ; un rôle de
    /// schéma garde l'id de sa base, D137).
    #[pyo3(signature = (nodes, families=None, limit=None, incoming=false, within=None, incoming_limit=None))]
    fn neighbors(&self, nodes: Vec<u64>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, within: Option<u64>, incoming_limit: Option<usize>) -> Vec<(u64, u64, u64, u8)> {
        self.0.neighbors_filtered(&nodes, families.as_deref(), limit, incoming, within, incoming_limit)
    }
    /// neighbors_packed — Ce qu'elle fait (D148) : les mêmes arêtes en `bytes` : 32 octets par arête, quatre `uint64` ; `within` (un id global :
    /// seuls les nœuds de sa base peuvent y être) et `incoming_limit` comme sur `Takalaya` (D152, D153).
    #[pyo3(signature = (nodes, families=None, limit=None, incoming=false, within=None, incoming_limit=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn neighbors_packed<'py>(&self, py: Python<'py>, nodes: Vec<u64>, families: Option<Vec<u8>>, limit: Option<usize>, incoming: bool, within: Option<u64>, incoming_limit: Option<usize>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &crate::neighbors::pack_global(&self.0.neighbors_filtered(&nodes, families.as_deref(), limit, incoming, within, incoming_limit)))
    }
    /// incoming_counts — Ce qu'elle fait (D153) : le compte entrant de chaque id global, dans sa base.
    #[pyo3(signature = (nodes, families=None))]
    fn incoming_counts(&self, nodes: Vec<u64>, families: Option<Vec<u8>>) -> Vec<usize> {
        self.0.incoming_counts(&nodes, families.as_deref())
    }
    /// node_lines — Ce qu'elle fait (D150) : les lignes d'ids globaux : `(lignes, attributs, offsets)` en `uint64`, `uint64`, `uint32` ; les rôles
    /// et le type de la requête sont des ids globaux, traduits par le nom dans chaque base (D137).
    #[pyo3(signature = (nodes, structure_roles=None, attribute_roles=None, name_roles=None, depth_type=None, incoming_roles=None))]
    #[allow(clippy::too_many_arguments)] // des mots-clés Python optionnels, pas des positions
    fn node_lines<'py>(&self, py: Python<'py>, nodes: Vec<u64>, structure_roles: Option<Vec<u64>>, attribute_roles: Option<Vec<u64>>, name_roles: Option<Vec<u64>>, depth_type: Option<u64>, incoming_roles: Option<Vec<u64>>) -> PyLines<'py> {
        let query = GlobalLinesQuery { incoming_roles: incoming_roles.unwrap_or_default(), structure_roles, attribute_roles: attribute_roles.unwrap_or_default(), name_roles: name_roles.unwrap_or_default(), depth_type };
        lines_to_py(py, self.0.node_lines(&nodes, &query).pack())
    }
    /// names — Ce qu'elle fait (D150) : le nom de chaque id global.
    fn names(&self, nodes: Vec<u64>) -> Vec<Option<String>> {
        nodes.iter().map(|&global_id| self.0.name(global_id).map(str::to_string)).collect()
    }
    /// name_keys — Ce qu'elle fait (D151) : la clé de nom de chaque id global (l'empreinte du texte : la même d'une base à l'autre).
    #[pyo3(signature = (nodes, name_roles=None))]
    fn name_keys(&self, nodes: Vec<u64>, name_roles: Option<Vec<u64>>) -> Vec<u64> {
        self.0.name_keys(&nodes, &name_roles.unwrap_or_default())
    }
    /// same_name_edges — Ce qu'elle fait (D151) : les paires (a, b) de même nom ou même texte, à travers les bases.
    #[pyo3(signature = (nodes_a, nodes_b, name_roles=None))]
    fn same_name_edges(&self, nodes_a: Vec<u64>, nodes_b: Vec<u64>, name_roles: Option<Vec<u64>>) -> Vec<(u64, u64)> {
        self.0.same_name_edges(&nodes_a, &nodes_b, &name_roles.unwrap_or_default())
    }
    /// nodes_with_name — Ce qu'elle fait (D151) : les nœuds qui portent ce texte, dans chaque base (ou la base de `within`), en ids globaux.
    #[pyo3(signature = (text, name_roles=None, within=None))]
    fn nodes_with_name(&self, text: &str, name_roles: Option<Vec<u64>>, within: Option<u64>) -> Vec<u64> {
        self.0.nodes_with_name(text, &name_roles.unwrap_or_default(), within)
    }
    /// short_texts — Ce qu'elle fait (D157) : le texte court de chaque id global, lu dans sa base.
    #[pyo3(signature = (nodes, width=60))]
    fn short_texts(&self, nodes: Vec<u64>, width: usize) -> Vec<Option<String>> {
        self.0.short_texts(&nodes, width)
    }
    /// name_key_of_text — Ce qu'elle fait (D156) : la clé « même nom / même texte » d'un texte donné.
    #[staticmethod]
    fn name_key_of_text(text: &str) -> u64 {
        crate::lines::text_key(text)
    }
    /// vector_dimension — Ce qu'elle fait (D147) : d de la première base qui a des vecteurs.
    fn vector_dimension(&self) -> Option<u32> {
        self.0.vector_dimension()
    }
    /// vectors_get — Ce qu'elle fait (D147) : les vecteurs d'ids globaux, chacun lu dans le fichier de sa base ; une base sans fichier rend
    /// `False` pour ses nœuds ; deux dimensions différentes lèvent `TakalayaError`.
    fn vectors_get<'py>(&self, py: Python<'py>, nodes: Vec<u64>) -> PyResult<(Bound<'py, PyBytes>, Vec<bool>)> {
        Ok(vectors_to_py(py, self.0.vectors_get(&nodes)?))
    }
    /// vectors_set — Ce qu'elle fait (D147) : chaque ligne écrite dans le fichier de la base de son id.
    fn vectors_set(&self, py: Python<'_>, nodes: Vec<u64>, matrix: PyBuffer<f32>) -> PyResult<()> {
        let values = matrix_of(py, &matrix)?;
        Ok(py.detach(|| self.0.vectors_set(&nodes, &values))?)
    }
    fn weight(&self, source: u64, role: u64, target: u64) -> Option<u32> {
        self.0.weight(source, role, target)
    }
    fn weight_all(&self, source: u64, target: u64) -> Option<u32> {
        self.0.weight_all(source, target)
    }
    fn pmi(&self, source: u64, role: u64, target: u64) -> Option<f32> {
        self.0.pmi(source, role, target)
    }
    #[pyo3(signature = (head, parts, forbidden, natures))]
    fn matching(&self, head: Option<u64>, parts: Vec<(u64, u64)>, forbidden: Vec<(u64, u64)>, natures: Vec<u64>) -> Vec<u64> {
        self.0.matching(head, &parts, &forbidden, &natures)
    }
    fn find(&self, head: u64, parts: Vec<(u64, u64)>) -> Option<u64> {
        self.0.find(head, &parts)
    }
    fn notion_count(&self) -> usize {
        self.0.notion_count()
    }

    // ════ D137 : les lectures de calque, par ids globaux (la base de l'id ; un rôle ou un type d'une autre base est traduit par son nom) ════
    fn calque_parent(&self, node: u64) -> Option<u64> {
        self.0.calque_parent(node)
    }
    fn calque_path(&self, node: u64) -> Vec<u64> {
        self.0.calque_path(node)
    }
    fn calque_type(&self, node: u64) -> Option<u64> {
        self.0.calque_type(node)
    }
    #[pyo3(signature = (calque, type_node=None))]
    fn calque_members(&self, calque: u64, type_node: Option<u64>) -> Vec<u64> {
        self.0.calque_members(calque, type_node)
    }
    fn is_in_calque(&self, node: u64, calque: u64) -> bool {
        self.0.is_in_calque(node, calque)
    }
    fn in_calque_many(&self, nodes: Vec<u64>, calque: u64) -> Vec<bool> {
        self.0.in_calque_many(&nodes, calque)
    }
    fn resolve_name(&self, text: &str, from_calque: u64) -> Option<u64> {
        self.0.resolve_name(text, from_calque)
    }
    fn resolve_name_in(&self, lang_name: &str, text: &str, from_calque: u64) -> PyResult<Option<u64>> {
        Ok(self.0.resolve_name_in(lang_name, text, from_calque)?)
    }
    fn resolve_name_as(&self, lang_name: &str, text: &str, from_calque: u64, nature: u64) -> Option<u64> {
        self.0.resolve_name_as(lang_name, text, from_calque, nature)
    }
    fn denotations(&self, text: &str) -> Vec<(u64, u64)> {
        self.0.denotations(text)
    }
    fn denotations_in(&self, lang_name: &str, text: &str) -> Vec<(u64, u64)> {
        self.0.denotations_in(lang_name, text)
    }
    fn span(&self, node: u64) -> Option<(u64, u32, u32)> {
        self.0.span(node)
    }
    fn span_line(&self, node: u64) -> Option<u32> {
        self.0.span_line(node)
    }
    fn source(&self, file_calque: u64) -> Option<String> {
        self.0.source(file_calque).map(str::to_string)
    }
    #[pyo3(signature = (node, version=None))]
    fn render_node(&self, node: u64, version: Option<u32>) -> PyResult<String> {
        if let Some(version) = version {
            return Err(TakalayaError::NoVersion(version).into());
        }
        Ok(self.0.render_node(node)?)
    }
    fn links_in_family(&self, source: u64, family: u8, role: u64) -> Vec<(u64, u32)> {
        self.0.links_in_family(source, family, role)
    }
    fn sources_in_family(&self, target: u64, family: u8, role: u64) -> Vec<u64> {
        self.0.sources_in_family(target, family, role)
    }
    fn weight_in_family(&self, source: u64, family: u8, role: u64, target: u64) -> Option<u32> {
        self.0.weight_in_family(source, family, role, target)
    }
    fn callers(&self, target: u64, role: u64) -> Vec<(u64, Option<u64>)> {
        self.0.callers(target, role)
    }
    // ════ D138 à D141, par ids globaux ════
    fn parts_ordered(&self, compound: u64) -> Vec<(u64, u64)> {
        self.0.parts_ordered(compound)
    }
    fn form_key(&self, compound: u64, fixed_roles: Vec<u64>) -> Option<u64> {
        self.0.form_key(compound, &fixed_roles)
    }
    fn form_leaves(&self, compound: u64, fixed_roles: Vec<u64>) -> Vec<u64> {
        self.0.form_leaves(compound, &fixed_roles)
    }
    /// form_index — Exemple (D138) : `b.form_index([contexte])` rend un `FormIndexes` (un index par base, ids globaux) ; le GIL est relâché.
    fn form_index(&self, py: Python<'_>, fixed_roles: Vec<u64>) -> PyFormIndexes {
        py.detach(|| PyFormIndexes(self.0.form_index(&fixed_roles)))
    }
    #[pyo3(signature = (word, limit=None))]
    fn search_words(&self, word: &str, limit: Option<usize>) -> Vec<(Option<u64>, u64, String)> {
        self.0.search_words(word, limit)
    }
    #[pyo3(signature = (from_node, excluded=None))]
    fn visible_names(&self, from_node: u64, excluded: Option<Vec<u64>>) -> Vec<(String, u64, u64)> {
        self.0.visible_names(from_node, &excluded.unwrap_or_default())
    }
    fn nodes_at(&self, file_calque: u64, start: u32, end: u32) -> Vec<u64> {
        self.0.nodes_at(file_calque, start, end)
    }

    /// source_of — Ce qu'elle fait (D161) : le texte du nœud (la tranche d'octets de son étendue), lu dans sa base.
    fn source_of(&self, node: u64) -> Option<String> {
        self.0.source_of(node)
    }
}

/// L'index des formes d'une base (D138) : `FormIndex` en Python. `Takalaya.form_index` / `Archive.form_index` le construisent ;
/// `FormIndex.open(chemin)` le relit ; `save(chemin)` l'écrit à côté de la base (24 octets par composé).
#[pyclass(name = "FormIndex", skip_from_py_object)]
pub struct PyFormIndex(crate::form::FormIndex);

#[pymethods]
impl PyFormIndex {
    #[staticmethod]
    fn open(path: &str) -> PyResult<Self> {
        Ok(PyFormIndex(crate::form::FormIndex::open(Path::new(path))?))
    }
    fn save(&self, path: &str) -> PyResult<()> {
        Ok(self.0.save(Path::new(path))?)
    }
    fn __len__(&self) -> usize {
        self.0.len()
    }
    fn fixed_role_names(&self) -> Vec<String> {
        self.0.fixed_role_names().to_vec()
    }
    /// key_of — Exemple : `index.key_of(appel)` rend la clé de forme rangée ; une notion rend `None`.
    fn key_of(&self, compound: u32) -> Option<u64> {
        self.0.key_of(compound)
    }
    /// nodes_of_form — Exemple : `index.nodes_of_form(key, 20)` rend jusqu'à 20 composés de cette forme, par id croissant.
    #[pyo3(signature = (key, limit=None))]
    fn nodes_of_form(&self, key: u64, limit: Option<usize>) -> Vec<u32> {
        self.0.nodes_of_form(key, limit)
    }
    fn count_of_form(&self, key: u64) -> usize {
        self.0.count_of_form(key)
    }
}

/// Les index des formes de plusieurs bases (D138 sur `Archives`) : `FormIndexes` en Python, ids globaux `base << 40 | id`.
#[pyclass(name = "FormIndexes", skip_from_py_object)]
pub struct PyFormIndexes(crate::archive::FormIndexes);

#[pymethods]
impl PyFormIndexes {
    #[staticmethod]
    fn open(paths: Vec<String>) -> PyResult<Self> {
        Ok(PyFormIndexes(crate::archive::FormIndexes::open(&paths)?))
    }
    fn save(&self, paths: Vec<String>) -> PyResult<()> {
        Ok(self.0.save(&paths)?)
    }
    fn __len__(&self) -> usize {
        self.0.len()
    }
    fn base_count(&self) -> usize {
        self.0.base_count()
    }
    fn key_of(&self, compound: u64) -> Option<u64> {
        self.0.key_of(compound)
    }
    #[pyo3(signature = (key, limit=None))]
    fn nodes_of_form(&self, key: u64, limit: Option<usize>) -> Vec<u64> {
        self.0.nodes_of_form(key, limit)
    }
    fn count_of_form(&self, key: u64) -> usize {
        self.0.count_of_form(key)
    }
}

/// takalaya — À quoi ça sert : le point d'entrée du module Python. PIÈGE : le nom de cette fonction DOIT être le nom du module
/// importé (= le nom de la crate). Exemple : `import takalaya` puis `takalaya.Takalaya(…)` et `takalaya.TakalayaError`.
/// Ce qu'elle fait : enregistre les classes (`module.add_class::<…>()?`), puis ajoute, sous le nom `TakalayaError`, le type
/// Python de l'exception (`module.py().get_type::<TakalayaException>()`) ; rend `Ok(())`.
#[pymodule]
fn takalaya(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyTakalaya>()?;
    module.add_class::<PyArchive>()?;
    module.add_class::<PyArchives>()?;
    module.add_class::<PyFrontier>()?;
    module.add_class::<PyTree>()?;
    module.add_class::<PyFormIndex>()?;
    module.add_class::<PyFormIndexes>()?;
    module.add("TakalayaError", module.py().get_type::<TakalayaException>())?;
    Ok(())
}

//! L'écriture par lots nommés (D129) : un lot d'écritures dont les nœuds sont donnés par leur NOM (un mot, un rôle, un nombre, une
//! étiquette dans une langue, une quantité), par une référence à une opération plus tôt dans le lot, ou par une clé du cache de session, et
//! résolus par takalaya, dans l'ordre du lot, au moment où chaque opération est écrite.
//!
//! Pourquoi : un id neuf est alloué au premier `intern` d'un mot ; deux écritures font la même base (octet pour octet) si elles font les
//! mêmes appels dans le même ordre. L'écrivain de Cortex par lots (D101 : `event_batch`, `accumulate_batch`) ne passe que des ids : il
//! doit écrire son lot avant chaque mot pas encore vu, pour l'interner à sa place — d'où des lots de 2,4 événements et 4,2 liens en
//! moyenne sur 2wiki-contextes, et aucun gain. Ici, le lot porte les noms : un document entier, ou mille, mots neufs compris, est un seul
//! appel, et les appels faits à la base sont exactement ceux de l'écrivain un à un, dans le même ordre.
use crate::{Count, NodeId, Takalaya, TakalayaError};

/// Un nœud d'une opération d'un lot (D129), résolu au moment où l'opération est écrite, par l'appel un à un qui lui correspond.
/// Exemple : `Name::Word("army")` est `intern("army")` ; `Name::Quantity(Box::new(Name::Id(date)), Box::new(Name::Number("18770513")),
/// None)` est `quantity(date, number("18770513"), None)` — un second appel sur une quantité existante compte une lecture de plus (le
/// hash-consing de `compound`) : un appelant qui garde ses noms en cache (l'écrivain de Cortex garde ses dates par leur texte) les
/// donne en `Cached(clé, …)`, et seule la première résolution d'une clé fait l'appel.
#[derive(Clone, Debug, PartialEq)]
pub enum Name<'a> {
    /// Un id déjà connu (rien n'est résolu ; l'écriture vérifie qu'il existe).
    Id(NodeId),
    /// Un mot de la langue des textes : `intern`.
    Word(&'a str),
    /// Un nom de rôle : `role`.
    Role(&'a str),
    /// Un nombre écrit : `number`.
    Number(&'a str),
    /// Une étiquette dans une langue nommée : `intern_in(langue, texte)` (un titre de document, par exemple).
    In(&'a str, &'a str),
    /// Une quantité : `quantity(unité, nombre, comparateur)`, ses trois noms résolus dans cet ordre.
    Quantity(Box<Name<'a>>, Box<Name<'a>>, Option<Box<Name<'a>>>),
    /// L'id rendu par une opération plus tôt dans le même lot (son index) : un `Resolve` ou un `Event` écrit.
    Earlier(usize),
    /// Un nom gardé dans le cache de la session (`Takalaya::name_cache`) sous une clé choisie par l'appelant : la première fois que la
    /// base voit cette clé, le nom est résolu (l'appel un à un) et son id gardé ; ensuite, l'id gardé, sans aucun appel. C'est le cache
    /// que l'écrivain de Cortex tient pour ses dates (`dates_cache`, par texte) : `Cached("d:1877-05-13", Quantity(…))`.
    Cached(&'a str, Box<Name<'a>>),
}

/// Une opération d'un lot (D129). Exemple : `BatchOp::Accumulate(Name::Word("a"), Name::Role("alias"), Name::Word("b"), 1)` est
/// `accumulate(intern("a"), role("alias"), intern("b"), 1)`.
#[derive(Clone, Debug, PartialEq)]
pub enum BatchOp<'a> {
    /// Résoudre un nom : l'id est rendu, et désignable par `Name::Earlier`.
    Resolve(Name<'a>),
    /// `accumulate(source, rôle, cible, compte)`, les trois noms résolus dans cet ordre.
    Accumulate(Name<'a>, Name<'a>, Name<'a>, Count),
    /// `event(verbe, parties)` puis `add_provenance(événement, document)` si un document est donné. Les noms sont résolus dans
    /// l'ordre : chaque partie (son rôle, puis sa valeur), puis le verbe, puis le document ; une partie (rôle, valeur) déjà donnée
    /// dans ce même événement n'est écrite qu'une fois (la première est gardée).
    Event(Name<'a>, Vec<(Name<'a>, Name<'a>)>, Option<Name<'a>>),
}

/// Le résultat d'une opération d'un lot (D129).
#[derive(Debug, PartialEq)]
pub enum BatchResult {
    /// `Resolve` : l'id du nom.
    Id(NodeId),
    /// `Accumulate` : le lien est écrit.
    Written,
    /// `Event` : l'id de l'événement, et vrai s'il vient d'être créé (un id neuf alloué par `event`, comme `allocated()` avant / après
    /// dans l'écrivain un à un).
    Event { id: NodeId, new: bool },
    /// L'opération est refusée (le refus de la première étape qui échoue : un nom, ou l'écriture) ; les suivantes sont écrites.
    Refused(TakalayaError),
}

impl BatchResult {
    /// id — Ce qu'elle fait : l'id que rend l'opération (un `Resolve` ou un `Event` écrit), rien sinon : ce que `Name::Earlier`
    /// désigne. Exemple : `BatchResult::Event { id: 61, new: true }.id()` rend `Some(61)` ; `Written.id()` rend rien.
    pub fn id(&self) -> Option<NodeId> {
        match self {
            BatchResult::Id(node_id) | BatchResult::Event { id: node_id, .. } => Some(*node_id),
            BatchResult::Written | BatchResult::Refused(_) => None,
        }
    }
}

impl Takalaya {
    /// write_batch — À quoi ça sert (D129) : écrire un ou plusieurs documents entiers (leurs liens, leurs événements, leurs mots neufs)
    /// en un appel, avec exactement les appels — donc les ids et les octets — de l'écriture un à un dans le même ordre.
    /// Exemple : `write_batch(&[Resolve(In("doc", "Fame (1936 film)")), Accumulate(Word("fame"), Role("alias"), Word("fame (1936
    /// film)"), 1), Event(Word("direct"), vec![(Role("agent"), Word("charles brabin"))], Some(Earlier(0)))])` rend les résultats
    /// `[Id(d), Written, Event { id: e, new: true }]` : la même base que `intern_in("doc", …)`, `accumulate(intern("fame"),
    /// role("alias"), intern(…), 1)`, puis `role("agent")`, `intern("charles brabin")`, `intern("direct")`, `event(…)` et
    /// `add_provenance(e, d)`. Un refus (`Accumulate(Word("a"), Role("alias"), Word("a"), 1)` : réflexif) rend
    /// `Refused(Memory(Reflexive))` à sa place et le lot continue.
    /// Ce qu'elle fait : pour chaque opération, dans l'ordre : ses noms résolus dans l'ordre documenté par `BatchOp` (chaque résolution
    /// est l'appel un à un : `intern`, `role`, `number`, `intern_in`, `quantity`) ; à la première résolution refusée, l'opération est
    /// refusée ; sinon l'écriture (`accumulate`, ou `allocated` / `event` / `allocated` / `add_provenance`).
    pub fn write_batch(&mut self, ops: &[BatchOp<'_>]) -> Vec<BatchResult> {
        let mut results: Vec<BatchResult> = Vec::with_capacity(ops.len());
        let mut parts: Vec<(NodeId, NodeId)> = Vec::new();
        for op in ops {
            let result = match op {
                BatchOp::Resolve(name) => self.resolve_batch_name(name, &results).map(BatchResult::Id),
                BatchOp::Accumulate(source, role, target, count) => (|| {
                    let source_node_id = self.resolve_batch_name(source, &results)?;
                    let role_node_id = self.resolve_batch_name(role, &results)?;
                    let target_node_id = self.resolve_batch_name(target, &results)?;
                    self.accumulate(source_node_id, role_node_id, target_node_id, *count)?;
                    Ok(BatchResult::Written)
                })(),
                BatchOp::Event(verb, named_parts, doc) => (|| {
                    parts.clear();
                    for (role, value) in named_parts {
                        let pair = (self.resolve_batch_name(role, &results)?, self.resolve_batch_name(value, &results)?);
                        if !parts.contains(&pair) {
                            parts.push(pair);
                        }
                    }
                    let verb_node_id = self.resolve_batch_name(verb, &results)?;
                    let doc_node_id = match doc {
                        Some(doc) => Some(self.resolve_batch_name(doc, &results)?),
                        None => None,
                    };
                    let allocated_before = self.allocated();
                    let event_node_id = self.event(verb_node_id, &parts)?;
                    let new = self.allocated() != allocated_before;
                    if let Some(doc_node_id) = doc_node_id {
                        self.add_provenance(event_node_id, doc_node_id);
                    }
                    Ok(BatchResult::Event { id: event_node_id, new })
                })(),
            };
            results.push(result.unwrap_or_else(BatchResult::Refused));
        }
        results
    }

    /// resolve_batch_name — Ce qu'elle fait (D129) : l'id d'un nom d'un lot, par l'appel un à un qui lui correspond ; `Earlier(k)` lit
    /// le résultat de l'opération `k` (refusé si elle n'a pas d'id ou n'est pas encore écrite) ; `Cached(clé, nom)` lit le cache de la
    /// session, ou résout le nom et l'y range (un nom refusé n'y entre pas).
    /// Exemple : `resolve_batch_name(&Word("army"), …)` rend `intern("army")`.
    fn resolve_batch_name(&mut self, name: &Name<'_>, results: &[BatchResult]) -> Result<NodeId, TakalayaError> {
        match name {
            Name::Id(node_id) => Ok(*node_id),
            Name::Word(text) => self.intern(text),
            Name::Role(text) => self.role(text),
            Name::Number(text) => self.number(text),
            Name::In(lang_name, text) => self.intern_in(lang_name, text),
            Name::Quantity(unit, number, comparator) => {
                let unit_node_id = self.resolve_batch_name(unit, results)?;
                let number_node_id = self.resolve_batch_name(number, results)?;
                let comparator_node_id = match comparator {
                    Some(comparator) => Some(self.resolve_batch_name(comparator, results)?),
                    None => None,
                };
                self.quantity(unit_node_id, number_node_id, comparator_node_id)
            }
            Name::Earlier(index) => results.get(*index).and_then(BatchResult::id).ok_or(TakalayaError::BatchReference(*index)),
            Name::Cached(key, inner) => {
                if let Some(&node_id) = self.name_cache.get(*key) {
                    return Ok(node_id);
                }
                let node_id = self.resolve_batch_name(inner, results)?;
                self.name_cache.insert((*key).into(), node_id);
                Ok(node_id)
            }
        }
    }
}

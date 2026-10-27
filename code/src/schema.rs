//! Les schémas et leurs règles (étape 11, takalaya V3 : F3, F4 ; D67, D68).
//!
//! **Le schéma.** Le vocabulaire d'un corpus est fait de nœuds d'un **calque de schéma** : un calque racine de type `schéma` (30).
//! Ses **types** sont des nœuds `dans→ S`, `est→ type` (57) ; ses **rôles**, des nœuds `dans→ S`, `est→ rôle` (28). Leurs noms sont
//! des dénotations de portée dans S, dans la table du vocabulaire : `valeur` de `schéma:python` (la droite d'une affectation) et
//! `valeur` de la prose (le réservé 16) sont deux nœuds. Le schéma d'un calque est le calque qui contient son type.
//!
//! **La nature fait partie de l'identité d'une entrée** (D76) : le type `paramètre` (le nœud d'un paramètre, `ast.arg`) et le rôle
//! `paramètre` (la partie d'une fonction qui le vise) sont deux entrées de S, deux nœuds, sous le même nom ; la portée de S les garde
//! tous les deux (`Symbols::denote_scoped_homonym`). Une lecture par nom dit la nature cherchée (`schema_type`, `schema_role`,
//! `resolve_name_as`) ; sans nature, deux candidats sont refusés (`AmbiguousName`), jamais départagés en silence.
//!
//! **Les règles** sont des arêtes de la famille nature entre nœuds du schéma, avec cinq rôles du noyau (D62) : `T →contient→ U`,
//! `H →accepte→ R`, `H →unique→ R`, `H →ordonné→ R`, `R →vers→ U`. takalaya les stocke et les vérifie à l'écriture ; il n'en écrit
//! aucune. La vérification est **générique sur le trait `Read`** : une règle écrite dans une version ne vaut que dans cette version
//! (pas 5).
use crate::calque::{general_role, has_nature_edge, is_calque, is_schema_type, members, parent, type_of, types_of};
use crate::layer::Read;
use crate::memory::MemoryError;
use crate::reserved::*;
use crate::symbols::SymbolError;
use crate::{NodeId, Takalaya, TakalayaError};
use thiserror::Error;

/// Les refus d'un schéma (D68), fusionnés dans `TakalayaError` par `#[from]` (D33, D37). Chaque variante nomme les nœuds en cause.
#[derive(Debug, Error, PartialEq)]
pub enum SchemaError {
    /// Le rôle n'est pas un rôle du schéma du calque : `paramètre` (Python) dans un article de prose.
    #[error("rôle #{role} refusé dans le calque #{calque} de type #{calque_type}")]
    RoleNotAllowed { calque: NodeId, role: NodeId, calque_type: NodeId },
    /// La tête a des règles `accepte` / `unique` / `ordonné`, et ce rôle n'en est pas une : `décorateur` dans un `appel`.
    #[error("le type #{head_type} n'accepte pas le rôle #{role}")]
    RoleNotAccepted { head_type: NodeId, role: NodeId },
    /// `H →unique→ R` et deux parties de ce rôle (rangs compris) : un `appel` à deux `fonction`.
    #[error("le type #{head_type} accepte le rôle #{role} une fois au plus")]
    RoleRepeated { head_type: NodeId, role: NodeId },
    /// `H →ordonné→ R` et le rôle sans rang : `argument` au lieu de `argument#1`.
    #[error("le type #{head_type} demande un rang pour le rôle #{role}")]
    RankRequired { head_type: NodeId, role: NodeId },
    /// `R →vers→ U` et une cible d'un autre type : une `fonction` qui vise une variable.
    #[error("la cible #{target} du rôle #{role} n'a pas le type attendu")]
    WrongTarget { role: NodeId, target: NodeId },
    /// `T →contient→ U` existe pour le type du calque, et pas pour ce type : un article dans un fichier Python.
    #[error("un calque de type #{container_type} ne contient pas le type #{member_type}")]
    TypeNotContained { container_type: NodeId, member_type: NodeId },
}

/// Les 42 réservés de la langue naturelle (D67) : `prose_schema()` les adopte dans `schéma:prose` ; leurs ids ne bougent pas. Les
/// 24 autres sont le noyau : takalaya s'en sert pour fonctionner (kind, est, dénote, de, traduit, ≈, instance, exception, contexte,
/// réservé, notion, rôle, schéma, et les 11 de D62).
pub const PROSE_RESERVED: [NodeId; 42] = [
    ASSOC, IS_A, POLARITE, MODALITE, TEMPS, ASPECT, QUANT, VALEUR, CMP, TETE, ATTRIBUT, COMPOSE, EVENEMENT, GROUPE, QUANTITE, NOMBRE,
    INDIVIDU, MOTIF, LANGUE, VERBE, NOM, UNITE, NON, POSSIBLE, OBLIGATOIRE, SOUHAITABLE, PASSE, FUTUR, EN_COURS, TOUS, CERTAINS, AUCUN,
    LA_PLUPART, EGAL, SUP, INF, ENVIRON, SUP_EGAL, INF_EGAL, SUPERIEUR, INFERIEUR, AXE,
];

/// is_kernel — À quoi ça sert : « ce nœud est-il du noyau ? » : un rôle du noyau (kind, dans, contexte, ≈…) passe toujours la
/// vérification d'un schéma — l'ancrage `dans` est dans chaque composé écrit dans un calque.
/// Exemple : `is_kernel(DANS)` vrai ; `is_kernel(CONTEXTE)` vrai ; `is_kernel(POLARITE)` faux (de la prose) ; `is_kernel(80)` faux.
/// Ce qu'elle fait : vrai si l'id est un réservé (1 à 66) qui n'est pas dans `PROSE_RESERVED`.
pub fn is_kernel(node_id: NodeId) -> bool {
    (1..=RESERVED_COUNT).contains(&node_id) && !PROSE_RESERVED.contains(&node_id)
}

/// is_schema — À quoi ça sert : « ce calque est-il un schéma ? ». Exemple : vrai pour `schéma:python`, faux pour `dates.py`.
/// Ce qu'elle fait : un calque dont un type posé est `schéma`.
pub fn is_schema<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    is_calque(reader, node_id) && types_of(reader, node_id).contains(&SCHEMA)
}

/// schema_of — À quoi ça sert : le type d'un calque et le schéma qui le déclare, s'il y en a un : de quoi vérifier ce qu'on y écrit.
/// Exemple : `schema_of(m, est_date)` rend `Some((python_fonction, schéma:python))` ; un calque de type `projet` (une notion
/// ordinaire) rend rien.
/// Ce qu'elle fait : le type (`type_of`) ; son parent, gardé si c'est un schéma.
pub fn schema_of<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId) -> Option<(NodeId, NodeId)> {
    let calque_type_node_id = type_of(reader, calque_node_id)?;
    let schema_node_id = parent(reader, calque_type_node_id).filter(|&schema_node_id| is_schema(reader, schema_node_id))?;
    Some((calque_type_node_id, schema_node_id))
}

/// rule_targets — Ce qu'elle fait : les cibles d'une règle posée sur un nœud (la tranche (nature, règle)), en ids.
fn rule_targets<R: Read + ?Sized>(reader: &R, node_id: NodeId, rule_role_node_id: NodeId) -> Vec<NodeId> {
    reader.links_of_family(node_id, reader.layout().families.nature, rule_role_node_id).into_iter().map(|(target_node_id, _)| target_node_id).collect()
}

/// target_type — Ce qu'elle fait : le type d'une cible pour la règle `vers` : la cible elle-même si c'est un type d'un schéma, sinon
/// `type_of`.
fn target_type<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Option<NodeId> {
    if is_schema_type(reader, node_id) { Some(node_id) } else { type_of(reader, node_id) }
}

/// check_compound_rules — À quoi ça sert : les règles d'un composé écrit dans un calque (D68), lues à travers n'importe quel lecteur.
/// Exemple : dans `est_date` (type `python_fonction`, schéma `schéma:python`), `appel{fonction: autre, argument#1: x}` passe ;
/// `appel{fonction: x}` rend `WrongTarget { role: fonction, target: x }` (la règle `fonction →vers→ python_fonction`).
/// Ce qu'elle fait :
///   1. le calque n'a pas de schéma (`schema_of`) : rien n'est vérifié ;
///   2. le type de la tête : la tête si c'est un type du schéma, sinon `type_of` ; ses règles `accepte`, `unique`, `ordonné` ;
///   3. pour chaque partie dont le rôle n'est pas du noyau : son rôle général (`general_role`) doit être un rôle du schéma (`dans→
///      S`, `est→ rôle`), sinon `RoleNotAllowed` ; si la tête a des règles, le rôle général doit en être une (`RoleNotAccepted`) ; si
///      la règle est `ordonné` et que le rôle n'a pas de rang, `RankRequired` ; si le rôle général a des règles `vers`, le type de la
///      cible doit en être une (`WrongTarget`) ;
///   4. pour chaque règle `unique`, au plus une partie de ce rôle général (`RoleRepeated`).
pub fn check_compound_rules<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<(), SchemaError> {
    let Some((calque_type_node_id, schema_node_id)) = schema_of(reader, calque_node_id) else {
        return Ok(());
    };
    let head_type_node_id = if is_schema_type(reader, head_node_id) { Some(head_node_id) } else { type_of(reader, head_node_id) };
    let (accepted, unique, ordered) = match head_type_node_id {
        Some(head_type_node_id) => (
            rule_targets(reader, head_type_node_id, ACCEPTE),
            rule_targets(reader, head_type_node_id, UNIQUE),
            rule_targets(reader, head_type_node_id, ORDONNE),
        ),
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    let head_has_rules = !(accepted.is_empty() && unique.is_empty() && ordered.is_empty());
    let head_type_node_id = head_type_node_id.unwrap_or(head_node_id);
    let mut general_role_node_ids: Vec<NodeId> = Vec::new();
    for &(role_node_id, target_node_id) in parts {
        if is_kernel(role_node_id) {
            continue;
        }
        let general_node_id = general_role(reader, role_node_id);
        general_role_node_ids.push(general_node_id);
        let declared = parent(reader, general_node_id) == Some(schema_node_id) && has_nature_edge(reader, general_node_id, ROLE);
        if !declared {
            return Err(SchemaError::RoleNotAllowed { calque: calque_node_id, role: role_node_id, calque_type: calque_type_node_id });
        }
        if head_has_rules {
            if !(accepted.contains(&general_node_id) || unique.contains(&general_node_id) || ordered.contains(&general_node_id)) {
                return Err(SchemaError::RoleNotAccepted { head_type: head_type_node_id, role: general_node_id });
            }
            if ordered.contains(&general_node_id) && role_node_id == general_node_id {
                return Err(SchemaError::RankRequired { head_type: head_type_node_id, role: general_node_id });
            }
        }
        let expected_types = rule_targets(reader, general_node_id, VERS);
        if !expected_types.is_empty() && !target_type(reader, target_node_id).is_some_and(|type_node_id| expected_types.contains(&type_node_id)) {
            return Err(SchemaError::WrongTarget { role: general_node_id, target: target_node_id });
        }
    }
    for &unique_role_node_id in &unique {
        if general_role_node_ids.iter().filter(|&&general_node_id| general_node_id == unique_role_node_id).count() > 1 {
            return Err(SchemaError::RoleRepeated { head_type: head_type_node_id, role: unique_role_node_id });
        }
    }
    Ok(())
}

/// check_contains_rule — À quoi ça sert : la règle « un calque de ce type peut contenir ce type » (D68), lue à travers n'importe quel
/// lecteur, avant de ranger un membre ou de créer un sous-calque.
/// Exemple : `python_fichier →contient→ python_fonction` et `→contient→ variable` : ranger une `variable` passe ; un calque
/// `prose_article` rend `TypeNotContained { container_type: python_fichier, member_type: prose_article }`. Un type sans règle
/// `contient` accepte tout.
/// Ce qu'elle fait : le type du calque (`type_of`) ; ses règles `contient` ; si elles existent et que le type du membre n'en est pas
/// une, `TypeNotContained`.
pub fn check_contains_rule<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId, member_type_node_id: NodeId) -> Result<(), SchemaError> {
    let Some(container_type_node_id) = type_of(reader, calque_node_id) else {
        return Ok(());
    };
    let contained = rule_targets(reader, container_type_node_id, CONTIENT);
    if !contained.is_empty() && !contained.contains(&member_type_node_id) {
        return Err(SchemaError::TypeNotContained { container_type: container_type_node_id, member_type: member_type_node_id });
    }
    Ok(())
}

impl Takalaya {
    /// check_contains — À quoi ça sert : la règle `contient` sur la base (`create_calque`, `put_in`, `intern_in_calque`).
    /// Exemple : `check_contains(fichier, prose_article)` rend `Err(Schema(TypeNotContained { … }))`.
    /// Ce qu'elle fait : `check_contains_rule(&self.memory, …)`, l'erreur convertie par `?`.
    pub(crate) fn check_contains(&self, calque_node_id: NodeId, member_type_node_id: NodeId) -> Result<(), TakalayaError> {
        check_contains_rule(&self.memory, calque_node_id, member_type_node_id)?;
        Ok(())
    }

    /// check_compound — À quoi ça sert : les règles d'un composé écrit dans un calque, sur la base (`compound_in`, `event_in`).
    /// Exemple : `check_compound(article, fonction_def, &[(paramètre, x)])` rend `Err(Schema(RoleNotAllowed { … }))`.
    /// Ce qu'elle fait : `check_compound_rules(&self.memory, …)`, l'erreur convertie par `?`.
    pub(crate) fn check_compound(&self, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<(), TakalayaError> {
        check_compound_rules(&self.memory, calque_node_id, head_node_id, parts)?;
        Ok(())
    }

    /// check_schema — Ce qu'elle fait : le refus commun de `declare_type`, `declare_role`, `adopt_in_schema` : `NENode` si le nœud
    /// n'existe pas, `NotASchema` s'il n'est pas un schéma.
    fn check_schema(&self, schema_node_id: NodeId) -> Result<(), TakalayaError> {
        if !self.memory.exists(schema_node_id) {
            return Err(MemoryError::NENode.into());
        }
        if !is_schema(&self.memory, schema_node_id) {
            return Err(TakalayaError::NotASchema(schema_node_id));
        }
        Ok(())
    }

    /// declare_schema — À quoi ça sert : le calque de schéma d'un corpus, nommé dans le vocabulaire (D67).
    /// Exemple : `declare_schema("schéma:python")` rend S ; un second appel rend S ; `vocabulary_id("schéma:python")` rend S.
    /// Ce qu'elle fait : si le nom désigne déjà un schéma dans le vocabulaire, le rend ; sinon un calque racine de type `schéma`, nommé
    /// dans la table du vocabulaire (`create_calque_in`).
    pub fn declare_schema(&mut self, name: &str) -> Result<NodeId, TakalayaError> {
        if let Some(existing_node_id) =
            self.symbols.candidates(VOCABULARY, name).iter().map(|&(node_id, _)| node_id).find(|&node_id| is_schema(&self.memory, node_id))
        {
            return Ok(existing_node_id);
        }
        self.create_calque_in(None, SCHEMA, name, VOCABULARY)
    }

    /// schema_entry — À quoi ça sert (D76) : l'entrée d'un schéma qui porte ce nom ET cette nature : `schema_entry(python,
    /// "paramètre", TYPE)` rend le type, `…, ROLE)` le rôle.
    /// Ce qu'elle fait : les candidats de la portée propre de S (table du vocabulaire, `scoped_candidates`), gardé celui qui a `est→
    /// nature` (au plus un : `declare_in_schema` n'en écrit pas deux de même nature).
    pub fn schema_entry(&self, schema_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Option<NodeId> {
        let label_id = self.symbols.label_of(VOCABULARY, name)?;
        self.symbols
            .scoped_candidates(VOCABULARY, label_id, schema_node_id)
            .into_iter()
            .find(|&node_id| has_nature_edge(&self.memory, node_id, nature_node_id))
    }

    /// schema_type — Exemple (D76) : `schema_type(python, "paramètre")` rend le type `paramètre`. Ce qu'elle fait : `schema_entry(…,
    /// TYPE)`.
    pub fn schema_type(&self, schema_node_id: NodeId, name: &str) -> Option<NodeId> {
        self.schema_entry(schema_node_id, name, TYPE)
    }

    /// schema_role — Exemple (D76) : `schema_role(python, "paramètre")` rend le rôle `paramètre`, un autre nœud que le type ;
    /// `schema_role(python, "argument#2")` rend le rôle de rang. Ce qu'elle fait : `schema_entry(…, ROLE)`.
    pub fn schema_role(&self, schema_node_id: NodeId, name: &str) -> Option<NodeId> {
        self.schema_entry(schema_node_id, name, ROLE)
    }

    /// declare_in_schema — Ce qu'elle fait : le pas commun de `declare_type` et `declare_role` : l'entrée de S de ce nom ET de cette
    /// nature (`schema_entry`) si elle existe, rendue ; sinon un nœud neuf, natures `notion` et celle demandée, `dans→ S`, le nom dans la
    /// portée de S — en homonyme (`denote_scoped_homonym`) si une entrée d'une autre nature porte déjà ce nom (D76 : le type et le rôle
    /// `paramètre`, deux nœuds).
    fn declare_in_schema(&mut self, schema_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Result<NodeId, TakalayaError> {
        self.check_schema(schema_node_id)?;
        if name.is_empty() {
            return Err(SymbolError::EmptyName.into());
        }
        if let Some(existing_node_id) = self.schema_entry(schema_node_id, name, nature_node_id) {
            return Ok(existing_node_id);
        }
        let node_id = self.ids.next();
        self.memory.touch(node_id);
        self.declare(node_id, NOTION)?;
        self.declare(node_id, nature_node_id)?;
        self.link_fact(node_id, DANS, schema_node_id)?;
        self.symbols.denote_scoped_homonym(VOCABULARY, name, schema_node_id, node_id)?;
        Ok(node_id)
    }

    /// declare_type — À quoi ça sert : un type du vocabulaire d'un corpus (D67) : `fonction`, `classe`, `variable` pour Python ;
    /// `personne`, `lieu` pour la prose.
    /// Exemple : `declare_type(python, "python_fonction")` rend T, le même au second appel ; `schema_type(python, "python_fonction")`
    /// rend T ; `declare_type(python, "paramètre")` après `declare_role(python, "paramètre")` rend un nœud neuf (D76). Refus : un nœud
    /// qui n'est pas un schéma (`NotASchema`).
    /// Ce qu'elle fait : `declare_in_schema(S, nom, TYPE)` (57 sert de nature « est un type »).
    pub fn declare_type(&mut self, schema_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        self.declare_in_schema(schema_node_id, name, TYPE)
    }

    /// declare_role — À quoi ça sert : un rôle du vocabulaire d'un corpus : `paramètre`, `retour`, `cible`, `valeur` pour Python.
    /// Exemple : `declare_role(python, "valeur")` rend un nœud différent du réservé `VALEUR` (16) : deux corpus, deux `valeur` ;
    /// `declare_role(python, "paramètre")` rend un autre nœud que `declare_type(python, "paramètre")` (D76).
    /// Ce qu'elle fait : `declare_in_schema(S, nom, ROLE)`.
    pub fn declare_role(&mut self, schema_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        self.declare_in_schema(schema_node_id, name, ROLE)
    }

    /// adopt_in_schema — À quoi ça sert : faire entrer dans un schéma un nœud qui existe déjà, avec son id : un rôle de Cortex créé par
    /// `role("agent")`, un réservé de la prose (D67 : « les ids ne bougent pas »).
    /// Exemple : `adopt_in_schema(prose, agent)` : `agent` passe désormais dans un article de prose. Refus : un nœud déjà rangé dans un
    /// autre calque (`AlreadyInCalque`), un nœud qui n'est pas un schéma (`NotASchema`).
    /// Ce qu'elle fait : `check_schema` ; le nœud doit exister ; s'il est déjà dans S, rien ; s'il est ailleurs, `AlreadyInCalque` ;
    /// sinon `dans→ S`.
    pub fn adopt_in_schema(&mut self, schema_node_id: NodeId, node_id: NodeId) -> Result<(), TakalayaError> {
        self.check_schema(schema_node_id)?;
        if !self.memory.exists(node_id) {
            return Err(MemoryError::NENode.into());
        }
        match parent(&self.memory, node_id) {
            Some(existing_node_id) if existing_node_id == schema_node_id => Ok(()),
            Some(existing_node_id) => Err(TakalayaError::AlreadyInCalque { node: node_id, calque: existing_node_id }),
            None => self.link_fact(node_id, DANS, schema_node_id),
        }
    }

    /// add_rule — À quoi ça sert : écrire une règle d'un schéma (D68), comme une donnée : une arête de la famille nature entre deux
    /// nœuds, avec un des cinq rôles de règle.
    /// Exemple : `add_rule(appel, UNIQUE, fonction)`, `add_rule(fonction, VERS, python_fonction)`,
    /// `add_rule(python_fichier, CONTIENT, variable)`. Refus : un autre rôle (`NotARule(rôle)`), un nœud inexistant (`NENode`).
    /// Une règle peut être réflexive (D77) : `add_rule(dossier, CONTIENT, dossier)` (un dossier contient des dossiers),
    /// `add_rule(fonction, CONTIENT, fonction)` (une fonction définie dans une fonction), `add_rule(classe, INVISIBLE_DEPUIS, classe)`.
    /// Ce qu'elle fait : `is_rule_role` ; les deux nœuds doivent exister ; si l'arête manque dans la famille nature,
    /// `Memory::link_self_allowed` (compte 1) : l'exception à D13, réservée aux sept rôles de règle.
    pub fn add_rule(&mut self, source_node_id: NodeId, rule_role_node_id: NodeId, target_node_id: NodeId) -> Result<(), TakalayaError> {
        if !is_rule_role(rule_role_node_id) {
            return Err(TakalayaError::NotARule(rule_role_node_id));
        }
        if !self.memory.exists(source_node_id) || !self.memory.exists(target_node_id) {
            return Err(MemoryError::NENode.into());
        }
        let nature_family = self.families().nature;
        if !self.memory.has(source_node_id, nature_family, rule_role_node_id, target_node_id) {
            self.memory.link_self_allowed(source_node_id, nature_family, rule_role_node_id, target_node_id, 1)?;
        }
        Ok(())
    }

    /// prose_schema — À quoi ça sert : le schéma de la prose, `schéma:prose`, qui adopte les 42 réservés de la langue naturelle
    /// (polarité, modalité, temps, aspect, quant, valeur, cmp, attribut, les valeurs de portée, les comparateurs…) : ils gardent leurs
    /// ids (D67). Cortex y adopte ensuite ses rôles (`adopt_in_schema(prose, agent)`) et y déclare ses types (`prose_article`).
    /// Exemple : `prose_schema()` rend S, le même au second appel ; `calque_members(S, None)` contient `POLARITE` et `VALEUR`, pas
    /// `KIND` ni `DANS`.
    /// Ce qu'elle fait : `declare_schema("schéma:prose")` ; `dans→ S` pour chaque réservé de `PROSE_RESERVED` qui n'est pas encore
    /// rangé.
    pub fn prose_schema(&mut self) -> Result<NodeId, TakalayaError> {
        let schema_node_id = self.declare_schema("schéma:prose")?;
        for reserved_node_id in PROSE_RESERVED {
            if parent(&self.memory, reserved_node_id).is_none() {
                self.link_fact(reserved_node_id, DANS, schema_node_id)?;
            }
        }
        Ok(schema_node_id)
    }

    /// calque_schema — Exemple : `calque_schema(est_date)` rend `Some(schéma:python)` ; un calque sans schéma, rien.
    /// Ce qu'elle fait : le schéma de `schema_of(&self.memory, …)`.
    pub fn calque_schema(&self, calque_node_id: NodeId) -> Option<NodeId> {
        schema_of(&self.memory, calque_node_id).map(|(_, schema_node_id)| schema_node_id)
    }

    /// schema_members — À quoi ça sert : les types ou les rôles d'un schéma. Exemple : `schema_members(python, ROLE)` rend
    /// `[paramètre, fonction, argument, décorateur]` (par id). Ce qu'elle fait : `members(S)` gardés s'ils ont `est→ nature`.
    pub fn schema_members(&self, schema_node_id: NodeId, nature_node_id: NodeId) -> Vec<NodeId> {
        members(&self.memory, schema_node_id, None).into_iter().filter(|&node_id| has_nature_edge(&self.memory, node_id, nature_node_id)).collect()
    }
}

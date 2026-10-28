//! Les schémas et leurs règles (étape 11, takalaya V3 : F3, F4 ; D67, D68 ; refondus par D79 à D85).
//!
//! **Le schéma.** Le vocabulaire d'un corpus est fait de nœuds d'un **calque de schéma** : un calque racine de type `schéma` (10).
//! Ses **entrées** sont ses types (`est→ type`) et ses rôles (`est→ rôle`) ; chacune est elle-même un **calque** (D80) : elle contient
//! ses règles, ses valeurs propres, et peut contenir d'autres entrées (un rôle propre à un type). Leurs noms sont des dénotations de
//! portée, dans la table du vocabulaire : `valeur` de `schéma:python` et `valeur` de la prose sont deux nœuds.
//!
//! **La nature fait partie de l'identité d'une entrée** (D76) : le type `paramètre` et le rôle `paramètre` sont deux entrées de S, deux
//! nœuds, sous le même nom ; une lecture par nom dit la nature cherchée.
//!
//! **Une règle est un nœud** (D79) : le composé `règle{sorte, cible, au_moins, au_plus, pour, dans: A}` rangé dans le calque A de
//! l'entrée qu'il règle. 900 = le type `fonction`, 950 = `règle{sorte: contient, cible: 900, dans: 900}` : les arêtes partent de 950,
//! aucune n'est réflexive (D13). Une règle ne se projette pas (`Layout.rule`), vaut si son compte est positif, se lit à travers le
//! trait `Read` (la base, une version, l'archive) : une règle écrite dans une version ne vaut que dans cette version.
//!
//! **L'héritage** (D81) : `méthode →est→ fonction` ; les ancêtres d'une entrée dans un ordre fixé (largeur d'abord, par id) ; pour
//! chaque clé (sorte, cible), le plus proche ancêtre qui a une règle gagne ; ses règles de même clé se combinent en la plus stricte.
//!
//! **Les offices** (D83) : le moteur (la nuit, `fill`, `compare`) lit « le rôle qui joue tel office » (la négation, l'hyperonyme, la
//! comparaison, la mesure) à travers les règles `office` des schémas, jamais un id de la prose.
//!
//! **La prose en données** (D84) : `prose_schema()` écrit `schéma:prose` comme n'importe quel schéma — ses rôles, ses natures, ses
//! valeurs fermées, ses règles `parmi` et `par_tête`, ses offices.
use crate::calque::{general_role, has_nature_edge, is_calque, members, parent, path, type_of, types_of};
use crate::layer::Read;
use crate::memory::MemoryError;
use crate::reserved::*;
use crate::symbols::SymbolError;
use crate::memory::Memory;
use crate::{Count, NodeId, Takalaya, TakalayaError};
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use thiserror::Error;

/// La garde des remontées (ancêtres, natures déduites) : une archive abîmée ne fait pas tourner en rond.
const GUARD: usize = 4_096;

/// Les refus d'un schéma (D68, D82), fusionnés dans `TakalayaError` par `#[from]` (D33, D37). Chaque variante nomme les nœuds en cause.
#[derive(Debug, Error, PartialEq)]
pub enum SchemaError {
    /// Le rôle n'est pas un rôle du schéma du calque : `paramètre` (Python) dans un article de prose.
    #[error("rôle #{role} refusé dans le calque #{calque} de type #{calque_type}")]
    RoleNotAllowed { calque: NodeId, role: NodeId, calque_type: NodeId },
    /// Le rôle est propre à un type (déclaré dans son calque, D80) dont la tête n'hérite pas : `asynchrone` sur une `classe`.
    #[error("le rôle #{role} est propre au type #{owner_type}, pas au type #{head_type}")]
    RoleOfAnotherType { role: NodeId, owner_type: NodeId, head_type: NodeId },
    /// La tête a des règles d'acceptation, et ce rôle n'en est pas une : `décorateur` dans un `appel`.
    #[error("le type #{head_type} n'accepte pas le rôle #{role}")]
    RoleNotAccepted { head_type: NodeId, role: NodeId },
    /// Plus de parties de ce rôle (rangs compris) que la borne haute : un `appel` à deux `fonction` (au plus 1).
    #[error("le type #{head_type} accepte le rôle #{role} {at_most} fois au plus ({found} écrites)")]
    TooMany { head_type: NodeId, role: NodeId, at_most: u32, found: u32 },
    /// Moins de parties de ce rôle que la borne basse : une `étape` sans `action` (au moins 1).
    #[error("le type #{head_type} demande le rôle #{role} {at_least} fois au moins ({found} écrites)")]
    TooFew { head_type: NodeId, role: NodeId, at_least: u32, found: u32 },
    /// Le rôle est ordonné et la partie n'a pas de rang : `argument` au lieu de `argument#1`.
    #[error("le type #{head_type} demande un rang pour le rôle #{role}")]
    RankRequired { head_type: NodeId, role: NodeId },
    /// D120 : un lien de structure posé sur un composé (`lier #appel mot_clé#1 $2`) : les parties d'un composé sont son squelette (D42 :
    /// ce qui le fait lui-même) ; un lien de plus ne serait ni rendu ni compté parmi ses parties. On crée le composé neuf (ses parties
    /// et la nouvelle), puis on le met à la place de l'ancien (`version_replace`, D78).
    #[error("le composé #{compound} ne reçoit pas de lien de structure (rôle #{role}) : créer le composé neuf, puis remplacer")]
    PartOfACompound { compound: NodeId, role: NodeId },
    /// `vers` : la cible n'a pas le type attendu (ni un type qui en hérite) : une `fonction` qui vise une variable.
    #[error("la cible #{target} du rôle #{role} n'a pas le type attendu")]
    WrongTarget { role: NodeId, target: NodeId },
    /// `parmi` : la valeur n'est pas une des valeurs fermées du rôle : `polarité: army`.
    #[error("la valeur #{value} n'est pas permise pour le rôle #{role}")]
    ValueNotAllowed { role: NodeId, value: NodeId },
    /// `contient` existe pour le type du calque, et pas pour ce type (ni un de ses ancêtres) : un dossier dans une fonction.
    #[error("un calque de type #{container_type} ne contient pas le type #{member_type}")]
    TypeNotContained { container_type: NodeId, member_type: NodeId },
    /// `contient{au_plus: n}` : le calque a déjà n membres de ce type.
    #[error("le calque #{calque} contient déjà {at_most} membres de type #{member_type}")]
    TooManyMembers { calque: NodeId, member_type: NodeId, at_most: u32 },
    /// Une règle dont la borne basse dépasse la borne haute.
    #[error("borne basse {at_least} au-dessus de la borne haute {at_most}")]
    BadBounds { at_least: u32, at_most: u32 },
    /// Une règle `office` dont la cible n'est pas un des six offices (D83).
    #[error("#{0} n'est pas un office")]
    NotAnOffice(NodeId),
    /// Un gabarit illisible, ou qui nomme un rôle ou un type absent du schéma (D87, D88) : `{valuer}` dans le gabarit de `renvoi`.
    #[error("gabarit du calque #{anchor} : {message}")]
    BadTemplate { anchor: NodeId, message: String },
    /// Un second gabarit actif dans le même calque (D87) : retirer l'ancien d'abord.
    #[error("le calque #{calque} a déjà un gabarit actif (règle #{rule})")]
    TemplateTaken { calque: NodeId, rule: NodeId },
}

// ═══════════════════════════════ la règle : sa forme, son écriture en parties, sa lecture ═══════════════════════════════

/// Ce qu'une règle dit (D79), avant d'être écrite : sa sorte, sa cible, ses bornes, sa valeur. `RuleSpec::new(CONTIENT).target(fonction)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleSpec {
    pub sort: NodeId,
    pub target: Option<NodeId>,
    pub at_least: Option<u32>,
    pub at_most: Option<u32>,
    pub value: Option<NodeId>,
}

impl RuleSpec {
    /// new — Exemple : `RuleSpec::new(ACCEPTE)` : une règle d'acceptation sans cible ni borne. Ce qu'elle fait : la sorte, rien d'autre.
    pub fn new(sort_node_id: NodeId) -> RuleSpec {
        RuleSpec { sort: sort_node_id, target: None, at_least: None, at_most: None, value: None }
    }
    /// target — Exemple : `RuleSpec::new(CONTIENT).target(fonction)`. Ce qu'elle fait : pose la cible.
    pub fn target(mut self, target_node_id: NodeId) -> RuleSpec {
        self.target = Some(target_node_id);
        self
    }
    /// at_least — Exemple : `RuleSpec::new(ACCEPTE).target(action).at_least(1)`. Ce qu'elle fait : pose la borne basse.
    pub fn at_least(mut self, bound: u32) -> RuleSpec {
        self.at_least = Some(bound);
        self
    }
    /// at_most — Exemple : `RuleSpec::new(ACCEPTE).target(temps_de_cuisson).at_most(3)`. Ce qu'elle fait : pose la borne haute.
    pub fn at_most(mut self, bound: u32) -> RuleSpec {
        self.at_most = Some(bound);
        self
    }
    /// value — Exemple : `RuleSpec::new(OFFICE).target(OFFICE_NEGATION).value(non)`. Ce qu'elle fait : pose la valeur (`pour`).
    pub fn value(mut self, value_node_id: NodeId) -> RuleSpec {
        self.value = Some(value_node_id);
        self
    }
}

/// Une règle lue (D85) : son id, le calque où elle est rangée, ce qu'elle dit, son compte (1 : elle vaut ; 0 : retirée).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: NodeId,
    pub anchor: NodeId,
    pub spec: RuleSpec,
    pub count: Count,
}

/// is_rule — Exemple : `is_rule(m, 950)` vrai ; `is_rule(m, fonction)` faux. Ce qu'elle fait : la tête du nœud vaut `layout.rule`.
pub fn is_rule<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    reader.head(node_id) == Some(reader.layout().rule)
}

/// bound_of — Ce qu'elle fait : la valeur d'un nœud-nombre en entier (une borne), rien sinon.
fn bound_of<R: Read + ?Sized>(reader: &R, number_node_id: NodeId) -> Option<u32> {
    reader.numeric(number_node_id).map(|value| value as u32)
}

/// read_rule — À quoi ça sert : une règle lue dans la base, une version ou l'archive : ses parties traduites en `Rule`.
/// Exemple : `read_rule(m, 950)` rend `Rule { id: 950, anchor: 900, spec: { sort: CONTIENT, target: Some(900), … }, count: 1 }` ; un
/// nœud qui n'est pas une règle rend rien.
/// Ce qu'elle fait : la tête doit être `règle` ; chaque partie selon son rôle (`sorte`, `cible`, `au_moins`, `au_plus`, `pour`, `dans`).
pub fn read_rule<R: Read + ?Sized>(reader: &R, rule_node_id: NodeId) -> Option<Rule> {
    if !is_rule(reader, rule_node_id) {
        return None;
    }
    let mut spec = RuleSpec::new(0);
    let mut anchor_node_id = 0;
    for (role_node_id, part_node_id) in reader.parts(rule_node_id) {
        match role_node_id {
            SORTE => spec.sort = part_node_id,
            CIBLE => spec.target = Some(part_node_id),
            AU_MOINS => spec.at_least = bound_of(reader, part_node_id),
            AU_PLUS => spec.at_most = bound_of(reader, part_node_id),
            POUR => spec.value = Some(part_node_id),
            DANS => anchor_node_id = part_node_id,
            _ => {}
        }
    }
    Some(Rule { id: rule_node_id, anchor: anchor_node_id, spec, count: reader.compound_count(rule_node_id).unwrap_or(0) })
}

/// rules_in — À quoi ça sert (D79, D85) : les règles actives rangées dans un calque, lues à travers n'importe quel lecteur.
/// Exemple : `rules_in(m, fonction)` rend la règle `contient fonction` et les règles d'acceptation de `fonction`, par id croissant ; un
/// calque sans règle (une variable, un rôle comme `agent` qui n'est pas un calque) rend `[]`.
/// Ce qu'elle fait : rien si le nœud n'est pas un calque (seule une entrée de schéma range des règles) ; sinon les sources de la tranche
/// (structure, `dans`) du calque dont la tête est `règle` et le compte positif, triées par id, lues par `read_rule`.
pub fn rules_in<R: Read + ?Sized>(reader: &R, anchor_node_id: NodeId) -> Vec<Rule> {
    if !is_calque(reader, anchor_node_id) {
        return Vec::new();
    }
    let mut rule_node_ids = reader.sources_of_family(anchor_node_id, reader.layout().families.structure, DANS);
    rule_node_ids.sort_unstable();
    rule_node_ids
        .into_iter()
        .filter_map(|node_id| read_rule(reader, node_id))
        .filter(|rule| rule.count > 0)
        .collect()
}

// ═══════════════════════════════ les entrées, l'héritage (D80, D81) ═══════════════════════════════

/// is_schema — À quoi ça sert : « ce calque est-il un schéma ? ». Exemple : vrai pour `schéma:python`, faux pour `dates.py`.
/// Ce qu'elle fait : un calque dont un type posé est `schéma`.
pub fn is_schema<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    is_calque(reader, node_id) && types_of(reader, node_id).contains(&SCHEMA)
}

/// schema_root — À quoi ça sert (D80) : le schéma auquel appartient une entrée, à n'importe quel étage : le rôle `asynchrone` rangé
/// dans le type `fonction` appartient à `schéma:python`.
/// Exemple : `schema_root(m, asynchrone)` rend `Some(schéma:python)` ; `schema_root(m, est_date)` rend rien (un calque de code n'est
/// pas dans un schéma).
/// Ce qu'elle fait : le premier nœud du chemin (`path`), le nœud lui-même exclu, qui est un schéma.
pub fn schema_root<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Option<NodeId> {
    path(reader, node_id).into_iter().skip(1).find(|&calque_node_id| is_schema(reader, calque_node_id))
}

/// is_entry_nature — Ce qu'elle fait : vrai si le nœud porte `est→ type` ou `est→ rôle`.
pub(crate) fn is_entry_nature<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    has_nature_edge(reader, node_id, TYPE) || has_nature_edge(reader, node_id, ROLE)
}

/// has_entry_nature — Ce qu'elle fait (D76, D133) : le filtre de `schema_entry`, lu à travers n'importe quel lecteur (la base, l'archive) :
/// pour `NOTION`, un nœud qui n'est ni un type ni un rôle (une valeur) ; sinon, un nœud qui a l'arête `est→ nature`.
#[inline]
pub(crate) fn has_entry_nature<R: Read + ?Sized>(reader: &R, node_id: NodeId, nature_node_id: NodeId) -> bool {
    if nature_node_id == NOTION { !is_entry_nature(reader, node_id) } else { has_nature_edge(reader, node_id, nature_node_id) }
}

/// is_schema_entry — À quoi ça sert (D80) : « ce nœud est-il un type ou un rôle d'un schéma ? » : seule une entrée range des règles,
/// hérite, et peut en contenir d'autres.
/// Exemple : vrai pour `fonction` et `asynchrone` de `schéma:python`, pour `polarité` de `schéma:prose` ; faux pour `agent` tant que
/// Cortex ne l'a pas adopté ; faux pour `KIND`.
/// Ce qu'elle fait : un nœud hors du noyau, `est→ type` ou `est→ rôle`, qui a un schéma au-dessus de lui (`schema_root`).
pub fn is_schema_entry<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    !is_kernel(node_id) && is_entry_nature(reader, node_id) && schema_root(reader, node_id).is_some()
}

/// is_schema_type — À quoi ça sert : « ce nœud est-il un type d'un schéma ? » (D67 : un type est `est→ type`).
/// Exemple : `is_schema_type(m, appel)` vrai quand `appel` a été déclaré par `declare_type` ; faux pour `army`.
/// Ce qu'elle fait : rend `has_nature_edge(reader, node_id, TYPE)`.
pub fn is_schema_type<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> bool {
    has_nature_edge(reader, node_id, TYPE)
}

/// entry_parents — Ce qu'elle fait (D81) : les parents d'héritage d'une entrée : les cibles de sa tranche (nature, `est`) qui sont des
/// calques hors du noyau portant `est→ type` ou `est→ rôle`, par id croissant (les natures du noyau — notion, calque, type, rôle — ne
/// sont pas des parents).
fn entry_parents<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Vec<NodeId> {
    let mut parent_node_ids: Vec<NodeId> = reader
        .links_of_family(node_id, reader.layout().families.nature, EST)
        .into_iter()
        .map(|(target_node_id, _)| target_node_id)
        .filter(|&target_node_id| !is_kernel(target_node_id) && is_calque(reader, target_node_id) && is_entry_nature(reader, target_node_id))
        .collect();
    parent_node_ids.sort_unstable();
    parent_node_ids
}

/// ancestors — À quoi ça sert (D81) : l'ordre dans lequel les règles d'une entrée se lisent : elle, puis ce dont elle hérite.
/// Exemple : `méthode →est→ fonction` (900), `méthode →est→ appelable` (905) : `ancestors(m, méthode)` rend `[méthode, fonction,
/// appelable, …]` ; pour un rôle de rang, `ancestors(m, argument#2)` rend `[argument#2, argument, …]`.
/// Ce qu'elle fait : le nœud ; s'il a un rôle général (`rang→`), le général ; puis un parcours en largeur des `entry_parents`, chacun
/// vu une fois, borné par `GUARD`.
pub fn ancestors<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Vec<NodeId> {
    let mut chain = vec![node_id];
    let general_node_id = general_role(reader, node_id);
    if general_node_id != node_id {
        chain.push(general_node_id);
    }
    let mut index = 0;
    while index < chain.len() && chain.len() < GUARD {
        for parent_node_id in entry_parents(reader, chain[index]) {
            if !chain.contains(&parent_node_id) {
                chain.push(parent_node_id);
            }
        }
        index += 1;
    }
    chain
}

/// is_a_type — À quoi ça sert (D81, point 6) : « un nœud de ce type vaut-il pour ce type-là ? » : le type lui-même ou un ancêtre.
/// Exemple : `is_a_type(m, méthode, fonction)` vrai ; `is_a_type(m, fonction, méthode)` faux.
/// Ce qu'elle fait : `ancestors(type).contains(attendu)`.
pub fn is_a_type<R: Read + ?Sized>(reader: &R, type_node_id: NodeId, expected_node_id: NodeId) -> bool {
    type_node_id == expected_node_id || ancestors(reader, type_node_id).contains(&expected_node_id)
}

// ═══════════════════════════════ la résolution (D81) ═══════════════════════════════

/// Les bornes d'une clé résolue : basse, haute, ordonnée.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub at_least: Option<u32>,
    pub at_most: Option<u32>,
    pub ordered: bool,
}

impl Bounds {
    /// strictest — À quoi ça sert (D81, point 4) : deux règles de même clé se combinent en la plus stricte.
    /// Exemple : (au plus 3) et (au plus 2, ordonné) donnent (au plus 2, ordonné) ; (au moins 1) et (au moins 2) donnent (au moins 2).
    /// Ce qu'elle fait : la plus petite borne haute, la plus grande borne basse, ordonné si l'une l'est.
    pub fn strictest(self, other: Bounds) -> Bounds {
        let at_most = match (self.at_most, other.at_most) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        };
        let at_least = match (self.at_least, other.at_least) {
            (Some(left), Some(right)) => Some(left.max(right)),
            (left, right) => left.or(right),
        };
        Bounds { at_least, at_most, ordered: self.ordered || other.ordered }
    }
}

/// Ce qui vaut pour une entrée après l'héritage (D81) : chaque liste triée par id de cible. C'est ce que les vérifications lisent, et ce
/// que la façade garde en cache (`RuleCache`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resolved {
    /// Les ancêtres, dans l'ordre de lecture (`ancestors`) : l'entrée elle-même en premier.
    pub ancestors: Vec<NodeId>,
    /// Le schéma de l'entrée (`schema_root`), rien pour un nœud hors de tout schéma.
    pub schema_root: Option<NodeId>,
    /// Le type dans lequel l'entrée est rangée, si ce n'est pas le schéma lui-même (un rôle propre à un type, D80).
    pub owner_type: Option<NodeId>,
    /// L'entrée est un rôle (`est→ rôle`) : seul un rôle peut être une partie d'un composé dans un schéma (D76 : le type `paramètre`
    /// n'en est pas un).
    pub is_role: bool,
    /// `contient` : (type contenu, bornes).
    pub contains: Vec<(NodeId, Bounds)>,
    /// `accepte` / `ordonné` rangées dans un type : (rôle accepté, bornes).
    pub accepts: Vec<(NodeId, Bounds)>,
    /// `accepte` / `ordonné` rangées dans un rôle, sans cible : la borne du rôle partout.
    pub own_bounds: Option<Bounds>,
    /// `vers` : les types permis pour la cible du rôle.
    pub targets: Vec<NodeId>,
    /// `parmi` : les valeurs permises du rôle.
    pub values: Vec<NodeId>,
    /// `invisible_depuis` : les types (ou `calque`) depuis lesquels ce type n'est pas vu.
    pub hidden_from: Vec<NodeId>,
    /// `puis` : les calques regardés après ce type, avant l'arrêt.
    pub then: Vec<NodeId>,
    /// `par_tête` : les natures de tête qui donnent cette nature.
    pub by_head: Vec<NodeId>,
    /// `rendu` (D87) : la notion du gabarit qui écrit un nœud de ce type (celui du plus proche ancêtre qui en a un).
    pub template: Option<NodeId>,
}

impl Resolved {
    /// acceptance — Exemple : `resolved(appel).acceptance(fonction)` rend `Some(au plus 1)`. Ce qu'elle fait : la recherche binaire.
    pub fn acceptance(&self, role_node_id: NodeId) -> Option<Bounds> {
        self.accepts.binary_search_by_key(&role_node_id, |&(node_id, _)| node_id).ok().map(|index| self.accepts[index].1)
    }
}

/// La clé d'une règle (D81, point 3) : (famille de sorte, cible, valeur). `accepte` et `ordonné` partagent la famille `accepte` ; la
/// valeur ne compte que pour un office (la négation `pour: non` et `pour: annulée` sont deux clés).
type RuleKey = (NodeId, NodeId, NodeId);
fn rule_key(spec: &RuleSpec) -> RuleKey {
    if spec.sort == RENDU {
        return (RENDU, 0, 0); // D87 : un gabarit par type, sa valeur n'entre pas dans la clé (le plus proche gagne)
    }
    let family = if spec.sort == ORDONNE { ACCEPTE } else { spec.sort };
    (family, spec.target.unwrap_or(0), spec.value.unwrap_or(0))
}

/// resolve — À quoi ça sert (D81) : les règles qui valent pour une entrée, héritage compris : ce que lisent toutes les vérifications.
/// Exemple : `lambda →est→ fonction` ; `fonction` accepte `décorateur` (sans borne) et `corps` ; `lambda` écrit `accepte{décorateur,
/// au_plus: 0}` : `resolve(m, lambda).accepts` rend `[(corps, sans borne), (décorateur, au plus 0)]`.
/// Ce qu'elle fait : pour chaque ancêtre (`ancestors`, dans l'ordre), ses règles actives (`rules_in`) ; une clé (sorte, cible) déjà
/// fournie par un ancêtre plus proche est sautée ; les règles de même clé chez le même ancêtre se combinent (`Bounds::strictest`) ;
/// puis chaque clé est rangée dans sa liste (triée par cible).
pub fn resolve<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Resolved {
    let mut claimed: BTreeMap<RuleKey, (RuleSpec, Bounds)> = BTreeMap::new();
    let chain = ancestors(reader, node_id);
    for &ancestor_node_id in &chain {
        let mut own: BTreeMap<RuleKey, (RuleSpec, Bounds)> = BTreeMap::new();
        for rule in rules_in(reader, ancestor_node_id) {
            let key = rule_key(&rule.spec);
            if claimed.contains_key(&key) {
                continue;
            }
            let bounds = Bounds { at_least: rule.spec.at_least, at_most: rule.spec.at_most, ordered: rule.spec.sort == ORDONNE };
            own.entry(key)
                .and_modify(|(_, existing)| *existing = existing.strictest(bounds))
                .or_insert((rule.spec, bounds));
        }
        claimed.extend(own);
    }
    let schema_root = schema_root(reader, node_id);
    let owner_type = parent(reader, node_id).filter(|&owner_node_id| Some(owner_node_id) != schema_root && is_schema_type(reader, owner_node_id));
    let is_role = has_nature_edge(reader, node_id, ROLE);
    let mut resolved = Resolved { ancestors: chain, schema_root, owner_type, is_role, ..Resolved::default() };
    for ((family, _, _), (spec, bounds)) in claimed {
        match (family, spec.target) {
            (CONTIENT, Some(target_node_id)) => resolved.contains.push((target_node_id, bounds)),
            (ACCEPTE, Some(target_node_id)) => resolved.accepts.push((target_node_id, bounds)),
            (ACCEPTE, None) => resolved.own_bounds = Some(resolved.own_bounds.map_or(bounds, |existing| existing.strictest(bounds))),
            (VERS, Some(target_node_id)) => resolved.targets.push(target_node_id),
            (PARMI, Some(target_node_id)) => resolved.values.push(target_node_id),
            (INVISIBLE_DEPUIS, Some(target_node_id)) => resolved.hidden_from.push(target_node_id),
            (PUIS, Some(target_node_id)) => resolved.then.push(target_node_id),
            (PAR_TETE, Some(target_node_id)) => resolved.by_head.push(target_node_id),
            (RENDU, _) => resolved.template = spec.value,
            _ => {}
        }
    }
    resolved.accepts.sort_unstable_by_key(|&(node_id, _)| node_id);
    resolved.contains.sort_unstable_by_key(|&(node_id, _)| node_id);
    for list in [&mut resolved.targets, &mut resolved.values, &mut resolved.hidden_from, &mut resolved.then, &mut resolved.by_head] {
        list.sort_unstable();
    }
    resolved
}

/// effective_rules — À quoi ça sert (D85) : les règles qui valent pour une entrée, héritage compris, dans l'ordre de lecture : ce qu'on
/// montre à un humain qui demande « qu'est-ce qui s'applique à `méthode` ? ».
/// Exemple : `effective_rules(m, méthode)` rend les règles de `méthode`, puis celles de `fonction` dont la clé n'est pas déjà prise.
/// Ce qu'elle fait : la même lecture que `resolve`, en gardant les règles elles-mêmes.
pub fn effective_rules<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Vec<Rule> {
    let mut claimed: std::collections::BTreeSet<RuleKey> = std::collections::BTreeSet::new();
    let mut effective = Vec::new();
    for ancestor_node_id in ancestors(reader, node_id) {
        let rules = rules_in(reader, ancestor_node_id);
        let keys: Vec<RuleKey> = rules.iter().map(|rule| rule_key(&rule.spec)).collect();
        for (rule, key) in rules.into_iter().zip(&keys) {
            if !claimed.contains(key) {
                effective.push(rule);
            }
        }
        claimed.extend(keys);
    }
    effective
}

// ═══════════════════════════════ le cache de la façade ═══════════════════════════════

/// Ce que lisent les vérifications : les règles résolues d'une entrée. La façade le sert depuis son cache (`RuleCache`) ; une version,
/// l'archive et une vue le calculent à chaque appel (`uncached`).
pub type Resolver<'a> = &'a dyn Fn(NodeId) -> Arc<Resolved>;

/// Le cache des règles résolues (D86) : chaque écriture d'un composé dans un schéma relit les règles de sa tête et de chaque rôle (un
/// rôle Python vise une vingtaine de types : vingt règles `vers` relues par partie, 873 682 opérations sur poc/). Le cache ne change ni
/// les données ni les octets du fichier (il n'est pas sauvé, `Skip`) ; il est vidé à chaque écriture qui peut changer une résolution :
/// une règle écrite, réactivée, retirée (`compound` ou `set_compound_count` d'un composé de tête `règle`), un héritage (`est→` depuis une
/// entrée), une entrée rangée (`dans→` depuis une entrée), et tout remplacement de la base (la nuit, `fold_into`, `apply_layer`).
#[derive(Default)]
pub struct RuleCache {
    resolved: Mutex<FxHashMap<NodeId, Arc<Resolved>>>,
}

impl RuleCache {
    /// get — Exemple : `cache.get(&memory, appel)` rend les règles résolues d'`appel`, calculées au premier appel, relues ensuite.
    /// Ce qu'elle fait : la table sous son verrou ; absente, `resolve` puis rangée.
    pub fn get(&self, memory: &Memory, node_id: NodeId) -> Arc<Resolved> {
        if let Some(resolved) = self.resolved.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&node_id) {
            return resolved.clone();
        }
        let resolved = Arc::new(resolve(memory, node_id));
        self.resolved.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(node_id, resolved.clone());
        resolved
    }

    /// clear — Exemple : après `write_rule`, la table est vide. Ce qu'elle fait : vide la table.
    pub fn clear(&self) {
        let mut table = self.resolved.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !table.is_empty() {
            table.clear();
        }
    }
}

// ═══════════════════════════════ les vérifications (D82) ═══════════════════════════════

/// schema_of — À quoi ça sert : le type d'un calque et le schéma qui le déclare, s'il y en a un : de quoi vérifier ce qu'on y écrit.
/// Exemple : `schema_of(m, est_date)` rend `Some((fonction, schéma:python))` ; un calque de type `projet` (une notion ordinaire) rend
/// rien ; un type (qui n'a pas de `type→`) rend rien.
/// Ce qu'elle fait : le type (`type_of`) ; le schéma au-dessus de ce type (`schema_root`, D80 : un type rangé dans un type compte).
pub fn schema_of<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId) -> Option<(NodeId, NodeId)> {
    let calque_type_node_id = type_of(reader, calque_node_id)?;
    let schema_node_id = schema_root(reader, calque_type_node_id)?;
    Some((calque_type_node_id, schema_node_id))
}

/// schema_of_with — Ce qu'elle fait : `schema_of` dont le schéma du type est lu par le résolveur (le cache de la façade).
fn schema_of_with<R: Read + ?Sized>(reader: &R, resolver: Resolver, calque_node_id: NodeId) -> Option<(NodeId, NodeId)> {
    let calque_type_node_id = type_of(reader, calque_node_id)?;
    let schema_node_id = resolver(calque_type_node_id).schema_root?;
    Some((calque_type_node_id, schema_node_id))
}

/// target_type — Ce qu'elle fait : le type d'une cible pour la règle `vers` : la cible elle-même si c'est un type d'un schéma, sinon
/// `type_of`.
fn target_type<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Option<NodeId> {
    if is_schema_type(reader, node_id) { Some(node_id) } else { type_of(reader, node_id) }
}

/// check_closed_value — À quoi ça sert (D82, `parmi`) : les valeurs fermées d'un rôle, vérifiées pour toute écriture (une partie, un
/// lien compté), dans un schéma ou hors de tout calque — ce que `takes_vocabulary_value` faisait pour six rôles de la prose, désormais
/// pour tout rôle qui porte des règles `parmi`.
/// Exemple : `polarité ∈ {non}` : `check_closed_value(m, r, polarité, non)` passe ; `(m, r, polarité, army)` rend `ValueNotAllowed {
/// role: polarité, value: army }` ; un rôle sans règle (`agent`, qui n'est pas un calque) passe sans rien lire d'autre.
/// Ce qu'elle fait : rien si la base n'a aucune règle `parmi` (`OfficeTable::closed_roles`, en cache) ; le rôle général ; rien s'il
/// n'est pas un calque (seule une entrée porte des règles, D80) ; sinon ses valeurs résolues : si la liste n'est pas vide, la valeur
/// doit en être.
pub fn check_closed_value<R: Read + ?Sized>(reader: &R, resolver: Resolver, role_node_id: NodeId, value_node_id: NodeId) -> Result<(), SchemaError> {
    check_closed_values(reader, resolver, &[(role_node_id, value_node_id)])
}

/// check_closed_values — À quoi ça sert (D82, D86) : `check_closed_value` pour toutes les parties d'un composé, la table des rôles
/// fermés lue une fois.
/// Exemple : `check_closed_values(m, r, &[(agent, chat), (polarité, army)])` rend `ValueNotAllowed { role: polarité, value: army }`.
/// Ce qu'elle fait : rien si la base n'a aucune règle `parmi` ; sinon `check_one_closed_value` pour chaque paire, dans l'ordre.
pub fn check_closed_values<R: Read + ?Sized>(reader: &R, resolver: Resolver, parts: &[(NodeId, NodeId)]) -> Result<(), SchemaError> {
    if parts.is_empty() || !reader.office_table().has_closed_values() {
        return Ok(()); // aucune règle `parmi` dans la base (le cache de la base, D86 : une lecture atomique)
    }
    for &(role_node_id, value_node_id) in parts {
        check_one_closed_value(reader, resolver, role_node_id, value_node_id)?;
    }
    Ok(())
}

/// check_one_closed_value — Ce qu'elle fait : la vérification d'une paire, la table déjà lue : le rôle général ; rien s'il n'est pas un
/// calque ; sinon ses valeurs résolues.
fn check_one_closed_value<R: Read + ?Sized>(reader: &R, resolver: Resolver, role_node_id: NodeId, value_node_id: NodeId) -> Result<(), SchemaError> {
    let general_node_id = general_role(reader, role_node_id);
    if !is_calque(reader, general_node_id) {
        return Ok(());
    }
    let resolved = resolver(general_node_id);
    if !resolved.values.is_empty() && resolved.values.binary_search(&value_node_id).is_err() {
        return Err(SchemaError::ValueNotAllowed { role: general_node_id, value: value_node_id });
    }
    Ok(())
}

/// check_compound_rules — À quoi ça sert (D68, D82) : les règles d'un composé écrit dans un calque, lues à travers n'importe quel
/// lecteur.
/// Exemple : dans `est_date` (type `fonction`, schéma `schéma:python`), `appel{fonction: autre, argument#1: x}` passe ;
/// `appel{fonction: x}` rend `WrongTarget { role: fonction, target: x }` (la règle `vers` rangée dans le rôle `fonction`) ;
/// `appel{fonction: f, fonction: g}` rend `TooMany { …, at_most: 1, found: 2 }` (la règle `accepte{fonction, au_plus: 1}` d'`appel`).
/// Ce qu'elle fait :
///   1. le calque n'a pas de schéma (`schema_of`) : rien n'est vérifié ;
///   2. le type de la tête : la tête si c'est un type d'un schéma, sinon `type_of` ; ses règles résolues et ses ancêtres ;
///   3. pour chaque partie dont le rôle n'est pas du noyau, dans l'ordre : son rôle général doit être un rôle (`est→ rôle`) du schéma
///      du calque ou d'un schéma qu'il importe (D115, `schema_admits`), sinon `RoleNotAllowed` ; s'il est rangé dans un type, ce type doit être un ancêtre du type de tête (`RoleOfAnotherType`) ; si la tête a
///      des règles d'acceptation, le rôle doit en être une (`RoleNotAccepted`) ; ordonné (par la tête ou par le rôle) et sans rang :
///      `RankRequired` ; les règles `vers` du rôle : le type de la cible ou un de ses ancêtres doit en être une (`WrongTarget`) ;
///   4. les bornes, par rôle général croissant : la borne de la tête et celle du rôle combinées (`strictest`) ; au-delà de la borne
///      haute, `TooMany` ; pour chaque rôle que la tête accepte avec une borne basse, en deçà, `TooFew`.
pub fn check_compound_rules<R: Read + ?Sized>(
    reader: &R,
    resolver: Resolver,
    calque_node_id: NodeId,
    head_node_id: NodeId,
    parts: &[(NodeId, NodeId)],
) -> Result<(), SchemaError> {
    let Some((calque_type_node_id, schema_node_id)) = schema_of_with(reader, resolver, calque_node_id) else {
        return Ok(());
    };
    let head_type_node_id = if is_schema_type(reader, head_node_id) { Some(head_node_id) } else { type_of(reader, head_node_id) };
    let head_rules = head_type_node_id.map(resolver).unwrap_or_default();
    let head_type_or_head = head_type_node_id.unwrap_or(head_node_id);
    let restricts = !head_rules.accepts.is_empty();
    let mut counts: BTreeMap<NodeId, (u32, Option<Bounds>)> = BTreeMap::new();
    for &(role_node_id, target_node_id) in parts {
        if is_kernel(role_node_id) {
            continue;
        }
        let general_node_id = general_role(reader, role_node_id);
        let role_rules = resolver(general_node_id);
        if !role_rules.is_role || !role_rules.schema_root.is_some_and(|role_schema_node_id| schema_admits(reader, schema_node_id, role_schema_node_id)) {
            return Err(SchemaError::RoleNotAllowed { calque: calque_node_id, role: role_node_id, calque_type: calque_type_node_id });
        }
        if let Some(owner_node_id) = role_rules.owner_type
            && !head_rules.ancestors.contains(&owner_node_id)
        {
            return Err(SchemaError::RoleOfAnotherType { role: general_node_id, owner_type: owner_node_id, head_type: head_type_or_head });
        }
        let acceptance = head_rules.acceptance(general_node_id);
        if restricts && acceptance.is_none() {
            return Err(SchemaError::RoleNotAccepted { head_type: head_type_or_head, role: general_node_id });
        }
        let bounds = match (acceptance, role_rules.own_bounds) {
            (Some(head_bounds), Some(role_bounds)) => Some(head_bounds.strictest(role_bounds)),
            (head_bounds, role_bounds) => head_bounds.or(role_bounds),
        };
        if bounds.is_some_and(|bounds| bounds.ordered) && role_node_id == general_node_id {
            return Err(SchemaError::RankRequired { head_type: head_type_or_head, role: general_node_id });
        }
        if !role_rules.targets.is_empty() {
            let allowed = target_type(reader, target_node_id).is_some_and(|type_node_id| {
                let target_ancestors = &resolver(type_node_id).ancestors;
                role_rules.targets.iter().any(|expected_node_id| target_ancestors.contains(expected_node_id))
            });
            if !allowed {
                return Err(SchemaError::WrongTarget { role: general_node_id, target: target_node_id });
            }
        }
        counts.entry(general_node_id).or_insert((0, bounds)).0 += 1;
    }
    for (&general_node_id, &(found, bounds)) in &counts {
        if let Some(at_most) = bounds.and_then(|bounds| bounds.at_most)
            && found > at_most
        {
            return Err(SchemaError::TooMany { head_type: head_type_or_head, role: general_node_id, at_most, found });
        }
    }
    for &(accepted_node_id, head_bounds) in &head_rules.accepts {
        if head_bounds.at_least.is_none() && counts.contains_key(&accepted_node_id) {
            continue;
        }
        let bounds = resolver(accepted_node_id).own_bounds.map_or(head_bounds, |role_bounds| head_bounds.strictest(role_bounds));
        if let Some(at_least) = bounds.at_least {
            let found = counts.get(&accepted_node_id).map_or(0, |&(found, _)| found);
            if found < at_least {
                return Err(SchemaError::TooFew { head_type: head_type_or_head, role: accepted_node_id, at_least, found });
            }
        }
    }
    Ok(())
}

/// schema_admits — À quoi ça sert (D115) : « un calque de ce schéma peut-il employer les rôles de cet autre schéma ? » : le sien, ou un
/// schéma qu'il importe (`import_schema`, l'arête `importe→` de la portée, D65). `schéma:réflexion` importe `schéma:exécution` : un fait
/// `résultat_de_test{nom_du_test, verdict…}` s'écrit dans le calque d'une tâche avec les rôles d'exécution, sans les redéclarer.
/// Exemple : `schema_admits(m, réflexion, réflexion)` vrai ; `schema_admits(m, réflexion, exécution)` vrai après l'import, faux avant ;
/// `schema_admits(m, exécution, réflexion)` faux (l'import a un sens).
/// Ce qu'elle fait : les deux sont le même nœud, ou l'arête (nature, `importe`, schéma du rôle) part du schéma du calque. L'import n'est
/// pas transitif : un schéma dit lui-même ce qu'il emploie.
pub fn schema_admits<R: Read + ?Sized>(reader: &R, schema_node_id: NodeId, role_schema_node_id: NodeId) -> bool {
    schema_node_id == role_schema_node_id || reader.has_edge(schema_node_id, reader.layout().families.nature, IMPORTE, role_schema_node_id)
}

/// is_part_role — À quoi ça sert (D114) : séparer un rôle de STRUCTURE (une partie de l'arbre : `mot_clé`, `corps`, `argument`) d'un
/// RENVOI (`référence`, `appelle`, `hérite` : un lien vers un nœud qui n'est pas une partie), sans que takalaya connaisse ces noms (D56) :
/// un rôle de structure est la cible d'au moins une règle `accepte` ou `ordonné` active (« `appel` accepte `mot_clé` ») ; un renvoi n'en
/// est la cible d'aucune.
/// Exemple : dans `schéma:python`, `is_part_role(m, mot_clé)` vrai, `is_part_role(m, référence)` faux.
/// Ce qu'elle fait : les composés qui ont le rôle général en partie `cible` (le miroir) ; vrai si l'un est une règle de compte positif
/// de sorte `accepte` ou `ordonné`.
pub fn is_part_role<R: Read + ?Sized>(reader: &R, general_role_node_id: NodeId) -> bool {
    reader.occurrences(general_role_node_id, CIBLE).into_iter().any(|rule_node_id| {
        read_rule(reader, rule_node_id).is_some_and(|rule| rule.count > 0 && (rule.spec.sort == ACCEPTE || rule.spec.sort == ORDONNE))
    })
}

/// check_link_rules — À quoi ça sert (D114) : les règles du schéma pour un LIEN compté écrit sur un nœud existant (un calque, un composé),
/// comme `check_compound_rules` les vérifie pour les parties d'un composé neuf. Sans elle, `lier #appel corps#1 x` ou `lier #appel
/// mot_clé#1 #fichier` passaient : seules les créations étaient vérifiées.
/// Exemple (T11.54, `schéma:python`) : `double →paramètre#2→ p` (un paramètre) passe ; `double →paramètre→ p` rend `RankRequired` ;
/// `double →paramètre#2→ return` rend `WrongTarget` (`paramètre` vise un `paramètre`) ; `appel →corps#1→ return` rend `RoleNotAccepted`
/// (`corps` est un rôle de structure qu'`appel` n'accepte pas) ; un second `appel →fonction→` rend `TooMany` ; `lecture →référence→ p`
/// passe (un renvoi : aucune règle `accepte` ne le vise) ; un lien de prose (`assoc`) sur un nœud de code passe (rôle hors du schéma).
/// Ce qu'elle fait :
///   1. rien pour un rôle du noyau, une source sans type, un type hors de tout schéma, un rôle qui n'est pas un rôle d'un schéma que le
///      schéma de la source admet (D115) : comme avant, ces liens ne regardent pas le schéma ;
///   2. les règles `vers` du rôle : le type de la cible (ou un ancêtre) doit en être une (`WrongTarget`) — pour tout lien de ce rôle ;
///   3. un renvoi (`is_part_role` faux) : rien de plus ; un rôle de structure sur un composé : `PartOfACompound` (D120) ;
///   4. un rôle de structure, vérifié comme une partie du type de la source : propre à un autre type (`RoleOfAnotherType`), non accepté
///      par un type qui a des règles d'acceptation (`RoleNotAccepted`), ordonné sans rang (`RankRequired`), et la borne haute : les
///      liens vivants du calque de ce rôle général (rangs compris, projections exclues, D120), plus celui-ci s'il est neuf, au plus `au_plus`
///      (`TooMany`). La borne basse ne se vérifie pas sur un lien (un calque se remplit lien par lien).
pub fn check_link_rules<R: Read + ?Sized>(reader: &R, resolver: Resolver, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), SchemaError> {
    if is_kernel(role_node_id) {
        return Ok(());
    }
    let Some(source_type_node_id) = type_of(reader, source_node_id) else { return Ok(()) };
    let type_rules = resolver(source_type_node_id);
    let Some(schema_node_id) = type_rules.schema_root else { return Ok(()) };
    let general_node_id = general_role(reader, role_node_id);
    let role_rules = resolver(general_node_id);
    if !role_rules.is_role || !role_rules.schema_root.is_some_and(|role_schema_node_id| schema_admits(reader, schema_node_id, role_schema_node_id)) {
        return Ok(());
    }
    if !role_rules.targets.is_empty() {
        let allowed = target_type(reader, target_node_id).is_some_and(|type_node_id| {
            let target_ancestors = &resolver(type_node_id).ancestors;
            role_rules.targets.iter().any(|expected_node_id| target_ancestors.contains(expected_node_id))
        });
        if !allowed {
            return Err(SchemaError::WrongTarget { role: general_node_id, target: target_node_id });
        }
    }
    if !is_part_role(reader, general_node_id) {
        return Ok(());
    }
    if reader.is_compound(source_node_id) {
        return Err(SchemaError::PartOfACompound { compound: source_node_id, role: role_node_id }); // D120 : ses parties sont son squelette
    }
    if let Some(owner_node_id) = role_rules.owner_type
        && !type_rules.ancestors.contains(&owner_node_id)
    {
        return Err(SchemaError::RoleOfAnotherType { role: general_node_id, owner_type: owner_node_id, head_type: source_type_node_id });
    }
    let acceptance = type_rules.acceptance(general_node_id);
    if !type_rules.accepts.is_empty() && acceptance.is_none() {
        return Err(SchemaError::RoleNotAccepted { head_type: source_type_node_id, role: general_node_id });
    }
    let bounds = match (acceptance, role_rules.own_bounds) {
        (Some(head_bounds), Some(role_bounds)) => Some(head_bounds.strictest(role_bounds)),
        (head_bounds, role_bounds) => head_bounds.or(role_bounds),
    };
    if bounds.is_some_and(|bounds| bounds.ordered) && role_node_id == general_node_id {
        return Err(SchemaError::RankRequired { head_type: source_type_node_id, role: general_node_id });
    }
    if let Some(at_most) = bounds.and_then(|bounds| bounds.at_most) {
        let of_this_role = |&(role_node_id, _): &(NodeId, NodeId)| general_role(reader, role_node_id) == general_node_id;
        let mut present: Vec<(NodeId, NodeId)> = reader.parts(source_node_id).into_iter().filter(of_this_role).collect();
        present.extend(
            reader
                .links_typed(source_node_id)
                .into_iter()
                // D120 : sans les projections (un calque partie d'un composé reçoit `calque →rôle→ tête` : une lambda en valeur d'une
                // affectation a `valeur→ affectation`) — une tête est un type du schéma, une partie ne l'est jamais (le rendu les saute aussi)
                .filter(|&(_, target_node_id, count)| count > 0 && !is_schema_type(reader, target_node_id))
                .map(|(role_node_id, target_node_id, _)| (role_node_id, target_node_id))
                .filter(of_this_role),
        );
        present.sort_unstable();
        present.dedup();
        let found = present.len() as u32 + u32::from(!present.contains(&(role_node_id, target_node_id)));
        if found > at_most {
            return Err(SchemaError::TooMany { head_type: source_type_node_id, role: general_node_id, at_most, found });
        }
    }
    Ok(())
}

/// contained_bounds — Ce qu'elle fait : la clé `contient` qui vaut pour un type de membre (le type lui-même, puis ses ancêtres, dans
/// l'ordre ; D81, point 6), avec sa cible et ses bornes ; rien si aucune ne le couvre.
fn contained_bounds(contains: &[(NodeId, Bounds)], member_ancestors: &[NodeId]) -> Option<(NodeId, Bounds)> {
    member_ancestors.iter().find_map(|&ancestor_node_id| contains.iter().find(|&&(node_id, _)| node_id == ancestor_node_id).copied())
}

/// member_has_type — Ce qu'elle fait : vrai si un membre a ce type ou un type qui en hérite (pour compter les membres d'une clé).
fn member_has_type<R: Read + ?Sized>(reader: &R, resolver: Resolver, member_node_id: NodeId, type_node_id: NodeId) -> bool {
    let mut member_types = types_of(reader, member_node_id);
    if member_types.is_empty() {
        member_types.extend(type_of(reader, member_node_id));
    }
    member_types.into_iter().any(|member_type_node_id| resolver(member_type_node_id).ancestors.contains(&type_node_id))
}

/// check_contains_rule — À quoi ça sert (D68, D82) : la règle « un calque de ce type peut contenir ce type, au plus n », lue à travers
/// n'importe quel lecteur, avant de ranger un membre ou de créer un sous-calque.
/// Exemple : `fonction` contient `fonction`, `classe`, `variable`… : un sous-calque `fonction` passe ; un `dossier` rend
/// `TypeNotContained { container_type: fonction, member_type: dossier }`. `recette` contient `temps_de_cuisson` au plus 3 : le
/// quatrième rend `TooManyMembers`. Un type sans règle `contient` accepte tout.
/// Ce qu'elle fait : le type du calque (`type_of`) ; ses règles `contient` résolues ; s'il y en a et qu'aucune ne couvre le type du
/// membre (lui ou un ancêtre), `TypeNotContained` ; si la clé qui le couvre a une borne haute, les membres actuels de ce type (le membre
/// `exclude` non compté : il est peut-être déjà là) ne doivent pas l'atteindre.
pub fn check_contains_rule<R: Read + ?Sized>(
    reader: &R,
    resolver: Resolver,
    calque_node_id: NodeId,
    member_type_node_id: NodeId,
    exclude: Option<NodeId>,
) -> Result<(), SchemaError> {
    let Some(container_type_node_id) = type_of(reader, calque_node_id) else {
        return Ok(());
    };
    let container_rules = resolver(container_type_node_id);
    if container_rules.contains.is_empty() {
        return Ok(());
    }
    let member_ancestors = resolver(member_type_node_id).ancestors.clone();
    let Some((key_type_node_id, bounds)) = contained_bounds(&container_rules.contains, &member_ancestors) else {
        return Err(SchemaError::TypeNotContained { container_type: container_type_node_id, member_type: member_type_node_id });
    };
    if let Some(at_most) = bounds.at_most {
        let present = members(reader, calque_node_id, None)
            .into_iter()
            .filter(|&member_node_id| Some(member_node_id) != exclude && !is_rule(reader, member_node_id))
            .filter(|&member_node_id| member_has_type(reader, resolver, member_node_id, key_type_node_id))
            .count() as u32;
        if present >= at_most {
            return Err(SchemaError::TooManyMembers { calque: calque_node_id, member_type: key_type_node_id, at_most });
        }
    }
    Ok(())
}

/// missing_members — À quoi ça sert (D82) : la borne basse d'une règle `contient` ne se vérifie pas à l'écriture (un calque se
/// remplit membre par membre) : cette lecture dit ce qui manque, quand on la pose.
/// Exemple : `recette` contient `étape` au moins 1 : une recette vide rend `[(étape, 1, 0)]` ; avec une étape, `[]`.
/// Ce qu'elle fait : le type du calque ; pour chaque clé `contient` résolue qui a une borne basse, le nombre de membres de ce type (ou
/// d'un type qui en hérite) ; rendue (type, borne, trouvés) si elle n'est pas atteinte.
pub fn missing_members<R: Read + ?Sized>(reader: &R, resolver: Resolver, calque_node_id: NodeId) -> Vec<(NodeId, u32, u32)> {
    let Some(container_type_node_id) = type_of(reader, calque_node_id) else {
        return Vec::new();
    };
    let calque_members = members(reader, calque_node_id, None);
    resolver(container_type_node_id)
        .contains
        .iter()
        .filter_map(|&(type_node_id, bounds)| {
            let at_least = bounds.at_least?;
            let found =
                calque_members.iter().filter(|&&member_node_id| member_has_type(reader, resolver, member_node_id, type_node_id)).count() as u32;
            (found < at_least).then_some((type_node_id, at_least, found))
        })
        .collect()
}

// ═══════════════════════════════ les natures déduites, les offices (D82, D83) ═══════════════════════════════

/// is_nature — À quoi ça sert : « ce nœud est-il un … ? », pour une notion (par son arête) comme pour un composé (par sa tête) : la
/// règle de `Takalaya::is`, lue à travers n'importe quel lecteur. `composé` est du noyau (avoir une tête) ; le reste est une donnée :
/// `événement` porte `par_tête{verbe}` dans `schéma:prose` (D84).
/// Exemple : `is_nature(m, build, verbe)` vrai (l'arête) ; `is_nature(m, 61, événement)` vrai (sa tête est un verbe) ; `is_nature(m, 61,
/// COMPOSE)` vrai ; `is_nature(m, army, événement)` faux.
/// Ce qu'elle fait : l'arête (nature, `est`, nature) — ou, pour une nature hors du noyau (un type d'un schéma), l'arête `type→` : un
/// geste rangé avec `put_in(fouetter, recette, Some(geste))` est un `geste` ; sinon `composé` : a une tête ; sinon, si la nature est un
/// calque, ses règles `par_tête` résolues (par le résolveur) : la tête du nœud a une de ces natures (récursif, borné à 64 têtes).
pub fn is_nature<R: Read + ?Sized>(reader: &R, resolver: Resolver, node_id: NodeId, nature_node_id: NodeId) -> bool {
    if has_nature_edge(reader, node_id, nature_node_id) {
        return true; // le cas courant (`build` est un verbe), sans liste
    }
    let mut current_node_id = node_id;
    let mut wanted = vec![nature_node_id];
    for _ in 0..64 {
        if wanted.iter().any(|&wanted_node_id| {
            has_nature_edge(reader, current_node_id, wanted_node_id)
                || (!is_kernel(wanted_node_id) && reader.has_edge(current_node_id, reader.layout().families.nature, TYPE, wanted_node_id))
        }) {
            return true;
        }
        let Some(head_node_id) = reader.head(current_node_id) else {
            return false;
        };
        if wanted.contains(&COMPOSE) {
            return true;
        }
        wanted = wanted
            .iter()
            .filter(|&&wanted_node_id| is_calque(reader, wanted_node_id))
            .flat_map(|&wanted_node_id| resolver(wanted_node_id).by_head.clone())
            .collect();
        if wanted.is_empty() {
            return false;
        }
        current_node_id = head_node_id;
    }
    false
}

/// offices — À quoi ça sert (D83) : qui joue tel office dans la base : le moteur lit « le rôle qui nie », « le rôle qui dit est une
/// sorte de », jamais un id de la prose. Plusieurs schémas peuvent déclarer le même office (la négation de la prose et celle d'une
/// recette).
/// Exemple : `offices(m, OFFICE_NEGATION)` rend `[(r1, polarité, Some(non)), (r2, statut, Some(annulée))]` ; une base sans prose et
/// sans office rend `[]`.
/// Ce qu'elle fait : `Read::offices_of` (la base le garde en cache, D86 ; `offices_uncached` calcule) : les sources de la tranche
/// (structure, `cible`) du nœud de l'office : des règles (seule une règle `office` peut viser un office, `write_rule` le garantit) ;
/// gardées si elles sont actives ; (règle, calque où elle est rangée, valeur `pour`), par id de règle croissant.
pub fn offices<R: Read + ?Sized>(reader: &R, office_node_id: NodeId) -> Vec<(NodeId, NodeId, Option<NodeId>)> {
    reader.offices_of(office_node_id).to_vec()
}

/// offices_uncached — Ce qu'elle fait (D86) : le calcul de `offices`, sans cache : `Read::offices_of` l'appelle, la base garde son
/// résultat.
pub fn offices_uncached<R: Read + ?Sized>(reader: &R, office_node_id: NodeId) -> Vec<(NodeId, NodeId, Option<NodeId>)> {
    let mut rule_node_ids = reader.sources_of_family(office_node_id, reader.layout().families.structure, CIBLE);
    rule_node_ids.sort_unstable();
    rule_node_ids
        .into_iter()
        .filter_map(|rule_node_id| read_rule(reader, rule_node_id))
        .filter(|rule| rule.count > 0 && rule.spec.sort == OFFICE)
        .map(|rule| (rule.id, rule.anchor, rule.spec.value))
        .collect()
}

/// Les joueurs des six offices d'une base, lus d'un coup (D83, D86) : ce que `compare` et `fill` consultent à chaque appel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfficeTable {
    /// Les paires (rôle, valeur) qui nient un composé.
    pub negation: Vec<(NodeId, NodeId)>,
    /// Les rôles « est une sorte de ».
    pub hyperonym: Vec<NodeId>,
    /// Les rôles du plus grand, du plus petit, de l'axe d'une comparaison lue.
    pub upper: Vec<NodeId>,
    pub lower: Vec<NodeId>,
    pub axis: Vec<NodeId>,
    /// Les rôles qui portent le nombre d'une quantité.
    pub measure: Vec<NodeId>,
    /// Les calques où une règle `parmi` est rangée (les rôles à valeurs fermées, D82), triés : vide, aucune écriture n'a de valeur
    /// fermée à vérifier — le cas d'une base sans schéma (T1.18 : 2 M liens).
    pub closed_roles: Vec<NodeId>,
}

impl OfficeTable {
    /// read — Exemple : dans une base de prose, `OfficeTable::read(m)` rend `{ negation: [(polarité, non)], hyperonym: [is_a], upper:
    /// [supérieur], lower: [inférieur], axis: [axe], measure: [valeur] }`. Ce qu'elle fait : `negation_pairs` et `office_roles` des cinq
    /// autres offices.
    pub fn read<R: Read + ?Sized>(reader: &R) -> OfficeTable {
        OfficeTable {
            negation: negation_pairs(reader),
            hyperonym: office_roles(reader, OFFICE_HYPERONYME),
            upper: office_roles(reader, OFFICE_SUPERIEUR),
            lower: office_roles(reader, OFFICE_INFERIEUR),
            axis: office_roles(reader, OFFICE_AXE),
            measure: office_roles(reader, OFFICE_MESURE),
            closed_roles: closed_roles_uncached(reader),
        }
    }
}

/// closed_roles_uncached — Ce qu'elle fait (D86) : les calques des règles `parmi` actives (les sources (structure, `sorte`) de `PARMI`),
/// sans doublon, triés.
fn closed_roles_uncached<R: Read + ?Sized>(reader: &R) -> Vec<NodeId> {
    let mut anchors: Vec<NodeId> = reader
        .sources_of_family(PARMI, reader.layout().families.structure, SORTE)
        .into_iter()
        .filter_map(|rule_node_id| read_rule(reader, rule_node_id))
        .filter(|rule| rule.count > 0)
        .map(|rule| rule.anchor)
        .collect();
    anchors.sort_unstable();
    anchors.dedup();
    anchors
}

impl OfficeTable {
    /// has_closed_values — Exemple : vrai dans une base de prose (`polarité`, `cmp`…), faux dans une base sans règle `parmi`. Ce qu'elle
    /// fait : la liste `closed_roles` n'est pas vide.
    pub fn has_closed_values(&self) -> bool {
        !self.closed_roles.is_empty()
    }
}

/// office_roles — À quoi ça sert (D83) : les rôles qui jouent un office sans valeur (l'hyperonyme, la comparaison, la mesure).
/// Exemple : `office_roles(m, OFFICE_HYPERONYME)` rend `[is_a]` dans une base de prose ; `[]` sinon.
/// Ce qu'elle fait : les calques des `offices`, sans doublon, dans l'ordre des règles.
pub fn office_roles<R: Read + ?Sized>(reader: &R, office_node_id: NodeId) -> Vec<NodeId> {
    let mut role_node_ids: Vec<NodeId> = Vec::new();
    for &(_, role_node_id, _) in reader.offices_of(office_node_id).iter() {
        if !role_node_ids.contains(&role_node_id) {
            role_node_ids.push(role_node_id);
        }
    }
    role_node_ids
}

/// negation_pairs — À quoi ça sert (D83) : les paires (rôle, valeur) qui nient un composé : ce que la nuit, `fill` et `is_negated` lisent.
/// Exemple : `[(polarité, non)]` dans une base de prose ; `[(polarité, non), (statut, annulée)]` avec la recette.
/// Ce qu'elle fait : les `offices` de la négation qui ont une valeur.
pub fn negation_pairs<R: Read + ?Sized>(reader: &R) -> Vec<(NodeId, NodeId)> {
    reader.offices_of(OFFICE_NEGATION).iter().filter_map(|&(_, role_node_id, value_node_id)| Some((role_node_id, value_node_id?))).collect()
}

/// is_negated_in — À quoi ça sert (D83) : « cette phrase dit-elle le contraire ? », pour tout corpus qui déclare sa négation.
/// Exemple : `voler{agent: pingouin, polarité: non}` vrai ; `étape{statut: annulée}` vrai si la recette déclare l'office ; `voler{agent:
/// merle}` faux.
/// Ce qu'elle fait : une des paires de `negation_pairs` est une partie du composé (famille structure).
pub fn is_negated_in<R: Read + ?Sized>(reader: &R, compound_node_id: NodeId, pairs: &[(NodeId, NodeId)]) -> bool {
    let structure_family = reader.layout().families.structure;
    pairs.iter().any(|&(role_node_id, value_node_id)| reader.has_edge(compound_node_id, structure_family, role_node_id, value_node_id))
}

// ═══════════════════════════════ la prose en données (D84) ═══════════════════════════════

/// Les ids du vocabulaire de la prose, lus dans `schéma:prose` (D84) : ce que les fonctions de commodité de la prose (`event`, `tense`,
/// `quantity`…) et les tests emploient à la place des anciennes constantes réservées (`POLARITE` 11, `NON` 36…).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prose {
    pub schema: NodeId,
    // les rôles
    pub is_a: NodeId,
    pub polarite: NodeId,
    pub modalite: NodeId,
    pub temps: NodeId,
    pub aspect: NodeId,
    pub quant: NodeId,
    pub valeur: NodeId,
    pub cmp: NodeId,
    pub contexte: NodeId,
    pub tete: NodeId,
    pub attribut: NodeId,
    // les natures (des types de `schéma:prose`)
    pub evenement: NodeId,
    pub groupe: NodeId,
    pub quantite: NodeId,
    pub individu: NodeId,
    pub motif: NodeId,
    pub langue: NodeId,
    pub verbe: NodeId,
    pub nom: NodeId,
    pub unite: NodeId,
    // les valeurs de portée
    pub non: NodeId,
    pub possible: NodeId,
    pub obligatoire: NodeId,
    pub souhaitable: NodeId,
    pub passe: NodeId,
    pub futur: NodeId,
    pub en_cours: NodeId,
    pub tous: NodeId,
    pub certains: NodeId,
    pub aucun: NodeId,
    pub la_plupart: NodeId,
    // les comparateurs
    pub egal: NodeId,
    pub sup: NodeId,
    pub inf: NodeId,
    pub environ: NodeId,
    pub sup_egal: NodeId,
    pub inf_egal: NodeId,
    // les rôles de comparaison
    pub superieur: NodeId,
    pub inferieur: NodeId,
    pub axe: NodeId,
}

/// Le nom du schéma de la prose.
pub const PROSE_SCHEMA_NAME: &str = "schéma:prose";

/// is_prose_name — À quoi ça sert : « ce nom est-il un nom de `schéma:prose` ? » : un remplisseur qui écrit par les noms (les aides
/// des tests, Cortex) sait qu'il doit d'abord créer la prose (`prose()`) — `polarité` n'existe pas dans une base sans prose.
/// Exemple : `is_prose_name("polarité")` vrai ; `is_prose_name("non")` vrai ; `is_prose_name("assoc")` faux (un rôle que tout corpus
/// crée par `role("assoc")`) ; `is_prose_name("agent")` faux (un rôle de Cortex, adopté).
/// Ce qu'elle fait : cherche le nom dans les listes de la prose (rôles, natures, valeurs, rôles de comparaison).
pub fn is_prose_name(name: &str) -> bool {
    PROSE_ROLES.contains(&name)
        || PROSE_NATURES.contains(&name)
        || PROSE_VALUES.iter().any(|&(value_name, _)| value_name == name)
        || PROSE_COMPARISON_ROLES.contains(&name)
}
/// Les rôles de la prose, dans l'ordre de création (l'ordre de l'ancien `RESERVED` : les rendus `voler{polarité: non, agent: …}` gardent
/// l'ordre de leurs parties). `assoc` (la co-occurrence de l'étape 1) n'en est pas : aucun corpus n'en a l'exclusivité, il se crée par
/// `role("assoc")`.
const PROSE_ROLES: [&str; 11] = ["is_a", "polarité", "modalité", "temps", "aspect", "quant", "valeur", "cmp", "contexte", "tête", "attribut"];
/// Les natures de la prose.
const PROSE_NATURES: [&str; 9] = ["événement", "groupe", "quantité", "individu", "motif", "langue", "verbe", "nom", "unité"];
/// Les valeurs fermées de la prose, chacune avec son rôle.
const PROSE_VALUES: [(&str, &str); 17] = [
    ("non", "polarité"),
    ("possible", "modalité"),
    ("obligatoire", "modalité"),
    ("souhaitable", "modalité"),
    ("passé", "temps"),
    ("futur", "temps"),
    ("en_cours", "aspect"),
    ("tous", "quant"),
    ("certains", "quant"),
    ("aucun", "quant"),
    ("la_plupart", "quant"),
    ("=", "cmp"),
    (">", "cmp"),
    ("<", "cmp"),
    ("~", "cmp"),
    (">=", "cmp"),
    ("<=", "cmp"),
];
/// Les rôles de comparaison, créés après les valeurs (l'ordre de l'ancien `RESERVED`).
const PROSE_COMPARISON_ROLES: [&str; 3] = ["supérieur", "inférieur", "axe"];
/// Les natures déduites par la tête : (nature, nature de la tête).
const PROSE_BY_HEAD: [(&str, &str); 3] = [("événement", "verbe"), ("groupe", "nom"), ("quantité", "unité")];
/// Les offices sans valeur : (rôle, office).
const PROSE_OFFICES: [(&str, NodeId); 5] =
    [("is_a", OFFICE_HYPERONYME), ("supérieur", OFFICE_SUPERIEUR), ("inférieur", OFFICE_INFERIEUR), ("axe", OFFICE_AXE), ("valeur", OFFICE_MESURE)];

/// uncached — À quoi ça sert : le résolveur d'un lecteur sans cache (une version, l'archive, une vue) : chaque appel relit les règles.
/// Exemple : `check_compound_rules(&fold, &uncached(&fold), …)`. Ce qu'elle fait : une fermeture qui rend `Arc::new(resolve(…))`.
pub fn uncached<R: Read + ?Sized>(reader: &R) -> impl Fn(NodeId) -> Arc<Resolved> + '_ {
    move |node_id| Arc::new(resolve(reader, node_id))
}

impl Takalaya {
    /// cached_resolver — À quoi ça sert (D86) : le résolveur de la base, servi par le cache de la façade.
    /// Exemple : `check_compound_rules(&self.memory, &self.cached_resolver(), …)`. Ce qu'elle fait : `self.rule_cache.get(&self.memory, …)`.
    pub(crate) fn cached_resolver(&self) -> impl Fn(NodeId) -> Arc<Resolved> + '_ {
        move |node_id| self.rule_cache.get(&self.memory, node_id)
    }

    /// forget_rules — Ce qu'elle fait (D86) : vide le cache des règles résolues ; appelée par toute écriture qui peut changer une
    /// résolution (voir `RuleCache`).
    pub(crate) fn forget_rules(&self) {
        self.rule_cache.clear();
    }

    /// check_contains — À quoi ça sert : la règle `contient` sur la base (`create_calque`, `put_in`, `intern_in_calque`).
    /// Exemple : `check_contains(fonction_c, dossier, None)` rend `Err(Schema(TypeNotContained { … }))`.
    /// Ce qu'elle fait : `check_contains_rule(&self.memory, résolveur en cache, …)`, l'erreur convertie par `?`.
    pub(crate) fn check_contains(&self, calque_node_id: NodeId, member_type_node_id: NodeId, exclude: Option<NodeId>) -> Result<(), TakalayaError> {
        check_contains_rule(&self.memory, &self.cached_resolver(), calque_node_id, member_type_node_id, exclude)?;
        Ok(())
    }

    /// check_compound — À quoi ça sert : les règles d'un composé écrit dans un calque, sur la base (`compound_in`, `event_in`).
    /// Exemple : `check_compound(article, fonction_def, &[(paramètre, x)])` rend `Err(Schema(RoleNotAllowed { … }))`.
    /// Ce qu'elle fait : `check_compound_rules(&self.memory, résolveur en cache, …)`, l'erreur convertie par `?`.
    pub(crate) fn check_compound(&self, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<(), TakalayaError> {
        check_compound_rules(&self.memory, &self.cached_resolver(), calque_node_id, head_node_id, parts)?;
        Ok(())
    }

    /// check_value — À quoi ça sert (D82) : la valeur d'un rôle fermé (`parmi`) doit être une de ses valeurs, sur la base.
    /// Exemple : `check_value(polarité, army)` rend `Err(Schema(ValueNotAllowed { role: polarité, value: army }))`.
    /// Ce qu'elle fait : `check_closed_value(&self.memory, résolveur en cache, …)`.
    pub(crate) fn check_value(&self, role_node_id: NodeId, value_node_id: NodeId) -> Result<(), TakalayaError> {
        check_closed_value(&self.memory, &self.cached_resolver(), role_node_id, value_node_id)?;
        Ok(())
    }

    /// check_values — Ce qu'elle fait : `check_closed_values` sur la base, pour toutes les parties d'un composé (la table lue une fois).
    pub(crate) fn check_values(&self, parts: &[(NodeId, NodeId)]) -> Result<(), TakalayaError> {
        check_closed_values(&self.memory, &self.cached_resolver(), parts)?;
        Ok(())
    }

    /// takes_closed_values — À quoi ça sert : « ce rôle a-t-il des valeurs fermées ? » : un lecteur de Cortex (ou un test) qui reçoit un
    /// texte pour la valeur d'un rôle sait s'il doit le chercher parmi les valeurs du vocabulaire ou dans les mots du texte.
    /// Exemple : `takes_closed_values(polarité)` vrai dans une base de prose ; `takes_closed_values(agent)` faux.
    /// Ce qu'elle fait : faux si la base n'a aucune règle `parmi` ; sinon la liste `values` résolue du rôle général n'est pas vide (faux
    /// si ce n'est pas un calque).
    pub fn takes_closed_values(&self, role_node_id: NodeId) -> bool {
        if !self.memory.office_table().has_closed_values() {
            return false; // aucune règle `parmi` dans la base (le cache, D86)
        }
        let general_node_id = general_role(&self.memory, role_node_id);
        is_calque(&self.memory, general_node_id) && !self.rule_cache.get(&self.memory, general_node_id).values.is_empty()
    }

    /// resolved_rules — À quoi ça sert : les règles résolues d'une entrée (D81), pour Cortex et les tests : ce que les vérifications
    /// lisent. Exemple : `resolved_rules(lambda).acceptance(décorateur)` rend `Some(au plus 0)`. Ce qu'elle fait : le cache.
    pub fn resolved_rules(&self, node_id: NodeId) -> Resolved {
        (*self.rule_cache.get(&self.memory, node_id)).clone()
    }

    /// check_container — Ce qu'elle fait : le refus commun des déclarations (D80) : `NENode` si le nœud n'existe pas, `NotASchema` s'il
    /// n'est ni un schéma ni une entrée d'un schéma (un type, un rôle).
    fn check_container(&self, container_node_id: NodeId) -> Result<(), TakalayaError> {
        if !self.memory.exists(container_node_id) {
            return Err(MemoryError::NENode.into());
        }
        if !is_schema(&self.memory, container_node_id) && !(is_calque(&self.memory, container_node_id) && is_schema_entry(&self.memory, container_node_id)) {
            return Err(TakalayaError::NotASchema(container_node_id));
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

    /// schema_entry — À quoi ça sert (D76) : l'entrée d'un calque de schéma (le schéma ou une entrée, D80) qui porte ce nom ET cette
    /// nature : `schema_entry(python, "paramètre", TYPE)` rend le type, `…, ROLE)` le rôle ; `schema_entry(asynchrone, "vrai", NOTION)`
    /// la valeur.
    /// Ce qu'elle fait : les candidats de la portée propre du calque (table du vocabulaire, `scoped_candidates`), gardé celui qui a `est→
    /// nature` — pour `NOTION`, celui qui n'est ni un type ni un rôle (une valeur).
    pub fn schema_entry(&self, container_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Option<NodeId> {
        let label_id = self.symbols.label_of(VOCABULARY, name)?;
        self.symbols
            .scoped_candidates(VOCABULARY, label_id, container_node_id)
            .into_iter()
            .find(|&node_id| has_entry_nature(&self.memory, node_id, nature_node_id))
    }

    /// schema_type — Exemple (D76) : `schema_type(python, "paramètre")` rend le type `paramètre`. Ce qu'elle fait : `schema_entry(…,
    /// TYPE)`.
    pub fn schema_type(&self, container_node_id: NodeId, name: &str) -> Option<NodeId> {
        self.schema_entry(container_node_id, name, TYPE)
    }

    /// schema_role — Exemple (D76) : `schema_role(python, "paramètre")` rend le rôle `paramètre`, un autre nœud que le type ;
    /// `schema_role(python, "argument#2")` rend le rôle de rang. Ce qu'elle fait : `schema_entry(…, ROLE)`.
    pub fn schema_role(&self, container_node_id: NodeId, name: &str) -> Option<NodeId> {
        self.schema_entry(container_node_id, name, ROLE)
    }

    /// declare_in_schema — Ce qu'elle fait : le pas commun de `declare_type`, `declare_role` et `declare_value` : l'entrée du calque de ce
    /// nom ET de cette nature (`schema_entry`) si elle existe, rendue ; sinon un nœud neuf, nature `notion` (et celle demandée, sauf pour
    /// une valeur), `dans→ calque`, le nom dans la portée du calque — en homonyme (`denote_scoped_homonym`) si une entrée d'une autre
    /// nature porte déjà ce nom (D76) ; un type et un rôle sont des calques (D80).
    fn declare_in_schema(&mut self, container_node_id: NodeId, name: &str, nature_node_id: NodeId) -> Result<NodeId, TakalayaError> {
        self.check_container(container_node_id)?;
        if name.is_empty() {
            return Err(SymbolError::EmptyName.into());
        }
        if let Some(existing_node_id) = self.schema_entry(container_node_id, name, nature_node_id) {
            return Ok(existing_node_id);
        }
        let node_id = self.ids.next();
        self.memory.touch(node_id);
        self.declare(node_id, NOTION)?;
        if nature_node_id != NOTION {
            self.declare(node_id, nature_node_id)?;
            self.declare(node_id, CALQUE)?;
        }
        self.link_fact(node_id, DANS, container_node_id)?;
        self.symbols.denote_scoped_homonym(VOCABULARY, name, container_node_id, node_id)?;
        Ok(node_id)
    }

    /// declare_type — À quoi ça sert : un type du vocabulaire d'un corpus (D67) : `fonction`, `classe`, `variable` pour Python ;
    /// `recette`, `étape` pour une recette. Un type est un calque (D80) : il range ses règles et ses valeurs.
    /// Exemple : `declare_type(python, "fonction")` rend T, le même au second appel ; `schema_type(python, "fonction")` rend T ;
    /// `declare_type(python, "paramètre")` après `declare_role(python, "paramètre")` rend un nœud neuf (D76). Refus : un nœud qui n'est
    /// ni un schéma ni une entrée (`NotASchema`).
    /// Ce qu'elle fait : `declare_in_schema(conteneur, nom, TYPE)` (9 sert de nature « est un type »).
    pub fn declare_type(&mut self, container_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        self.declare_in_schema(container_node_id, name, TYPE)
    }

    /// declare_role — À quoi ça sert : un rôle du vocabulaire d'un corpus : `paramètre`, `retour`, `cible` pour Python ; déclaré dans un
    /// type, un rôle propre à ce type (D80) : `declare_role(fonction, "asynchrone")`.
    /// Exemple : `declare_role(python, "valeur")` rend un nœud différent de la `valeur` de la prose : deux corpus, deux `valeur` ;
    /// `declare_role(python, "paramètre")` rend un autre nœud que `declare_type(python, "paramètre")` (D76).
    /// Ce qu'elle fait : `declare_in_schema(conteneur, nom, ROLE)`.
    pub fn declare_role(&mut self, container_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        self.declare_in_schema(container_node_id, name, ROLE)
    }

    /// declare_value — À quoi ça sert (D80) : une valeur propre d'une entrée, nommée dans sa portée : `vrai` et `faux` du rôle
    /// `asynchrone`, `four` et `poêle` du rôle `cuisson`. La déclaration nomme ; une règle `parmi` permet.
    /// Exemple : `declare_value(cuisson, "four")` rend V ; le même appel rend V ; `resolve_name_in("vocabulaire", "four", cuisson)` rend V.
    /// Ce qu'elle fait : `declare_in_schema(conteneur, nom, NOTION)` : une notion, pas un calque.
    pub fn declare_value(&mut self, container_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        self.declare_in_schema(container_node_id, name, NOTION)
    }

    /// adopt_in_schema — À quoi ça sert : faire entrer dans un schéma un nœud qui existe déjà, avec son id : un rôle de Cortex créé par
    /// `role("agent")` (D67 : « les ids ne bougent pas »). Un rôle ou un type adopté devient un calque (D80).
    /// Exemple : `adopt_in_schema(prose, agent)` : `agent` passe désormais dans un article de prose. Refus : un nœud déjà rangé dans un
    /// autre calque (`AlreadyInCalque`), un conteneur qui n'est ni un schéma ni une entrée (`NotASchema`).
    /// Ce qu'elle fait : `check_container` ; le nœud doit exister ; s'il est déjà dans le conteneur, rien ; s'il est ailleurs,
    /// `AlreadyInCalque` ; sinon `est→ calque` s'il est un rôle ou un type, puis `dans→ conteneur`.
    pub fn adopt_in_schema(&mut self, container_node_id: NodeId, node_id: NodeId) -> Result<(), TakalayaError> {
        self.check_container(container_node_id)?;
        if !self.memory.exists(node_id) {
            return Err(MemoryError::NENode.into());
        }
        match parent(&self.memory, node_id) {
            Some(existing_node_id) if existing_node_id == container_node_id => Ok(()),
            Some(existing_node_id) => Err(TakalayaError::AlreadyInCalque { node: node_id, calque: existing_node_id }),
            None => {
                if is_entry_nature(&self.memory, node_id) && !is_calque(&self.memory, node_id) {
                    self.declare(node_id, CALQUE)?;
                }
                self.forget_rules();
                self.link_fact(node_id, DANS, container_node_id)
            }
        }
    }

    /// import_schema — À quoi ça sert (D115) : un schéma emploie les rôles d'un autre : `schéma:réflexion` importe `schéma:exécution`, et
    /// le fait `résultat_de_test{nom_du_test, verdict, exécuteur…}` (le type et le gabarit d'exécution) s'écrit dans le calque d'une tâche
    /// sans redéclarer ses rôles. L'arête est celle de la portée (`importe→`, D65) : les noms de l'importé se résolvent aussi depuis le
    /// schéma qui importe.
    /// Exemple : avant, `compound_in(tâche, résultat_de_test, [(verdict_exécution, ok)])` rend `Schema(RoleNotAllowed)` ; après
    /// `import_schema(réflexion, exécution)`, il passe. Refus : un des deux qui n'est pas un schéma (`NotASchema`), un schéma qui
    /// s'importe lui-même (`Memory(Reflexive)`).
    /// Ce qu'elle fait : les deux sont des schémas (`is_schema`) ; `link_fact(schéma, IMPORTE, importé)` ; le cache des règles vidé.
    pub fn import_schema(&mut self, schema_node_id: NodeId, imported_schema_node_id: NodeId) -> Result<(), TakalayaError> {
        for node_id in [schema_node_id, imported_schema_node_id] {
            if !is_schema(&self.memory, node_id) {
                return Err(TakalayaError::NotASchema(node_id));
            }
        }
        self.forget_rules();
        self.link_fact(schema_node_id, IMPORTE, imported_schema_node_id)
    }

    /// inherit — À quoi ça sert (D81) : « une méthode est une fonction » : l'entrée reçoit les règles de son parent, plus les siennes.
    /// Exemple : `inherit(méthode, fonction)` : un composé de tête `méthode` accepte ce qu'accepte `fonction` ; `inherit(fonction,
    /// méthode)` ensuite rend `Cycle(fonction)`. Refus : un nœud qui n'est pas une entrée de schéma, ou deux natures différentes (un type
    /// sous un rôle) : `NotASchemaEntry` ; un nœud qui hériterait de lui-même : `Cycle`.
    /// Ce qu'elle fait : les deux sont des entrées (`is_schema_entry`) de même nature ; le parent ne doit pas déjà avoir l'entrée parmi ses
    /// ancêtres ; `link_fact(entrée, EST, parent)`.
    pub fn inherit(&mut self, entry_node_id: NodeId, parent_node_id: NodeId) -> Result<(), TakalayaError> {
        for node_id in [entry_node_id, parent_node_id] {
            if !self.memory.exists(node_id) {
                return Err(MemoryError::NENode.into());
            }
            if !is_schema_entry(&self.memory, node_id) {
                return Err(TakalayaError::NotASchemaEntry(node_id));
            }
        }
        if is_schema_type(&self.memory, entry_node_id) != is_schema_type(&self.memory, parent_node_id) {
            return Err(TakalayaError::NotASchemaEntry(parent_node_id));
        }
        if entry_node_id == parent_node_id || ancestors(&self.memory, parent_node_id).contains(&entry_node_id) {
            return Err(TakalayaError::Cycle(entry_node_id));
        }
        self.forget_rules();
        self.link_fact(entry_node_id, EST, parent_node_id)
    }

    /// rule_parts — Ce qu'elle fait : les parties d'une règle (D79) : `(sorte, S)`, puis `(cible, X)`, `(au_moins, n)`, `(au_plus, n)`,
    /// `(pour, V)` présentes, et `(dans, calque)` ; les bornes deviennent des nombres (`number`, créés s'ils manquent).
    pub(crate) fn rule_parts(&mut self, anchor_node_id: NodeId, spec: &RuleSpec) -> Result<Vec<(NodeId, NodeId)>, TakalayaError> {
        let mut parts = vec![(SORTE, spec.sort)];
        if let Some(target_node_id) = spec.target {
            parts.push((CIBLE, target_node_id));
        }
        if let Some(at_least) = spec.at_least {
            parts.push((AU_MOINS, self.number(&at_least.to_string())?));
        }
        if let Some(at_most) = spec.at_most {
            parts.push((AU_PLUS, self.number(&at_most.to_string())?));
        }
        if let Some(value_node_id) = spec.value {
            parts.push((POUR, value_node_id));
        }
        parts.push((DANS, anchor_node_id));
        Ok(parts)
    }

    /// check_rule_spec — Ce qu'elle fait : les refus d'une règle avant toute écriture (aucun id n'est alloué) : une sorte inconnue
    /// (`NotARule`), un calque d'attache inexistant ou qui n'est pas un calque, une cible ou une valeur inexistante, une règle `office`
    /// dont la cible n'est pas un office (`NotAnOffice`) ou un office visé par une autre sorte (`NotARule`), des bornes à l'envers
    /// (`BadBounds`). La lecture se fait à travers `exists` (la base, ou la pile d'une version).
    pub(crate) fn check_rule_spec(&self, exists: &dyn Fn(NodeId) -> bool, is_anchor_calque: bool, anchor_node_id: NodeId, spec: &RuleSpec) -> Result<(), TakalayaError> {
        if !is_rule_sort(spec.sort) {
            return Err(TakalayaError::NotARule(spec.sort));
        }
        if !exists(anchor_node_id) {
            return Err(MemoryError::NENode.into());
        }
        if !is_anchor_calque {
            return Err(TakalayaError::NotACalque(anchor_node_id));
        }
        if spec.target.is_some_and(|node_id| !exists(node_id)) || spec.value.is_some_and(|node_id| !exists(node_id)) {
            return Err(MemoryError::NENode.into());
        }
        if spec.sort == RENDU && (spec.value.is_none() || spec.target.is_some() || spec.at_least.is_some() || spec.at_most.is_some()) {
            return Err(SchemaError::BadTemplate { anchor: anchor_node_id, message: "une règle rendu a un gabarit (pour), ni cible ni bornes".to_string() }.into());
        }
        match (spec.sort, spec.target) {
            (OFFICE, Some(target_node_id)) if !is_office(target_node_id) => return Err(SchemaError::NotAnOffice(target_node_id).into()),
            (OFFICE, None) => return Err(SchemaError::NotAnOffice(0).into()),
            (sort, Some(target_node_id)) if sort != OFFICE && is_office(target_node_id) => return Err(TakalayaError::NotARule(sort)),
            _ => {}
        }
        if let (Some(at_least), Some(at_most)) = (spec.at_least, spec.at_most)
            && at_least > at_most
        {
            return Err(SchemaError::BadBounds { at_least, at_most }.into());
        }
        Ok(())
    }

    /// write_rule — À quoi ça sert (D79) : écrire une règle comme un nœud, rangé dans le calque du type, du rôle ou de la nature qu'elle
    /// règle. La même règle écrite deux fois est un seul nœud ; une règle retirée se réactive.
    /// Exemple : `write_rule(fonction, &RuleSpec::new(CONTIENT).target(fonction))` rend #950 = `règle{sorte: contient, cible: fonction,
    /// dans: fonction}` (aucune arête réflexive) ; le même appel rend #950 ; `write_rule(temps_de_cuisson…)` avec `.at_most(3)` écrit la
    /// borne comme le nombre « 3 ». Refus, sans rien écrire : ceux de `check_rule_spec`.
    /// Ce qu'elle fait : les refus ; les parties (`rule_parts`) ; le squelette cherché (`find`) : trouvé, son compte remis à 1 s'il était
    /// retiré ; sinon `compound(règle, parties, 1)`.
    pub fn write_rule(&mut self, anchor_node_id: NodeId, spec: &RuleSpec) -> Result<NodeId, TakalayaError> {
        let memory = &self.memory;
        self.check_rule_spec(&|node_id| memory.exists(node_id), is_calque(memory, anchor_node_id), anchor_node_id, spec)?;
        if spec.sort == RENDU {
            self.check_template_rule(&rules_in(&self.memory, anchor_node_id), anchor_node_id, spec)?;
        }
        let parts = self.rule_parts(anchor_node_id, spec)?;
        if let Some(rule_node_id) = self.find(REGLE, &parts) {
            if self.memory.compound_count(rule_node_id) == Some(0) {
                self.memory.set_count(rule_node_id, 1)?;
                self.forget_rules();
            }
            return Ok(rule_node_id);
        }
        Ok(self.compound(REGLE, &parts, 1)?.0) // `compound` vide le cache : la tête est `règle`
    }

    /// check_template_rule — À quoi ça sert (D87) : les refus propres à une règle `rendu`, avant toute écriture : le gabarit se lit et
    /// ses noms existent dans le schéma du calque (`BadTemplate`, vérifié d'abord) ; aucun autre gabarit actif dans ce calque
    /// (`TemplateTaken`).
    /// Exemple : `write_rule(renvoi, rendu «{valuer}»)` rend `BadTemplate { anchor: renvoi, message: "rôle inconnu « valuer » …" }`.
    /// Ce qu'elle fait : les règles actives du calque (lues par l'appelant : la base, ou la version) ; le nom de la notion du gabarit ;
    /// `compile_template`.
    pub(crate) fn check_template_rule(&self, active_rules: &[Rule], anchor_node_id: NodeId, spec: &RuleSpec) -> Result<(), TakalayaError> {
        let text = spec.value.and_then(|value_node_id| self.name(value_node_id)).ok_or_else(|| SchemaError::BadTemplate {
            anchor: anchor_node_id,
            message: "la notion du gabarit n'a pas de nom".to_string(),
        })?;
        self.compile_template(anchor_node_id, text).map_err(|message| SchemaError::BadTemplate { anchor: anchor_node_id, message })?;
        if let Some(other) = active_rules.iter().find(|rule| rule.spec.sort == RENDU && rule.spec.value != spec.value) {
            return Err(SchemaError::TemplateTaken { calque: anchor_node_id, rule: other.id }.into());
        }
        Ok(())
    }

    /// add_rule — À quoi ça sert : la forme courte de `write_rule` : une sorte et une cible, sans borne.
    /// Exemple : `add_rule(appel, ORDONNE, argument)`, `add_rule(fonction, VERS, expression)`, `add_rule(dossier, CONTIENT, dossier)`.
    /// Ce qu'elle fait : `write_rule(calque, &RuleSpec::new(sorte).target(cible))`.
    pub fn add_rule(&mut self, anchor_node_id: NodeId, sort_node_id: NodeId, target_node_id: NodeId) -> Result<NodeId, TakalayaError> {
        self.write_rule(anchor_node_id, &RuleSpec::new(sort_node_id).target(target_node_id))
    }

    /// rules_of — À quoi ça sert (D85) : les règles actives rangées dans un calque (sans l'héritage), par id : de quoi les lire, les
    /// compter, en retirer une.
    /// Exemple : `rules_of(fonction)` rend `[#950, …]` ; `rules_of(agent)` rend `[]`.
    /// Ce qu'elle fait : les ids de `rules_in(&self.memory, …)`.
    pub fn rules_of(&self, anchor_node_id: NodeId) -> Vec<NodeId> {
        rules_in(&self.memory, anchor_node_id).into_iter().map(|rule| rule.id).collect()
    }

    /// rule — Exemple : `rule(950)` rend `Some(Rule { anchor: fonction, spec: { sort: CONTIENT, target: Some(fonction) … }, count: 1 })`.
    /// Ce qu'elle fait : `read_rule(&self.memory, …)`.
    pub fn rule(&self, rule_node_id: NodeId) -> Option<Rule> {
        read_rule(&self.memory, rule_node_id)
    }

    /// effective_rules — Exemple : `effective_rules(méthode)` rend ses règles puis celles de `fonction` non masquées (D81). Ce qu'elle
    /// fait : `effective_rules(&self.memory, …)`.
    pub fn effective_rules(&self, node_id: NodeId) -> Vec<Rule> {
        effective_rules(&self.memory, node_id)
    }

    /// retire_rule — À quoi ça sert (D79, D85) : une règle ne vaut plus ; elle reste connue (son id, ses parties) ; la réécrire la
    /// réactive.
    /// Exemple : `retire_rule(950)` : `rules_of(fonction)` ne la rend plus, un dossier passe de nouveau dans une fonction ; `rule(950)`
    /// rend son compte 0. Refus : un nœud qui n'est pas une règle (`NotARule(nœud)`).
    /// Ce qu'elle fait : `set_count(règle, 0)`.
    pub fn retire_rule(&mut self, rule_node_id: NodeId) -> Result<(), TakalayaError> {
        if !is_rule(&self.memory, rule_node_id) {
            return Err(TakalayaError::NotARule(rule_node_id));
        }
        self.memory.set_count(rule_node_id, 0)?;
        self.forget_rules();
        Ok(())
    }

    /// modify_rule — À quoi ça sert (D85) : changer les bornes d'une règle : la règle neuve est écrite, l'ancienne retirée ; rend l'id
    /// neuf (une règle est identifiée par ce qu'elle dit, D42).
    /// Exemple : `modify_rule(r3, None, Some(4))` sur `accepte{temps_de_cuisson, au_plus: 3}` rend r4 = `…au_plus: 4` ; r3 retirée.
    /// Ce qu'elle fait : lit la règle (`NotARule` sinon) ; `write_rule` au même calque, même sorte, même cible, même valeur, bornes
    /// neuves ; si l'id diffère, `retire_rule` de l'ancienne.
    pub fn modify_rule(&mut self, rule_node_id: NodeId, at_least: Option<u32>, at_most: Option<u32>) -> Result<NodeId, TakalayaError> {
        let rule = read_rule(&self.memory, rule_node_id).ok_or(TakalayaError::NotARule(rule_node_id))?;
        let spec = RuleSpec { at_least, at_most, ..rule.spec };
        let new_rule_node_id = self.write_rule(rule.anchor, &spec)?;
        if new_rule_node_id != rule_node_id {
            self.retire_rule(rule_node_id)?;
        }
        Ok(new_rule_node_id)
    }

    /// offices — Exemple : `offices(OFFICE_NEGATION)` rend `[(r, polarité, Some(non))]` dans une base de prose. Ce qu'elle fait :
    /// `offices(&self.memory, …)`.
    pub fn offices(&self, office_node_id: NodeId) -> Vec<(NodeId, NodeId, Option<NodeId>)> {
        offices(&self.memory, office_node_id)
    }

    /// declare_office — À quoi ça sert (D83) : « dans ce corpus, ce rôle joue cet office » : la négation d'une recette, son hyperonyme.
    /// Exemple : `declare_office(statut, OFFICE_NEGATION, Some(annulée))` ; `declare_office(sorte_de, OFFICE_HYPERONYME, None)`.
    /// Ce qu'elle fait : `write_rule(rôle, &RuleSpec::new(OFFICE).target(office)` avec la valeur `pour` si elle est donnée).
    pub fn declare_office(&mut self, role_node_id: NodeId, office_node_id: NodeId, value_node_id: Option<NodeId>) -> Result<NodeId, TakalayaError> {
        let mut spec = RuleSpec::new(OFFICE).target(office_node_id);
        spec.value = value_node_id;
        self.write_rule(role_node_id, &spec)
    }

    /// missing_members — Exemple : une recette sans étape rend `[(étape, 1, 0)]`. Ce qu'elle fait : `missing_members(&self.memory, …)`.
    pub fn missing_members(&self, calque_node_id: NodeId) -> Vec<(NodeId, u32, u32)> {
        missing_members(&self.memory, &self.cached_resolver(), calque_node_id)
    }

    /// calque_schema — Exemple : `calque_schema(est_date)` rend `Some(schéma:python)` ; un calque sans schéma, rien.
    /// Ce qu'elle fait : le schéma de `schema_of(&self.memory, …)`.
    pub fn calque_schema(&self, calque_node_id: NodeId) -> Option<NodeId> {
        schema_of(&self.memory, calque_node_id).map(|(_, schema_node_id)| schema_node_id)
    }

    /// schema_members — À quoi ça sert : les types ou les rôles rangés directement dans un schéma (ou une entrée). Exemple :
    /// `schema_members(python, ROLE)` rend `[paramètre, fonction, argument, décorateur]` (par id). Ce qu'elle fait : `members(S)` gardés
    /// s'ils ont `est→ nature`.
    pub fn schema_members(&self, container_node_id: NodeId, nature_node_id: NodeId) -> Vec<NodeId> {
        members(&self.memory, container_node_id, None).into_iter().filter(|&node_id| has_nature_edge(&self.memory, node_id, nature_node_id)).collect()
    }

    /// set_calque_type — À quoi ça sert : un calque qui change de type, donc de schéma (« ce fichier n'est plus du Python, c'est une
    /// recette ») : ce qu'on y écrit ensuite suit les règles du nouveau type.
    /// Exemple : `set_calque_type(c, étape)` : `calque_type(c)` rend `étape`, `calque_schema(c)` rend `schéma:recette`. Refus : un nœud
    /// qui n'est pas un calque, un type inexistant, un type que le parent ne permet pas (`TypeNotContained`).
    /// Ce qu'elle fait : les refus (la règle `contient` du parent, le calque lui-même non compté) ; chaque arête `type→` existante est
    /// retirée des deux tables (`Memory::remove_edge`) ; `type→ nouveau`.
    pub fn set_calque_type(&mut self, calque_node_id: NodeId, type_node_id: NodeId) -> Result<(), TakalayaError> {
        self.check_calque(calque_node_id)?;
        if !self.memory.exists(type_node_id) {
            return Err(MemoryError::NENode.into());
        }
        if let Some(parent_node_id) = parent(&self.memory, calque_node_id) {
            self.check_contains(parent_node_id, type_node_id, Some(calque_node_id))?;
        }
        let nature_family = self.families().nature;
        for old_type_node_id in types_of(&self.memory, calque_node_id) {
            self.memory.remove_edge(calque_node_id, nature_family, TYPE, old_type_node_id);
        }
        self.link_fact(calque_node_id, TYPE, type_node_id)
    }

    // ════ la prose en données (D84) ════

    /// prose_ids — À quoi ça sert : les ids de la prose, lus dans la base, sans rien créer : ce que lisent `tense`, `detours`, `quantities`
    /// et les tests. Une base qui n'a jamais écrit de prose rend rien.
    /// Exemple : après `prose_schema()`, `prose_ids().unwrap().polarite` vaut `vocabulary_id("polarité")`.
    /// Ce qu'elle fait : le cache rempli par `prose()` ; sinon le schéma `schéma:prose` du vocabulaire, puis chaque nom par
    /// `vocabulary_id` (rien si l'un manque).
    pub fn prose_ids(&self) -> Option<Prose> {
        if let Some(prose) = self.prose_cache {
            return Some(prose);
        }
        let schema_node_id = self.symbols.id_in(VOCABULARY, PROSE_SCHEMA_NAME).filter(|&node_id| is_schema(&self.memory, node_id))?;
        let get = |name: &str| self.symbols.id_in(VOCABULARY, name);
        Some(Prose {
            schema: schema_node_id,
            is_a: get("is_a")?,
            polarite: get("polarité")?,
            modalite: get("modalité")?,
            temps: get("temps")?,
            aspect: get("aspect")?,
            quant: get("quant")?,
            valeur: get("valeur")?,
            cmp: get("cmp")?,
            contexte: get("contexte")?,
            tete: get("tête")?,
            attribut: get("attribut")?,
            evenement: get("événement")?,
            groupe: get("groupe")?,
            quantite: get("quantité")?,
            individu: get("individu")?,
            motif: get("motif")?,
            langue: get("langue")?,
            verbe: get("verbe")?,
            nom: get("nom")?,
            unite: get("unité")?,
            non: get("non")?,
            possible: get("possible")?,
            obligatoire: get("obligatoire")?,
            souhaitable: get("souhaitable")?,
            passe: get("passé")?,
            futur: get("futur")?,
            en_cours: get("en_cours")?,
            tous: get("tous")?,
            certains: get("certains")?,
            aucun: get("aucun")?,
            la_plupart: get("la_plupart")?,
            egal: get("=")?,
            sup: get(">")?,
            inf: get("<")?,
            environ: get("~")?,
            sup_egal: get(">=")?,
            inf_egal: get("<=")?,
            superieur: get("supérieur")?,
            inferieur: get("inférieur")?,
            axe: get("axe")?,
        })
    }

    /// prose — À quoi ça sert : les ids de la prose, `schéma:prose` créé s'il manque : ce qu'appellent les écritures de la prose
    /// (`event`, `group`, `quantity`, `event_in`) — une base « contient de la prose » dès sa première phrase.
    /// Exemple : `prose()?.verbe` ; deux appels rendent les mêmes ids.
    /// Ce qu'elle fait : `prose_ids()`, sinon `prose_schema()` puis `prose_ids()` ; le résultat gardé dans le cache.
    pub fn prose(&mut self) -> Result<Prose, TakalayaError> {
        if let Some(prose) = self.prose_cache {
            return Ok(prose);
        }
        if let Some(prose) = self.prose_ids() {
            self.prose_cache = Some(prose);
            return Ok(prose);
        }
        self.prose_schema()?;
        let prose = self.prose_ids().expect("prose_schema vient d'écrire tout le vocabulaire de la prose");
        self.prose_cache = Some(prose);
        Ok(prose)
    }

    /// vocabulary_notion — Ce qu'elle fait : un nom de la table du vocabulaire (global : `vocabulary_id` le trouve), nature `notion`,
    /// créé s'il manque — les noms de la prose y vivent, comme les rôles que Cortex crée par `role` (D84).
    fn vocabulary_notion(&mut self, name: &str) -> Result<NodeId, TakalayaError> {
        self.notion_in(VOCABULARY, name)
    }

    /// prose_schema — À quoi ça sert (D84) : le schéma de la prose, écrit comme des données : ses rôles, ses natures, ses valeurs
    /// fermées, ses règles `parmi` et `par_tête`, ses offices. Cortex y adopte ensuite ses rôles (`adopt_in_schema(prose, agent)`) et y
    /// déclare ses types (`prose_article`).
    /// Exemple : `prose_schema()` rend S, le même au second appel ; `calque_members(S, None)` contient `polarité` et `valeur` ;
    /// `rules_of(polarité)` rend `[parmi non, office négation pour non]`.
    /// Ce qu'elle fait, dans cet ordre (les ids en dépendent) : `declare_schema("schéma:prose")` ; si `polarité` y est déjà, rien
    /// d'autre ; sinon les rôles (`role`, adoptés), les natures (des types, adoptées), les valeurs (rangées dans leur rôle), les rôles de
    /// comparaison ; puis les règles : `parmi` de chaque valeur, `par_tête` (événement ← verbe, groupe ← nom, quantité ← unité), les
    /// offices (négation : polarité pour non ; hyperonyme : is_a ; supérieur, inférieur, axe ; mesure : valeur).
    pub fn prose_schema(&mut self) -> Result<NodeId, TakalayaError> {
        let schema_node_id = self.declare_schema(PROSE_SCHEMA_NAME)?;
        if let Some(polarite_node_id) = self.vocabulary_id("polarité")
            && parent(&self.memory, polarite_node_id) == Some(schema_node_id)
        {
            return Ok(schema_node_id);
        }
        for role_name in PROSE_ROLES {
            let role_node_id = self.role(role_name)?;
            self.adopt_in_schema(schema_node_id, role_node_id)?;
        }
        for nature_name in PROSE_NATURES {
            let nature_node_id = self.vocabulary_notion(nature_name)?;
            if !has_nature_edge(&self.memory, nature_node_id, TYPE) {
                self.declare(nature_node_id, TYPE)?;
            }
            self.adopt_in_schema(schema_node_id, nature_node_id)?;
        }
        for (value_name, role_name) in PROSE_VALUES {
            let value_node_id = self.vocabulary_notion(value_name)?;
            let role_node_id = self.vocabulary_id(role_name).expect("les rôles de la prose sont écrits avant leurs valeurs");
            if parent(&self.memory, value_node_id).is_none() {
                self.link_fact(value_node_id, DANS, role_node_id)?;
            }
        }
        for role_name in PROSE_COMPARISON_ROLES {
            let role_node_id = self.role(role_name)?;
            self.adopt_in_schema(schema_node_id, role_node_id)?;
        }
        for (value_name, role_name) in PROSE_VALUES {
            let (value_node_id, role_node_id) = (self.vocabulary_id(value_name).unwrap(), self.vocabulary_id(role_name).unwrap());
            self.add_rule(role_node_id, PARMI, value_node_id)?;
        }
        for (nature_name, head_nature_name) in PROSE_BY_HEAD {
            let (nature_node_id, head_nature_node_id) = (self.vocabulary_id(nature_name).unwrap(), self.vocabulary_id(head_nature_name).unwrap());
            self.add_rule(nature_node_id, PAR_TETE, head_nature_node_id)?;
        }
        let (polarite_node_id, non_node_id) = (self.vocabulary_id("polarité").unwrap(), self.vocabulary_id("non").unwrap());
        self.declare_office(polarite_node_id, OFFICE_NEGATION, Some(non_node_id))?;
        for (role_name, office_node_id) in PROSE_OFFICES {
            let role_node_id = self.vocabulary_id(role_name).unwrap();
            self.declare_office(role_node_id, office_node_id, None)?;
        }
        Ok(schema_node_id)
    }
}

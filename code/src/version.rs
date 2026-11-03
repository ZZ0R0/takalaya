//! Les versions posées sur un calque (étape 11, takalaya V3 : F10, D69) et le rendu d'un fichier par épissure (F7, D70).
//!
//! **Une version** est ce qui change : une pile de `Layer` (le type de l'étape 8, inchangé : deux mémoires creuses de deltas) gardée
//! par la façade, avec un **point d'attache** : le calque sur lequel elle est posée (ou rien : toute la base). Ses lectures sont le pli
//! (`layer::Fold`, le même code que `View`) ; ses écritures vont dans son calque ouvert et sont refusées hors du sous-arbre du calque
//! d'attache. Deux versions sont deux piles : ce qu'écrit la version posée sur `dates.py` est invisible depuis la version posée sur
//! `vers_takalaya.py`, et depuis la base.
//!
//! Trois usages, un mécanisme : la conversation (une version posée sur le calque de la conversation), la modification de code (une
//! version posée sur un fichier, rendue, testée, consolidée ou jetée), la nuit.
//!
//! **Le rendu** (`render_source`) : le texte source d'un calque fichier, où chaque nœud remplacé dans la version est remplacé par le
//! texte de son remplaçant ; tout le reste garde ses octets. `fold_into` réécrit le texte et décale les étendues.
use crate::calque::{is_calque, is_in_subtree, resolve_scoped, with_ranks, Lookup, Scoped};
use crate::render::Renderer;
use crate::layer::{consolidate_in_place_with, freeze, stack_compound, Fold, Layer, Read};
use crate::memory::{MemoryError, Skeleton};
use crate::reserved::{CALQUE, DANS, EST, KIND, OCTET, REGLE, TYPE};
use crate::schema::{check_closed_value, check_compound_rules, check_contains_rule, check_link_rules, is_rule, read_rule, resolve, RuleSpec, Resolved};
use crate::{Count, NodeId, Takalaya, TakalayaError};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// Le numéro d'une version ouverte dans une façade : rendu par `open_version`, passé à toutes les fonctions `version_*`. D112 : le plus
/// petit numéro libre (le numéro d'une version jetée est redonné).
pub type VersionId = u32;

/// D112 : le premier id de l'espace des versions à ids propres (2³¹) ; la base numérote en dessous.
pub const VERSION_IDS_BASE: NodeId = 1 << 31;
/// D112 : le nombre d'ids d'une version à ids propres (2²⁴ = 16 777 216 nœuds).
pub const VERSION_IDS_WIDTH: NodeId = 1 << 24;
/// D112 : le nombre de versions à ids propres ouvertes à la fois (127 places de 2²⁴ ids sous 2³²).
pub const VERSION_ID_SLOTS: u32 = 127;

/// is_version_local — À quoi ça sert (D112) : « cet id est-il celui d'un nœud né dans une version à ids propres ? ».
/// Exemple : `is_version_local(2_147_483_650)` vrai ; `is_version_local(501)` faux. Ce qu'elle fait : l'id est au moins 2³¹.
pub fn is_version_local(node_id: NodeId) -> bool {
    node_id >= VERSION_IDS_BASE
}

/// Les ids propres d'une version (D112) : sa place, son compteur, la fin de sa plage.
struct OwnIds {
    slot: u32,
    space: crate::ids::IdSpace,
    end: NodeId,
}

impl OwnIds {
    /// check_room — Ce qu'elle fait : `VersionIdsExhausted` si la plage est pleine (avant toute écriture qui prend un id).
    fn check_room(&self, version_id: VersionId) -> Result<(), TakalayaError> {
        if self.space.allocated() < self.end { Ok(()) } else { Err(TakalayaError::VersionIdsExhausted(version_id)) }
    }
}

/// Une version (D69) : une pile de calques de deltas, posée sur un calque. Chaque calque de la pile garde ses remplacements (ancien
/// nœud → nouveau nœud, pour le rendu) : `rewind_version` jette l'ouvert ET ses remplacements.
pub struct Version {
    /// Le point d'attache : la version ne modifie que le sous-arbre de ce calque ; `None` : toute la base.
    calque: Option<NodeId>,
    /// Les calques gelés, du plus ancien au plus récent (`commit_version`).
    frozen: Vec<Arc<Layer>>,
    /// Les remplacements de chaque calque gelé, dans le même ordre.
    frozen_replaced: Vec<FxHashMap<NodeId, NodeId>>,
    /// Le calque ouvert : le seul où l'on écrit.
    open: Layer,
    /// Les remplacements de l'ouvert.
    open_replaced: FxHashMap<NodeId, NodeId>,
    /// Les textes donnés par Cortex aux nœuds neufs de chaque calque gelé (D74 : une occurrence écrite dans la version n'a ni nom ni
    /// étendue avant `fold_into`), dans l'ordre de `frozen`.
    frozen_texts: Vec<FxHashMap<NodeId, Box<str>>>,
    /// Les textes de l'ouvert.
    open_texts: FxHashMap<NodeId, Box<str>>,
    /// D78 : les parents reconstruits par chaque calque gelé (ancien parent → parent neuf, dans l'ordre de reconstruction), pour que
    /// `fold_into` donne au parent neuf l'étendue de l'ancien.
    frozen_rebuilt: Vec<Vec<(NodeId, NodeId)>>,
    /// Les parents reconstruits de l'ouvert.
    open_rebuilt: Vec<(NodeId, NodeId)>,
    /// D89 : les nœuds dont la version a écrit une arête sortante (un lien ajouté, retiré, remplacé), par calque gelé, puis l'ouvert :
    /// les candidats à la réécriture au plus près (un calque dont un lien de structure a changé).
    frozen_touched: Vec<FxHashSet<NodeId>>,
    open_touched: FxHashSet<NodeId>,
    /// D91 : les calques créés dans la version (calque, parent, nom), par calque gelé, puis l'ouvert ; le nom est dénoté dans la portée
    /// du parent à `fold_into` (la portée n'est pas versionnée).
    frozen_calques: Vec<Vec<(NodeId, NodeId, String)>>,
    open_calques: Vec<(NodeId, NodeId, String)>,
    /// D108 : les noms écrits ou retirés dans une portée par la version (une variable neuve, un calque déplacé), par calque gelé, puis
    /// l'ouvert, dans l'ordre ; lus par `version_resolve_name`, écrits dans la portée à `fold_into`.
    frozen_names: Vec<Vec<NameChange>>,
    open_names: Vec<NameChange>,
    /// D112 : les ids propres de la version (rien : ses nœuds prennent les ids de la base, comme avant).
    own_ids: Option<OwnIds>,
    /// D117 : vrai dès que la version a écrit quelque chose qui peut changer une résolution de règles (une règle écrite, réactivée ou
    /// retirée, un fait de la famille nature depuis un nœud de la base : un héritage, un calque rangé ailleurs). Tant qu'il est faux,
    /// les règles d'un nœud de la base lues à travers la version sont celles de la base : le cache de la façade les sert.
    rules_written: bool,
    /// D147 : les vecteurs d'activation posés par la version (par étape gelée, puis l'ouvert).
    pub(crate) vectors: crate::vectors::VersionVectors,
}

/// Un nom écrit (`add`) ou retiré dans la portée d'un calque par une version (D108).
#[derive(Clone, Debug)]
struct NameChange {
    scope: NodeId,
    name: String,
    node: NodeId,
    add: bool,
    /// D123 : le nom écrit devient le nom du nœud (un calque renommé : `name` rend le neuf après `fold_into`).
    primary: bool,
}

/// Ce que le rendu lit d'une version (D89) : ses remplacements (le plus récent gagne), ses textes, ses parents reconstruits (D78),
/// les nœuds touchés.
pub(crate) struct RenderData {
    pub(crate) replacements: FxHashMap<NodeId, NodeId>,
    pub(crate) texts: FxHashMap<NodeId, Box<str>>,
    pub(crate) rebuilt: Vec<(NodeId, NodeId)>,
    pub(crate) touched: FxHashSet<NodeId>,
}

impl Takalaya {
    // ════ ouvrir, lire ════

    /// open_version — À quoi ça sert : ouvrir une version posée sur un calque (ou sur toute la base) : « fais accepter `d:1899` à
    /// `est_date` » ouvre une version sur `dates.py` ; « Actually she was called Paule » écrit dans une version posée sur le calque de
    /// la conversation.
    /// Exemple : `open_version(Some(dates))` rend 0, puis `open_version(None)` rend 1 ; après `drop_version(0)`, l'ouverture suivante
    /// rend 0 (D112). Refus : un calque qui n'en est pas un (`NotACalque`), un nœud inexistant (`Memory(NENode)`).
    /// Ce qu'elle fait : `open_version_with(calque, false)` : les nœuds de la version prennent les ids de la base (ils les gardent après
    /// `fold_into`).
    pub fn open_version(&mut self, calque_node_id: Option<NodeId>) -> Result<VersionId, TakalayaError> {
        self.open_version_with(calque_node_id, false)
    }

    /// open_version_with — À quoi ça sert (D112) : ouvrir une version dont les nœuds neufs ont des ids PROPRES, qui ne dépendent que de
    /// ce que la version écrit : la même tâche de réflexion jouée seule ou après cent autres dans le même processus crée les mêmes ids
    /// (#2147483650, #2147483651…), sans recharger la base (0,6 s par tâche pour `poc/`). La base ne prête rien à la version : ni ids ni
    /// compteur ; une version jetée rend sa place. `fold_into` les renumérote dans la base (`fold_into_ids` rend la table).
    /// Exemple : `open_version_with(Some(projet), true)` rend 1 (la version de la tâche a pris 0) ; son premier nœud neuf est
    /// 2³¹ + 1·2²⁴ ; `drop_version(1)` puis la même ouverture : le même numéro, les mêmes ids. Refus : ceux d'`open_version`, et plus de
    /// 127 versions à ids propres ouvertes (`NoIdSlot`).
    /// Ce qu'elle fait : `check_calque` si un calque est donné ; le plus petit numéro de version libre ; avec `own_ids`, la plus petite
    /// place libre `k` (parmi 127) et un compteur qui part de 2³¹ + k·2²⁴ ; une `Version` vide (un ouvert de la disposition de la base)
    /// rangée sous ce numéro ; rend ce numéro.
    pub fn open_version_with(&mut self, calque_node_id: Option<NodeId>, own_ids: bool) -> Result<VersionId, TakalayaError> {
        if let Some(calque_node_id) = calque_node_id {
            self.check_calque(calque_node_id)?;
        }
        let version_id = (0..).find(|candidate| !self.versions.contains_key(candidate)).expect("un numéro libre");
        let own_ids = if own_ids {
            let taken: FxHashSet<u32> = self.versions.values().filter_map(|version| version.own_ids.as_ref().map(|own| own.slot)).collect();
            let slot = (0..VERSION_ID_SLOTS).find(|slot| !taken.contains(slot)).ok_or(TakalayaError::NoIdSlot(VERSION_ID_SLOTS))?;
            let start = VERSION_IDS_BASE + slot * VERSION_IDS_WIDTH;
            Some(OwnIds { slot, space: crate::ids::IdSpace::starting_at(start), end: start + VERSION_IDS_WIDTH })
        } else {
            None
        };
        let open = Layer::new(self.memory.layout());
        self.versions.insert(
            version_id,
            Version {
                calque: calque_node_id,
                frozen: Vec::new(),
                frozen_replaced: Vec::new(),
                open,
                open_replaced: FxHashMap::default(),
                frozen_texts: Vec::new(),
                open_texts: FxHashMap::default(),
                frozen_rebuilt: Vec::new(),
                open_rebuilt: Vec::new(),
                frozen_touched: Vec::new(),
                open_touched: FxHashSet::default(),
                frozen_calques: Vec::new(),
                open_calques: Vec::new(),
                frozen_names: Vec::new(),
                open_names: Vec::new(),
                own_ids,
                rules_written: false,
                vectors: crate::vectors::VersionVectors::default(),
            },
        );
        Ok(version_id)
    }

    /// version_has_own_ids — Ce qu'elle fait (D112) : vrai si la version a été ouverte avec des ids propres.
    pub fn version_has_own_ids(&self, version_id: VersionId) -> Result<bool, TakalayaError> {
        Ok(self.version(version_id)?.own_ids.is_some())
    }

    /// version_next_id — Ce qu'elle fait (D112) : l'id d'un nœud créé dans la version (un calque, l'octet de naissance d'une
    /// occurrence) : de son compteur propre, ou de la base ; `VersionIdsExhausted` si sa plage est pleine.
    fn version_next_id(&self, version_id: VersionId) -> Result<NodeId, TakalayaError> {
        match &self.version(version_id)?.own_ids {
            Some(own) => {
                own.check_room(version_id)?;
                Ok(own.space.next())
            }
            None => Ok(self.ids.next()),
        }
    }

    /// version_check_value — Ce qu'elle fait (D82) : les valeurs fermées (`parmi`) lues à travers la version : une règle `parmi` écrite
    /// dans la version ne vaut que pour elle.
    fn version_check_value(&self, version_id: VersionId, role_node_id: NodeId, value_node_id: NodeId) -> Result<(), TakalayaError> {
        if !self.version(version_id)?.rules_written && !self.memory.office_table().has_closed_values() {
            return Ok(()); // D117 : aucune règle `parmi` dans la base, aucune règle écrite dans la version (la table de la base, en cache)
        }
        let reader = self.version_reader(version_id)?;
        check_closed_value(&reader, &self.version_resolver(version_id, &reader)?, role_node_id, value_node_id)?;
        Ok(())
    }

    /// version_check_link — Ce qu'elle fait (D114) : les valeurs fermées, puis les règles du schéma d'un lien (`check_link_rules`), lues à
    /// travers la version ; un nœud inexistant est laissé au refus `NENode` de `version_link`.
    fn version_check_link(&self, version_id: VersionId, edge: (NodeId, NodeId, NodeId)) -> Result<(), TakalayaError> {
        let (source_node_id, role_node_id, target_node_id) = edge;
        let reader = self.version_reader(version_id)?;
        let resolver = self.version_resolver(version_id, &reader)?;
        if self.version(version_id)?.rules_written || self.memory.office_table().has_closed_values() {
            check_closed_value(&reader, &resolver, role_node_id, target_node_id)?; // D117 : sans règle `parmi` nulle part, rien à lire
        }
        if reader.exists(source_node_id) && reader.exists(target_node_id) {
            check_link_rules(&reader, &resolver, source_node_id, role_node_id, target_node_id)?;
        }
        Ok(())
    }

    /// version_resolver — À quoi ça sert (D117) : le résolveur des règles à travers une version, servi par le cache de la façade quand
    /// la version n'a rien écrit qui change une résolution : les 74 822 `version_occurrence_in` du jeu de modifications git relisaient
    /// chacune les règles de sa tête et de chaque rôle à travers le pli (62 µs par appel, contre 4,3 µs pour `occurrence_in` sur la base).
    /// Exemple : une version qui ajoute `strict` à `est_date` (des occurrences, des liens comptés, un calque neuf) : `resolver(appel)` est
    /// lu dans le cache de la base ; après `version_write_rule`, il est recalculé à travers la version, à chaque appel.
    /// Ce qu'elle fait : si `rules_written` est faux et que le nœud existe dans la base, `rule_cache.get` ; sinon `resolve` sur le pli
    /// (un nœud né dans la version — un calque neuf — n'a pas de règles dans la base : son chemin passe par la version).
    pub(crate) fn version_resolver<'r>(&'r self, version_id: VersionId, reader: &'r Fold<'r>) -> Result<impl Fn(NodeId) -> Arc<Resolved> + 'r, TakalayaError> {
        let rules_written = self.version(version_id)?.rules_written;
        Ok(move |node_id: NodeId| {
            if !rules_written && self.memory.exists(node_id) {
                self.rule_cache.get(&self.memory, node_id)
            } else {
                Arc::new(resolve(reader, node_id))
            }
        })
    }

    /// note_rule_write — Ce qu'elle fait (D117) : lève `rules_written` si une arête écrite dans la version peut changer une résolution :
    /// la tête `règle` d'un composé (une règle écrite, réactivée, retirée), ou un fait de la famille nature depuis un nœud de la base
    /// (`est→` d'une entrée, `dans→` d'un calque déplacé, `type→`). Une occurrence, un lien compté, un calque neuf ne la lèvent pas.
    fn note_rule_write(&mut self, version_id: VersionId, family: u8, edge: (NodeId, NodeId, NodeId)) {
        let (source_node_id, role_node_id, target_node_id) = edge;
        let touches = (role_node_id == KIND && target_node_id == REGLE) || (family == self.families().nature && self.memory.exists(source_node_id));
        if touches && let Some(version) = self.versions.get_mut(&version_id) {
            version.rules_written = true;
        }
    }

    /// note_compound_write — Ce qu'elle fait (D117) : lève `rules_written` pour un composé de tête `règle` écrit ou recompté dans la
    /// version.
    fn note_compound_write(&mut self, version_id: VersionId, head_node_id: NodeId) {
        if head_node_id == REGLE && let Some(version) = self.versions.get_mut(&version_id) {
            version.rules_written = true;
        }
    }

    /// version — Ce qu'elle fait : la version de ce numéro, ou `NoVersion(numéro)`.
    fn version(&self, version_id: VersionId) -> Result<&Version, TakalayaError> {
        self.versions.get(&version_id).ok_or(TakalayaError::NoVersion(version_id))
    }

    /// version_reader — À quoi ça sert : tout ce qu'on lit à travers une version : le pli de sa pile sur la base, qui implémente le
    /// trait `Read` (`weight`, `parts`, `matching`…, et les lectures génériques de `calque.rs` et `schema.rs`).
    /// Exemple : `version_reader(v)?.weight(guitare, assoc, corde)` rend 12 403 sur l'exemple guitare.
    /// Ce qu'elle fait : `Fold::new(&self.memory, &version.frozen, Some(&version.open))`.
    pub fn version_reader(&self, version_id: VersionId) -> Result<Fold<'_>, TakalayaError> {
        let version = self.version(version_id)?;
        Ok(Fold::new(&self.memory, &version.frozen, Some(&version.open)))
    }

    /// version_calque — Exemple : `version_calque(v)` rend `Some(dates)`. Ce qu'elle fait : le point d'attache de la version.
    pub fn version_calque(&self, version_id: VersionId) -> Result<Option<NodeId>, TakalayaError> {
        Ok(self.version(version_id)?.calque)
    }

    /// check_version_node — À quoi ça sert : le refus des écritures hors du sous-arbre (D69). Un nœud est dans le sous-arbre de la
    /// version s'il y est rangé (`is_in_subtree`, lu à travers la version), ou s'il a une étendue dans un fichier du sous-arbre (un
    /// littéral du texte de `dates.py`).
    /// Exemple : sur une version posée sur `dates.py`, `est_date` passe, le littéral de `FORME_DATE` passe, `ecrire_operation` (dans
    /// `vers_takalaya.py`) rend `OutsideVersion { calque: dates, node: ecrire_operation }` ; sur une version posée sur rien, tout passe.
    /// Ce qu'elle fait : rien à vérifier sans point d'attache ; sinon les deux règles ci-dessus.
    fn check_version_node(&self, version_id: VersionId, node_id: NodeId) -> Result<(), TakalayaError> {
        let Some(calque_node_id) = self.version(version_id)?.calque else {
            return Ok(());
        };
        let reader = self.version_reader(version_id)?;
        let in_subtree = is_in_subtree(&reader, node_id, calque_node_id)
            || self.memory.span(node_id).is_some_and(|(file_node_id, _, _)| is_in_subtree(&reader, file_node_id, calque_node_id));
        if in_subtree { Ok(()) } else { Err(TakalayaError::OutsideVersion { calque: calque_node_id, node: node_id }) }
    }

    /// check_version_exists — Ce qu'elle fait : `Memory(NENode)` si un des nœuds n'existe nulle part dans la pile de la version.
    fn check_version_exists(&self, version_id: VersionId, node_ids: &[NodeId]) -> Result<(), TakalayaError> {
        let reader = self.version_reader(version_id)?;
        if node_ids.iter().all(|&node_id| reader.exists(node_id)) { Ok(()) } else { Err(MemoryError::NENode.into()) }
    }

    // ════ écrire dans une version ════

    /// version_link — Ce qu'elle fait : le pas commun des écritures d'arêtes : les nœuds existent, la source est dans le sous-arbre ;
    /// les trois nœuds existent dans l'ouvert (un calque est creux, D52.1), puis `link` (dans `adds`) ou `set` (dans `sets`).
    fn version_link(&mut self, version_id: VersionId, family: u8, as_set: bool, edge: (NodeId, NodeId, NodeId), count: Count) -> Result<(), TakalayaError> {
        let (source_node_id, role_node_id, target_node_id) = edge;
        self.check_version_exists(version_id, &[source_node_id, role_node_id, target_node_id])?;
        self.check_version_node(version_id, source_node_id)?;
        self.note_rule_write(version_id, family, edge);
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_touched.insert(source_node_id);
        let delta_memory = if as_set { &mut version.open.sets } else { &mut version.open.adds };
        for node_id in [source_node_id, role_node_id, target_node_id] {
            delta_memory.touch(node_id);
        }
        if as_set {
            delta_memory.set(source_node_id, family, role_node_id, target_node_id, count)?;
            // un compte exact (D107) : l'ajout que l'ouvert portait déjà sur cette arête est ramené à 0 (`version_accumulate` puis
            // `version_set(…, 0)` dans la même étape : l'arête vaut 0, comme `version_put`)
            if version.open.adds.weight(source_node_id, family, role_node_id, target_node_id).is_some() {
                version.open.adds.set(source_node_id, family, role_node_id, target_node_id, 0)?;
            }
        } else {
            delta_memory.link(source_node_id, family, role_node_id, target_node_id, count)?;
        }
        Ok(())
    }

    /// version_accumulate — À quoi ça sert : `accumulate` dans une version : `+count` sur `source →rôle→ cible` du profil, vu par la
    /// version seulement.
    /// Exemple : l'exemple guitare : `version_accumulate(v, guitare, ASSOC, corde, 3)` ; la base garde 12 400, la version lit 12 403.
    /// Refus : ceux d'`accumulate` (`Schema(ValueNotAllowed)`, `Reflexive`, `NENode`), une source hors du sous-arbre (`OutsideVersion`),
    /// et les règles du schéma d'un lien (D114 : `Schema(RoleNotAccepted)`, `Schema(WrongTarget)`, `Schema(RankRequired)`,
    /// `Schema(TooMany)`…), rien n'étant écrit.
    /// Ce qu'elle fait : `version_check_link` (les valeurs fermées et les règles, telles que la version les voit), puis `version_link`
    /// dans la famille comptée, en ajout.
    pub fn version_accumulate(&mut self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        self.version_check_link(version_id, (source_node_id, role_node_id, target_node_id))?;
        let stats_family = self.families().stats;
        self.version_link(version_id, stats_family, false, (source_node_id, role_node_id, target_node_id), count)
    }

    /// version_set — À quoi ça sert : `replace` dans une version : un compte exact, qui masque tout ce qui est en dessous — et ce que
    /// l'étape ouverte avait déjà ajouté sur cette arête (D107 : lier puis délier dans la même étape ne laisse rien).
    /// Exemple : `version_set(v, guitare, ASSOC, luthier, 0)` : la version lit 0, même si un calque plus ancien ajoutait 2.
    /// Ce qu'elle fait : un compte positif pose un lien : `version_check_link` (D114) ; un compte 0 le retire : `version_check_value`
    /// seule (délier ne viole aucune règle d'acceptation) ; puis `version_link` dans la famille comptée, en remplacement.
    pub fn version_set(&mut self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        if count > 0 {
            self.version_check_link(version_id, (source_node_id, role_node_id, target_node_id))?;
        } else {
            self.version_check_value(version_id, role_node_id, target_node_id)?;
        }
        let stats_family = self.families().stats;
        self.version_link(version_id, stats_family, true, (source_node_id, role_node_id, target_node_id), count)
    }

    /// version_fact — À quoi ça sert : un fait de la famille nature dans une version : `dans→`, `type→`, une règle d'un schéma (T11.15 :
    /// un schéma modifié dans une version ne change ce qui est accepté que dans cette version).
    /// Exemple : `version_fact(v, décorateur, DANS, schéma:python)` : à travers `v`, `décorateur` est un rôle de Python.
    /// Ce qu'elle fait : rien si la version voit déjà ce fait ; sinon `version_link` dans la famille nature, en ajout, compte 1.
    pub fn version_fact(&mut self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), TakalayaError> {
        let nature_family = self.families().nature;
        let already = self
            .version_reader(version_id)?
            .links_of_family(source_node_id, nature_family, role_node_id)
            .iter()
            .any(|&(existing_node_id, _)| existing_node_id == target_node_id);
        if already {
            return Ok(());
        }
        self.version_link(version_id, nature_family, false, (source_node_id, role_node_id, target_node_id), 1)
    }

    /// version_compound_in — À quoi ça sert : `compound_in` dans une version : un composé ancré dans un calque du sous-arbre, vérifié
    /// par les règles du schéma telles que la version les voit.
    /// Exemple : dans la version de la conversation, `version_compound_in(v, conversation, mother, &[(of, jeunet), (is, paule)], 1)`
    /// rend (#c1, vrai) : la version voit Paule et Paulette, la base Paulette seule. Refus, sans rien écrire : un calque hors du
    /// sous-arbre (`OutsideVersion`), qui n'en est pas un (`NotACalque`), une règle violée (`Schema(…)`), une valeur hors du
    /// vocabulaire (`NotInVocabulary`), un nœud inexistant (`Memory(NENode)`).
    /// Ce qu'elle fait : 1. les refus, lus à travers la version ; 2. les parties plus `(DANS, calque)`, le squelette ; 3.
    /// `stack_compound` sur la base, les gelés et l'ouvert de la version (un id de l'`IdSpace` de la façade s'il est neuf).
    pub fn version_compound_in(&mut self, version_id: VersionId, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
        let mut anchored_parts = parts.to_vec();
        anchored_parts.push((DANS, calque_node_id));
        let skeleton = Skeleton::canonical(&self.memory.layout(), head_node_id, &anchored_parts);
        {
            let reader = self.version_reader(version_id)?;
            if !reader.exists(calque_node_id) {
                return Err(MemoryError::NENode.into());
            }
            if !is_calque(&reader, calque_node_id) {
                return Err(TakalayaError::NotACalque(calque_node_id));
            }
            if let Some(version_calque_node_id) = self.version(version_id)?.calque
                && !is_in_subtree(&reader, calque_node_id, version_calque_node_id)
            {
                return Err(TakalayaError::OutsideVersion { calque: version_calque_node_id, node: calque_node_id });
            }
            check_compound_rules(&reader, &self.version_resolver(version_id, &reader)?, calque_node_id, head_node_id, parts)?;
            // D159 : une partie peut viser un nœud né dans une AUTRE version ouverte (une note de la tâche sur un appel neuf de la version du
            // code) ; sa vie se relit ensuite par `version_parts_alive`
            if skeleton.0.iter().any(|key| !self.node_alive(version_id, &reader, key.node) || !reader.exists(key.role())) {
                return Err(MemoryError::NENode.into());
            }
        }
        for &(role_node_id, part_node_id) in parts {
            self.version_check_value(version_id, role_node_id, part_node_id)?;
        }
        self.note_compound_write(version_id, head_node_id);
        let Takalaya { memory, versions, ids, .. } = self;
        let version = versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        let id_space = match &version.own_ids {
            Some(own) => {
                own.check_room(version_id)?;
                &own.space
            }
            None => &*ids,
        };
        Ok(stack_compound(memory, &version.frozen, &mut version.open, id_space, skeleton, count)?)
    }

    // ════ les règles dans une version (D85) ════

    /// version_write_rule — À quoi ça sert (D85) : écrire une règle dans une version : elle ne vaut que dans la version (la base, les
    /// autres versions ne la voient pas) ; `rewind_version` l'oublie, `fold_into` la verse dans la base.
    /// Exemple : `version_write_rule(v, recette, &RuleSpec::new(CONTIENT).target(note))` : à travers `v`, une recette contient des
    /// notes ; dans la base, non. Refus : ceux de `write_rule`, lus à travers la version, et un calque hors du sous-arbre de la version
    /// (`OutsideVersion`).
    /// Ce qu'elle fait : les refus de la règle (à travers la version) ; ses parties (les nombres d'une borne sont des notions de la base,
    /// créées s'il le faut, comme `number`) ; le squelette cherché dans la pile : trouvé et retiré dans la version, son compte remis à 1
    /// dans la version ; trouvé et actif, rien ; sinon `version_compound_in(calque, règle, parties)`.
    pub fn version_write_rule(&mut self, version_id: VersionId, anchor_node_id: NodeId, spec: &RuleSpec) -> Result<NodeId, TakalayaError> {
        {
            let reader = self.version_reader(version_id)?;
            self.check_rule_spec(&|node_id| reader.exists(node_id), is_calque(&reader, anchor_node_id), anchor_node_id, spec)?;
            if spec.sort == crate::reserved::RENDU {
                self.check_template_rule(&crate::schema::rules_in(&reader, anchor_node_id), anchor_node_id, spec)?;
            }
        }
        let mut parts = self.rule_parts(anchor_node_id, spec)?;
        let found_node_id = self.version_reader(version_id)?.find(&Skeleton::canonical(&self.memory.layout(), REGLE, &parts));
        if let Some(rule_node_id) = found_node_id {
            if self.version_reader(version_id)?.compound_count(rule_node_id) == Some(0) {
                self.check_version_node(version_id, rule_node_id)?;
                self.version_put(version_id, self.families().structure, (rule_node_id, KIND, REGLE), 1)?;
            }
            return Ok(rule_node_id);
        }
        parts.retain(|&(role_node_id, _)| role_node_id != DANS);
        Ok(self.version_compound_in(version_id, anchor_node_id, REGLE, &parts, 1)?.0)
    }

    /// version_retire_rule — À quoi ça sert (D85) : une règle ne vaut plus, dans la version seulement.
    /// Exemple : `version_retire_rule(v, r)` : à travers `v`, `rules_of` ne la rend plus ; la base la garde active. Refus : un nœud qui
    /// n'est pas une règle (`NotARule`), une règle hors du sous-arbre de la version (`OutsideVersion`).
    /// Ce qu'elle fait : le compte de la règle posé à 0 dans l'ouvert (`version_put` sur l'arête de tête).
    pub fn version_retire_rule(&mut self, version_id: VersionId, rule_node_id: NodeId) -> Result<(), TakalayaError> {
        if !is_rule(&self.version_reader(version_id)?, rule_node_id) {
            return Err(TakalayaError::NotARule(rule_node_id));
        }
        self.check_version_node(version_id, rule_node_id)?;
        let structure_family = self.families().structure;
        self.version_put(version_id, structure_family, (rule_node_id, KIND, REGLE), 0)
    }

    /// version_modify_rule — À quoi ça sert (D85) : changer les bornes d'une règle dans la version : la neuve écrite, l'ancienne retirée,
    /// à travers la version seulement.
    /// Exemple : `version_modify_rule(v, r3, None, Some(4))` : à travers `v`, une recette a au plus 4 temps de cuisson ; la base, 3.
    /// Ce qu'elle fait : lit la règle à travers la version ; `version_write_rule` aux nouvelles bornes ; `version_retire_rule` de l'ancienne
    /// si l'id diffère ; rend l'id neuf.
    pub fn version_modify_rule(&mut self, version_id: VersionId, rule_node_id: NodeId, at_least: Option<u32>, at_most: Option<u32>) -> Result<NodeId, TakalayaError> {
        let rule = read_rule(&self.version_reader(version_id)?, rule_node_id).ok_or(TakalayaError::NotARule(rule_node_id))?;
        let new_rule_node_id = self.version_write_rule(version_id, rule.anchor, &RuleSpec { at_least, at_most, ..rule.spec })?;
        if new_rule_node_id != rule_node_id {
            self.version_retire_rule(version_id, rule_node_id)?;
        }
        Ok(new_rule_node_id)
    }

    /// version_rules_of — Exemple : `version_rules_of(v, recette)` rend les règles actives vues par la version. Ce qu'elle fait :
    /// `schema::rules_in` à travers la version.
    pub fn version_rules_of(&self, version_id: VersionId, anchor_node_id: NodeId) -> Result<Vec<NodeId>, TakalayaError> {
        Ok(crate::schema::rules_in(&self.version_reader(version_id)?, anchor_node_id).into_iter().map(|rule| rule.id).collect())
    }

    /// version_replace — À quoi ça sert : modifier un nœud dans une version (F7) : « à la place de `ancien`, écrire le texte de
    /// `nouveau` », et garder l'arbre égal au texte (D78) : les composés qui contenaient l'ancien sont reconstruits avec le nouveau,
    /// jusqu'au calque. Tout vit dans le calque ouvert : `rewind_version` l'oublie.
    /// Exemple : `version_replace(v, motif1, motif2)` où `name(motif2) = r"d:\d{4}"` : `render_source(dates, Some(v))` ne change que
    /// les octets du motif. Renommer la lecture `n` (octet 4206) de `return n is not None and 1000 <= n <= 2100` en `nombre` : la
    /// comparaison `1000 <= n <= 2100` est reconstruite avec `nombre` en `comparé#1` (un composé neuf, même octet), puis le `and` qui la
    /// contient, puis le `return` ; le lien `corps#2` de `est_annee` vise le `return` neuf. Refus : un nœud inexistant (`Memory(NENode)`),
    /// un ancien nœud hors du sous-arbre (`OutsideVersion`), une règle du schéma violée par le premier parent reconstruit (`Schema`,
    /// rien n'est écrit).
    /// Ce qu'elle fait : les refus ; `open_replaced.insert(ancien, nouveau)` ; `rebuild_after_replacement` (D78).
    pub fn version_replace(&mut self, version_id: VersionId, old_node_id: NodeId, new_node_id: NodeId) -> Result<(), TakalayaError> {
        self.check_version_exists(version_id, &[old_node_id, new_node_id])?;
        self.check_version_node(version_id, old_node_id)?;
        self.check_rebuild(version_id, old_node_id, new_node_id)?;
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_replaced.insert(old_node_id, new_node_id);
        self.rebuild_after_replacement(version_id, old_node_id, new_node_id)
    }

    /// version_span — À quoi ça sert (D78) : l'étendue d'un nœud telle que la version la voit, dans le texte de la base : la sienne, ou
    /// pour un parent reconstruit dans la version, celle du parent qu'il remplace, pour un remplaçant (`version_replace`), celle du nœud
    /// qu'il remplace (le plus récent d'abord). Le texte d'un remplaçant se lit par `render_source` : l'étendue dit où il est écrit.
    /// Exemple : le `return` reconstruit par le renommage de `n` a l'étendue du `return` d'origine, (dates, 4193, 4239).
    /// Ce qu'elle fait : `Memory::span` ; sinon, l'ancien parent de ce nœud dans les listes de reconstruction (ouvert, puis gelés du plus
    /// récent au plus ancien), ou l'ancien nœud dont il est le remplaçant, et son étendue (récursif, borné à 64 pas).
    pub fn version_span(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<(NodeId, u32, u32)>, TakalayaError> {
        let version = self.version(version_id)?;
        let mut current_node_id = node_id;
        for _ in 0..64 {
            if let Some(span) = self.memory.span(current_node_id) {
                return Ok(Some(span));
            }
            let origin = version
                .open_rebuilt
                .iter()
                .rev()
                .chain(version.frozen_rebuilt.iter().rev().flat_map(|pairs| pairs.iter().rev()))
                .find(|&&(_, rebuilt_node_id)| rebuilt_node_id == current_node_id)
                .map(|&(old_node_id, _)| old_node_id)
                .or_else(|| {
                    std::iter::once(&version.open_replaced)
                        .chain(version.frozen_replaced.iter().rev())
                        .find_map(|replaced| replaced.iter().find(|&(_, &new_node_id)| new_node_id == current_node_id).map(|(&old_node_id, _)| old_node_id))
                });
            match origin {
                Some(old_node_id) => current_node_id = old_node_id,
                None => return Ok(None),
            }
        }
        Ok(None)
    }

    /// enclosing_parents — Ce qu'elle fait (D78) : les composés vivants de la version (compte > 0) qui ont ce nœud en partie (tout rôle
    /// sauf la tête, l'ancrage `dans` et l'octet) ET dont l'étendue englobe la sienne dans le même fichier : les parents de l'arbre du
    /// texte. Un nœud sans étendue n'en a pas (une notion partagée, `«n»`, est une partie de milliers de composés : seuls ceux qui
    /// l'entourent dans le texte sont ses parents) ; triés par id.
    fn enclosing_parents(&self, version_id: VersionId, node_id: NodeId) -> Result<Vec<NodeId>, TakalayaError> {
        let Some((file_node_id, start, end)) = self.version_span(version_id, node_id)? else { return Ok(Vec::new()) };
        let reader = self.version_reader(version_id)?;
        let layout = self.memory.layout();
        let mut parent_node_ids: Vec<NodeId> = reader
            .merged_in(node_id)
            .into_iter()
            .filter(|(key, _)| key.family() == layout.families.structure && ![layout.kind, DANS, OCTET].contains(&key.role()))
            .map(|(key, _)| key.node)
            .collect();
        parent_node_ids.sort_unstable();
        parent_node_ids.dedup();
        let mut kept = Vec::new();
        for parent_node_id in parent_node_ids {
            if reader.compound_count(parent_node_id).unwrap_or(0) == 0 {
                continue;
            }
            if let Some((parent_file_node_id, parent_start, parent_end)) = self.version_span(version_id, parent_node_id)?
                && parent_file_node_id == file_node_id
                && parent_start <= start
                && parent_end >= end
            {
                kept.push(parent_node_id);
            }
        }
        Ok(kept)
    }

    /// check_rebuild — Ce qu'elle fait (D78) : avant d'écrire quoi que ce soit, les règles du schéma pour chaque parent direct de
    /// l'ancien nœud, ses parties lues avec le nouveau à sa place (`check_compound_rules` à travers la version). Plus haut, rien à
    /// vérifier : un parent reconstruit a la même tête et le même type que l'ancien, ses parents restent valides.
    fn check_rebuild(&self, version_id: VersionId, old_node_id: NodeId, new_node_id: NodeId) -> Result<(), TakalayaError> {
        let parent_node_ids = self.enclosing_parents(version_id, old_node_id)?;
        let reader = self.version_reader(version_id)?;
        for parent_node_id in parent_node_ids {
            let (Some(head_node_id), Some(calque_node_id)) = (reader.head(parent_node_id), reader.part(parent_node_id, DANS)) else { continue };
            let parts: Vec<(NodeId, NodeId)> = reader
                .parts(parent_node_id)
                .into_iter()
                .filter(|&(role_node_id, _)| role_node_id != DANS)
                .map(|(role_node_id, part_node_id)| (role_node_id, if part_node_id == old_node_id { new_node_id } else { part_node_id }))
                .collect();
            check_compound_rules(&reader, &self.version_resolver(version_id, &reader)?, calque_node_id, head_node_id, &parts)?;
        }
        Ok(())
    }

    /// version_put — Ce qu'elle fait (D78) : que la version lise exactement `value` sur une arête : l'ajout de l'ouvert sur cette arête
    /// ramené à 0, un remplacement à `value` dans l'ouvert (le pli lit « remplacement + ajouts du même calque », la consolidation aussi).
    fn version_put(&mut self, version_id: VersionId, family: u8, edge: (NodeId, NodeId, NodeId), value: Count) -> Result<(), TakalayaError> {
        let (source_node_id, role_node_id, target_node_id) = edge;
        self.note_rule_write(version_id, family, edge);
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_touched.insert(source_node_id);
        if version.open.adds.weight(source_node_id, family, role_node_id, target_node_id).is_some() {
            version.open.adds.set(source_node_id, family, role_node_id, target_node_id, 0)?;
        }
        for node_id in [source_node_id, role_node_id, target_node_id] {
            version.open.sets.touch(node_id);
        }
        version.open.sets.set(source_node_id, family, role_node_id, target_node_id, value)?;
        Ok(())
    }

    /// version_add — Ce qu'elle fait (D78) : `+count` sur une arête, dans l'ajout de l'ouvert (les trois nœuds y existent).
    fn version_add(&mut self, version_id: VersionId, family: u8, edge: (NodeId, NodeId, NodeId), count: Count) -> Result<(), TakalayaError> {
        let (source_node_id, role_node_id, target_node_id) = edge;
        self.note_rule_write(version_id, family, edge);
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_touched.insert(source_node_id);
        for node_id in [source_node_id, role_node_id, target_node_id] {
            version.open.adds.touch(node_id);
        }
        version.open.adds.link(source_node_id, family, role_node_id, target_node_id, count)?;
        Ok(())
    }

    /// rebuild_after_replacement — À quoi ça sert (D78) : l'invariant « l'arbre = le texte » après un remplacement, dans la version.
    /// Exemple : renommer la lecture `n` de l'octet 4206 dans `est_annee` : `comparaison{gauche: 1000, comparé#1: n, comparé#2: 2100,
    /// octet: 4199}` → la même avec `nombre` (composé neuf, même octet) ; le `and` qui la contient, le `return` qui contient le `and` ;
    /// le lien compté `est_annee →corps#2→ return` passe au `return` neuf ; les anciens sont retirés.
    /// Ce qu'elle fait :
    ///   1. la chaîne des parents : depuis (ancien, nouveau), les parents qui l'entourent dans le texte (`enclosing_parents`) ; pour
    ///      chacun, un composé neuf de même tête, mêmes parties (ancrage et octet compris), l'ancien remplacé par le nouveau, de même
    ///      compte (`stack_compound`, la projection comprise) ; la paire (parent, parent neuf) rangée dans `open_rebuilt` et remontée à
    ///      son tour, jusqu'à un composé sans parent qui l'entoure (une instruction : son parent est un calque, par un lien compté) ;
    ///   2. chaque ancien qui est un composé (la feuille donnée par Cortex, si c'en est un, et chaque parent) est RETIRÉ : ce que sa
    ///      projection avait écrit dans le profil est retiré (`projection_of`), son compte posé à 0 ;
    ///   3. ses liens hors structure et hors nature : les entrants passent au nouveau (même rôle, même compte) ; les sortants passent au
    ///      parent neuf pour un parent reconstruit (un appel dont un argument change appelle toujours la même fonction) et sont retirés
    ///      pour la feuille (son contenu a changé : Cortex écrit les liens du nouveau nœud, `référence` d'une occurrence renommée).
    ///
    /// Une notion sans étendue (un mot de la base, partagé) n'a pas de parent dans le texte : rien n'est reconstruit, et ses liens ne
    /// bougent pas (ils ne sont pas les siens à cet endroit).
    fn rebuild_after_replacement(&mut self, version_id: VersionId, old_node_id: NodeId, new_node_id: NodeId) -> Result<(), TakalayaError> {
        let layout = self.memory.layout();
        let (structure_family, stats_family, nature_family) = (layout.families.structure, layout.families.stats, layout.families.nature);
        // 1. la chaîne des parents
        let mut replaced_pairs: Vec<(NodeId, NodeId, bool)> = vec![(old_node_id, new_node_id, true)];
        let mut to_climb: Vec<(NodeId, NodeId)> = vec![(old_node_id, new_node_id)];
        while let Some((child_node_id, new_child_node_id)) = to_climb.pop() {
            for parent_node_id in self.enclosing_parents(version_id, child_node_id)? {
                let (skeleton, count) = {
                    let reader = self.version_reader(version_id)?;
                    let head_node_id = reader.head(parent_node_id).ok_or(MemoryError::NENode)?;
                    let parts: Vec<(NodeId, NodeId)> = reader
                        .parts(parent_node_id)
                        .into_iter()
                        .map(|(role_node_id, part_node_id)| (role_node_id, if part_node_id == child_node_id { new_child_node_id } else { part_node_id }))
                        .collect();
                    (Skeleton::canonical(&layout, head_node_id, &parts), reader.compound_count(parent_node_id).unwrap_or(1).max(1))
                };
                if let Some(head_node_id) = skeleton.head(&layout) {
                    self.note_compound_write(version_id, head_node_id);
                }
                let Takalaya { memory, versions, ids, .. } = self;
                let version = versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
                let id_space = match &version.own_ids {
                    Some(own) => {
                        own.check_room(version_id)?;
                        &own.space
                    }
                    None => &*ids,
                };
                let (rebuilt_node_id, _) = stack_compound(memory, &version.frozen, &mut version.open, id_space, skeleton, count)?;
                version.open_rebuilt.push((parent_node_id, rebuilt_node_id));
                replaced_pairs.push((parent_node_id, rebuilt_node_id, false));
                to_climb.push((parent_node_id, rebuilt_node_id));
            }
        }
        // 2. les anciens composés retirés : leur projection hors du profil, leur compte à 0
        for &(retired_node_id, _, _) in &replaced_pairs {
            let (projection, head_node_id) = {
                let reader = self.version_reader(version_id)?;
                if !reader.is_compound(retired_node_id) {
                    continue;
                }
                let projection: Vec<(NodeId, NodeId, NodeId, Count, Count)> = crate::calque::projection_of(&reader, retired_node_id)
                    .into_iter()
                    .map(|(source_node_id, role_node_id, target_node_id, count)| (source_node_id, role_node_id, target_node_id, count, 0))
                    .collect();
                (projection, reader.head(retired_node_id).ok_or(MemoryError::NENode)?)
            };
            for (source_node_id, role_node_id, target_node_id, count, _) in projection {
                let current = self.version_reader(version_id)?.weight(source_node_id, role_node_id, target_node_id).unwrap_or(0);
                self.version_put(version_id, stats_family, (source_node_id, role_node_id, target_node_id), current.saturating_sub(count))?;
            }
            self.version_put(version_id, structure_family, (retired_node_id, layout.kind, head_node_id), 0)?;
        }
        // 3. leurs liens : les entrants au nouveau ; les sortants au parent neuf, ou retirés pour la feuille
        for &(retired_node_id, replacement_node_id, is_leaf) in &replaced_pairs {
            let (incoming, outgoing) = {
                let reader = self.version_reader(version_id)?;
                if !reader.is_compound(retired_node_id) {
                    continue;
                }
                let moved_family = |family: u8| family != structure_family && family != nature_family;
                let incoming: Vec<(NodeId, u8, NodeId, Count)> = reader
                    .merged_in(retired_node_id)
                    .into_iter()
                    .filter(|&(key, count)| moved_family(key.family()) && count > 0)
                    .map(|(key, count)| (key.node, key.family(), key.role(), count))
                    .collect();
                let outgoing: Vec<(NodeId, u8, NodeId, Count)> = reader
                    .merged_out(retired_node_id)
                    .into_iter()
                    .filter(|&(key, count)| moved_family(key.family()) && count > 0)
                    .map(|(key, count)| (key.node, key.family(), key.role(), count))
                    .collect();
                (incoming, outgoing)
            };
            for (source_node_id, family, role_node_id, count) in incoming {
                self.version_put(version_id, family, (source_node_id, role_node_id, retired_node_id), 0)?;
                if source_node_id != replacement_node_id {
                    self.version_add(version_id, family, (source_node_id, role_node_id, replacement_node_id), count)?;
                }
            }
            for (target_node_id, family, role_node_id, count) in outgoing {
                self.version_put(version_id, family, (retired_node_id, role_node_id, target_node_id), 0)?;
                if !is_leaf && target_node_id != replacement_node_id {
                    self.version_add(version_id, family, (replacement_node_id, role_node_id, target_node_id), count)?;
                }
            }
        }
        Ok(())
    }

    /// version_set_text — À quoi ça sert (D74) : le texte qu'un nœud neuf de la version écrira dans le fichier. Renommer `n` en
    /// `nombre` dans `est_annee` crée, dans la version, une occurrence neuve par occurrence ancienne (`nom{nom: nombre, octet: …}`) ;
    /// une occurrence n'a pas de nom (son nom de variable est une partie), et pas encore d'étendue : Cortex donne son texte ici.
    /// takalaya ne sait toujours pas écrire du Python (D70) : il recopie ce texte.
    /// Exemple : `version_set_text(v, nombre1, "nombre")`, puis `version_replace(v, n1, nombre1)` : `render_source(dates, Some(v))`
    /// écrit « nombre » à la place des octets de `n1`. Refus : un nœud inexistant dans la version (`Memory(NENode)`), hors du
    /// sous-arbre (`OutsideVersion`). Le texte vit dans le calque ouvert : `rewind_version` l'oublie ; `fold_into` l'écrit dans le texte
    /// source, et le nœud reçoit son étendue (son texte se lit ensuite par l'étendue).
    /// Ce qu'elle fait : les refus ; `open_texts.insert(nœud, texte)`.
    pub fn version_set_text(&mut self, version_id: VersionId, node_id: NodeId, text: &str) -> Result<(), TakalayaError> {
        self.check_version_exists(version_id, &[node_id])?;
        self.check_version_node(version_id, node_id)?;
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_texts.insert(node_id, text.into());
        Ok(())
    }

    /// commit_version — À quoi ça sert : « nouvelle étape de la version » : l'ouvert devient un gelé, un ouvert neuf commence.
    /// Exemple : après `version_accumulate(…)` puis `commit_version(v)`, un `rewind_version(v)` ne l'efface plus.
    /// Ce qu'elle fait : si l'ouvert a une arête, un remplacement ou un texte, il est gelé (`freeze`) et poussé avec ses remplacements
    /// et ses textes ; un ouvert neuf le remplace.
    pub fn commit_version(&mut self, version_id: VersionId) -> Result<(), TakalayaError> {
        let layout = self.memory.layout();
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        let open = std::mem::replace(&mut version.open, Layer::new(layout));
        let open_replaced = std::mem::take(&mut version.open_replaced);
        let open_texts = std::mem::take(&mut version.open_texts);
        let open_rebuilt = std::mem::take(&mut version.open_rebuilt);
        let open_touched = std::mem::take(&mut version.open_touched);
        let open_calques = std::mem::take(&mut version.open_calques);
        let open_names = std::mem::take(&mut version.open_names);
        if !open.is_empty() || !open_replaced.is_empty() || !open_texts.is_empty() || !open_rebuilt.is_empty() || !open_calques.is_empty()
            || !open_names.is_empty() || !version.vectors.open.is_empty()
        {
            version.frozen.push(freeze(open));
            version.frozen_replaced.push(open_replaced);
            version.frozen_texts.push(open_texts);
            version.frozen_rebuilt.push(open_rebuilt);
            version.frozen_touched.push(open_touched);
            version.frozen_calques.push(open_calques);
            version.frozen_names.push(open_names);
            version.vectors.commit(); // D147 : les vecteurs d'activation gelés avec l'étape
        }
        Ok(())
    }

    /// rewind_version — À quoi ça sert : « oublie ce que je viens de faire » : jeter l'ouvert et ses remplacements ; la base et les
    /// gelés n'ont jamais bougé.
    /// Exemple : `version_replace(v, motif1, motif2)` puis `rewind_version(v)` : `render_source(dates, Some(v))` rend le fichier
    /// d'origine, octet pour octet.
    /// Ce qu'elle fait : un ouvert neuf, une table de remplacements vide, une table de textes vide, une liste de parents reconstruits
    /// vide (D78 : les parents neufs vivaient dans l'ouvert, ils partent avec lui).
    pub fn rewind_version(&mut self, version_id: VersionId) -> Result<(), TakalayaError> {
        let layout = self.memory.layout();
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open = Layer::new(layout);
        version.open_replaced.clear();
        version.open_texts.clear();
        version.open_rebuilt.clear();
        version.open_touched.clear();
        version.open_calques.clear();
        version.open_names.clear();
        version.vectors.rewind(); // D147 : les activations de l'ouvert partent avec lui
        Ok(())
    }

    /// version_step_count — À quoi ça sert (D111) : le nombre d'étapes gardées d'une version (ses calques gelés) : le repère où
    /// `rewind_to` revient. L'environnement de réflexion le lit à l'ouverture d'une sous-tâche.
    /// Exemple : une version neuve rend 0 ; après une écriture et `commit_version`, 1 ; un `commit_version` d'un ouvert vide ne compte
    /// pas. Ce qu'elle fait : la longueur de la liste des gelés.
    pub fn version_step_count(&self, version_id: VersionId) -> Result<usize, TakalayaError> {
        Ok(self.version(version_id)?.frozen.len())
    }

    /// rewind_to — À quoi ça sert (D111) : revenir à une étape déjà gardée : la sous-tâche du 3ᵉ appelant échoue après deux essais
    /// gardés ; tout ce qu'elle a écrit depuis son ouverture est jeté, la racine garde ce qu'elle avait fait avant.
    /// Exemple : étapes 1 (le paramètre ajouté), 2 et 3 (deux appels modifiés) gardées, une écriture ouverte : `rewind_to(v, 1)` ;
    /// `version_step_count(v)` rend 1, `render_source` rend le texte de l'étape 1 ; `rewind_to(v, 3)` ensuite rend `NoStep`.
    /// `rewind_to(v, version_step_count(v))` est `rewind_version(v)`. Refus : une étape au-delà des étapes gardées (`NoStep`).
    /// Ce qu'elle fait : chaque liste des gelés (calques, remplacements, textes, parents reconstruits, nœuds touchés, calques créés,
    /// noms) tronquée à `step` ; puis `rewind_version` (l'ouvert jeté). Les ids des étapes jetées ne sont pas redonnés (D112).
    pub fn rewind_to(&mut self, version_id: VersionId, step: usize) -> Result<(), TakalayaError> {
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        if step > version.frozen.len() {
            return Err(TakalayaError::NoStep { version: version_id, step, steps: version.frozen.len() });
        }
        version.frozen.truncate(step);
        version.frozen_replaced.truncate(step);
        version.frozen_texts.truncate(step);
        version.frozen_rebuilt.truncate(step);
        version.frozen_touched.truncate(step);
        version.frozen_calques.truncate(step);
        version.frozen_names.truncate(step);
        version.vectors.rewind_to(step); // D147
        self.rewind_version(version_id)
    }

    /// drop_version — À quoi ça sert : jeter une version entière (les tests ont échoué). Exemple : `drop_version(v)` ; ensuite
    /// `version_reader(v)` rend `NoVersion(v)`. Ce qu'elle fait : retire la version de la table.
    pub fn drop_version(&mut self, version_id: VersionId) -> Result<(), TakalayaError> {
        self.versions.remove(&version_id).map(|_| ()).ok_or(TakalayaError::NoVersion(version_id))
    }

    /// fold_into — À quoi ça sert : consolider une version dans la base (les tests ont passé ; la conversation est finie) : ses
    /// calques versés, hash-consing compris, ses colonnes recopiées, ses fichiers réécrits.
    /// Exemple : après la version de la conversation, `matching(mother, {of: jeunet})` sur la base rend les deux faits ; après la
    /// version de `dates.py`, `render_source(dates, None)` rend le texte modifié et l'étendue de la ligne suivante est décalée.
    /// Rend le nombre de composés de la version réunis à un composé déjà dans la base.
    /// Ce qu'elle fait : 1. (D90) chaque fichier touché rendu par la version AVANT la consolidation, avec l'endroit de chaque nœud
    /// écrit et chaque morceau recopié ; 2. retire la version ; 3. ses calques gelés et son ouvert, du plus ancien au plus récent ;
    /// `consolidate_into_base` ; les colonnes de chaque calque (`absorb_columns`, ids traduits par la table d'alias rendue) ; la base
    /// remplacée ; 4. (D90) chaque fichier : son texte neuf, et les étendues (`apply_rendered`) ; 5. (D91) les noms des calques créés
    /// dans la version, dans la portée de leur parent ; 6. (D78) chaque parent reconstruit reçoit l'étendue de l'ancien, qui la perd ;
    /// 7. (D78) les arêtes à 0 d'un composé retiré (hors structure et nature) sont effacées, avec leur miroir :
    /// `sources_in_family(symbole, référence)` ne rend plus l'occurrence remplacée.
    pub fn fold_into(&mut self, version_id: VersionId) -> Result<usize, TakalayaError> {
        Ok(self.fold_into_ids(version_id)?.0)
    }

    /// fold_into_ids — À quoi ça sert (D112) : `fold_into`, et la table des ids d'une version à ids propres : chaque nœud né dans la
    /// version reçoit un id de la base, et l'appelant qui garde un id de la version (le paramètre neuf, pour lire son étendue) le traduit.
    /// Exemple : une version à ids propres a créé le paramètre 2³¹+2 et l'appel 2³¹+5 ; `fold_into_ids(v)` rend `(0, [(2³¹+2, 501),
    /// (2³¹+5, 503)])` ; `span(501)` est l'étendue du paramètre écrit. Pour une version ordinaire, la table est vide (ses nœuds ont déjà des
    /// ids de la base). Ce qu'elle fait : `fold_into` (voir ci-dessus), qui garde la table de la consolidation ; rend (réunions, les paires
    /// (id de la version, id de la base) triées).
    pub fn fold_into_ids(&mut self, version_id: VersionId) -> Result<(usize, Vec<(NodeId, NodeId)>), TakalayaError> {
        self.fold_into_with(version_id, false)
    }

    /// fold_into_with — À quoi ça sert (D147) : `fold_into_ids`, et le sort des vecteurs d'activation de la version : jetés
    /// (`keep_vectors` faux, le défaut : une activation est la pensée d'une tâche, pas une connaissance), ou écrits dans les vecteurs de
    /// base (vrai : la tâche a appris quelque chose sur ces nœuds), chaque id de version traduit en id de la base.
    /// Exemple : la version écrit un vecteur sur le paramètre neuf 2³¹+2 ; `fold_into_with(v, true)` rend `(0, [(2³¹+2, 501), …])` et
    /// `vectors_get(&[501])` rend ce vecteur ; avec `false`, `vectors_get(&[501])` rend `[false]`. Une base sans vecteurs en reçoit (sa
    /// dimension devient celle de la version).
    pub fn fold_into_with(&mut self, version_id: VersionId, keep_vectors: bool) -> Result<(usize, Vec<(NodeId, NodeId)>), TakalayaError> {
        let kept = if keep_vectors { Some((self.version(version_id)?.vectors.all(), self.version(version_id)?.vectors.dimension)) } else { None };
        let (merged_count, renumbered) = self.fold_into_inner(version_id)?;
        if let Some((rows, dimension)) = kept
            && !rows.is_empty()
        {
            let dimension = self.vectors.as_ref().map(crate::vectors::Vectors::dimension).or(dimension).expect("une version qui a des vecteurs a une dimension");
            let translate: FxHashMap<NodeId, NodeId> = renumbered.iter().copied().collect();
            let mut pairs: Vec<(NodeId, Vec<u16>)> = rows.into_iter().map(|(node_id, row)| (*translate.get(&node_id).unwrap_or(&node_id), row)).collect();
            pairs.sort_unstable_by_key(|(node_id, _)| *node_id);
            let vectors = self.vectors.get_or_insert(crate::vectors::Vectors::new(dimension)?);
            for (node_id, row) in pairs {
                vectors.set(node_id, &row)?;
            }
        }
        Ok((merged_count, renumbered))
    }

    /// fold_into_inner — Ce qu'elle fait : le corps de `fold_into_ids` (voir ci-dessus), sans les vecteurs.
    fn fold_into_inner(&mut self, version_id: VersionId) -> Result<(usize, Vec<(NodeId, NodeId)>), TakalayaError> {
        let mut rendered: Vec<(NodeId, crate::render::Out)> = Vec::new();
        for file_node_id in self.version_files(version_id)? {
            let renderer = Renderer::new(self, Some(file_node_id), Some(version_id), false)?;
            rendered.push((file_node_id, renderer.render_file_recorded()?));
        }
        let version = self.versions.remove(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        let rebuilt_pairs: Vec<(NodeId, NodeId)> =
            version.frozen_rebuilt.into_iter().flatten().chain(version.open_rebuilt).collect();
        let new_calques: Vec<(NodeId, NodeId, String)> = version.frozen_calques.into_iter().flatten().chain(version.open_calques).collect();
        let name_changes: Vec<NameChange> = version.frozen_names.into_iter().flatten().chain(version.open_names).collect();
        let mut layers: Vec<Arc<Layer>> = version.frozen;
        let mut replaced_maps: Vec<FxHashMap<NodeId, NodeId>> = version.frozen_replaced;
        if !version.open.is_empty() {
            layers.push(freeze(version.open));
        }
        replaced_maps.push(version.open_replaced);
        // D112 : les ids propres de la version renumérotés dans la base, pendant la consolidation
        let seed = if version.own_ids.is_some() { self.renumbering_seed(&layers)? } else { FxHashMap::default() };
        let mut merged_memory = self.memory.clone_all();
        let ids = &self.ids;
        let fresh = |node_id: NodeId| is_version_local(node_id).then(|| ids.next());
        let (alias, merged_count) = consolidate_in_place_with(&mut merged_memory, &layers, seed, &fresh)?;
        let translate = |node_id: NodeId| -> NodeId { *alias.get(&node_id).unwrap_or(&node_id) };
        for layer in &layers {
            merged_memory.absorb_columns(&layer.adds, &translate);
        }
        self.memory = merged_memory;
        self.forget_rules(); // la version a pu écrire, retirer, modifier des règles (D85)
        let mut retired_node_ids: Vec<NodeId> = Vec::new();
        let mut replaced_old: FxHashSet<NodeId> = FxHashSet::default();
        for replaced in &replaced_maps {
            let mut pairs: Vec<(NodeId, NodeId)> = replaced.iter().map(|(&old_node_id, &new_node_id)| (old_node_id, new_node_id)).collect();
            pairs.sort_unstable();
            for (old_node_id, _) in pairs {
                replaced_old.insert(translate(old_node_id));
                retired_node_ids.push(translate(old_node_id));
            }
        }
        for (file_node_id, out) in rendered {
            self.apply_rendered(file_node_id, out, &replaced_old, &translate);
        }
        for (calque_node_id, parent_node_id, name) in new_calques {
            let lang = self.lang;
            self.symbols.denote_scoped(lang, &name, translate(parent_node_id), translate(calque_node_id))?;
        }
        // D108 : les noms de la version dans la portée, dans l'ordre (retirer `f` de la classe, l'écrire dans le fichier)
        for change in name_changes {
            let lang = self.lang;
            let (scope_node_id, node_id) = (translate(change.scope), translate(change.node));
            if change.add {
                self.symbols.denote_scoped(lang, &change.name, scope_node_id, node_id)?;
                if change.primary {
                    self.symbols.make_primary(lang, &change.name, node_id); // D123 : un calque renommé porte son nom neuf
                }
            } else {
                self.symbols.undenote_scoped(lang, &change.name, scope_node_id, node_id);
                // un calque déplacé : son `dans→` vers l'ancien parent (posé à 0) est effacé, des deux côtés (les membres de l'ancien
                // parent ne le listent plus)
                let families = self.families();
                self.memory.erase_zero_edges(node_id, &[families.structure, families.stats, families.derived]);
            }
        }
        // D78 : chaque parent neuf prend l'étendue (déjà décalée) de celui qu'il remplace, dans l'ordre de reconstruction
        for (old_parent_node_id, rebuilt_node_id) in rebuilt_pairs {
            let (old_parent_node_id, rebuilt_node_id) = (translate(old_parent_node_id), translate(rebuilt_node_id));
            if let Some((file_node_id, start, end)) = self.memory.span(old_parent_node_id) {
                self.memory.remove_span(old_parent_node_id);
                self.memory.set_span(rebuilt_node_id, file_node_id, start, end);
            }
            retired_node_ids.push(old_parent_node_id);
        }
        // D78 : un composé retiré n'a plus de liens (comptés, dérivés, libres) : leurs arêtes à 0 sont effacées des deux côtés
        for retired_node_id in retired_node_ids {
            if self.memory.is_compound(retired_node_id) {
                self.memory.erase_zero_edges(retired_node_id, &[self.families().structure, self.families().nature]);
            }
        }
        let mut renumbered: Vec<(NodeId, NodeId)> =
            alias.iter().filter(|&(&local_node_id, _)| is_version_local(local_node_id)).map(|(&local_node_id, &node_id)| (local_node_id, node_id)).collect();
        renumbered.sort_unstable();
        Ok((merged_count, renumbered))
    }

    /// renumbering_seed — Ce qu'elle fait (D112) : avant la consolidation d'une version à ids propres, les traductions qui ne passent pas
    /// par un composé : (1) chaque nœud de la version qui n'est pas un composé (un calque créé, `version_create_calque`) reçoit un id de
    /// la base, par id de version croissant ; (2) le nombre de l'octet de naissance d'une occurrence neuve (`-2147483651`, D91) est
    /// remplacé par le nombre d'un id neuf de la base (`-504`) : une occurrence versée reste distincte pour toujours de celles d'une autre
    /// version à ids propres qui aurait eu la même place.
    fn renumbering_seed(&mut self, layers: &[Arc<Layer>]) -> Result<FxHashMap<NodeId, NodeId>, TakalayaError> {
        let is_compound_somewhere = |node_id: NodeId| layers.iter().any(|layer| layer.adds.is_compound(node_id));
        let mut plain_node_ids: std::collections::BTreeSet<NodeId> = std::collections::BTreeSet::new();
        let mut births: std::collections::BTreeMap<u64, NodeId> = std::collections::BTreeMap::new();
        for layer in layers {
            for node_id in layer.adds.ids().into_iter().chain(layer.sets.ids()) {
                if !is_version_local(node_id) {
                    continue;
                }
                if !is_compound_somewhere(node_id) {
                    plain_node_ids.insert(node_id);
                    continue;
                }
                let Some(skeleton) = layer.adds.skeleton_of(node_id) else { continue };
                for key in skeleton.0.iter().filter(|key| key.role() == OCTET) {
                    if let Some(value) = self.memory.numeric(key.node)
                        && value < 0.0
                        && -value >= f64::from(VERSION_IDS_BASE)
                    {
                        births.insert((-value) as u64, key.node);
                    }
                }
            }
        }
        let mut seed: FxHashMap<NodeId, NodeId> = FxHashMap::default();
        for node_id in plain_node_ids {
            seed.insert(node_id, self.ids.next());
        }
        for (_, octet_node_id) in births {
            let birth = self.ids.next();
            seed.insert(octet_node_id, self.number(&format!("-{birth}"))?);
        }
        Ok(seed)
    }

    /// version_files — Ce qu'elle fait (D90) : les fichiers (calques à texte source) qu'une version réécrit : celui de chaque nœud
    /// remplacé, de chaque nœud touché, de chaque nœud qui a reçu un texte, par id croissant.
    fn version_files(&self, version_id: VersionId) -> Result<Vec<NodeId>, TakalayaError> {
        let data = self.version_render_data(version_id)?;
        let mut files: FxHashSet<NodeId> = FxHashSet::default();
        let nodes = data.replacements.keys().chain(data.texts.keys()).chain(data.touched.iter());
        for &node_id in nodes {
            if let Some((file_node_id, _, _)) = self.memory.span(node_id)
                && self.memory.source(file_node_id).is_some()
            {
                files.insert(file_node_id);
            }
        }
        let mut files: Vec<NodeId> = files.into_iter().collect();
        files.sort_unstable();
        Ok(files)
    }

    /// apply_rendered — À quoi ça sert (D90) : après `fold_into`, le texte d'un fichier est celui que la version rendait, et chaque nœud
    /// a l'étendue de l'endroit où il est écrit : l'arbre suit le texte, pour le neuf comme pour l'ancien.
    /// Exemple : le paramètre neuf `strict` reçoit l'étendue de `strict: bool=False` ; `est_date` grandit d'autant ; la ligne suivante
    /// est décalée ; le littéral remplacé de `FORME_DATE` perd la sienne.
    /// Ce qu'elle fait : un nœud écrit (noté par le rendu) reçoit son endroit ; un ancien nœud remplacé perd son étendue ; un autre
    /// nœud du fichier a son début et sa fin lus dans les morceaux recopiés (le début dans le morceau qui commence là, la fin dans
    /// celui qui finit là) ; s'il n'y en a pas, il a disparu du texte : son étendue est retirée. Puis le texte neuf.
    fn apply_rendered(&mut self, file_node_id: NodeId, out: crate::render::Out, replaced_old: &FxHashSet<NodeId>, translate: &dyn Fn(NodeId) -> NodeId) {
        let mut placed: FxHashMap<NodeId, (u32, u32)> = FxHashMap::default();
        let mut placed_order: Vec<NodeId> = Vec::new();
        for &(node_id, start, end) in &out.records {
            let node_id = translate(node_id);
            if placed.insert(node_id, (start, end)).is_none() {
                placed_order.push(node_id);
            }
        }
        let segments = &out.segments;
        let map_start = |position: u32| -> Option<u32> {
            segments
                .iter()
                .find(|&&(_, source_start, length)| source_start <= position && position < source_start + length)
                .or_else(|| segments.iter().find(|&&(_, source_start, length)| source_start + length == position))
                .map(|&(out_start, source_start, _)| out_start + position - source_start)
        };
        let map_end = |position: u32| -> Option<u32> {
            segments
                .iter()
                .find(|&&(_, source_start, length)| source_start < position && position <= source_start + length)
                .or_else(|| segments.iter().find(|&&(_, source_start, _)| source_start == position))
                .map(|&(out_start, source_start, _)| out_start + position - source_start)
        };
        for (node_id, start, end) in self.memory.spans_in(file_node_id) {
            if placed.contains_key(&node_id) {
                continue;
            }
            if replaced_old.contains(&node_id) {
                self.memory.remove_span(node_id);
                continue;
            }
            match (map_start(start), map_end(end.max(start))) {
                (Some(new_start), Some(new_end)) if new_start <= new_end => self.memory.set_span(node_id, file_node_id, new_start, new_end),
                (Some(new_start), _) if start == end => self.memory.set_span(node_id, file_node_id, new_start, new_start),
                _ => self.memory.remove_span(node_id),
            }
        }
        for node_id in placed_order {
            let (start, end) = placed[&node_id];
            self.memory.set_span(node_id, file_node_id, start, end);
        }
        self.memory.set_source(file_node_id, &out.text);
    }

    /// version_render_data — Ce qu'elle fait : ce que le rendu lit d'une version (D89) : remplacements, textes, parents
    /// reconstruits (du plus ancien au plus récent), nœuds touchés.
    pub(crate) fn version_render_data(&self, version_id: VersionId) -> Result<RenderData, TakalayaError> {
        let version = self.version(version_id)?;
        let rebuilt: Vec<(NodeId, NodeId)> = version.frozen_rebuilt.iter().flatten().chain(version.open_rebuilt.iter()).copied().collect();
        let mut touched: FxHashSet<NodeId> = version.open_touched.clone();
        for frozen_touched in &version.frozen_touched {
            touched.extend(frozen_touched.iter().copied());
        }
        Ok(RenderData { replacements: self.version_replacements(version_id)?, texts: self.version_texts(version_id)?, rebuilt, touched })
    }

    // ════ D91 : les nœuds neufs d'une version ════

    /// version_create_calque — À quoi ça sert (D91) : un calque neuf dans une version : la fonction que Cortex ajoute à `dates.py`.
    /// Exemple : `version_create_calque(v, dates, fonction, "est_jour_strict")` rend #c ; à travers `v`, `calque_parent(c) = dates` et
    /// `calque_type(c) = fonction` ; la base ne le voit pas ; après `fold_into`, `resolve_name("est_jour_strict", dates)` rend #c. Refus :
    /// un parent hors du sous-arbre (`OutsideVersion`), qui n'est pas un calque (`NotACalque`), un type que le parent ne contient pas
    /// (`Schema(TypeNotContained)`), un nom vide.
    /// Ce qu'elle fait : les refus, lus à travers la version ; un id neuf (`IdSpace` de la façade), rendu existant dans l'ouvert ;
    /// `dans→ parent`, `est→ calque`, `type→` écrits dans l'ouvert ; (calque, parent, nom) gardé avec l'ouvert.
    pub fn version_create_calque(&mut self, version_id: VersionId, parent_node_id: NodeId, type_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        if name.is_empty() {
            return Err(crate::symbols::SymbolError::EmptyName.into());
        }
        {
            let reader = self.version_reader(version_id)?;
            if !reader.exists(parent_node_id) || !reader.exists(type_node_id) {
                return Err(MemoryError::NENode.into());
            }
            if !is_calque(&reader, parent_node_id) {
                return Err(TakalayaError::NotACalque(parent_node_id));
            }
            check_contains_rule(&reader, &self.version_resolver(version_id, &reader)?, parent_node_id, type_node_id, None)?;
        }
        self.check_version_node(version_id, parent_node_id)?;
        let calque_node_id = self.version_next_id(version_id)?;
        let nature_family = self.families().nature;
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        // les trois faits écrits ensemble dans l'ouvert : le calque n'est dans le sous-arbre qu'une fois son `dans→` posé
        for (role_node_id, target_node_id) in [(DANS, parent_node_id), (EST, CALQUE), (TYPE, type_node_id)] {
            for node_id in [calque_node_id, role_node_id, target_node_id] {
                version.open.adds.touch(node_id);
            }
            version.open.adds.link(calque_node_id, nature_family, role_node_id, target_node_id, 1)?;
        }
        version.open_touched.insert(calque_node_id);
        version.open_calques.push((calque_node_id, parent_node_id, name.to_string()));
        Ok(calque_node_id)
    }

    /// version_names — Ce qu'elle fait (D108) : les noms écrits ou retirés par la version, gelés puis ouvert, dans l'ordre.
    fn version_names(&self, version_id: VersionId) -> Result<Vec<NameChange>, TakalayaError> {
        let version = self.version(version_id)?;
        // les calques créés dans la version d'abord (D91 : leur nom est écrit dans la portée du parent à `fold_into`), puis les
        // changements de noms
        let calques = version
            .frozen_calques
            .iter()
            .flatten()
            .chain(version.open_calques.iter())
            .map(|(calque_node_id, parent_node_id, name)| NameChange { scope: *parent_node_id, name: name.clone(), node: *calque_node_id, add: true, primary: false });
        Ok(calques.chain(version.frozen_names.iter().flatten().chain(version.open_names.iter()).cloned()).collect())
    }

    /// version_scope_lookup — Ce qu'elle fait (D108) : ce qu'un nom désigne dans la portée d'UN calque, vu par la version : le dernier
    /// changement de la version pour (calque, nom), sinon la portée de la base (moins les nœuds que la version y a retirés).
    fn version_scope_candidates(&self, names: &[NameChange], text: &str, calque_node_id: NodeId) -> Vec<NodeId> {
        let mut candidates = self
            .symbols
            .label_of(self.lang, text)
            .map(|label_id| self.symbols.scoped_candidates(self.lang, label_id, calque_node_id))
            .unwrap_or_default();
        for change in names.iter().filter(|change| change.scope == calque_node_id && change.name == text) {
            if change.add {
                candidates = vec![change.node];
            } else {
                candidates.retain(|&node_id| node_id != change.node);
            }
        }
        candidates
    }

    /// version_resolve_name — À quoi ça sert (D108) : `resolve_name` à travers une version : les noms qu'elle a écrits (une variable
    /// neuve `total` dans `est_date`, une fonction neuve `_entier` dans le fichier) et retirés (une fonction déplacée hors de sa classe),
    /// les calques déplacés (leur `dans→`).
    /// Exemple : la version écrit `total = 0` dans `est_date` et dénote `total` ; `version_resolve_name(v, "total", est_date)` rend la
    /// variable neuve ; `resolve_name("total", est_date)` (la base) ne rend rien avant `fold_into`.
    /// Ce qu'elle fait : la recherche de portée de la base (`resolve_scoped`, règles comprises : `invisible_depuis`, `puis`) sur le
    /// lecteur de la version, chaque calque lu par `version_scope_candidates`.
    pub fn version_resolve_name(&self, version_id: VersionId, text: &str, from_node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        let names = self.version_names(version_id)?;
        let lookup = |calque_node_id: NodeId| Lookup::from_candidates(self.version_scope_candidates(&names, text, calque_node_id));
        match resolve_scoped(&reader, &self.version_resolver(version_id, &reader)?, from_node_id, &lookup) {
            Scoped::Found(node_id) => Ok(Some(node_id)),
            Scoped::Closed => Ok(None),
            Scoped::Open => Ok(self.symbols.id_in(self.lang, text)),
            Scoped::Ambiguous { calque, candidates } => Err(TakalayaError::AmbiguousName { text: text.to_string(), calque, candidates }),
        }
    }

    /// version_visible_names — À quoi ça sert (D142) : `visible_names` à travers une version : les noms que la version a écrits
    /// (`version_denote_in_calque`, un calque créé) y sont, ceux qu'elle a retirés n'y sont plus, les calques déplacés comptent où ils sont.
    /// Exemple : la version crée `nom_importé{nom: logging}` dans `log.py` et le dénote « logging » ; `version_visible_names(v, getLogger,
    /// &[])` contient `("logging", le nœud neuf, log.py)` ; `visible_names(getLogger, &[])` (la base) ne l'a pas avant `fold_into`.
    /// Ce qu'elle fait : `calque::visible_names` sur le lecteur de la version, avec son résolveur ; la portée d'un calque = celle de la
    /// base (`scope_names`) corrigée par les changements de noms de la version, dans l'ordre (un ajout remplace les nœuds du nom, un
    /// retrait ôte le sien) — la règle de `version_scope_candidates`, pour tous les noms d'un calque à la fois.
    pub fn version_visible_names(&self, version_id: VersionId, from_node_id: NodeId, excluded: &[NodeId]) -> Result<Vec<crate::calque::VisibleName>, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        let names = self.version_names(version_id)?;
        let scope_of = |calque_node_id: NodeId| -> Vec<(String, NodeId)> {
            let mut entries = self.scope_names(calque_node_id);
            for change in names.iter().filter(|change| change.scope == calque_node_id) {
                if change.add {
                    entries.retain(|(name, _)| *name != change.name);
                    entries.push((change.name.clone(), change.node));
                } else {
                    entries.retain(|(name, node_id)| !(*name == change.name && *node_id == change.node));
                }
            }
            entries
        };
        Ok(crate::calque::visible_names(&reader, &self.version_resolver(version_id, &reader)?, from_node_id, excluded, &scope_of))
    }

    /// nodes_at — À quoi ça sert (D144) : retrouver les nœuds par leur étendue exacte dans un fichier (le trou d'un exercice : « le nœud
    /// des octets 84 à 123 de log.py »), sans lire tous les membres de la fonction.
    /// Exemple : `nodes_at(log.py, 84, 123)` rend `[l'affectation]` ; `nodes_at(log.py, 93, 123)` rend `[l'appel]` ; deux nœuds de même
    /// étendue (une instruction-expression et son expression) sont rendus tous les deux, par id croissant ; rien pour une étendue inconnue.
    /// Ce qu'elle fait : les étendues du fichier (`Memory::spans_in`), gardées si (début, fin) sont ceux demandés.
    pub fn nodes_at(&self, file_calque_node_id: NodeId, start: u32, end: u32) -> Vec<NodeId> {
        let mut node_ids: Vec<NodeId> =
            self.memory.spans_in(file_calque_node_id).into_iter().filter(|&(_, span_start, span_end)| span_start == start && span_end == end).map(|(node_id, _, _)| node_id).collect();
        node_ids.sort_unstable();
        node_ids
    }

    /// version_denote_in_calque — À quoi ça sert (D108) : la portée d'un nom neuf écrit dans une version : la variable `total` créée
    /// par `total = 0` dans `est_date` est dénotée `total` dans `est_date` — lue par `version_resolve_name`, écrite dans la portée à
    /// `fold_into`, oubliée par `rewind_version`.
    /// Refus : un calque qui n'en est pas un à travers la version (`NotACalque`), un nœud inexistant (`Memory(NENode)`), un nom vide,
    /// un nom qui désigne déjà un autre nœud dans ce calque (`Symbol(ScopeTaken)`), un calque hors de la version (`OutsideVersion`).
    pub fn version_denote_in_calque(&mut self, version_id: VersionId, calque_node_id: NodeId, text: &str, node_id: NodeId) -> Result<(), TakalayaError> {
        if text.is_empty() {
            return Err(crate::symbols::SymbolError::EmptyName.into());
        }
        self.check_version_exists(version_id, &[calque_node_id, node_id])?;
        if !is_calque(&self.version_reader(version_id)?, calque_node_id) {
            return Err(TakalayaError::NotACalque(calque_node_id));
        }
        self.check_version_node(version_id, calque_node_id)?;
        let names = self.version_names(version_id)?;
        if let Some(&existing) = self.version_scope_candidates(&names, text, calque_node_id).iter().find(|&&existing| existing != node_id) {
            return Err(crate::symbols::SymbolError::ScopeTaken { text: text.to_string(), calque: calque_node_id, existing }.into());
        }
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_names.push(NameChange { scope: calque_node_id, name: text.to_string(), node: node_id, add: true, primary: false });
        Ok(())
    }

    /// version_move_calque — À quoi ça sert (D108) : déplacer un calque dans une version : une méthode sortie de sa classe devient une
    /// fonction du fichier ; son `dans→` suit (la portée de ses noms aussi), et son nom passe de la portée de l'ancien parent à celle du
    /// neuf. Les liens de structure (le `corps#k` du nouveau parent) sont écrits à part, comme pour tout nœud.
    /// `new_name` : le nom dans le nouveau parent (rien : le nom du calque) — une compréhension `<genexpr>` déplacée dans une fonction
    /// qui en a déjà une y prend un autre nom.
    /// Exemple : `version_move_calque(v, normaliser, dates, None)` : `version_reader(v)` lit `normaliser →dans→ dates.py` ;
    /// `version_resolve_name(v, "normaliser", dates)` rend la fonction ; après `fold_into`, `resolve_name` aussi.
    /// Refus : un nœud qui n'est pas un calque, un parent qui n'en est pas un (`NotACalque`), la règle `contient` du nouveau parent
    /// (`Schema(…)`), le nom déjà pris dans le nouveau parent par un autre nœud (`Symbol(ScopeTaken)`), un parent qui est le calque
    /// lui-même ou l'un de ses descendants (`Memory(Reflexive)`), hors de la version (`OutsideVersion`).
    /// Ce qu'elle fait : les vérifications sur le lecteur de la version ; `dans→ ancien` posé à 0 et `dans→ neuf` ajouté (famille
    /// nature) ; le nom retiré de l'ancien parent et écrit dans le neuf (D108, `open_names`).
    pub fn version_move_calque(&mut self, version_id: VersionId, calque_node_id: NodeId, new_parent_node_id: NodeId, new_name: Option<&str>) -> Result<(), TakalayaError> {
        self.check_version_exists(version_id, &[calque_node_id, new_parent_node_id])?;
        let old_parent_node_id = {
            let reader = self.version_reader(version_id)?;
            if !is_calque(&reader, calque_node_id) {
                return Err(TakalayaError::NotACalque(calque_node_id));
            }
            if !is_calque(&reader, new_parent_node_id) {
                return Err(TakalayaError::NotACalque(new_parent_node_id));
            }
            if is_in_subtree(&reader, new_parent_node_id, calque_node_id) {
                return Err(MemoryError::Reflexive.into());
            }
            if let Some(type_node_id) = crate::calque::type_of(&reader, calque_node_id) {
                check_contains_rule(&reader, &self.version_resolver(version_id, &reader)?, new_parent_node_id, type_node_id, None)?;
            }
            crate::calque::parent(&reader, calque_node_id)
        };
        self.check_version_node(version_id, calque_node_id)?;
        self.check_version_node(version_id, new_parent_node_id)?;
        if old_parent_node_id == Some(new_parent_node_id) {
            return Ok(());
        }
        let old_name = self.name(calque_node_id).map(str::to_string);
        let name = new_name.map(str::to_string).or_else(|| old_name.clone());
        let names = self.version_names(version_id)?;
        if let Some(name) = &name
            && let Some(&existing) = self.version_scope_candidates(&names, name, new_parent_node_id).iter().find(|&&existing| existing != calque_node_id)
        {
            return Err(crate::symbols::SymbolError::ScopeTaken { text: name.clone(), calque: new_parent_node_id, existing }.into());
        }
        let nature_family = self.families().nature;
        if let Some(old_parent_node_id) = old_parent_node_id {
            self.version_put(version_id, nature_family, (calque_node_id, DANS, old_parent_node_id), 0)?;
        }
        self.version_add(version_id, nature_family, (calque_node_id, DANS, new_parent_node_id), 1)?;
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_touched.insert(calque_node_id);
        if let (Some(old_name), Some(old_parent_node_id)) = (old_name, old_parent_node_id) {
            version.open_names.push(NameChange { scope: old_parent_node_id, name: old_name, node: calque_node_id, add: false, primary: false });
        }
        if let Some(name) = name {
            version.open_names.push(NameChange { scope: new_parent_node_id, name, node: calque_node_id, add: true, primary: false });
        }
        Ok(())
    }

    /// version_rename_calque — À quoi ça sert (D123) : renommer un calque dans une version (une fonction `decode_bag` qui devient
    /// `print_bag` : le jeu de modifications de Cortex l'apparie par ses descendants, et sans renommage le nom neuf ne désignait rien).
    /// Exemple : `version_rename_calque(v, decode_bag, "print_bag")` : `version_resolve_name(v, "print_bag", fichier)` rend la fonction,
    /// `version_resolve_name(v, "decode_bag", fichier)` plus rien ; après `fold_into`, `resolve_name` aussi, et `name` rend « print_bag ».
    /// Refus : un nœud qui n'est pas un calque (`NotACalque`), un nom vide, un nom déjà pris dans le parent par un autre nœud
    /// (`Symbol(ScopeTaken)`), hors de la version (`OutsideVersion`).
    /// Ce qu'elle fait : l'ancien nom retiré de la portée du parent, le neuf écrit (D108, `open_names`), marqué comme le nom du calque.
    pub fn version_rename_calque(&mut self, version_id: VersionId, calque_node_id: NodeId, new_name: &str) -> Result<(), TakalayaError> {
        if new_name.is_empty() {
            return Err(crate::symbols::SymbolError::EmptyName.into());
        }
        self.check_version_exists(version_id, &[calque_node_id])?;
        let parent_node_id = {
            let reader = self.version_reader(version_id)?;
            if !is_calque(&reader, calque_node_id) {
                return Err(TakalayaError::NotACalque(calque_node_id));
            }
            crate::calque::parent(&reader, calque_node_id)
        };
        self.check_version_node(version_id, calque_node_id)?;
        let Some(parent_node_id) = parent_node_id else { return Ok(()) };
        let old_name = self.version_name(version_id, calque_node_id)?;
        if old_name.as_deref() == Some(new_name) {
            return Ok(());
        }
        let names = self.version_names(version_id)?;
        if let Some(&existing) = self.version_scope_candidates(&names, new_name, parent_node_id).iter().find(|&&existing| existing != calque_node_id) {
            return Err(crate::symbols::SymbolError::ScopeTaken { text: new_name.to_string(), calque: parent_node_id, existing }.into());
        }
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_touched.insert(calque_node_id);
        if let Some(old_name) = old_name {
            version.open_names.push(NameChange { scope: parent_node_id, name: old_name, node: calque_node_id, add: false, primary: false });
        }
        version.open_names.push(NameChange { scope: parent_node_id, name: new_name.to_string(), node: calque_node_id, add: true, primary: true });
        Ok(())
    }

    /// version_occurrence_in — À quoi ça sert (D91) : une occurrence neuve écrite dans une version, distincte de toute autre : les deux
    /// lectures neuves de `x` dans `f(x, x)` sont deux nœuds (D74), chacun avec sa future étendue.
    /// Exemple : `version_occurrence_in(v, est_date, nom, &[(attribut:nom, «strict»), (attribut:contexte, «lecture»)])` rend
    /// `nom{…, octet: −501234}`. Refus : ceux de `version_compound_in`.
    /// Ce qu'elle fait : un id neuf (`version_next_id` : de l'`IdSpace` de la base, unique pour toujours, l'`IdSpace` est sauvé ; ou du
    /// compteur propre de la version, D112, renuméroté à `fold_into`) ; le nombre négatif −id (`number`, D45 : jamais l'octet d'un texte,
    /// qui est positif) ; la partie `(octet, nombre)` ajoutée ; `version_compound_in`.
    pub fn version_occurrence_in(&mut self, version_id: VersionId, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
        let birth = self.version_next_id(version_id)?;
        let octet_node_id = self.number(&format!("-{birth}"))?;
        let mut occurrence_parts = parts.to_vec();
        occurrence_parts.push((OCTET, octet_node_id));
        Ok(self.version_compound_in(version_id, calque_node_id, head_node_id, &occurrence_parts, 1)?.0)
    }

    /// version_retire — À quoi ça sert (D91) : un composé ne vaut plus dans la version (un fait d'exécuteur invalidé : le type relevé
    /// sur un site d'appel d'une fonction que la version modifie) ; la base le garde ; `rewind_version` le rétablit.
    /// Exemple : `version_retire(v, type_observé)` : à travers `v`, son compte est 0. Refus : un nœud qui n'est pas un composé
    /// (`Memory(NENode)`), hors du sous-arbre (`OutsideVersion`).
    /// Ce qu'elle fait : son arête de tête posée à 0 dans l'ouvert (`version_put`).
    pub fn version_retire(&mut self, version_id: VersionId, compound_node_id: NodeId) -> Result<(), TakalayaError> {
        let head_node_id = self.version_reader(version_id)?.head(compound_node_id).ok_or(MemoryError::NENode)?;
        self.check_version_node(version_id, compound_node_id)?;
        let structure_family = self.families().structure;
        self.version_put(version_id, structure_family, (compound_node_id, KIND, head_node_id), 0)
    }

    // ════ D147 : les vecteurs d'activation d'une version ════

    /// version_vector_dimension — Ce qu'elle fait : la dimension des vecteurs vus par la version : celle de la base, sinon celle fixée par
    /// la version, sinon rien.
    pub fn version_vector_dimension(&self, version_id: VersionId) -> Result<Option<u32>, TakalayaError> {
        Ok(self.vector_dimension().or(self.version(version_id)?.vectors.dimension))
    }

    /// version_vectors_set — À quoi ça sert (D147 b) : le vecteur d'activation de N nœuds pendant une tâche : posé dans l'étape ouverte de
    /// la version, il masque le vecteur de base pour qui lit à travers la version, suit `commit_version` (gelé avec l'étape),
    /// `rewind_version` (jeté avec l'ouvert) et `rewind_to` ; `fold_into` le jette, `fold_into_with(v, true)` l'écrit dans la base.
    /// Exemple : `version_vectors_set(v, &[f], &activation)` ; `version_vectors_get(v, &[f])` rend l'activation, `vectors_get(&[f])`
    /// toujours le vecteur de base ; après `rewind_version(v)`, `version_vectors_get(v, &[f])` rend de nouveau celui de la base.
    /// Refus : un nœud que la version ne voit pas (`Memory(NENode)`), une matrice de la mauvaise forme (`VectorShape`).
    /// Ce qu'elle fait : les nœuds existent dans le pli ; d (base, puis version, puis inférée) ; f32 → f16 ; l'ouvert.
    pub fn version_vectors_set(&mut self, version_id: VersionId, node_ids: &[NodeId], values: &[f32]) -> Result<(), TakalayaError> {
        self.version_vectors_set_f16(version_id, node_ids, &crate::vectors::to_f16(values))
    }

    /// version_vectors_set_f16 — Ce qu'elle fait : `version_vectors_set` avec des f16.
    pub fn version_vectors_set_f16(&mut self, version_id: VersionId, node_ids: &[NodeId], values: &[u16]) -> Result<(), TakalayaError> {
        self.check_version_exists(version_id, node_ids)?;
        let base_dimension = self.vector_dimension();
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        let dimension = version.vectors.dimension_for(base_dimension, node_ids.len(), values.len())?;
        version.vectors.set_many(node_ids, values, dimension);
        Ok(())
    }

    /// version_vectors_get — À quoi ça sert (D147 b) : les vecteurs de N nœuds tels que la version les voit : l'activation si la version
    /// l'a écrite (ouvert, puis gelés du plus récent au plus ancien), sinon le vecteur de base ; le masque dit qui en a un.
    /// Exemple : voir `version_vectors_set`. Ce qu'elle fait : `vectors::get_many_over`, f16 → f32 ; sans dimension connue, (vide, tout faux).
    pub fn version_vectors_get(&self, version_id: VersionId, node_ids: &[NodeId]) -> Result<(Vec<f32>, Vec<bool>), TakalayaError> {
        let (halves, mask) = self.version_vectors_get_f16(version_id, node_ids)?;
        Ok((crate::vectors::to_f32(&halves), mask))
    }

    /// version_vectors_get_f16 — Ce qu'elle fait : les f16 bruts.
    pub fn version_vectors_get_f16(&self, version_id: VersionId, node_ids: &[NodeId]) -> Result<(Vec<u16>, Vec<bool>), TakalayaError> {
        let version = self.version(version_id)?;
        let Some(dimension) = self.vector_dimension().or(version.vectors.dimension) else { return Ok((Vec::new(), vec![false; node_ids.len()])) };
        let base = |node_id: NodeId| self.vectors.as_ref().and_then(|vectors| vectors.get(node_id)).map(|row| row.to_vec());
        Ok(crate::vectors::get_many_over(&version.vectors, base, node_ids, dimension))
    }

    // ════ lire à travers une version ════

    /// version_weight — Exemple : sur l'exemple guitare, `version_weight(v, guitare, ASSOC, corde)` rend `Some(12 403)`.
    /// Ce qu'elle fait : `version_reader(v)?.weight(…)`.
    pub fn version_weight(&self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<Option<Count>, TakalayaError> {
        Ok(self.version_reader(version_id)?.weight(source_node_id, role_node_id, target_node_id))
    }

    /// version_parts — À quoi ça sert : les parties d'un composé tel que la version le voit (un composé écrit dans la version — un fait
    /// d'exécuteur — n'existe pas dans la base). Exemple : `version_parts(v, fait)` rend `[(site, #appel), (receveur, «builtins.str»)…]`.
    /// Ce qu'elle fait : `version_reader(v)?.parts(…)`.
    pub fn version_parts(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<Vec<(NodeId, NodeId)>, TakalayaError> {
        Ok(self.version_reader(version_id)?.parts(compound_node_id))
    }

    /// version_compound_count — À quoi ça sert (D91) : le compte d'un composé tel que la version le voit : 0 pour un fait retiré dans la
    /// version (`version_retire`), le compte de la base sinon.
    /// Exemple : après `version_retire(v, fait)`, `version_compound_count(v, fait)` rend `Some(0)` ; `compound_count(fait)` (la base) rend
    /// son compte d'avant. Ce qu'elle fait : `version_reader(v)?.compound_count(…)`.
    pub fn version_compound_count(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<Option<Count>, TakalayaError> {
        Ok(self.version_reader(version_id)?.compound_count(compound_node_id))
    }

    /// version_matching — À quoi ça sert : `matching` à travers une version (les composés de la version et ceux de la base).
    /// Exemple : dans la version de la conversation, `version_matching(v, Some(mother), &[(of, jeunet)])` rend les deux faits.
    /// Ce qu'elle fait : les contraintes de `matching` (rôles développés en leurs rangs), `calque::matching_any` sur le pli, triées par
    /// id.
    pub fn version_matching(&self, version_id: VersionId, head_node_id: Option<NodeId>, parts: &[(NodeId, NodeId)]) -> Result<Vec<NodeId>, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        let structure_family = self.families().structure;
        let mut constraints: Vec<(u8, Vec<NodeId>, Vec<NodeId>)> = Vec::new();
        if let Some(head_node_id) = head_node_id {
            constraints.push((structure_family, vec![KIND], vec![head_node_id]));
        }
        for &(role_node_id, part_node_id) in parts {
            constraints.push((structure_family, with_ranks(&reader, role_node_id), vec![part_node_id]));
        }
        let mut results = crate::calque::matching_any(&reader, &constraints, &[]);
        results.sort_unstable();
        Ok(results)
    }

    /// version_calque_members — Exemple : dans la version de la conversation, `version_calque_members(v, conversation, None)` rend le
    /// fait écrit dans la version. Ce qu'elle fait : `calque::members` sur le pli.
    pub fn version_calque_members(&self, version_id: VersionId, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Result<Vec<NodeId>, TakalayaError> {
        Ok(crate::calque::members(&self.version_reader(version_id)?, calque_node_id, type_node_id))
    }

    /// version_is — Exemple : `version_is(v, décorateur, ROLE)` vrai. Ce qu'elle fait : l'arête `est→ nature` lue à travers la version.
    pub fn version_is(&self, version_id: VersionId, node_id: NodeId, nature_node_id: NodeId) -> Result<bool, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        let nature_family = self.families().nature;
        Ok(reader.links_of_family(node_id, nature_family, EST).iter().any(|&(target_node_id, _)| target_node_id == nature_node_id))
    }

    // ════ D116 : lire un nœud à travers une version comme sur la base ════

    /// version_links_typed — À quoi ça sert (D116) : `links_typed` à travers une version : le `paramètre#2` neuf de `double` que la
    /// version a lié, et plus le `corps#1` qu'elle a délié. Sans cette lecture, l'environnement de réflexion gardait lui-même ce que la
    /// version ajoutait ou retirait.
    /// Exemple : après `version_accumulate(v, f, paramètre#2, p, 1)`, `version_links_typed(v, f)` contient `(paramètre#2, p, 1)` ;
    /// `links_typed(f)` (la base) non ; après `version_set(v, f, corps#1, r, 0)`, le lien n'y est plus.
    /// Ce qu'elle fait : les liens de la famille comptée lus par le pli (un lien à 0 n'est pas rendu), triés comme `links_typed` :
    /// compte décroissant, puis (rôle, cible) croissants.
    pub fn version_links_typed(&self, version_id: VersionId, source_node_id: NodeId) -> Result<Vec<(NodeId, NodeId, Count)>, TakalayaError> {
        let mut edges = self.version_reader(version_id)?.links_typed(source_node_id);
        edges.sort_by(|left, right| right.2.cmp(&left.2).then(left.0.cmp(&right.0)).then(left.1.cmp(&right.1)));
        Ok(edges)
    }

    /// version_links_in_family — À quoi ça sert (D116) : `links_in_family` à travers une version (le `référence` d'une occurrence neuve).
    /// Exemple : `version_links_in_family(v, lecture, stats, référence)` rend `[(symbole, 1)]`. Ce qu'elle fait : la tranche lue par le pli.
    pub fn version_links_in_family(&self, version_id: VersionId, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Result<Vec<(NodeId, Count)>, TakalayaError> {
        Ok(self.version_reader(version_id)?.links_of_family(source_node_id, family, role_node_id))
    }

    /// version_sources_in_family — À quoi ça sert (D116) : `sources_in_family` à travers une version : les lecteurs d'un symbole, y
    /// compris les occurrences neuves de la version. Exemple : `version_sources_in_family(v, symbole, stats, référence)`.
    /// Ce qu'elle fait : le miroir de la tranche, lu par le pli (calculé côté source).
    pub fn version_sources_in_family(&self, version_id: VersionId, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Result<Vec<NodeId>, TakalayaError> {
        Ok(self.version_reader(version_id)?.sources_of_family(target_node_id, family, role_node_id))
    }

    /// version_head — À quoi ça sert (D116) : la tête d'un composé écrit dans la version (le type d'un argument neuf). Exemple :
    /// `version_head(v, argument_neuf)` rend `Some(argument_nommé)` ; `head(argument_neuf)` (la base) rend rien.
    /// Ce qu'elle fait : la tête lue par le pli.
    pub fn version_head(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        Ok(self.version_reader(version_id)?.head(compound_node_id))
    }

    /// version_is_compound — Ce qu'elle fait (D116) : vrai si le pli lui voit une tête.
    pub fn version_is_compound(&self, version_id: VersionId, node_id: NodeId) -> Result<bool, TakalayaError> {
        Ok(self.version_reader(version_id)?.is_compound(node_id))
    }

    /// version_exists — Ce qu'elle fait (D116) : vrai si le nœud existe dans la base ou dans un calque de la pile de la version.
    pub fn version_exists(&self, version_id: VersionId, node_id: NodeId) -> Result<bool, TakalayaError> {
        Ok(self.version_reader(version_id)?.exists(node_id))
    }

    /// version_calque_parent — À quoi ça sert (D116) : le calque où un nœud est rangé, à travers la version : celui d'un nœud neuf (sa
    /// partie `dans`, ou le `dans→` d'un calque créé dans la version), le nouveau parent d'un calque déplacé (D108).
    /// Exemple : `version_calque_parent(v, g)` rend `Some(m.py)` pour la fonction `g` créée dans la version ; `calque_parent(g)` rien.
    /// Ce qu'elle fait : `calque::parent` sur le pli.
    pub fn version_calque_parent(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        Ok(crate::calque::parent(&self.version_reader(version_id)?, node_id))
    }

    /// version_calque_path — À quoi ça sert (D116) : le chemin d'un nœud jusqu'à la racine, à travers la version : `[argument_neuf, f,
    /// m.py, projet]` ; sur la base, `calque_path(argument_neuf)` rend `[argument_neuf]`.
    /// Ce qu'elle fait : `calque::path` sur le pli.
    pub fn version_calque_path(&self, version_id: VersionId, node_id: NodeId) -> Result<Vec<NodeId>, TakalayaError> {
        Ok(crate::calque::path(&self.version_reader(version_id)?, node_id))
    }

    /// version_calque_type — À quoi ça sert (D116) : le type d'un nœud à travers la version : le `type→` d'un calque créé dans la
    /// version, la tête (type d'un schéma) d'un composé neuf. Exemple : `version_calque_type(v, g)` rend `Some(fonction)`.
    /// Ce qu'elle fait : `calque::type_of` sur le pli.
    pub fn version_calque_type(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        Ok(crate::calque::type_of(&self.version_reader(version_id)?, node_id))
    }

    /// version_is_calque — Ce qu'elle fait (D116) : l'arête `est→ calque` lue par le pli (un calque créé dans la version en est un).
    pub fn version_is_calque(&self, version_id: VersionId, node_id: NodeId) -> Result<bool, TakalayaError> {
        Ok(is_calque(&self.version_reader(version_id)?, node_id))
    }

    /// version_name — À quoi ça sert (D116) : le nom d'un nœud vu par la version : un calque créé dans la version porte le nom donné à
    /// `version_create_calque` (la base ne le connaît qu'après `fold_into`) ; tout autre nœud, son nom dans la base.
    /// Exemple : `version_name(v, g)` rend `Some("g")` ; `name(g)` rend rien avant `fold_into`.
    /// Ce qu'elle fait : les calques créés dans l'ouvert, puis dans les gelés du plus récent au plus ancien ; sinon `name`.
    pub fn version_name(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<String>, TakalayaError> {
        let version = self.version(version_id)?;
        let created = version
            .open_calques
            .iter()
            .rev()
            .chain(version.frozen_calques.iter().rev().flat_map(|calques| calques.iter().rev()))
            .find(|(calque_node_id, _, _)| *calque_node_id == node_id)
            .map(|(_, _, name)| name.clone());
        // D123 : le dernier renommage de la version
        let renamed = version
            .open_names
            .iter()
            .rev()
            .chain(version.frozen_names.iter().rev().flat_map(|names| names.iter().rev()))
            .find(|change| change.node == node_id && change.add && change.primary)
            .map(|change| change.name.clone());
        Ok(renamed.or(created).or_else(|| self.name(node_id).map(str::to_string)))
    }

    /// version_exits — À quoi ça sert (D116) : `exits` à travers une version (les liens et les faits qu'elle a écrits, ceux qu'elle a
    /// retirés en moins). Ce qu'elle fait : `exits_of` sur le pli, les composés lus dans sa table entrante (famille des structures, tout
    /// rôle sauf la tête).
    pub fn version_exits(&self, version_id: VersionId, node_id: NodeId, limit: Option<usize>) -> Result<crate::exits::Exits, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        let layout = self.memory.layout();
        let containing: Vec<NodeId> = reader
            .merged_in(node_id)
            .into_iter()
            .filter(|(key, _)| key.family() == layout.families.structure && key.role() != layout.kind)
            .map(|(key, _)| key.node)
            .collect();
        Ok(crate::exits::exits_of(&reader, node_id, containing, limit))
    }

    // ════ D110 : le parent de structure ════

    /// structure_parent — À quoi ça sert (D110) : le nœud qui contient celui-ci dans l'arbre du texte, et le rôle par lequel il le
    /// contient : depuis un argument, l'appel (`argument#2`) ; depuis l'appel, l'expression qui le porte ; depuis une instruction, la
    /// fonction (`corps#3`) ; depuis le nom ou l'annotation de retour de `def f(x) -> int:`, la fonction (`nom`, `retour`), même s'ils
    /// sont rangés dans le fichier (D135). L'environnement de réflexion remonte ainsi d'un nœud profond à un nœud visible ; il construisait
    /// l'index lui-même, fichier par fichier (≈ 20 s pour `poc/`).
    /// Exemple : dans `return double(double(x))`, l'appel intérieur rend `(appel extérieur, argument#1)` ; l'appel extérieur, `(return,
    /// valeur)` ; le `return`, `(quadruple, corps#1)` ; la fonction `quadruple`, `(b.py, corps#1)` ; le fichier, rien ; la notion `«x»`
    /// (une valeur, partie de toutes les occurrences de `x`), rien.
    /// Ce qu'elle fait : `structure_parent_with` sur la base (un pli sans calque).
    pub fn structure_parent(&self, node_id: NodeId) -> Option<(NodeId, NodeId)> {
        self.structure_parent_with(&Fold::new(&self.memory, &[], None), node_id, |node_id| self.memory.span(node_id))
    }

    /// version_structure_parent — À quoi ça sert (D110) : `structure_parent` à travers une version : le parent d'un nœud neuf (un
    /// argument nommé ajouté à un appel neuf), le parent reconstruit (D78) d'un nœud dont un frère a été remplacé.
    /// Exemple : l'appel `f(x)` remplacé par l'appel neuf `f(x, strict=False)` : `version_structure_parent(v, mot_clé_neuf)` rend
    /// `(appel neuf, mot_clé#1)` ; l'ancien appel, retiré, n'est le parent de rien. Ce qu'elle fait : `structure_parent_with` sur le pli
    /// de la version, les étendues lues par `version_span`.
    pub fn version_structure_parent(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<(NodeId, NodeId)>, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        Ok(self.structure_parent_with(&reader, node_id, |node_id| self.version_span(version_id, node_id).ok().flatten()))
    }

    /// structure_parent_with — Ce qu'elle fait (D110) :
    ///   0. une notion nue (ni composé ni calque : un mot, un nombre) est une valeur, pas un nœud de l'arbre : rien ;
    ///   1. les candidats, lus dans la table entrante du nœud (le pli) : (a) chaque composé vivant (compte > 0) qui l'a en partie, par
    ///      un rôle qui n'est ni la tête, ni l'ancrage `dans`, ni l'`octet` ; (b) chaque calque qui le vise par un lien compté vivant
    ///      (compte positif) ET qui est le calque où il est rangé (`calque::parent`) — un `corps#k`, un `paramètre#k` ; un renvoi (`référence`,
    ///      `appelle`) part d'une occurrence, pas du calque de sa cible, et n'est pas retenu ; (c) D135 : chaque calque qui le vise par un
    ///      lien compté vivant d'un rôle de STRUCTURE (`schema::is_part_role` du rôle général : la cible d'une règle `accepte` ou
    ///      `ordonné`, D114), même si le nœud est rangé ailleurs — le nom de `def f`, son annotation de retour, ses décorateurs, les bases
    ///      d'une classe sont rangés dans le calque au-dessus (leurs noms se résolvent dans la portée englobante) ; un renvoi d'un calque
    ///      (`hérite`) n'est pas retenu ; un type du schéma visé par la projection `calque →rôle→ tête` (D120) n'est ni composé ni
    ///      calque : le point 0 l'écarte ;
    ///   2. un seul candidat : il est le parent ;
    ///   3. plusieurs : si le nœud a une étendue, ceux dont l'étendue (même fichier) l'englobe, le plus intérieur (début le plus grand,
    ///      puis fin la plus petite, puis id le plus petit) ; sans étendue, ou si aucun ne l'englobe, rien : une notion partagée (le mot
    ///      `«x»`, la partie de toutes les occurrences de `x`) n'a pas de parent unique.
    fn structure_parent_with(&self, reader: &Fold<'_>, node_id: NodeId, span_of: impl Fn(NodeId) -> Option<(NodeId, u32, u32)>) -> Option<(NodeId, NodeId)> {
        if !reader.is_compound(node_id) && !is_calque(reader, node_id) {
            return None;
        }
        let layout = self.memory.layout();
        let (structure_family, stats_family) = (layout.families.structure, layout.families.stats);
        let mut calque_of_node: Option<Option<NodeId>> = None;
        let mut candidates: Vec<(NodeId, NodeId)> = Vec::new();
        for (key, count) in reader.merged_in(node_id) {
            let (source_node_id, role_node_id) = (key.node, key.role());
            if key.family() == structure_family {
                if [layout.kind, DANS, OCTET].contains(&role_node_id) || reader.compound_count(source_node_id).unwrap_or(0) == 0 {
                    continue;
                }
                candidates.push((source_node_id, role_node_id));
            } else if key.family() == stats_family && count > 0 && is_calque(reader, source_node_id) {
                let calque_node_id = *calque_of_node.get_or_insert_with(|| crate::calque::parent(reader, node_id));
                // D135 : le calque où le nœud est rangé, ou un calque qui le vise par un rôle de STRUCTURE (la cible d'une règle
                // `accepte` ou `ordonné`, D114) — le `nom`, le `retour`, un `décorateur#k` d'une fonction, une `base#k` d'une classe,
                // rangés dans le calque au-dessus
                if calque_node_id == Some(source_node_id)
                    || crate::schema::is_part_role(reader, crate::calque::general_role(reader, role_node_id))
                {
                    candidates.push((source_node_id, role_node_id));
                }
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        if candidates.len() <= 1 {
            return candidates.first().copied();
        }
        let (file_node_id, start, end) = span_of(node_id)?;
        candidates
            .into_iter()
            .filter_map(|(parent_node_id, role_node_id)| {
                let (parent_file_node_id, parent_start, parent_end) = span_of(parent_node_id)?;
                (parent_file_node_id == file_node_id && parent_start <= start && parent_end >= end)
                    .then_some(((std::cmp::Reverse(parent_start), parent_end, parent_node_id), role_node_id))
            })
            .min()
            .map(|((_, _, parent_node_id), role_node_id)| (parent_node_id, role_node_id))
    }

    /// version_replacements — Ce qu'elle fait : les remplacements que la version voit : ceux de l'ouvert, puis ceux des gelés du plus
    /// récent au plus ancien ; pour un même ancien nœud, le plus récent gagne.
    fn version_replacements(&self, version_id: VersionId) -> Result<FxHashMap<NodeId, NodeId>, TakalayaError> {
        let version = self.version(version_id)?;
        let mut replacements: FxHashMap<NodeId, NodeId> = version.open_replaced.clone();
        for frozen_replaced in version.frozen_replaced.iter().rev() {
            for (&old_node_id, &new_node_id) in frozen_replaced {
                replacements.entry(old_node_id).or_insert(new_node_id);
            }
        }
        Ok(replacements)
    }

    /// version_texts — Ce qu'elle fait : les textes donnés aux nœuds neufs que la version voit (`version_set_text`) : ceux de l'ouvert,
    /// puis ceux des gelés du plus récent au plus ancien ; pour un même nœud, le plus récent gagne.
    fn version_texts(&self, version_id: VersionId) -> Result<FxHashMap<NodeId, Box<str>>, TakalayaError> {
        let version = self.version(version_id)?;
        let mut texts: FxHashMap<NodeId, Box<str>> = version.open_texts.clone();
        for frozen_texts in version.frozen_texts.iter().rev() {
            for (&node_id, text) in frozen_texts {
                texts.entry(node_id).or_insert_with(|| text.clone());
            }
        }
        Ok(texts)
    }

    // ════ les étendues, les textes, le rendu (F7, D70) ════

    /// set_source — À quoi ça sert : le texte source d'un calque fichier, octet pour octet : ce que le rendu recopie autour des nœuds
    /// modifiés. Exemple : `set_source(dates, "FORME_DATE = …\n")`. Refus : un nœud qui n'est pas un calque (`NotACalque`).
    /// Ce qu'elle fait : `check_calque` ; `Memory::set_source`.
    pub fn set_source(&mut self, file_calque_node_id: NodeId, text: &str) -> Result<(), TakalayaError> {
        self.check_calque(file_calque_node_id)?;
        self.memory.set_source(file_calque_node_id, text);
        Ok(())
    }

    /// source — Exemple : `source(dates)` rend le texte posé ; un calque sans texte, rien. Ce qu'elle fait : `Memory::source`.
    pub fn source(&self, file_calque_node_id: NodeId) -> Option<&str> {
        self.memory.source(file_calque_node_id)
    }

    /// set_span — À quoi ça sert : l'endroit du texte d'où vient un nœud (octets, fin exclue) : pour citer et pour rendre.
    /// Exemple : `set_span(littéral, dates, 13, 35)`. Refus : un nœud inexistant (`Memory(NENode)`), un fichier qui n'est pas un calque
    /// (`NotACalque`), une étendue à l'envers, hors du texte, ou qui coupe un caractère UTF-8 (`BadSpan`).
    /// Ce qu'elle fait : les refus (le texte n'est vérifié que s'il est posé) ; `Memory::set_span`.
    pub fn set_span(&mut self, node_id: NodeId, file_calque_node_id: NodeId, start: u32, end: u32) -> Result<(), TakalayaError> {
        if !self.memory.exists(node_id) {
            return Err(MemoryError::NENode.into());
        }
        self.check_calque(file_calque_node_id)?;
        if !self.span_fits(file_calque_node_id, start, end) {
            return Err(TakalayaError::BadSpan { node: node_id, start, end });
        }
        self.memory.set_span(node_id, file_calque_node_id, start, end);
        Ok(())
    }

    /// span_fits — Ce qu'elle fait : vrai si l'étendue est à l'endroit et, quand le texte du fichier est posé, tient dedans sans couper
    /// un caractère UTF-8 (le refus `BadSpan` de `set_span` et d'`occurrence_in`).
    fn span_fits(&self, file_calque_node_id: NodeId, start: u32, end: u32) -> bool {
        start <= end
            && !self.memory.source(file_calque_node_id).is_some_and(|text| {
                end as usize > text.len() || !text.is_char_boundary(start as usize) || !text.is_char_boundary(end as usize)
            })
    }

    /// occurrence_in — À quoi ça sert (D74) : écrire un composé LU DANS UN TEXTE, à son endroit : chaque occurrence reste un nœud, avec
    /// sa propre étendue. `compound_in` seul donne un seul nœud à deux composés de même forme dans le même calque (le hash-consing) : les
    /// deux `n` lus dans `return n is not None and 1000 <= n <= 2100` (`est_annee`, poc/ingestion/dates.py) seraient un nœud, avec une
    /// étendue, et le rendu comme le renommage perdraient l'autre. La partie `octet` (69) — l'octet où l'occurrence commence dans le
    /// texte de son fichier — les sépare ; comme l'ancrage `dans`, elle ne se projette pas (`Layout::projects`) : le profil compte
    /// toujours « `n` lu 2 fois dans `est_annee` », et `matching` sur la forme sans `octet` retrouve toutes les occurrences.
    /// Exemple : `occurrence_in(est_annee, nom, &[(nom_du_nom, n)], dates, 10412, 10413)` rend #n1, `…, 10439, 10440)` rend #n2 ≠ #n1 ;
    /// `span(n1) = (dates, 10412, 10413)` ; relire la même occurrence (même forme, même octet, même étendue) rend #n1, compté 2.
    /// Refus, sans rien écrire : un calque ou un fichier qui n'en est pas un (`NotACalque`), une étendue impossible (`BadSpan`, nœud 0),
    /// une règle du schéma violée (`Schema`), la même forme au même octet avec une autre étendue (`OccurrenceTaken` : une occurrence
    /// déplacée par un `fold_into` dont l'octet de naissance est réutilisé).
    /// Ce qu'elle fait : 1. les refus de calque, d'étendue et de règles ; 2. si le nombre de l'octet existe déjà et qu'un composé de
    /// cette forme à cet octet existe (`find`), son étendue doit être celle-ci ; 3. le nombre (`number`, D45), les parties plus
    /// `(OCTET, nombre)` et `(DANS, calque)`, `compound` (D100 : les vérifications de `compound_in` sont celles de l'étape 1) ; 4. l'étendue d'un composé neuf (`Memory::set_span`) ; 5. rend l'id.
    pub fn occurrence_in(
        &mut self,
        calque_node_id: NodeId,
        head_node_id: NodeId,
        parts: &[(NodeId, NodeId)],
        file_calque_node_id: NodeId,
        start: u32,
        end: u32,
    ) -> Result<NodeId, TakalayaError> {
        self.check_calque(calque_node_id)?;
        self.check_calque(file_calque_node_id)?;
        if !self.span_fits(file_calque_node_id, start, end) {
            return Err(TakalayaError::BadSpan { node: 0, start, end });
        }
        self.check_compound(calque_node_id, head_node_id, parts)?;
        let start_text = start.to_string();
        let mut occurrence_parts = Vec::with_capacity(parts.len() + 2);
        occurrence_parts.extend_from_slice(parts);
        if let Some(existing_octet_node_id) = self.id(&start_text) {
            occurrence_parts.push((OCTET, existing_octet_node_id));
            occurrence_parts.push((DANS, calque_node_id));
            if let Some(existing_node_id) = self.find(head_node_id, &occurrence_parts)
                && self.memory.span(existing_node_id) != Some((file_calque_node_id, start, end))
            {
                return Err(TakalayaError::OccurrenceTaken { node: existing_node_id, start });
            }
            occurrence_parts.truncate(parts.len());
        }
        let octet_node_id = self.number(&start_text)?;
        occurrence_parts.push((OCTET, octet_node_id));
        occurrence_parts.push((DANS, calque_node_id));
        // D100 : `compound`, pas `compound_in` : le calque et les règles sont déjà vérifiés ci-dessus ; `compound_in` les revérifiait sur
        // les mêmes parties plus `octet`, un rôle du noyau que les règles sautent (`is_kernel`) — le même verdict, une seconde fois.
        let (node_id, created) = self.compound(head_node_id, &occurrence_parts, 1)?;
        if created {
            self.memory.set_span(node_id, file_calque_node_id, start, end);
        }
        Ok(node_id)
    }

    /// span — Exemple : `span(littéral)` rend `Some((dates, 13, 35))`. Ce qu'elle fait : `Memory::span`.
    pub fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.memory.span(node_id)
    }

    /// span_line — À quoi ça sert : citer « ligne 14 » : le numéro de ligne (à partir de 1) où commence l'étendue d'un nœud.
    /// Exemple : un nœud dont l'étendue commence au premier octet de la troisième ligne rend `Some(3)`.
    /// Ce qu'elle fait : 1 plus le nombre de `\n` du texte source avant le début de l'étendue ; rien sans étendue ou sans texte.
    pub fn span_line(&self, node_id: NodeId) -> Option<u32> {
        let (file_node_id, start, _) = self.memory.span(node_id)?;
        let text = self.memory.source(file_node_id)?;
        Some(1 + text.as_bytes()[..start as usize].iter().filter(|&&byte| byte == b'\n').count() as u32)
    }

    /// render_source — À quoi ça sert : le texte d'un fichier tel qu'une version le voit (F7, D89) : le texte source où chaque nœud
    /// remplacé est écrit par son remplaçant, chaque nœud dont la version a changé les parties réécrit au plus près, chaque nœud neuf
    /// écrit par la règle de son type (D87) ; tout le reste garde ses octets, commentaires et blancs compris. Sans version,
    /// `render_source(f, None)` rend `f` octet pour octet.
    /// Exemple : après `version_replace(v, motif1, motif2)`, `render_source(dates, Some(v))` ne change que les octets du motif ; après
    /// l'ajout du paramètre#2 `strict` à `est_date`, la ligne `def est_date(base: str, strict: bool=False) -> bool:` seule change.
    /// Refus : un calque sans texte (`NoSource`), une version inconnue (`NoVersion`), un nœud neuf sans texte, sans nom et sans gabarit
    /// (`NoText`).
    /// Ce qu'elle fait : le texte source sans version ; sinon `Renderer::render_file` (render.rs).
    pub fn render_source(&self, file_calque_node_id: NodeId, version_id: Option<VersionId>) -> Result<String, TakalayaError> {
        let text = self.memory.source(file_calque_node_id).ok_or(TakalayaError::NoSource(file_calque_node_id))?;
        let Some(version_id) = version_id else { return Ok(text.to_string()) };
        Ok(Renderer::new(self, Some(file_calque_node_id), Some(version_id), false)?.render_file()?.text)
    }
}

// ════ D155 à D159 : les lectures du calque de travail à travers une version, la fourche, la vie d'une partie ════

/// Les noms vus par une version (D156) : ce que `Takalaya::version_name` rend, nœud par nœud, porté par le trait `Names` pour que les
/// lectures génériques de `lines.rs` (`node_lines`, `name_key`, `nodes_with_name`, `short_texts`) voient les noms de la version — un calque
/// créé (« g »), un nœud renommé (D123), un texte posé par `version_set_text` (« y ») — là où elles ne voyaient que la base (un nœud neuf
/// rendait 0 à `F_NAME_NODE` et `NO_NAME_KEY`). La portée (`scoped_nodes_of`) est celle de la base corrigée par les changements de noms de la
/// version, dans l'ordre (la règle de `version_scope_candidates`, pour un texte sur tous les calques).
pub struct VersionNames<'a> {
    takalaya: &'a Takalaya,
    version: &'a Version,
    changes: Vec<NameChange>,
}

impl VersionNames<'_> {
    /// version_text — Ce qu'elle fait : le texte posé sur un nœud neuf par `version_set_text` : l'ouvert, puis les gelés du plus récent au
    /// plus ancien.
    fn version_text(&self, node_id: NodeId) -> Option<&str> {
        self.version
            .open_texts
            .get(&node_id)
            .or_else(|| self.version.frozen_texts.iter().rev().find_map(|texts| texts.get(&node_id)))
            .map(|text| &**text)
    }
}

impl crate::form::Names for VersionNames<'_> {
    /// name_of — Ce qu'elle fait (D156) : la règle de `version_name` (le dernier renommage, puis le calque créé, puis la base), et à défaut le
    /// texte posé par la version (`version_set_text`) : un littéral neuf « 1 » a « 1 » pour nom.
    fn name_of(&self, node_id: NodeId) -> Option<&str> {
        let renamed = self
            .version
            .open_names
            .iter()
            .rev()
            .chain(self.version.frozen_names.iter().rev().flat_map(|names| names.iter().rev()))
            .find(|change| change.node == node_id && change.add && change.primary)
            .map(|change| change.name.as_str());
        let created = || {
            self.version
                .open_calques
                .iter()
                .rev()
                .chain(self.version.frozen_calques.iter().rev().flat_map(|calques| calques.iter().rev()))
                .find(|(calque_node_id, _, _)| *calque_node_id == node_id)
                .map(|(_, _, name)| name.as_str())
        };
        renamed.or_else(created).or_else(|| self.takalaya.name(node_id)).or_else(|| self.version_text(node_id))
    }
    fn span_of(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.takalaya.memory.span(node_id)
    }
    fn notion_of(&self, text: &str) -> Option<NodeId> {
        self.takalaya.symbols.id_in(self.takalaya.lang, text)
    }
    /// scoped_nodes_of — Ce qu'elle fait (D156) : les (calque, nœud) que le texte nomme dans une portée de la base, corrigés par les
    /// changements de noms de la version pour ce texte, dans l'ordre : un ajout dans un calque remplace ce que le texte y nommait, un retrait
    /// ôte le nœud ; triés.
    fn scoped_nodes_of(&self, text: &str) -> Vec<(NodeId, NodeId)> {
        let mut entries = crate::form::Names::scoped_nodes_of(self.takalaya, text);
        for change in self.changes.iter().filter(|change| change.name == text) {
            if change.add {
                entries.retain(|&(scope, _)| scope != change.scope);
                entries.push((change.scope, change.node));
            } else {
                entries.retain(|&(scope, node_id)| !(scope == change.scope && node_id == change.node));
            }
        }
        entries.sort_unstable();
        entries.dedup();
        entries
    }
}

impl Takalaya {
    /// version_write_key — À quoi ça sert (D171) : la clé de CE QUE la version a écrit, indépendante des ids neufs et des `commit_version` :
    /// deux essais qui font les mêmes écritures ont la même clé (G7 cas 4, G8 r7, r21, r22 : « cet essai a déjà été testé, avec ce verdict »
    /// — 118 seconds essais identiques au premier en P5). Cortex écrit ensuite `essai{clé: «…», verdict: «échec»}` dans la version de la tâche
    /// et le retrouve par `find_in` (D163) ou `nodes_with_name` (D151).
    /// Exemple : deux versions sur `a.py` qui créent chacune `appel{fonction: f, argument#1: x}` puis le retirent ont la même clé ; une
    /// troisième qui crée `appel{fonction: f, argument#1: y}` une autre ; une version vide rend `(clé du vide, 0)`.
    /// Ce qu'elle fait : `tutors::WriteKey` : chaque étape (gelée puis l'ouvert) : son `Layer`, ses remplacements, ses textes, ses noms et ses
    /// calques créés ; un id est neuf s'il n'a aucune arête dans la base (l'octet de naissance d'une occurrence neuve compris).
    pub fn version_write_key(&self, version_id: VersionId) -> Result<(u64, usize), TakalayaError> {
        let version = self.version(version_id)?;
        let mut key = crate::tutors::WriteKey::default();
        for layer in version.frozen.iter().map(|layer| &**layer).chain(std::iter::once(&version.open)) {
            key.layer(layer);
        }
        for replaced in version.frozen_replaced.iter().chain(std::iter::once(&version.open_replaced)) {
            for (&old_node_id, &new_node_id) in replaced {
                key.replaced(old_node_id, new_node_id);
            }
        }
        for texts in version.frozen_texts.iter().chain(std::iter::once(&version.open_texts)) {
            for (&node_id, text) in texts {
                key.text(node_id, text);
            }
        }
        for calques in version.frozen_calques.iter().chain(std::iter::once(&version.open_calques)) {
            for (calque_node_id, parent_node_id, name) in calques {
                key.name(*parent_node_id, name, *calque_node_id, true);
            }
        }
        for names in version.frozen_names.iter().chain(std::iter::once(&version.open_names)) {
            for change in names {
                key.name(change.scope, &change.name, change.node, change.add);
            }
        }
        // neuf = sans aucune arête dans la base : `memory.exists` ne suffit pas (le magasin dense tient pour existant tout id sous le plus
        // grand id touché, et une version sans ids propres prend ses ids au compteur de la base, entre des notions que la base apprend)
        let has_edges = |node_id: NodeId| self.memory.out(node_id).is_some_and(|table| !table.is_empty()) || self.memory.r#in(node_id).is_some_and(|table| !table.is_empty());
        Ok(key.finish(|node_id| !has_edges(node_id)))
    }

    /// version_name_reader — À quoi ça sert (D156) : les noms vus par une version, pour les lectures génériques de `lines.rs`.
    /// Exemple : `version_name_reader(v)?.name_of(g_créé)` rend `Some("g")`. Ce qu'elle fait : la version, ses changements de noms.
    pub fn version_name_reader(&self, version_id: VersionId) -> Result<VersionNames<'_>, TakalayaError> {
        Ok(VersionNames { takalaya: self, version: self.version(version_id)?, changes: self.version_names(version_id)? })
    }

    /// born_in_version — À quoi ça sert (D175) : « ce nœud est-il né dans cette version ? » (`FLAG_NEW`, D157). Exemple : dans une version SANS
    /// ids propres, deux `version_occurrence_in` de suite : la première occurrence a l'id 126, puis l'octet de naissance de la seconde est une
    /// notion que la BASE apprend (id 128) — le magasin dense de la base tient alors pour existant tout id sous 129, et `memory.exists(126)`
    /// répondait vrai : la première occurrence perdait `FLAG_NEW`.
    /// Ce qu'elle fait : vrai si la base ne l'a pas ; ou si la base n'a aucune arête pour lui (ni sortante ni entrante) et qu'une étape de la
    /// version lui a écrit une arête sortante.
    fn born_in_version(&self, version: &Version, node_id: NodeId) -> bool {
        if !self.memory.exists(node_id) {
            return true;
        }
        let base_edges = self.memory.out(node_id).is_some_and(|table| !table.is_empty()) || self.memory.r#in(node_id).is_some_and(|table| !table.is_empty());
        !base_edges && version.frozen.iter().map(|layer| &**layer).chain(std::iter::once(&version.open)).any(|layer| layer.adds.out(node_id).is_some_and(|table| !table.is_empty()) || layer.sets.out(node_id).is_some_and(|table| !table.is_empty()))
    }

    /// version_line_flags — Ce qu'elle fait (D157) : lève sur chaque ligne existante de `lines` les drapeaux que seule la version connaît :
    /// `FLAG_NEW` (le nœud n'existe pas dans la base), `FLAG_REPLACED` (la version l'a remplacé), `FLAG_TOUCHED` (la version a écrit une de
    /// ses arêtes sortantes).
    pub(crate) fn version_line_flags(&self, version_id: VersionId, lines: &mut crate::lines::NodeLines) -> Result<(), TakalayaError> {
        use crate::lines::{FLAG_EXISTS, FLAG_NEW, FLAG_REPLACED, FLAG_TOUCHED, F_FLAGS, F_ID, LINE_FIELDS};
        let version = self.version(version_id)?;
        let replaced = |node_id: NodeId| version.open_replaced.contains_key(&node_id) || version.frozen_replaced.iter().any(|replaced| replaced.contains_key(&node_id));
        let touched = |node_id: NodeId| version.open_touched.contains(&node_id) || version.frozen_touched.iter().any(|touched| touched.contains(&node_id));
        for line in lines.lines.chunks_mut(LINE_FIELDS) {
            if line[F_FLAGS] & FLAG_EXISTS == 0 {
                continue;
            }
            let node_id = line[F_ID];
            if self.born_in_version(version, node_id) {
                line[F_FLAGS] |= FLAG_NEW;
            }
            if replaced(node_id) {
                line[F_FLAGS] |= FLAG_REPLACED;
            }
            if touched(node_id) {
                line[F_FLAGS] |= FLAG_TOUCHED;
            }
        }
        Ok(())
    }

    /// fork_version — À quoi ça sert (D158) : ouvrir une version SUR LA TÊTE d'une autre : la nouvelle voit tout ce que la première a écrit
    /// jusqu'ici (ses étapes gelées, son ouvert, ses remplacements, ses textes, ses noms, ses calques créés, ses vecteurs d'activation) et
    /// continue seule : ce qu'elle écrit ensuite, la première ne le voit pas, et ce que la première écrit ensuite, elle ne le voit pas — la
    /// fourche d'un processus. C'est ce que `essais(env, joueurs)` de Cortex (P4 §8) demandait : K essais qui partent de ce que la tâche a
    /// déjà écrit dans sa version du code, au lieu de K versions vides.
    /// Exemple : la version 0 écrit `f(y)` à la place du second `f(x)` ; `fork_version(0)` rend 1 ; `version_render_source(1, a.py)` montre
    /// `f(y)` ; la version 1 retire le troisième appel : la version 0 le voit toujours ; `drop_version(1)` ne change rien à la version 0 ;
    /// `fold_into(1)` verse les deux écritures dans la base. Refus : `NoVersion`.
    /// Ce qu'elle fait : `open_version_with(même calque, ids propres si la première en a)` — la fourche a sa PROPRE plage d'ids (D112 : deux
    /// versions ouvertes ne se donnent jamais le même id ; les nœuds copiés gardent les ids de la première, que la fourche ne redonne pas) ;
    /// puis la copie : les calques gelés sont partagés (`Arc`, rien n'est copié : geler la première par `commit_version` avant de fourcher rend
    /// la fourche presque gratuite), l'ouvert est copié (`Layer: Clone`, ses deux mémoires creuses), avec toutes les tables de la version.
    pub fn fork_version(&mut self, parent_version_id: VersionId) -> Result<VersionId, TakalayaError> {
        let (calque_node_id, own_ids) = {
            let parent = self.version(parent_version_id)?;
            (parent.calque, parent.own_ids.is_some())
        };
        let child_version_id = self.open_version_with(calque_node_id, own_ids)?;
        let parent = self.version(parent_version_id)?;
        let copy = Version {
            calque: parent.calque,
            frozen: parent.frozen.clone(),
            frozen_replaced: parent.frozen_replaced.clone(),
            open: parent.open.clone(),
            open_replaced: parent.open_replaced.clone(),
            frozen_texts: parent.frozen_texts.clone(),
            open_texts: parent.open_texts.clone(),
            frozen_rebuilt: parent.frozen_rebuilt.clone(),
            open_rebuilt: parent.open_rebuilt.clone(),
            frozen_touched: parent.frozen_touched.clone(),
            open_touched: parent.open_touched.clone(),
            frozen_calques: parent.frozen_calques.clone(),
            open_calques: parent.open_calques.clone(),
            frozen_names: parent.frozen_names.clone(),
            open_names: parent.open_names.clone(),
            own_ids: None,
            rules_written: parent.rules_written,
            vectors: parent.vectors.clone(),
        };
        let child = self.versions.get_mut(&child_version_id).ok_or(TakalayaError::NoVersion(child_version_id))?;
        let own_ids = child.own_ids.take();
        *child = copy;
        child.own_ids = own_ids;
        Ok(child_version_id)
    }

    /// version_parts_alive — À quoi ça sert (D159) : les parties d'un fait avec, pour chacune, « sa cible vit-elle encore ? » : une note
    /// `note{cible: X}` écrite dans la version de la tâche vise un nœud `X` né dans la version du code ; après `rewind_version` de celle-ci,
    /// `X` n'existe plus et rien ne le disait (`version_parts` rend toujours `(cible, X)`). Une partie vit si son nœud existe dans le pli de
    /// la version lue ; sinon, si c'est un id d'une version à ids propres (D112), si la version qui possède cette plage est ouverte et l'a
    /// encore ; sinon s'il est dans la base.
    /// Exemple : la version 0 (la tâche) écrit `note{cible: appel_neuf}` où `appel_neuf` est né dans la version 1 (le code) ;
    /// `version_parts_alive(0, note)` rend `[(cible, appel_neuf, true), …]` ; après `rewind_version(1)` : `(cible, appel_neuf, false)` ; une
    /// partie qui vise la base (`site: f`) reste vraie. Refus : `NoVersion`.
    /// Ce qu'elle fait : `version_parts`, puis `node_alive` pour chaque cible.
    pub fn version_parts_alive(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<Vec<(NodeId, NodeId, bool)>, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        let parts = reader.parts(compound_node_id);
        Ok(parts.into_iter().map(|(role_node_id, part_node_id)| (role_node_id, part_node_id, self.node_alive(version_id, &reader, part_node_id))).collect())
    }

    /// version_dead_parts — À quoi ça sert (D159) : d'un lot de faits, les parties dont la cible est morte : `[(fait, rôle, cible)]`, dans
    /// l'ordre des faits puis des parties — ce que le pilote retire de son calque de travail ou marque. Exemple : après `rewind_version(code)`,
    /// `version_dead_parts(tâche, &[note_1, note_2])` rend `[(note_2, cible, appel_neuf)]`. Ce qu'elle fait : `version_parts_alive` filtré.
    pub fn version_dead_parts(&self, version_id: VersionId, compound_node_ids: &[NodeId]) -> Result<Vec<(NodeId, NodeId, NodeId)>, TakalayaError> {
        let reader = self.version_reader(version_id)?;
        let mut dead: Vec<(NodeId, NodeId, NodeId)> = Vec::new();
        for &compound_node_id in compound_node_ids {
            for (role_node_id, part_node_id) in reader.parts(compound_node_id) {
                if !self.node_alive(version_id, &reader, part_node_id) {
                    dead.push((compound_node_id, role_node_id, part_node_id));
                }
            }
        }
        Ok(dead)
    }

    /// node_alive — Ce qu'elle fait (D159) : « ce nœud vit-il ? » vu d'une version. Un id né dans une version à ids propres (D112) appartient
    /// à la plage (`slot`) d'UNE version : si c'est celle de la version lue, il vit s'il est dans son pli ; sinon il vit si la version ouverte
    /// qui possède sa plage l'a encore (le pli de la version lue ne fait pas foi : y écrire `note{cible: X}` y a créé le miroir de `X`, qui
    /// n'est pas `X`). Un id de la base vit s'il est dans le pli ou dans la base.
    fn node_alive(&self, version_id: VersionId, reader: &Fold<'_>, node_id: NodeId) -> bool {
        if is_version_local(node_id) {
            let slot = (node_id - VERSION_IDS_BASE) / VERSION_IDS_WIDTH;
            if self.versions.get(&version_id).and_then(|version| version.own_ids.as_ref()).is_some_and(|own| own.slot == slot) {
                return reader.exists(node_id);
            }
            return self
                .versions
                .values()
                .filter(|version| version.own_ids.as_ref().is_some_and(|own| own.slot == slot))
                .any(|version| Fold::new(&self.memory, &version.frozen, Some(&version.open)).exists(node_id));
        }
        reader.exists(node_id) || self.memory.exists(node_id)
    }
}

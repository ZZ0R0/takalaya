//! Les versions posées sur une `Archive` (D149, plan de fusion F1). Une version de la façade (`version.rs`) est une pile de `Layer` lue par
//! un `Fold` par-dessus la `Memory` chargée ; ici la même pile est lue par un `Fold<'_, ArchivedView>` par-dessus le FICHIER MAPPÉ : ouvrir
//! une base de 1,8 Go et y poser un trou ou une tâche coûte l'ouverture de l'archive (quelques dizaines de microsecondes, 0 octet résident)
//! au lieu de `Takalaya::load` (~5 s, ~2 Go).
//!
//! Ce qui change par rapport à `version.rs` : les ids neufs viennent d'un compteur qui repart du premier id libre de l'archive (`allocated()`,
//! partagé par toutes les versions de l'archive : la base ne grandit pas, aucun id n'est repris) ; les nombres (l'octet de naissance d'une
//! occurrence, D91) sont des nœuds de la version, pas de la table des noms ; la portée de la base se lit dans les tables archivées ; les
//! règles passent par `schema::uncached` ; et **`fold_into` n'existe pas** (l'archive est en lecture seule) : la version s'EXPORTE
//! (`version_operations`, le journal de ses écritures, dans l'ordre) pour être rejouée sur la base chargée par qui veut la garder.
//!
//! Ce qui n'est pas repris (consigné dans le rapport) : la reconstruction des parents après un remplacement (D78 : `version_replace` note le
//! remplacement, le rendu l'applique, mais les composés qui contiennent l'ancien nœud ne sont pas recréés), le renommage et le déplacement
//! de calque (D108, D123), les règles écrites dans une version (D85), les versions sur `Archives` (plusieurs bases).
use crate::archive::ArchivedView;
use crate::calque::{is_calque, is_in_subtree, path, resolve_scoped, Lookup, Scoped};
use crate::layer::{freeze, stack_compound, Fold, Layer, Read};
use crate::memory::{MemoryError, Skeleton};
use crate::render::Renderer;
use crate::reserved::{CALQUE, DANS, EST, KIND, OCTET, TYPE};
use crate::schema::{check_closed_value, check_closed_values, check_compound_rules, check_contains_rule, check_link_rules, uncached};
use crate::vectors::VersionVectors;
use crate::version::VersionId;
use crate::{Count, NodeId, TakalayaError};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// Une écriture d'une version posée sur une archive, telle que le journal la garde : ce que `version_operations` exporte, à rejouer sur la
/// base chargée (`occurrence_in`, `denote_in_calque`, `set_text`…) par qui veut consolider. Les ids de nœuds nés dans la version (≥
/// `allocated()` de l'archive) sont ceux de la version : le rejoueur les traduit au fil des créations.
#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    CompoundIn { node: NodeId, calque: NodeId, head: NodeId, parts: Vec<(NodeId, NodeId)>, count: Count, created: bool },
    OccurrenceIn { node: NodeId, calque: NodeId, head: NodeId, parts: Vec<(NodeId, NodeId)> },
    Accumulate { source: NodeId, role: NodeId, target: NodeId, count: Count },
    Set { source: NodeId, role: NodeId, target: NodeId, count: Count },
    Fact { source: NodeId, role: NodeId, target: NodeId },
    Retire { compound: NodeId },
    Replace { old: NodeId, new: NodeId },
    SetText { node: NodeId, text: String },
    CreateCalque { node: NodeId, parent: NodeId, type_node: NodeId, name: String },
    DenoteInCalque { calque: NodeId, text: String, node: NodeId },
}

/// Un nom écrit (`add`) ou retiré dans la portée d'un calque par la version (la règle de D108, reprise).
#[derive(Clone, Debug)]
struct ScopeChange {
    scope: NodeId,
    name: String,
    node: NodeId,
    add: bool,
}

/// Ce qu'une étape (gelée ou ouverte) porte en plus de son `Layer` : remplacements, textes, noms, calques créés, nœuds touchés, noms des
/// nœuds neufs (l'octet de naissance), et le journal de ses écritures.
#[derive(Default)]
struct StepData {
    replaced: FxHashMap<NodeId, NodeId>,
    texts: FxHashMap<NodeId, Box<str>>,
    names: Vec<ScopeChange>,
    calques: Vec<(NodeId, NodeId, String)>,
    touched: FxHashSet<NodeId>,
    node_names: FxHashMap<NodeId, String>,
    journal: Vec<Operation>,
}

impl StepData {
    /// is_empty — Ce qu'elle fait : vrai si l'étape n'a rien noté (le `Layer` est regardé à part).
    fn is_empty(&self) -> bool {
        self.replaced.is_empty() && self.texts.is_empty() && self.names.is_empty() && self.calques.is_empty() && self.node_names.is_empty() && self.journal.is_empty()
    }
}

/// Une version posée sur une archive : son point d'attache, ses étapes gelées (calques + données), l'ouvert, ses vecteurs d'activation.
pub struct ArchiveVersion {
    calque: Option<NodeId>,
    frozen: Vec<Arc<Layer>>,
    frozen_data: Vec<StepData>,
    open: Layer,
    open_data: StepData,
    vectors: VersionVectors,
}

impl ArchiveVersion {
    /// fold — Ce qu'elle fait : le pli de la pile sur l'archive.
    fn fold<'a>(&'a self, view: &'a ArchivedView) -> Fold<'a, ArchivedView> {
        Fold::new(view, &self.frozen, Some(&self.open))
    }

    /// steps — Ce qu'elle fait : les données des étapes, gelées puis l'ouverte, du plus ancien au plus récent.
    fn steps(&self) -> impl DoubleEndedIterator<Item = &StepData> {
        self.frozen_data.iter().chain(std::iter::once(&self.open_data))
    }

    /// names — Ce qu'elle fait : les changements de portée, dans l'ordre : les calques créés (leur nom dans le parent), puis les noms.
    fn names(&self) -> Vec<ScopeChange> {
        let calques = self.steps().flat_map(|step| step.calques.iter()).map(|(calque_node_id, parent_node_id, name)| ScopeChange { scope: *parent_node_id, name: name.clone(), node: *calque_node_id, add: true });
        calques.chain(self.steps().flat_map(|step| step.names.iter()).cloned()).collect()
    }

    /// replacements — Ce qu'elle fait : tous les remplacements, le plus récent gagne.
    fn replacements(&self) -> FxHashMap<NodeId, NodeId> {
        let mut replacements = FxHashMap::default();
        for step in self.steps() {
            replacements.extend(step.replaced.iter().map(|(&old, &new)| (old, new)));
        }
        replacements
    }

    /// texts — Ce qu'elle fait : tous les textes, le plus récent gagne.
    fn texts(&self) -> FxHashMap<NodeId, Box<str>> {
        let mut texts = FxHashMap::default();
        for step in self.steps() {
            texts.extend(step.texts.iter().map(|(&node_id, text)| (node_id, text.clone())));
        }
        texts
    }

    /// touched — Ce qu'elle fait : l'union des nœuds touchés.
    fn touched(&self) -> FxHashSet<NodeId> {
        self.steps().flat_map(|step| step.touched.iter().copied()).collect()
    }
}

/// Les versions ouvertes sur une archive, et le compteur d'ids qu'elles partagent (il repart du premier id libre de l'archive : la base
/// ne grandit pas, aucun id n'est repris par la base ; deux versions de la même archive ne se donnent jamais le même id).
pub struct ArchiveVersions {
    ids: crate::ids::IdSpace,
    table: FxHashMap<VersionId, ArchiveVersion>,
}

impl ArchiveVersions {
    /// new — Ce qu'elle fait : un compteur qui repart de `allocated` (le premier id libre de l'archive), aucune version.
    pub fn new(allocated: NodeId) -> ArchiveVersions {
        ArchiveVersions { ids: crate::ids::IdSpace::starting_at(allocated), table: FxHashMap::default() }
    }

    /// get — Ce qu'elle fait : la version de ce numéro, ou `NoVersion`.
    fn get(&self, version_id: VersionId) -> Result<&ArchiveVersion, TakalayaError> {
        self.table.get(&version_id).ok_or(TakalayaError::NoVersion(version_id))
    }

    /// get_mut — Ce qu'elle fait : la même, en écriture.
    fn get_mut(&mut self, version_id: VersionId) -> Result<&mut ArchiveVersion, TakalayaError> {
        self.table.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))
    }
}

/// check_node — Ce qu'elle fait : le refus `OutsideVersion` (D69) : un nœud hors du sous-arbre du calque d'attache (rangé dedans, ou dont
/// l'étendue est dans un fichier du sous-arbre) ; rien à vérifier sans point d'attache.
fn check_node(view: &ArchivedView, version: &ArchiveVersion, fold: &Fold<'_, ArchivedView>, node_id: NodeId) -> Result<(), TakalayaError> {
    let Some(calque_node_id) = version.calque else { return Ok(()) };
    let inside = is_in_subtree(fold, node_id, calque_node_id) || view.span(node_id).is_some_and(|(file_node_id, _, _)| is_in_subtree(fold, file_node_id, calque_node_id));
    if inside { Ok(()) } else { Err(TakalayaError::OutsideVersion { calque: calque_node_id, node: node_id }) }
}

/// check_exists — Ce qu'elle fait : `Memory(NENode)` si un des nœuds n'existe ni dans l'archive ni dans la pile.
fn check_exists(fold: &Fold<'_, ArchivedView>, node_ids: &[NodeId]) -> Result<(), TakalayaError> {
    if node_ids.iter().all(|&node_id| fold.exists(node_id)) { Ok(()) } else { Err(MemoryError::NENode.into()) }
}

impl ArchivedView {
    /// versions_lock — Ce qu'elle fait : le verrou des versions (un verrou empoisonné est repris : les données restent cohérentes, chaque
    /// écriture est faite entièrement ou refusée avant de toucher la pile).
    fn versions_lock(&self) -> std::sync::MutexGuard<'_, ArchiveVersions> {
        self.versions.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// read_version — Ce qu'elle fait : une lecture à travers une version : son pli sur l'archive, sous le verrou.
    fn read_version<T>(&self, version_id: VersionId, read: impl FnOnce(&ArchiveVersion, &Fold<'_, ArchivedView>) -> Result<T, TakalayaError>) -> Result<T, TakalayaError> {
        let guard = self.versions_lock();
        let version = guard.get(version_id)?;
        let fold = version.fold(self);
        read(version, &fold)
    }

    // ════ ouvrir, geler, rembobiner, jeter ════

    /// open_version — À quoi ça sert (D149) : poser une version sur une archive : le trou d'un exercice (P3) ou la tâche d'un agent dans
    /// `code-stdlib.rkyv` (330 Mo), sans charger la base.
    /// Exemple : `view.open_version(Some(log_py))` rend 0 ; une seconde rend 1 ; après `drop_version(0)`, 0 est redonné. Refus : un nœud
    /// qui n'est pas un calque (`NotACalque`), inexistant (`Memory(NENode)`).
    /// Ce qu'elle fait : les refus ; le plus petit numéro libre ; une version vide (un ouvert de la disposition de l'archive).
    pub fn open_version(&self, calque_node_id: Option<NodeId>) -> Result<VersionId, TakalayaError> {
        if let Some(calque_node_id) = calque_node_id {
            if !self.memory().exists(calque_node_id) {
                return Err(MemoryError::NENode.into());
            }
            if !is_calque(self, calque_node_id) {
                return Err(TakalayaError::NotACalque(calque_node_id));
            }
        }
        let mut guard = self.versions_lock();
        let version_id = (0..).find(|candidate| !guard.table.contains_key(candidate)).expect("un numéro libre");
        guard.table.insert(
            version_id,
            ArchiveVersion { calque: calque_node_id, frozen: Vec::new(), frozen_data: Vec::new(), open: Layer::new(self.layout()), open_data: StepData::default(), vectors: VersionVectors::default() },
        );
        Ok(version_id)
    }

    /// open_versions — Exemple : `[0, 2]` quand la 1 a été jetée. Ce qu'elle fait : les numéros ouverts, triés.
    pub fn open_versions(&self) -> Vec<VersionId> {
        let mut version_ids: Vec<VersionId> = self.versions_lock().table.keys().copied().collect();
        version_ids.sort_unstable();
        version_ids
    }

    /// version_calque — Ce qu'elle fait : le point d'attache de la version.
    pub fn version_calque(&self, version_id: VersionId) -> Result<Option<NodeId>, TakalayaError> {
        Ok(self.versions_lock().get(version_id)?.calque)
    }

    /// drop_version — Ce qu'elle fait : retire la version (ses ids ne sont pas redonnés).
    pub fn drop_version(&self, version_id: VersionId) -> Result<(), TakalayaError> {
        self.versions_lock().table.remove(&version_id).map(|_| ()).ok_or(TakalayaError::NoVersion(version_id))
    }

    /// commit_version — Ce qu'elle fait (D111) : l'ouvert devient une étape gelée s'il porte quelque chose (une arête, un remplacement, un
    /// texte, un nom, un calque, un vecteur d'activation) ; un ouvert neuf le remplace.
    pub fn commit_version(&self, version_id: VersionId) -> Result<(), TakalayaError> {
        let layout = self.layout();
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        if version.open.is_empty() && version.open_data.is_empty() && version.vectors.open.is_empty() {
            return Ok(());
        }
        let open = std::mem::replace(&mut version.open, Layer::new(layout));
        let open_data = std::mem::take(&mut version.open_data);
        version.frozen.push(freeze(open));
        version.frozen_data.push(open_data);
        version.vectors.commit();
        Ok(())
    }

    /// rewind_version — Ce qu'elle fait : l'ouvert jeté (arêtes, remplacements, textes, noms, calques, vecteurs) ; les étapes gelées restent.
    pub fn rewind_version(&self, version_id: VersionId) -> Result<(), TakalayaError> {
        let layout = self.layout();
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        version.open = Layer::new(layout);
        version.open_data = StepData::default();
        version.vectors.rewind();
        Ok(())
    }

    /// version_step_count — Ce qu'elle fait (D111) : le nombre d'étapes gelées.
    pub fn version_step_count(&self, version_id: VersionId) -> Result<usize, TakalayaError> {
        Ok(self.versions_lock().get(version_id)?.frozen.len())
    }

    /// rewind_to — Ce qu'elle fait (D111) : les étapes gelées tronquées à `step`, puis l'ouvert jeté ; `NoStep` au-delà.
    pub fn rewind_to(&self, version_id: VersionId, step: usize) -> Result<(), TakalayaError> {
        {
            let mut guard = self.versions_lock();
            let version = guard.get_mut(version_id)?;
            if step > version.frozen.len() {
                return Err(TakalayaError::NoStep { version: version_id, step, steps: version.frozen.len() });
            }
            version.frozen.truncate(step);
            version.frozen_data.truncate(step);
            version.vectors.rewind_to(step);
        }
        self.rewind_version(version_id)
    }

    /// version_operations — À quoi ça sert (D149) : ce que la version a écrit, dans l'ordre (étapes gelées puis ouvert) : l'export qui
    /// remplace `fold_into` sur une archive. Celui qui veut garder le travail rejoue ces opérations sur la base chargée (`Takalaya::load`),
    /// en traduisant les ids des nœuds nés dans la version au fil des créations (T11.79 le fait : le rendu de la base rejouée est celui de
    /// la version).
    /// Exemple : après `version_occurrence_in` puis `version_denote_in_calque`, `[OccurrenceIn { node: 2 000 017, … }, DenoteInCalque { …,
    /// node: 2 000 017 }]`. Ce qu'elle fait : les journaux, concaténés.
    pub fn version_operations(&self, version_id: VersionId) -> Result<Vec<Operation>, TakalayaError> {
        Ok(self.versions_lock().get(version_id)?.steps().flat_map(|step| step.journal.iter().cloned()).collect())
    }

    // ════ écrire dans une version ════

    /// compound_in_locked — Ce qu'elle fait : les refus de `version_compound_in` (lus à travers le pli), puis `stack_compound` sur
    /// l'archive, les gelés et l'ouvert ; sous le verrou déjà pris.
    fn compound_in_locked(&self, ids: &crate::ids::IdSpace, version: &mut ArchiveVersion, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
        let mut anchored_parts = parts.to_vec();
        anchored_parts.push((DANS, calque_node_id));
        let skeleton = Skeleton::canonical(&self.layout(), head_node_id, &anchored_parts);
        {
            let fold = version.fold(self);
            if !fold.exists(calque_node_id) {
                return Err(MemoryError::NENode.into());
            }
            if !is_calque(&fold, calque_node_id) {
                return Err(TakalayaError::NotACalque(calque_node_id));
            }
            check_node(self, version, &fold, calque_node_id)?;
            let resolver = uncached(&fold);
            check_compound_rules(&fold, &resolver, calque_node_id, head_node_id, parts)?;
            check_closed_values(&fold, &resolver, parts)?;
            if skeleton.0.iter().any(|key| !fold.exists(key.node) || !fold.exists(key.role())) {
                return Err(MemoryError::NENode.into());
            }
        }
        Ok(stack_compound(self, &version.frozen, &mut version.open, ids, skeleton, count)?)
    }

    /// version_compound_in — À quoi ça sert (D149) : `compound_in` dans une version posée sur l'archive (un fait, un nœud typé), vérifié par
    /// les règles du schéma lues dans le fichier. Exemple : `version_compound_in(v, log_py, appel, &[(fonction, f), (argument#1, x)], 1)`
    /// rend `(2 000 017, true)` : un id au-delà de ceux de l'archive. Refus : ceux de la façade (`NotACalque`, `OutsideVersion`, `Schema`,
    /// `Memory(NENode)`). Ce qu'elle fait : `compound_in_locked`, le journal.
    pub fn version_compound_in(&self, version_id: VersionId, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
        let mut guard = self.versions_lock();
        let ArchiveVersions { ids, table } = &mut *guard;
        let version = table.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        let (node_id, created) = self.compound_in_locked(ids, version, calque_node_id, head_node_id, parts, count)?;
        version.open_data.journal.push(Operation::CompoundIn { node: node_id, calque: calque_node_id, head: head_node_id, parts: parts.to_vec(), count, created });
        Ok((node_id, created))
    }

    /// version_occurrence_in — À quoi ça sert (D149, D91) : une occurrence neuve dans la version, distincte de toute autre : le nœud que P3
    /// remet dans un trou, le `nom` que P1 crée. L'octet de naissance (D91 : le nombre `−id`) est un nœud de la version (l'archive ne crée
    /// pas de nombre) ; son nom se lit par `version_name`.
    /// Exemple : `version_occurrence_in(v, f, nom, &[(attribut:nom, «y»), (attribut:contexte, lecture)])` rend un id ≥ `allocated()` ;
    /// `version_parts(v, id)` a `(octet, o)` avec `version_numeric` négatif ; deux appels de même forme rendent deux ids.
    /// Ce qu'elle fait : deux ids neufs (naissance, octet), l'octet touché dans l'ouvert avec sa valeur, puis `compound_in_locked` avec
    /// `(OCTET, octet)` ; le journal garde les parties SANS l'octet (le rejoueur appelle `version_occurrence_in` ou `occurrence_in`).
    pub fn version_occurrence_in(&self, version_id: VersionId, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
        let mut guard = self.versions_lock();
        let ArchiveVersions { ids, table } = &mut *guard;
        let version = table.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        {
            // les refus avant de prendre un id : les mêmes que `compound_in_locked`, sur les parties données
            let fold = version.fold(self);
            if !fold.exists(calque_node_id) {
                return Err(MemoryError::NENode.into());
            }
            if !is_calque(&fold, calque_node_id) {
                return Err(TakalayaError::NotACalque(calque_node_id));
            }
            check_node(self, version, &fold, calque_node_id)?;
            check_exists(&fold, &parts.iter().flat_map(|&(role_node_id, part_node_id)| [role_node_id, part_node_id]).collect::<Vec<_>>())?;
        }
        let birth = ids.next();
        let octet_node_id = ids.next();
        version.open.adds.touch(octet_node_id);
        version.open.adds.set_numeric(octet_node_id, -(birth as f64));
        version.open_data.node_names.insert(octet_node_id, format!("-{birth}"));
        let mut occurrence_parts = parts.to_vec();
        occurrence_parts.push((OCTET, octet_node_id));
        let (node_id, _) = self.compound_in_locked(ids, version, calque_node_id, head_node_id, &occurrence_parts, 1)?;
        version.open_data.journal.push(Operation::OccurrenceIn { node: node_id, calque: calque_node_id, head: head_node_id, parts: parts.to_vec() });
        Ok(node_id)
    }

    /// link_locked — Ce qu'elle fait : le pas commun des écritures d'arêtes (la règle de `Takalaya::version_link`, D107 comprise) : les
    /// nœuds existent, la source est dans le sous-arbre ; `link` dans `adds` ou `set` dans `sets` de l'ouvert.
    fn link_locked(&self, version: &mut ArchiveVersion, family: u8, as_set: bool, edge: (NodeId, NodeId, NodeId), count: Count) -> Result<(), TakalayaError> {
        let (source_node_id, role_node_id, target_node_id) = edge;
        {
            let fold = version.fold(self);
            check_exists(&fold, &[source_node_id, role_node_id, target_node_id])?;
            check_node(self, version, &fold, source_node_id)?;
        }
        version.open_data.touched.insert(source_node_id);
        let delta_memory = if as_set { &mut version.open.sets } else { &mut version.open.adds };
        for node_id in [source_node_id, role_node_id, target_node_id] {
            delta_memory.touch(node_id);
        }
        if as_set {
            delta_memory.set(source_node_id, family, role_node_id, target_node_id, count)?;
            if version.open.adds.weight(source_node_id, family, role_node_id, target_node_id).is_some() {
                version.open.adds.set(source_node_id, family, role_node_id, target_node_id, 0)?;
            }
        } else {
            delta_memory.link(source_node_id, family, role_node_id, target_node_id, count)?;
        }
        Ok(())
    }

    /// check_link_locked — Ce qu'elle fait (D114) : les valeurs fermées et les règles du schéma d'un lien, lues à travers le pli.
    fn check_link_locked(&self, version: &ArchiveVersion, edge: (NodeId, NodeId, NodeId), positive: bool) -> Result<(), TakalayaError> {
        let (source_node_id, role_node_id, target_node_id) = edge;
        let fold = version.fold(self);
        let resolver = uncached(&fold);
        if fold.office_table().has_closed_values() {
            check_closed_value(&fold, &resolver, role_node_id, target_node_id)?;
        }
        if positive && fold.exists(source_node_id) && fold.exists(target_node_id) {
            check_link_rules(&fold, &resolver, source_node_id, role_node_id, target_node_id)?;
        }
        Ok(())
    }

    /// version_accumulate — Ce qu'elle fait (D149) : `+count` sur `source →rôle→ cible` de la famille comptée, dans la version ; les
    /// refus de la façade (règles D114, `OutsideVersion`, `NENode`).
    pub fn version_accumulate(&self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        let stats_family = self.families().stats;
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        self.check_link_locked(version, (source_node_id, role_node_id, target_node_id), true)?;
        self.link_locked(version, stats_family, false, (source_node_id, role_node_id, target_node_id), count)?;
        version.open_data.journal.push(Operation::Accumulate { source: source_node_id, role: role_node_id, target: target_node_id, count });
        Ok(())
    }

    /// version_set — Ce qu'elle fait (D149) : un compte exact sur une arête comptée, dans la version (0 : le lien retiré).
    pub fn version_set(&self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        let stats_family = self.families().stats;
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        self.check_link_locked(version, (source_node_id, role_node_id, target_node_id), count > 0)?;
        self.link_locked(version, stats_family, true, (source_node_id, role_node_id, target_node_id), count)?;
        version.open_data.journal.push(Operation::Set { source: source_node_id, role: role_node_id, target: target_node_id, count });
        Ok(())
    }

    /// version_fact — Ce qu'elle fait (D149) : un fait de la famille nature (`type→`, `est→`) dans la version ; rien si elle le voit déjà.
    pub fn version_fact(&self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), TakalayaError> {
        let nature_family = self.families().nature;
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        let already = version.fold(self).links_of_family(source_node_id, nature_family, role_node_id).iter().any(|&(existing, _)| existing == target_node_id);
        if already {
            return Ok(());
        }
        self.link_locked(version, nature_family, false, (source_node_id, role_node_id, target_node_id), 1)?;
        version.open_data.journal.push(Operation::Fact { source: source_node_id, role: role_node_id, target: target_node_id });
        Ok(())
    }

    /// version_retire — Ce qu'elle fait (D149, D91) : le composé ne vaut plus dans la version (son arête de tête à 0 dans `sets`) ; le trou de
    /// P3 : le sous-arbre retiré. Refus : un nœud qui n'est pas un composé (`Memory(NENode)`), hors du sous-arbre.
    pub fn version_retire(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<(), TakalayaError> {
        let structure_family = self.families().structure;
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        let head_node_id = {
            let fold = version.fold(self);
            let head_node_id = fold.head(compound_node_id).ok_or(MemoryError::NENode)?;
            check_node(self, version, &fold, compound_node_id)?;
            head_node_id
        };
        version.open_data.touched.insert(compound_node_id);
        if version.open.adds.weight(compound_node_id, structure_family, KIND, head_node_id).is_some() {
            version.open.adds.set(compound_node_id, structure_family, KIND, head_node_id, 0)?;
        }
        for node_id in [compound_node_id, KIND, head_node_id] {
            version.open.sets.touch(node_id);
        }
        version.open.sets.set(compound_node_id, structure_family, KIND, head_node_id, 0)?;
        version.open_data.journal.push(Operation::Retire { compound: compound_node_id });
        Ok(())
    }

    /// version_replace — Ce qu'elle fait (D149, F7) : l'ancien nœud est remplacé par le nouveau pour le rendu (`version_render_source`,
    /// `version_render_node`) ; SANS la reconstruction des parents de D78 (consigné). Refus : un nœud inexistant, l'ancien hors du sous-arbre.
    pub fn version_replace(&self, version_id: VersionId, old_node_id: NodeId, new_node_id: NodeId) -> Result<(), TakalayaError> {
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        {
            let fold = version.fold(self);
            check_exists(&fold, &[old_node_id, new_node_id])?;
            check_node(self, version, &fold, old_node_id)?;
        }
        version.open_data.replaced.insert(old_node_id, new_node_id);
        version.open_data.journal.push(Operation::Replace { old: old_node_id, new: new_node_id });
        Ok(())
    }

    /// version_set_text — Ce qu'elle fait (D74) : le texte d'un nœud neuf (sans nom ni étendue), pour le rendu.
    pub fn version_set_text(&self, version_id: VersionId, node_id: NodeId, text: &str) -> Result<(), TakalayaError> {
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        {
            let fold = version.fold(self);
            check_exists(&fold, &[node_id])?;
            check_node(self, version, &fold, node_id)?;
        }
        version.open_data.texts.insert(node_id, text.into());
        version.open_data.journal.push(Operation::SetText { node: node_id, text: text.to_string() });
        Ok(())
    }

    /// version_create_calque — Ce qu'elle fait (D91) : un calque neuf dans la version (`dans→ parent`, `est→ calque`, `type→`), son nom
    /// dans la portée du parent ; les refus de la façade (`NotACalque`, `Schema(TypeNotContained)`, un nom vide, `OutsideVersion`).
    pub fn version_create_calque(&self, version_id: VersionId, parent_node_id: NodeId, type_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError> {
        if name.is_empty() {
            return Err(crate::symbols::SymbolError::EmptyName.into());
        }
        let nature_family = self.families().nature;
        let mut guard = self.versions_lock();
        let ArchiveVersions { ids, table } = &mut *guard;
        let version = table.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        {
            let fold = version.fold(self);
            check_exists(&fold, &[parent_node_id, type_node_id])?;
            if !is_calque(&fold, parent_node_id) {
                return Err(TakalayaError::NotACalque(parent_node_id));
            }
            check_contains_rule(&fold, &uncached(&fold), parent_node_id, type_node_id, None)?;
            check_node(self, version, &fold, parent_node_id)?;
        }
        let calque_node_id = ids.next();
        for (role_node_id, target_node_id) in [(DANS, parent_node_id), (EST, CALQUE), (TYPE, type_node_id)] {
            for node_id in [calque_node_id, role_node_id, target_node_id] {
                version.open.adds.touch(node_id);
            }
            version.open.adds.link(calque_node_id, nature_family, role_node_id, target_node_id, 1)?;
        }
        version.open_data.touched.insert(calque_node_id);
        version.open_data.calques.push((calque_node_id, parent_node_id, name.to_string()));
        version.open_data.journal.push(Operation::CreateCalque { node: calque_node_id, parent: parent_node_id, type_node: type_node_id, name: name.to_string() });
        Ok(calque_node_id)
    }

    /// scope_candidates — Ce qu'elle fait (D108) : ce qu'un nom désigne dans la portée d'UN calque, vu par la version : la portée de
    /// l'archive corrigée par les changements de la version, dans l'ordre (un ajout remplace, un retrait ôte le sien).
    fn scope_candidates(&self, names: &[ScopeChange], text: &str, calque_node_id: NodeId) -> Vec<NodeId> {
        let lang_id = self.text_lang_id();
        let mut candidates = self.label_of(lang_id, text).map(|label_id| self.scoped_candidates(lang_id, label_id, calque_node_id)).unwrap_or_default();
        for change in names.iter().filter(|change| change.scope == calque_node_id && change.name == text) {
            if change.add {
                candidates = vec![change.node];
            } else {
                candidates.retain(|&node_id| node_id != change.node);
            }
        }
        candidates
    }

    /// version_denote_in_calque — Ce qu'elle fait (D108, D143) : le nom d'un nœud neuf dans la portée d'un calque, vu par la version (lu par
    /// `version_resolve_name`, `version_visible_names`) ; les refus de la façade (`NotACalque`, `Memory(NENode)`, un nom vide,
    /// `Symbol(ScopeTaken)`, `OutsideVersion`).
    pub fn version_denote_in_calque(&self, version_id: VersionId, calque_node_id: NodeId, text: &str, node_id: NodeId) -> Result<(), TakalayaError> {
        if text.is_empty() {
            return Err(crate::symbols::SymbolError::EmptyName.into());
        }
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        {
            let fold = version.fold(self);
            check_exists(&fold, &[calque_node_id, node_id])?;
            if !is_calque(&fold, calque_node_id) {
                return Err(TakalayaError::NotACalque(calque_node_id));
            }
            check_node(self, version, &fold, calque_node_id)?;
        }
        let names = version.names();
        if let Some(&existing) = self.scope_candidates(&names, text, calque_node_id).iter().find(|&&existing| existing != node_id) {
            return Err(crate::symbols::SymbolError::ScopeTaken { text: text.to_string(), calque: calque_node_id, existing }.into());
        }
        version.open_data.names.push(ScopeChange { scope: calque_node_id, name: text.to_string(), node: node_id, add: true });
        version.open_data.journal.push(Operation::DenoteInCalque { calque: calque_node_id, text: text.to_string(), node: node_id });
        Ok(())
    }

    // ════ D147 : les vecteurs d'activation ════

    /// version_vector_dimension — Ce qu'elle fait : la dimension des vecteurs vus par la version (le fichier de l'archive, sinon celle fixée
    /// par la version).
    pub fn version_vector_dimension(&self, version_id: VersionId) -> Result<Option<u32>, TakalayaError> {
        Ok(self.vector_dimension().or(self.versions_lock().get(version_id)?.vectors.dimension))
    }

    /// version_vectors_set — Ce qu'elle fait (D147 b) : le vecteur d'activation de N nœuds dans l'étape ouverte de la version (voir
    /// `Takalaya::version_vectors_set`) ; les nœuds existent dans le pli.
    pub fn version_vectors_set(&self, version_id: VersionId, node_ids: &[NodeId], values: &[f32]) -> Result<(), TakalayaError> {
        self.version_vectors_set_f16(version_id, node_ids, &crate::vectors::to_f16(values))
    }

    /// version_vectors_set_f16 — Ce qu'elle fait : la même, en f16.
    pub fn version_vectors_set_f16(&self, version_id: VersionId, node_ids: &[NodeId], values: &[u16]) -> Result<(), TakalayaError> {
        let base_dimension = self.vector_dimension();
        let mut guard = self.versions_lock();
        let version = guard.get_mut(version_id)?;
        check_exists(&version.fold(self), node_ids)?;
        let dimension = version.vectors.dimension_for(base_dimension, node_ids.len(), values.len())?;
        version.vectors.set_many(node_ids, values, dimension);
        Ok(())
    }

    /// version_vectors_get — Ce qu'elle fait (D147 b) : l'activation si la version l'a, sinon le vecteur de base lu dans le fichier mappé ;
    /// (vide, tout faux) sans dimension connue.
    pub fn version_vectors_get(&self, version_id: VersionId, node_ids: &[NodeId]) -> Result<(Vec<f32>, Vec<bool>), TakalayaError> {
        let (halves, mask) = self.version_vectors_get_f16(version_id, node_ids)?;
        Ok((crate::vectors::to_f32(&halves), mask))
    }

    /// version_vectors_get_f16 — Ce qu'elle fait : les f16 bruts.
    pub fn version_vectors_get_f16(&self, version_id: VersionId, node_ids: &[NodeId]) -> Result<(Vec<u16>, Vec<bool>), TakalayaError> {
        let guard = self.versions_lock();
        let version = guard.get(version_id)?;
        let Some(dimension) = self.vector_dimension().or(version.vectors.dimension) else { return Ok((Vec::new(), vec![false; node_ids.len()])) };
        let base_get = |node_id: NodeId| {
            let (row, mask) = self.vectors_get_f16(&[node_id]);
            mask.first().copied().unwrap_or(false).then_some(row)
        };
        Ok(crate::vectors::get_many_over(&version.vectors, base_get, node_ids, dimension))
    }

    // ════ lire à travers une version ════

    /// version_exists — Ce qu'elle fait : vrai si le nœud existe dans l'archive ou dans la pile.
    pub fn version_exists(&self, version_id: VersionId, node_id: NodeId) -> Result<bool, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(fold.exists(node_id)))
    }

    /// version_is_compound — Ce qu'elle fait : vrai si le nœud a une tête, vu par la version.
    pub fn version_is_compound(&self, version_id: VersionId, node_id: NodeId) -> Result<bool, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(fold.is_compound(node_id)))
    }

    /// version_head — Ce qu'elle fait : la tête d'un composé, vue par la version.
    pub fn version_head(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(fold.head(compound_node_id)))
    }

    /// version_parts — Ce qu'elle fait : les parties d'un composé, vues par la version (celles d'un composé né dans la version comprises).
    pub fn version_parts(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<Vec<(NodeId, NodeId)>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(fold.parts(compound_node_id)))
    }

    /// version_compound_count — Ce qu'elle fait : le compte d'un composé vu par la version (0 après `version_retire`).
    pub fn version_compound_count(&self, version_id: VersionId, compound_node_id: NodeId) -> Result<Option<Count>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(fold.compound_count(compound_node_id)))
    }

    /// version_numeric — Ce qu'elle fait : la valeur d'un nombre (celui d'un octet de naissance né dans la version : négatif).
    pub fn version_numeric(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<f64>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(fold.numeric(node_id)))
    }

    /// version_weight — Ce qu'elle fait : le compte d'un lien de la famille comptée, vu par la version.
    pub fn version_weight(&self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<Option<Count>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(fold.weight(source_node_id, role_node_id, target_node_id)))
    }

    /// version_links_typed — Ce qu'elle fait : les liens comptés d'un nœud vus par la version, triés comme la façade (compte décroissant,
    /// puis rôle, cible).
    pub fn version_links_typed(&self, version_id: VersionId, source_node_id: NodeId) -> Result<Vec<(NodeId, NodeId, Count)>, TakalayaError> {
        self.read_version(version_id, |_, fold| {
            let mut edges = fold.links_typed(source_node_id);
            edges.sort_by(|left, right| right.2.cmp(&left.2).then(left.0.cmp(&right.0)).then(left.1.cmp(&right.1)));
            Ok(edges)
        })
    }

    /// version_links_in_family — Ce qu'elle fait : les cibles d'un rôle dans une famille, vues par la version, par compte décroissant.
    pub fn version_links_in_family(&self, version_id: VersionId, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Result<Vec<(NodeId, Count)>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::sorted_by_count(fold.links_of_family(source_node_id, family, role_node_id))))
    }

    /// version_sources_in_family — Ce qu'elle fait : les sources d'un rôle dans une famille, vues par la version, par id.
    pub fn version_sources_in_family(&self, version_id: VersionId, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Result<Vec<NodeId>, TakalayaError> {
        self.read_version(version_id, |_, fold| {
            let mut sources = fold.sources_of_family(target_node_id, family, role_node_id);
            sources.sort_unstable();
            Ok(sources)
        })
    }

    /// version_matching — Ce qu'elle fait : les composés de cette tête et de ces parties, vus par la version (rangs développés), par compte
    /// décroissant.
    pub fn version_matching(&self, version_id: VersionId, head_node_id: Option<NodeId>, parts: &[(NodeId, NodeId)]) -> Result<Vec<NodeId>, TakalayaError> {
        self.read_version(version_id, |_, fold| {
            let structure_family = self.families().structure;
            let mut constraints: Vec<(u8, Vec<NodeId>, Vec<NodeId>)> = Vec::new();
            if let Some(head_node_id) = head_node_id {
                constraints.push((structure_family, vec![KIND], vec![head_node_id]));
            }
            for &(role_node_id, part_node_id) in parts {
                constraints.push((structure_family, crate::calque::with_ranks(fold, role_node_id), vec![part_node_id]));
            }
            let mut results = crate::calque::matching_any(fold, &constraints, &[]);
            results.sort_by_key(|&compound_node_id| std::cmp::Reverse(fold.compound_count(compound_node_id).unwrap_or(0)));
            Ok(results)
        })
    }

    /// version_is_calque — Ce qu'elle fait : vrai si le nœud est un calque, vu par la version (un calque créé dedans compris).
    pub fn version_is_calque(&self, version_id: VersionId, node_id: NodeId) -> Result<bool, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(is_calque(fold, node_id)))
    }

    /// version_calque_parent — Ce qu'elle fait : le parent (`dans→`) vu par la version.
    pub fn version_calque_parent(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::calque::parent(fold, node_id)))
    }

    /// version_calque_path — Ce qu'elle fait : le chemin des calques, vu par la version.
    pub fn version_calque_path(&self, version_id: VersionId, node_id: NodeId) -> Result<Vec<NodeId>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(path(fold, node_id)))
    }

    /// version_calque_type — Ce qu'elle fait : le type d'un calque, vu par la version.
    pub fn version_calque_type(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::calque::type_of(fold, node_id)))
    }

    /// version_calque_members — Ce qu'elle fait : les membres d'un calque (d'un type), vus par la version.
    pub fn version_calque_members(&self, version_id: VersionId, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Result<Vec<NodeId>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::calque::members(fold, calque_node_id, type_node_id)))
    }

    /// version_name — Ce qu'elle fait : le nom d'un nœud vu par la version : un calque créé dedans, l'octet de naissance d'une occurrence
    /// neuve (« -2000017 »), sinon le nom de l'archive.
    pub fn version_name(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<String>, TakalayaError> {
        let guard = self.versions_lock();
        let version = guard.get(version_id)?;
        let created = version.steps().flat_map(|step| step.calques.iter()).rev().find(|(calque_node_id, _, _)| *calque_node_id == node_id).map(|(_, _, name)| name.clone());
        let numbered = version.steps().rev().find_map(|step| step.node_names.get(&node_id).cloned());
        Ok(created.or(numbered).or_else(|| self.name(node_id).map(str::to_string)))
    }

    /// version_span — Ce qu'elle fait (D78, sans reconstruction) : l'étendue d'un nœud : la sienne dans l'archive, sinon celle du nœud qu'il
    /// remplace (en chaîne, bornée à 64 pas).
    pub fn version_span(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<(NodeId, u32, u32)>, TakalayaError> {
        let guard = self.versions_lock();
        let version = guard.get(version_id)?;
        let replacements = version.replacements();
        let mut current_node_id = node_id;
        for _ in 0..64 {
            if let Some(span) = self.span(current_node_id) {
                return Ok(Some(span));
            }
            match replacements.iter().find(|&(_, &new_node_id)| new_node_id == current_node_id).map(|(&old_node_id, _)| old_node_id) {
                Some(old_node_id) => current_node_id = old_node_id,
                None => return Ok(None),
            }
        }
        Ok(None)
    }

    /// version_resolve_name — Ce qu'elle fait (D108) : `resolve_name` à travers la version : la portée de l'archive corrigée par ses noms,
    /// les calques créés, les règles lues dans le fichier ; `AmbiguousName` pour des homonymes.
    pub fn version_resolve_name(&self, version_id: VersionId, text: &str, from_node_id: NodeId) -> Result<Option<NodeId>, TakalayaError> {
        self.read_version(version_id, |version, fold| {
            let names = version.names();
            let lookup = |calque_node_id: NodeId| Lookup::from_candidates(self.scope_candidates(&names, text, calque_node_id));
            match resolve_scoped(fold, &uncached(fold), from_node_id, &lookup) {
                Scoped::Found(node_id) => Ok(Some(node_id)),
                Scoped::Closed => Ok(None),
                Scoped::Open => Ok(self.id_in(self.text_lang_id(), text)),
                Scoped::Ambiguous { calque, candidates } => Err(TakalayaError::AmbiguousName { text: text.to_string(), calque, candidates }),
            }
        })
    }

    /// version_visible_names — Ce qu'elle fait (D142) : `visible_names` à travers la version : la portée de chaque calque (l'index de
    /// l'archive) corrigée par les noms de la version, `excluded` compris (D146).
    pub fn version_visible_names(&self, version_id: VersionId, from_node_id: NodeId, excluded: &[NodeId]) -> Result<Vec<crate::calque::VisibleName>, TakalayaError> {
        self.read_version(version_id, |version, fold| {
            let names = version.names();
            let index = self.scope_index();
            let scope_of = |calque_node_id: NodeId| -> Vec<(String, NodeId)> {
                let mut entries = index.get(&calque_node_id).cloned().unwrap_or_default();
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
            Ok(crate::calque::visible_names(fold, &uncached(fold), from_node_id, excluded, &scope_of))
        })
    }

    /// version_exits — Ce qu'elle fait (D116) : `exits` à travers la version.
    pub fn version_exits(&self, version_id: VersionId, node_id: NodeId, limit: Option<usize>) -> Result<crate::exits::Exits, TakalayaError> {
        self.read_version(version_id, |_, fold| {
            let layout = self.layout();
            let containing: Vec<NodeId> = fold.merged_in(node_id).into_iter().filter(|(key, _)| key.family() == layout.families.structure && key.role() != layout.kind).map(|(key, _)| key.node).collect();
            Ok(crate::exits::exits_of(fold, node_id, containing, limit))
        })
    }

    /// version_neighbors — Ce qu'elle fait (D148) : le voisinage par lots à travers la version.
    pub fn version_neighbors(&self, version_id: VersionId, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Result<Vec<crate::neighbors::Neighbor>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::neighbors::neighbors_of(fold, node_ids, families, limit, incoming)))
    }

    /// version_neighbors_filtered — Ce qu'elle fait (D152, D153) : `neighbors_filtered` sur le pli de la version (le sous-arbre, la borne entrante).
    #[allow(clippy::too_many_arguments)] // les sept paramètres de `neighbors_filtered` plus la version
    pub fn version_neighbors_filtered(&self, version_id: VersionId, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool, within: Option<NodeId>, incoming_limit: Option<usize>) -> Result<Vec<crate::neighbors::Neighbor>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::neighbors::neighbors_filtered(fold, node_ids, families, limit, incoming, within, incoming_limit)))
    }

    /// version_node_lines — Ce qu'elle fait (D150, D155 à D157) : `lines::node_lines` sur le pli de la version, les noms vus par la version
    /// (`ArchiveVersionNames`, D156 : un calque créé, un texte posé, sinon l'archive), les étendues de l'archive (un nœud neuf n'en a pas) ; les
    /// drapeaux `FLAG_NEW`, `FLAG_REPLACED`, `FLAG_TOUCHED` (D157) comme sur la base chargée.
    pub fn version_node_lines(&self, version_id: VersionId, node_ids: &[NodeId], query: &crate::lines::LinesQuery) -> Result<crate::lines::NodeLines, TakalayaError> {
        use crate::lines::{FLAG_EXISTS, FLAG_NEW, FLAG_REPLACED, FLAG_TOUCHED, F_FLAGS, F_ID, LINE_FIELDS};
        self.read_version(version_id, |version, fold| {
            let names = ArchiveVersionNames { view: self, version, changes: version.names() };
            let mut lines = crate::lines::node_lines(fold, &names, node_ids, query);
            for line in lines.lines.chunks_mut(LINE_FIELDS) {
                if line[F_FLAGS] & FLAG_EXISTS == 0 {
                    continue;
                }
                let node_id = line[F_ID];
                if !Read::exists(self, node_id) {
                    line[F_FLAGS] |= FLAG_NEW;
                }
                if version.steps().any(|step| step.replaced.contains_key(&node_id)) {
                    line[F_FLAGS] |= FLAG_REPLACED;
                }
                if version.steps().any(|step| step.touched.contains(&node_id)) {
                    line[F_FLAGS] |= FLAG_TOUCHED;
                }
            }
            Ok(lines)
        })
    }

    /// version_same_name_edges — Ce qu'elle fait (D151, D156) : `lines::same_name_edges` sur le pli de la version, les noms vus par la version.
    pub fn version_same_name_edges(&self, version_id: VersionId, ids_a: &[NodeId], ids_b: &[NodeId], name_roles: &[NodeId]) -> Result<Vec<(NodeId, NodeId)>, TakalayaError> {
        self.read_version(version_id, |version, fold| Ok(crate::lines::same_name_edges(fold, &ArchiveVersionNames { view: self, version, changes: version.names() }, ids_a, ids_b, name_roles)))
    }

    /// version_name_keys — Ce qu'elle fait (D156) : `lines::name_keys` sur le pli de la version, les noms vus par la version.
    pub fn version_name_keys(&self, version_id: VersionId, node_ids: &[NodeId], name_roles: &[NodeId]) -> Result<Vec<u64>, TakalayaError> {
        self.read_version(version_id, |version, fold| Ok(crate::lines::name_keys(fold, &ArchiveVersionNames { view: self, version, changes: version.names() }, node_ids, name_roles)))
    }

    /// version_nodes_with_name — Ce qu'elle fait (D156) : `lines::nodes_with_name` sur le pli de la version (les nœuds neufs qui portent le texte,
    /// les calques créés sous ce nom).
    pub fn version_nodes_with_name(&self, version_id: VersionId, text: &str, name_roles: &[NodeId], within: Option<NodeId>) -> Result<Vec<NodeId>, TakalayaError> {
        self.read_version(version_id, |version, fold| Ok(crate::lines::nodes_with_name(fold, &ArchiveVersionNames { view: self, version, changes: version.names() }, text, name_roles, within)))
    }

    /// version_node_names — Ce qu'elle fait (D155) : le nom de chaque nœud tel que la version le voit, en un appel.
    pub fn version_node_names(&self, version_id: VersionId, node_ids: &[NodeId]) -> Result<Vec<Option<String>>, TakalayaError> {
        self.read_version(version_id, |version, _| {
            let names = ArchiveVersionNames { view: self, version, changes: Vec::new() };
            Ok(node_ids.iter().map(|&node_id| crate::form::Names::name_of(&names, node_id).map(str::to_string)).collect())
        })
    }

    /// version_short_texts — Ce qu'elle fait (D157) : `lines::short_texts` à travers la version (les sources de l'archive, les textes posés).
    pub fn version_short_texts(&self, version_id: VersionId, node_ids: &[NodeId], width: usize) -> Result<Vec<Option<String>>, TakalayaError> {
        self.read_version(version_id, |version, _| Ok(crate::lines::short_texts(&ArchiveVersionNames { view: self, version, changes: Vec::new() }, |file_node_id| self.source(file_node_id), node_ids, width)))
    }

    /// version_incoming_counts — Ce qu'elle fait (D155) : `incoming_counts` sur le pli de la version.
    pub fn version_incoming_counts(&self, version_id: VersionId, node_ids: &[NodeId], families: Option<&[u8]>) -> Result<Vec<usize>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::neighbors::incoming_counts(fold, node_ids, families)))
    }

    /// version_render_node — À quoi ça sert (D89, D149) : le texte d'un nœud tel que la version le voit, lu dans le fichier mappé : un nœud
    /// de l'archive avec ses descendants remplacés réécrits, un nœud neuf par son texte (`version_set_text`) ou le gabarit de son type.
    /// Exemple : après `version_replace(v, x, y_neuf)` et `version_set_text(v, y_neuf, "y")`, `version_render_node(v, appel)` rend `f(y)`.
    /// Ce qu'elle fait : le fichier du nœud ; un `Renderer` sur l'archive avec le pli de la version, ses remplacements, ses textes, ses
    /// nœuds touchés (pas de parents reconstruits : D78 n'est pas repris) ; `render_alone`.
    pub fn version_render_node(&self, version_id: VersionId, node_id: NodeId) -> Result<String, TakalayaError> {
        self.read_version(version_id, |version, _| {
            let fold = version.fold(self);
            let file_node_id = self.span(node_id).map(|(file_node_id, _, _)| file_node_id).or_else(|| path(&fold, node_id).into_iter().find(|&calque_node_id| self.source(calque_node_id).is_some()));
            Renderer::with_version(self, file_node_id, false, Some(fold), version.replacements(), version.texts(), Vec::new(), version.touched())?.render_alone(node_id)
        })
    }

    /// version_render_source — Ce qu'elle fait (F7, D89) : le texte d'un fichier tel que la version le voit : chaque nœud remplacé écrit par
    /// son remplaçant, le reste octet pour octet. Refus : un calque sans texte (`NoSource`).
    pub fn version_render_source(&self, version_id: VersionId, file_calque_node_id: NodeId) -> Result<String, TakalayaError> {
        self.read_version(version_id, |version, _| {
            self.source(file_calque_node_id).ok_or(TakalayaError::NoSource(file_calque_node_id))?;
            let fold = version.fold(self);
            Ok(Renderer::with_version(self, Some(file_calque_node_id), false, Some(fold), version.replacements(), version.texts(), Vec::new(), version.touched())?.render_file()?.text)
        })
    }
}

// ═══════════════════════════════════ D165, D166, D170, D171 : les lectures des tuteurs à travers une version d'archive ═══════════════════════════════════

impl ArchivedView {
    /// version_write_key — Ce qu'elle fait (D171) : la règle de `Takalaya::version_write_key` sur une version d'archive : chaque étape, son
    /// `Layer`, ses remplacements, ses textes, ses calques créés et ses noms ; un id est neuf s'il n'existe pas dans l'archive.
    pub fn version_write_key(&self, version_id: VersionId) -> Result<(u64, usize), TakalayaError> {
        let guard = self.versions_lock();
        let version = guard.get(version_id)?;
        let mut key = crate::tutors::WriteKey::default();
        for layer in version.frozen.iter().map(|layer| &**layer).chain(std::iter::once(&version.open)) {
            key.layer(layer);
        }
        for step in version.steps() {
            for (&old_node_id, &new_node_id) in &step.replaced {
                key.replaced(old_node_id, new_node_id);
            }
            for (&node_id, text) in &step.texts {
                key.text(node_id, text);
            }
            for (calque_node_id, parent_node_id, name) in &step.calques {
                key.name(*parent_node_id, name, *calque_node_id, true);
            }
            for change in &step.names {
                key.name(change.scope, &change.name, change.node, change.add);
            }
        }
        let memory = self.memory();
        Ok(key.finish(|node_id| !memory.exists(node_id)))
    }

    /// version_name_uses — Ce qu'elle fait (D165) : `tutors::name_uses` sur le pli de la version, les noms vus par elle.
    pub fn version_name_uses(&self, version_id: VersionId, symbols: &[NodeId], query: &crate::tutors::UsesQuery) -> Result<Vec<crate::tutors::NameUse>, TakalayaError> {
        self.read_version(version_id, |version, fold| {
            let names = ArchiveVersionNames { view: self, version, changes: version.names() };
            Ok(crate::tutors::name_uses(fold, &names, |file_node_id| self.source(file_node_id), symbols, query))
        })
    }

    /// version_unread_names — Ce qu'elle fait (D166) : la portée vue par la version, puis `tutors::unread_symbols` à travers elle.
    pub fn version_unread_names(&self, version_id: VersionId, calque_node_id: NodeId, query: &crate::tutors::UsesQuery, read_contexts: &[NodeId]) -> Result<Vec<(String, NodeId, usize)>, TakalayaError> {
        let scope = crate::tutors::own_scope(self.version_visible_names(version_id, calque_node_id, query.excluded)?, calque_node_id);
        self.read_version(version_id, |version, fold| {
            let names = ArchiveVersionNames { view: self, version, changes: version.names() };
            Ok(crate::tutors::unread_symbols(fold, &names, |file_node_id| self.source(file_node_id), &scope, query, read_contexts))
        })
    }

    /// version_spectrum_scores — Ce qu'elle fait (D170) : `tutors::spectrum_scores` sur le pli de la version.
    pub fn version_spectrum_scores(&self, version_id: VersionId, node_ids: &[NodeId], role_node_id: NodeId, failing: &[NodeId]) -> Result<Vec<crate::tutors::SpectrumScore>, TakalayaError> {
        self.read_version(version_id, |_, fold| Ok(crate::tutors::spectrum_scores(fold, node_ids, role_node_id, failing)))
    }

    /// version_structure_parents — Ce qu'elle fait (D174) : `tutors::structure_parent_of` sur le pli de la version (les étendues de l'archive :
    /// un nœud neuf n'en a pas).
    pub fn version_structure_parents(&self, version_id: VersionId, node_ids: &[NodeId]) -> Result<Vec<Option<(NodeId, NodeId)>>, TakalayaError> {
        self.read_version(version_id, |_, fold| {
            let span_of = |node_id: NodeId| self.memory().span(node_id);
            Ok(node_ids.iter().map(|&node_id| crate::tutors::structure_parent_of(fold, node_id, &span_of)).collect())
        })
    }
}

/// Les noms vus par une version posée sur une archive (D156) : la règle de `version_name` (un calque créé, le nom d'un nœud neuf, sinon
/// l'archive) et à défaut le texte posé par `version_set_text` ; la portée de l'archive corrigée par les changements de noms de la version.
/// Le pendant de `version::VersionNames` pour `ArchivedView`.
struct ArchiveVersionNames<'a> {
    view: &'a ArchivedView,
    version: &'a ArchiveVersion,
    changes: Vec<ScopeChange>,
}

impl crate::form::Names for ArchiveVersionNames<'_> {
    fn name_of(&self, node_id: NodeId) -> Option<&str> {
        let created = self.version.steps().flat_map(|step| step.calques.iter()).rev().find(|(calque_node_id, _, _)| *calque_node_id == node_id).map(|(_, _, name)| name.as_str());
        let numbered = || self.version.steps().rev().find_map(|step| step.node_names.get(&node_id).map(String::as_str));
        let text = || self.version.steps().rev().find_map(|step| step.texts.get(&node_id).map(|text| &**text));
        created.or_else(numbered).or_else(|| self.view.name(node_id)).or_else(text)
    }
    fn span_of(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.view.memory().span(node_id)
    }
    fn notion_of(&self, text: &str) -> Option<NodeId> {
        self.view.id(text)
    }
    fn scoped_nodes_of(&self, text: &str) -> Vec<(NodeId, NodeId)> {
        let mut entries = self.view.denotations(text);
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

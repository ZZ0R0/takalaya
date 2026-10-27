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
use crate::calque::{is_calque, is_in_subtree, with_ranks};
use crate::layer::{consolidate_into_base, freeze, stack_compound, Fold, Layer, Read};
use crate::memory::{MemoryError, Skeleton};
use crate::reserved::{DANS, EST, KIND, OCTET};
use crate::schema::check_compound_rules;
use crate::{Count, NodeId, Takalaya, TakalayaError};
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// Le numéro d'une version ouverte dans une façade : rendu par `open_version`, passé à toutes les fonctions `version_*`.
pub type VersionId = u32;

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
}

impl Takalaya {
    // ════ ouvrir, lire ════

    /// open_version — À quoi ça sert : ouvrir une version posée sur un calque (ou sur toute la base) : « fais accepter `d:1899` à
    /// `est_date` » ouvre une version sur `dates.py` ; « Actually she was called Paule » écrit dans une version posée sur le calque de
    /// la conversation.
    /// Exemple : `open_version(Some(dates))` rend 0, puis `open_version(None)` rend 1. Refus : un calque qui n'en est pas un
    /// (`NotACalque`), un nœud inexistant (`Memory(NENode)`).
    /// Ce qu'elle fait : `check_calque` si un calque est donné ; une `Version` vide (un ouvert de la disposition de la base) rangée
    /// sous le prochain numéro ; rend ce numéro.
    pub fn open_version(&mut self, calque_node_id: Option<NodeId>) -> Result<VersionId, TakalayaError> {
        if let Some(calque_node_id) = calque_node_id {
            self.check_calque(calque_node_id)?;
        }
        let version_id = self.next_version_id;
        self.next_version_id += 1;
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
            },
        );
        Ok(version_id)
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
    /// les trois nœuds existent dans l'ouvert (un calque est creux, D52.1), puis `link` (dans `adds`) ou `set` (dans `sets`) ; une
    /// règle de la famille nature passe par `link_self_allowed` (D77 : `fonction →contient→ fonction` écrit dans une version).
    fn version_link(&mut self, version_id: VersionId, family: u8, as_set: bool, edge: (NodeId, NodeId, NodeId), count: Count) -> Result<(), TakalayaError> {
        let (source_node_id, role_node_id, target_node_id) = edge;
        self.check_version_exists(version_id, &[source_node_id, role_node_id, target_node_id])?;
        self.check_version_node(version_id, source_node_id)?;
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        let delta_memory = if as_set { &mut version.open.sets } else { &mut version.open.adds };
        for node_id in [source_node_id, role_node_id, target_node_id] {
            delta_memory.touch(node_id);
        }
        let rule_edge = family == delta_memory.layout().families.nature && crate::reserved::is_rule_role(role_node_id);
        if as_set {
            delta_memory.set(source_node_id, family, role_node_id, target_node_id, count)?;
        } else if rule_edge {
            delta_memory.link_self_allowed(source_node_id, family, role_node_id, target_node_id, count)?; // D77 : une règle peut être réflexive
        } else {
            delta_memory.link(source_node_id, family, role_node_id, target_node_id, count)?;
        }
        Ok(())
    }

    /// version_accumulate — À quoi ça sert : `accumulate` dans une version : `+count` sur `source →rôle→ cible` du profil, vu par la
    /// version seulement.
    /// Exemple : l'exemple guitare : `version_accumulate(v, guitare, ASSOC, corde, 3)` ; la base garde 12 400, la version lit 12 403.
    /// Refus : ceux d'`accumulate` (`NotInVocabulary`, `Reflexive`, `NENode`), une source hors du sous-arbre (`OutsideVersion`).
    /// Ce qu'elle fait : `check_value`, puis `version_link` dans la famille comptée, en ajout.
    pub fn version_accumulate(&mut self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        self.check_value(role_node_id, target_node_id)?;
        let stats_family = self.families().stats;
        self.version_link(version_id, stats_family, false, (source_node_id, role_node_id, target_node_id), count)
    }

    /// version_set — À quoi ça sert : `replace` dans une version : un compte exact, qui masque tout ce qui est en dessous.
    /// Exemple : `version_set(v, guitare, ASSOC, luthier, 0)` : la version lit 0, même si un calque plus ancien ajoutait 2.
    /// Ce qu'elle fait : `check_value`, puis `version_link` dans la famille comptée, en remplacement.
    pub fn version_set(&mut self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        self.check_value(role_node_id, target_node_id)?;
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
            check_compound_rules(&reader, calque_node_id, head_node_id, parts)?;
            if skeleton.0.iter().any(|key| !reader.exists(key.node) || !reader.exists(key.role())) {
                return Err(MemoryError::NENode.into());
            }
        }
        for &(role_node_id, part_node_id) in parts {
            self.check_value(role_node_id, part_node_id)?;
        }
        let Takalaya { memory, versions, ids, .. } = self;
        let version = versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        Ok(stack_compound(memory, &version.frozen, &mut version.open, ids, skeleton, count)?)
    }

    /// version_replace — À quoi ça sert : modifier un nœud dans une version, pour le rendu (F7) : « à la place de `ancien`, écrire le
    /// texte de `nouveau` ». Le remplacement vit dans le calque ouvert : `rewind_version` l'oublie.
    /// Exemple : `version_replace(v, motif1, motif2)` où `name(motif2) = r"d:\d{4}"` : `render_source(dates, Some(v))` ne change que
    /// les octets du motif. Refus : un nœud inexistant (`Memory(NENode)`), un ancien nœud hors du sous-arbre (`OutsideVersion`).
    /// Ce qu'elle fait : les refus ; `open_replaced.insert(ancien, nouveau)`.
    pub fn version_replace(&mut self, version_id: VersionId, old_node_id: NodeId, new_node_id: NodeId) -> Result<(), TakalayaError> {
        self.check_version_exists(version_id, &[old_node_id, new_node_id])?;
        self.check_version_node(version_id, old_node_id)?;
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open_replaced.insert(old_node_id, new_node_id);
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
        if !open.is_empty() || !open_replaced.is_empty() || !open_texts.is_empty() {
            version.frozen.push(freeze(open));
            version.frozen_replaced.push(open_replaced);
            version.frozen_texts.push(open_texts);
        }
        Ok(())
    }

    /// rewind_version — À quoi ça sert : « oublie ce que je viens de faire » : jeter l'ouvert et ses remplacements ; la base et les
    /// gelés n'ont jamais bougé.
    /// Exemple : `version_replace(v, motif1, motif2)` puis `rewind_version(v)` : `render_source(dates, Some(v))` rend le fichier
    /// d'origine, octet pour octet.
    /// Ce qu'elle fait : un ouvert neuf, une table de remplacements vide, une table de textes vide.
    pub fn rewind_version(&mut self, version_id: VersionId) -> Result<(), TakalayaError> {
        let layout = self.memory.layout();
        let version = self.versions.get_mut(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        version.open = Layer::new(layout);
        version.open_replaced.clear();
        version.open_texts.clear();
        Ok(())
    }

    /// drop_version — À quoi ça sert : jeter une version entière (les tests ont échoué). Exemple : `drop_version(v)` ; ensuite
    /// `version_reader(v)` rend `NoVersion(v)`. Ce qu'elle fait : retire la version de la table.
    pub fn drop_version(&mut self, version_id: VersionId) -> Result<(), TakalayaError> {
        self.versions.remove(&version_id).map(|_| ()).ok_or(TakalayaError::NoVersion(version_id))
    }

    /// fold_into — À quoi ça sert : consolider une version dans la base (les tests ont passé ; la conversation est finie) : ses
    /// calques versés, hash-consing compris, ses colonnes recopiées, ses remplacements écrits dans les textes sources.
    /// Exemple : après la version de la conversation, `matching(mother, {of: jeunet})` sur la base rend les deux faits ; après la
    /// version de `dates.py`, `render_source(dates, None)` rend le texte modifié et l'étendue de la ligne suivante est décalée.
    /// Rend le nombre de composés de la version réunis à un composé déjà dans la base.
    /// Ce qu'elle fait : 1. retire la version ; 2. ses calques gelés et son ouvert (s'il n'est pas vide), du plus ancien au plus
    /// récent ; 3. `consolidate_into_base` ; 4. les colonnes de chaque calque (`absorb_columns`, ids traduits par la table d'alias
    /// rendue) ; 5. la base remplacée ; 6. les remplacements, du plus ancien calque au plus récent (par ancien id dans un calque),
    /// écrits par `apply_replacement`, avec les textes que la version a donnés à ses nœuds neufs (`version_set_text`, D74).
    pub fn fold_into(&mut self, version_id: VersionId) -> Result<usize, TakalayaError> {
        let version = self.versions.remove(&version_id).ok_or(TakalayaError::NoVersion(version_id))?;
        let mut layers: Vec<Arc<Layer>> = version.frozen;
        let mut replaced_maps: Vec<FxHashMap<NodeId, NodeId>> = version.frozen_replaced;
        if !version.open.is_empty() {
            layers.push(freeze(version.open));
        }
        replaced_maps.push(version.open_replaced);
        let mut texts: FxHashMap<NodeId, Box<str>> = FxHashMap::default();
        for layer_texts in version.frozen_texts.into_iter().chain(std::iter::once(version.open_texts)) {
            texts.extend(layer_texts); // le plus récent gagne
        }
        let (mut merged_memory, alias) = consolidate_into_base(&self.memory, &layers)?;
        let translate = |node_id: NodeId| -> NodeId { *alias.get(&node_id).unwrap_or(&node_id) };
        for layer in &layers {
            merged_memory.absorb_columns(&layer.adds, &translate);
        }
        self.memory = merged_memory;
        let texts: FxHashMap<NodeId, Box<str>> = texts.into_iter().map(|(node_id, text)| (translate(node_id), text)).collect();
        for replaced in replaced_maps {
            let mut pairs: Vec<(NodeId, NodeId)> = replaced.into_iter().collect();
            pairs.sort_unstable();
            for (old_node_id, new_node_id) in pairs {
                self.apply_replacement(translate(old_node_id), translate(new_node_id), &texts)?;
            }
        }
        Ok(alias.len())
    }

    /// apply_replacement — À quoi ça sert : écrire un remplacement dans le texte source de la base, et garder les étendues justes.
    /// Exemple : `FORME_DATE = r"d:\d{4}-\d{2}-\d{2}"\n` (36 octets), le littéral (13, 35) remplacé par `r"d:\d{4}"` (10 octets) : la
    /// ligne (0, 36) devient (0, 24) ; la ligne suivante (36, 56) devient (24, 44) ; le littéral perd son étendue, le remplaçant
    /// reçoit (13, 23).
    /// Ce qu'elle fait : rien si l'ancien nœud n'a pas d'étendue ou son fichier pas de texte. Sinon : le texte du remplaçant
    /// (`text_of_in` : celui que la version lui a donné, sinon son nom, sinon son étendue) ; le texte réécrit (avant, remplaçant, après) ; δ = la différence de longueur ; pour chaque autre étendue du fichier :
    /// commencée après la fin, décalée de δ ; englobante, sa fin décalée de δ ; finie avant le début, inchangée ; sinon (dedans, ou à
    /// cheval) retirée. Puis l'ancien perd son étendue, le remplaçant reçoit la sienne, le fichier son texte neuf.
    fn apply_replacement(&mut self, old_node_id: NodeId, new_node_id: NodeId, texts: &FxHashMap<NodeId, Box<str>>) -> Result<(), TakalayaError> {
        let Some((file_node_id, start, end)) = self.memory.span(old_node_id) else {
            return Ok(());
        };
        let Some(text) = self.memory.source(file_node_id) else {
            return Ok(());
        };
        let new_text = self.text_of_in(new_node_id, texts)?;
        let rewritten = format!("{}{}{}", &text[..start as usize], new_text, &text[end as usize..]);
        let new_len = new_text.len() as i64;
        let delta = new_len - (end as i64 - start as i64);
        let shift = |offset: u32| -> u32 { (offset as i64 + delta) as u32 };
        for (node_id, span_start, span_end) in self.memory.spans_in(file_node_id) {
            if node_id == old_node_id || node_id == new_node_id {
                continue;
            }
            if span_start >= end {
                self.memory.set_span(node_id, file_node_id, shift(span_start), shift(span_end));
            } else if span_start <= start && span_end >= end {
                self.memory.set_span(node_id, file_node_id, span_start, shift(span_end));
            } else if span_end > start {
                self.memory.remove_span(node_id);
            }
        }
        self.memory.remove_span(old_node_id);
        self.memory.set_span(new_node_id, file_node_id, start, start + new_len as u32);
        self.memory.set_source(file_node_id, &rewritten);
        Ok(())
    }

    // ════ lire à travers une version ════

    /// version_weight — Exemple : sur l'exemple guitare, `version_weight(v, guitare, ASSOC, corde)` rend `Some(12 403)`.
    /// Ce qu'elle fait : `version_reader(v)?.weight(…)`.
    pub fn version_weight(&self, version_id: VersionId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<Option<Count>, TakalayaError> {
        Ok(self.version_reader(version_id)?.weight(source_node_id, role_node_id, target_node_id))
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
    /// `(OCTET, nombre)`, `compound_in` ; 4. l'étendue d'un composé neuf (`Memory::set_span`) ; 5. rend l'id.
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
        if let Some(existing_octet_node_id) = self.id(&start_text) {
            let mut existing_parts = parts.to_vec();
            existing_parts.push((OCTET, existing_octet_node_id));
            existing_parts.push((DANS, calque_node_id));
            if let Some(existing_node_id) = self.find(head_node_id, &existing_parts)
                && self.memory.span(existing_node_id) != Some((file_calque_node_id, start, end))
            {
                return Err(TakalayaError::OccurrenceTaken { node: existing_node_id, start });
            }
        }
        let octet_node_id = self.number(&start_text)?;
        let mut occurrence_parts = parts.to_vec();
        occurrence_parts.push((OCTET, octet_node_id));
        let (node_id, created) = self.compound_in(calque_node_id, head_node_id, &occurrence_parts, 1)?;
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

    /// text_of_in — À quoi ça sert : le texte qu'un nœud remplaçant écrit dans un fichier : son nom (un littéral, un identifiant), sinon
    /// le texte de son étendue (du code déplacé). takalaya ne sait pas écrire du Python : un remplaçant sans texte est refusé.
    /// Exemple : `text_of_in(motif2, &vide)` rend `r"d:\d{4}"` ; un composé neuf sans nom ni étendue rend `Err(NoText(id))`, sauf si
    /// la version lui a donné un texte (`version_set_text`, D74) : `text_of_in(nombre1, &{nombre1: "nombre"})` rend « nombre ».
    /// Ce qu'elle fait : le texte donné par la version, sinon `name`, sinon l'étendue lue dans le texte source de son fichier, sinon
    /// `NoText`.
    fn text_of_in(&self, node_id: NodeId, texts: &FxHashMap<NodeId, Box<str>>) -> Result<String, TakalayaError> {
        if let Some(text) = texts.get(&node_id) {
            return Ok(text.to_string());
        }
        if let Some(name) = self.name(node_id) {
            return Ok(name.to_string());
        }
        if let Some((file_node_id, start, end)) = self.memory.span(node_id)
            && let Some(text) = self.memory.source(file_node_id)
        {
            return Ok(text[start as usize..end as usize].to_string());
        }
        Err(TakalayaError::NoText(node_id))
    }

    /// render_source — À quoi ça sert : le texte d'un fichier tel qu'une version le voit (F7) : le texte source où chaque nœud
    /// remplacé dans la version est remplacé par le texte de son remplaçant ; tout le reste garde ses octets, commentaires et blancs
    /// compris. C'est ce qui rend l'aller-retour exact : sans version, `render_source(f, None)` rend `f` octet pour octet.
    /// Exemple : après `version_replace(v, motif1, motif2)`, `render_source(dates, Some(v))` ne change que les octets du motif ;
    /// `render_source(dates, Some(w))` (une version posée sur un autre fichier) rend le fichier d'origine. Refus : un calque sans texte
    /// (`NoSource`), une version inconnue (`NoVersion`), un remplaçant sans texte (`NoText`).
    /// Ce qu'elle fait : 1. le texte source ; 2. les remplacements de la version dont l'ancien nœud a une étendue dans ce fichier, en
    /// (début, fin, remplaçant) ; 3. triés par début, puis par fin décroissante ; une étendue qui commence avant la fin de la
    /// précédente prise est sautée (le plus englobant gagne) ; 4. l'épissure : les octets entre les étendues, puis le texte de chaque
    /// remplaçant (`text_of_in`, avec les textes de la version).
    pub fn render_source(&self, file_calque_node_id: NodeId, version_id: Option<VersionId>) -> Result<String, TakalayaError> {
        let text = self.memory.source(file_calque_node_id).ok_or(TakalayaError::NoSource(file_calque_node_id))?;
        let (replacements, texts) = match version_id {
            Some(version_id) => (self.version_replacements(version_id)?, self.version_texts(version_id)?),
            None => (FxHashMap::default(), FxHashMap::default()),
        };
        let mut pieces: Vec<(u32, u32, NodeId)> = replacements
            .iter()
            .filter_map(|(&old_node_id, &new_node_id)| match self.memory.span(old_node_id) {
                Some((span_file_node_id, start, end)) if span_file_node_id == file_calque_node_id => Some((start, end, new_node_id)),
                _ => None,
            })
            .collect();
        pieces.sort_by(|left, right| left.0.cmp(&right.0).then(right.1.cmp(&left.1)).then(left.2.cmp(&right.2)));
        let mut rendered = String::with_capacity(text.len());
        let mut cursor: u32 = 0;
        for (start, end, new_node_id) in pieces {
            if start < cursor {
                continue;
            }
            rendered.push_str(&text[cursor as usize..start as usize]);
            rendered.push_str(&self.text_of_in(new_node_id, &texts)?);
            cursor = end;
        }
        rendered.push_str(&text[cursor as usize..]);
        Ok(rendered)
    }
}

//! Le contrat de lecture du raisonneur (étape 5) : `walk.rs` lit « quelque chose qui répond à ces
//! questions » — `Memory` aujourd'hui, `View` (étape 8) demain, sans toucher au même code.
//! L'étape 8 ajoute ici les CALQUES (étape 8, D39/D40) : un calque = deux mémoires CREUSES de deltas ;
//! une vue = la pile qu'un contexte lit ; la lecture est un pli, du haut vers le bas.
use crate::ids::IdSpace;
use crate::memory::{Adj, Families, Key, Layout, Memory, MemoryError, Skeleton};
use crate::reserved::KIND;
use crate::{Count, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// Ce que le raisonneur lit — `Memory` et `View` l'implémentent ; `walk.rs` accepte les deux.
/// Toutes les lectures portent sur la famille comptée de la base lue, que `layout()` désigne (D58).
pub trait Read {
    /// layout — À quoi ça sert : la disposition de la base lue, pour trouver ses familles (D58).
    /// Exemple : `layout().families.structure` vaut 0 dans les bases de test.
    fn layout(&self) -> Layout;
    /// links_typed — À quoi ça sert : les liens comptés d'un nœud, avec leur rôle : ce que `Follow` suit.
    /// Exemple : `links_typed(cat)` contient `(assoc, fur, 5)` et `(agent, hunt, 6)`.
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)>;
    /// links — À quoi ça sert : les cibles d'un seul rôle. Exemple : `links(cat, agent)` rend `[(hunt, 6)]`.
    /// Ce qu'elle fait, par défaut : filtre `links_typed` sur le rôle demandé et garde (cible, compte).
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        self.links_typed(source_node_id)
            .into_iter()
            .filter(|&(link_role_node_id, _, _)| link_role_node_id == role_node_id)
            .map(|(_, target_node_id, count)| (target_node_id, count))
            .collect()
    }
    /// out_count — À quoi ça sert : la masse sortante d'un nœud, ce par quoi `Diffuse` divise.
    /// Exemple : `out_count(lynx)` vaut 11.
    /// Ce qu'elle fait, par défaut : somme les comptes de `links_typed`.
    fn out_count(&self, source_node_id: NodeId) -> Count {
        self.links_typed(source_node_id).iter().map(|&(_, _, count)| count).sum()
    }
    /// closests — À quoi ça sert : les nœuds qui partagent ses voisins dans le même rôle (D21), avec leur score : ce que
    /// `Closest` lit. Exemple : `closests(lynx)` contient `(cat, 3.42)` et `(wolf, 3.14)`.
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)>;
    /// motif_confidence — À quoi ça sert : la confiance d'un motif, appliquée à chaque pas (D24).
    /// Exemple : 1,0 pour un motif inconnu ; 0,8 après `set_motif(vec![SIMILAIRE, agent], None, 0.8)`.
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32;
    /// head — À quoi ça sert : la tête d'un composé. Exemple : `head(e)` rend `Some(hunt)`.
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId>;
    /// parts — À quoi ça sert : les (rôle, partie) d'un composé, sans la tête.
    /// Exemple : `parts(e)` rend `[(agent, cat), (patient, mouse)]`.
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)>;
    /// part — À quoi ça sert : la partie d'un rôle. Exemple : `part(e, agent)` rend `Some(cat)`.
    /// Ce qu'elle fait, par défaut : cherche dans `parts` la première paire de ce rôle et rend sa partie.
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        self.parts(compound_node_id)
            .into_iter()
            .find(|&(part_role_node_id, _)| part_role_node_id == role_node_id)
            .map(|(_, part_node_id)| part_node_id)
    }
    /// compound_count — À quoi ça sert : combien de fois un composé a été lu. Exemple : `compound_count(e)` rend `Some(6)`.
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count>;
    /// numeric — À quoi ça sert : la valeur d'une notion-nombre (étape 4), pour `compare`.
    /// Exemple : `numeric(n20)` rend `Some(20.0)`.
    fn numeric(&self, node_id: NodeId) -> Option<f64>;
    /// derived — À quoi ça sert : les arêtes de la famille dérivée d'un nœud, avec leur compte (confiance × 1000).
    /// Exemple : après `link_derived(renard, SIMILAIRE, chat, 0.82)`, `derived(renard, SIMILAIRE)` rend `[(chat, 820)]`.
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;
    /// occurrences — À quoi ça sert : les composés où ce nœud tient ce rôle.
    /// Exemple : `occurrences(cat, agent)` rend `[e]`.
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;
    /// matching — À quoi ça sert : la subsomption, sur des contraintes (famille, rôle, nœud).
    /// Exemple : `matching(&[(0, kind, hunt), (0, agent, cat)], &[])` rend `[e]`.
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>;
    /// is_compound — À quoi ça sert : « est-ce un composé ? ». Exemple : `is_compound(e)` est vrai, `is_compound(cat)` faux.
    /// Ce qu'elle fait, par défaut : vrai si `head` rend quelque chose.
    fn is_compound(&self, node_id: NodeId) -> bool {
        self.head(node_id).is_some()
    }
}

impl Read for crate::memory::Memory {
    // L'écriture `Memory::links(self, …)` est obligatoire : `self.links(…)` appellerait la méthode du trait,
    // qui porte le même nom, et l'appel tournerait en rond.
    fn layout(&self) -> Layout {
        crate::memory::Memory::layout(self)
    }
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        crate::memory::Memory::links_typed(self, source_node_id, self.layout.families.stats)
    }
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        crate::memory::Memory::links(self, source_node_id, self.layout.families.stats, role_node_id)
    }
    fn out_count(&self, source_node_id: NodeId) -> Count {
        crate::memory::Memory::out_count(self, source_node_id, self.layout.families.stats)
    }
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        crate::memory::Memory::closests(self, source_node_id)
    }
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        crate::memory::Memory::motif_confidence(self, role_node_ids, head_node_id)
    }
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        crate::memory::Memory::head(self, compound_node_id)
    }
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        crate::memory::Memory::parts(self, compound_node_id)
    }
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        crate::memory::Memory::part(self, compound_node_id, role_node_id)
    }
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        crate::memory::Memory::compound_count(self, compound_node_id)
    }
    fn numeric(&self, node_id: NodeId) -> Option<f64> {
        crate::memory::Memory::numeric(self, node_id)
    }
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        crate::memory::Memory::links(self, source_node_id, self.layout.families.derived, role_node_id)
    }
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        crate::memory::Memory::occurrences(self, part_node_id, role_node_id)
    }
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        crate::memory::Memory::matching(self, constraints, forbidden)
    }
}

// ══ Les calques et la vue (étape 8) ═════════════════════════════════════════════════════

/// Un calque : deux mémoires CREUSES ; `adds` s'additionne, `sets` masque le dessous.
pub struct Layer {
    pub adds: Memory,
    pub sets: Memory,
}

impl Layer {
    /// Un calque vide, de la même disposition que la base qu'il recouvre.
    pub fn new(layout: Layout) -> Layer {
        Layer {
            adds: Memory::sparse(layout),
            sets: Memory::sparse(layout),
        }
    }
    pub fn layout(&self) -> Layout {
        self.adds.layout()
    }
    pub fn is_empty(&self) -> bool {
        self.adds.edge_count() == 0 && self.sets.edge_count() == 0
    }
}

/// Le gel : CONSOMME le calque — après, écrire ne compile plus (le `&mut` a disparu par le type).
pub fn freeze(layer: Layer) -> Arc<Layer> {
    Arc::new(layer)
}

/// La vue d'un contexte : une base gelée, des calques gelés, au plus un calque ouvert.
pub struct View {
    pub base: Arc<Memory>,
    pub frozen: Vec<Arc<Layer>>,
    pub open: Option<Layer>,
}

impl View {
    /// Les familles de la base sous la vue : les calques ont la même disposition.
    fn families(&self) -> Families {
        self.base.layout().families
    }
    pub fn new(base: Arc<Memory>) -> View {
        let open = Some(Layer::new(base.layout()));
        View {
            base,
            frozen: Vec::new(),
            open,
        }
    }
    /// Les calques, du haut vers le bas (l'ouvert d'abord).
    fn layers_top_down(&self) -> Vec<&Layer> {
        let mut layers: Vec<&Layer> = Vec::new();
        if let Some(open_layer) = &self.open {
            layers.push(open_layer);
        }
        for frozen_layer in self.frozen.iter().rev() {
            layers.push(frozen_layer);
        }
        layers
    }
    /// LE PLI : sommer les `adds` en descendant ; au premier `sets`, s'arrêter.
    fn fold_out(&self, source_node_id: NodeId, key: Key) -> Option<Count> {
        let mut added: Count = 0;
        let mut found = false;
        for layer in self.layers_top_down() {
            if let Some(edge) = layer.adds.out(source_node_id).and_then(|adjacency| adjacency.get(key)) {
                added += edge.count;
                found = true;
            }
            if let Some(edge) = layer.sets.out(source_node_id).and_then(|adjacency| adjacency.get(key)) {
                return Some(edge.count + added);
            }
        }
        match self.base.out(source_node_id).and_then(|adjacency| adjacency.get(key)) {
            Some(edge) => Some(edge.count + added),
            None => {
                if found {
                    Some(added)
                } else {
                    None
                }
            }
        }
    }
    /// Toutes les clés vivantes d'une table (sortante ou entrante), sur toute la pile, triées.
    fn keys_of<V: Copy + Default>(
        &self,
        node_id: NodeId,
        table: &dyn Fn(&Memory, NodeId) -> Option<&Adj<V>>,
    ) -> Vec<Key> {
        let mut keys: FxHashSet<Key> = FxHashSet::default();
        for layer in self.layers_top_down() {
            for delta_memory in [&layer.adds, &layer.sets] {
                if let Some(adjacency) = table(delta_memory, node_id) {
                    for (key, _) in adjacency.iter() {
                        keys.insert(*key);
                    }
                }
            }
        }
        if let Some(adjacency) = table(&self.base, node_id) {
            for (key, _) in adjacency.iter() {
                keys.insert(*key);
            }
        }
        let mut sorted_keys: Vec<Key> = keys.into_iter().collect();
        sorted_keys.sort();
        sorted_keys
    }
    fn keys_out(&self, node_id: NodeId) -> Vec<Key> {
        self.keys_of(node_id, &|memory, node_id| memory.out(node_id))
    }
    fn keys_in(&self, node_id: NodeId) -> Vec<Key> {
        self.keys_of(node_id, &|memory, node_id| memory.r#in(node_id))
    }
    /// La table sortante pliée : (clé, compte) pour toutes les clés vivantes.
    pub fn merged_out(&self, source_node_id: NodeId) -> Vec<(Key, Count)> {
        let structure_family = self.families().structure;
        self.keys_out(source_node_id)
            .into_iter()
            .filter_map(|key| {
                self.fold_out(source_node_id, key)
                    .filter(|&count| count > 0 || key.family() == structure_family)
                    .map(|count| (key, count))
            })
            .collect()
    }
    /// L'entrante pliée : le miroir se lit côté source (une seule vérité : `out`).
    pub fn merged_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)> {
        let structure_family = self.families().structure;
        self.keys_in(target_node_id)
            .into_iter()
            .filter_map(|key| {
                self.fold_out(key.node, Key { famrole: key.famrole, node: target_node_id })
                    .filter(|&count| count > 0 || key.family() == structure_family)
                    .map(|count| (key, count))
            })
            .collect()
    }
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.fold_out(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))
    }
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        let stats_family = self.families().stats;
        let counts: Vec<Count> = self
            .merged_out(source_node_id)
            .into_iter()
            .filter(|(key, _)| key.family() == stats_family && key.node == target_node_id)
            .map(|(_, count)| count)
            .collect();
        if counts.is_empty() {
            None
        } else {
            Some(counts.iter().sum())
        }
    }
    // ── écritures : dans l'ouvert seulement ────────────────────────────────────────
    fn open_mut(&mut self) -> &mut Layer {
        self.open.get_or_insert_with(|| Layer::new(self.base.layout()))
    }
    /// Dans un calque CREUX, les trois nœuds d'une arête doivent exister avant `link` : on les crée.
    fn touch_edge(delta_memory: &mut Memory, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) {
        delta_memory.touch(source_node_id);
        delta_memory.touch(role_node_id);
        delta_memory.touch(target_node_id);
    }
    pub fn accumulate(
        &mut self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), MemoryError> {
        let stats_family = self.families().stats;
        let open_layer = self.open_mut();
        Self::touch_edge(&mut open_layer.adds, source_node_id, role_node_id, target_node_id);
        open_layer.adds.link(source_node_id, stats_family, role_node_id, target_node_id, count)
    }
    pub fn replace(
        &mut self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), MemoryError> {
        let stats_family = self.families().stats;
        let open_layer = self.open_mut();
        Self::touch_edge(&mut open_layer.sets, source_node_id, role_node_id, target_node_id);
        open_layer.sets.set(source_node_id, stats_family, role_node_id, target_node_id, count)
    }
    pub fn link_derived(
        &mut self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), MemoryError> {
        let derived_family = self.families().derived;
        let open_layer = self.open_mut();
        Self::touch_edge(&mut open_layer.adds, source_node_id, role_node_id, target_node_id);
        open_layer
            .adds
            .link(source_node_id, derived_family, role_node_id, target_node_id, count)
    }
    /// Dans un calque, un composé se soumet au squelette : trouvé → rappel (comptes additionnés, projections
    /// écrites dans l'ouvert) ; neuf → id alloué, structure seule, projections écrites ici.
    pub fn compound(
        &mut self,
        ids: &IdSpace,
        skeleton: Skeleton,
        count: Count,
    ) -> Result<(NodeId, bool), MemoryError> {
        let layout = self.base.layout();
        let structure_family = layout.families.structure;
        let stats_family = layout.families.stats;
        let head_node_id = skeleton.head(&layout).ok_or(MemoryError::NENode)?;
        if let Some(compound_node_id) = self.find(&skeleton) {
            // les chaînes de têtes se lisent dans TOUTE la vue, avant d'écrire dans l'ouvert
            let chains = self.head_chains(&self.parts(compound_node_id));
            let open_layer = self.open_mut();
            Self::touch_edge(&mut open_layer.adds, compound_node_id, KIND, head_node_id);
            open_layer
                .adds
                .link(compound_node_id, structure_family, KIND, head_node_id, count)?;
            for (role_node_id, chain_node_id) in chains {
                Self::touch_edge(&mut open_layer.adds, chain_node_id, role_node_id, head_node_id);
                if chain_node_id != head_node_id {
                    open_layer
                        .adds
                        .link(chain_node_id, stats_family, role_node_id, head_node_id, count)?;
                }
            }
            return Ok((compound_node_id, false));
        }
        let compound_node_id = ids.next();
        let parts: Vec<(NodeId, NodeId)> = skeleton
            .0
            .iter()
            .filter(|key| key.role() != KIND)
            .map(|key| (key.role(), key.node))
            .collect();
        let chains = self.head_chains(&parts);
        let open_layer = self.open_mut();
        open_layer.adds.touch(compound_node_id);
        for key in &skeleton.0 {
            open_layer.adds.touch(key.node);
            open_layer.adds.touch(key.role());
        }
        // structure seule dans l'ouvert ; les projections (qui touchent la base) sont écrites à côté
        open_layer
            .adds
            .insert_compound_raw(compound_node_id, &skeleton, count)?;
        for (role_node_id, chain_node_id) in chains {
            Self::touch_edge(&mut open_layer.adds, chain_node_id, role_node_id, head_node_id);
            if chain_node_id != head_node_id {
                open_layer
                    .adds
                    .link(chain_node_id, stats_family, role_node_id, head_node_id, count)?;
            }
        }
        Ok((compound_node_id, true))
    }
    /// Les chaînes de têtes d'une liste de parties, lues dans la VUE : (rôle, la partie puis chaque tête).
    fn head_chains(&self, parts: &[(NodeId, NodeId)]) -> Vec<(NodeId, NodeId)> {
        let mut chains: Vec<(NodeId, NodeId)> = Vec::new();
        for &(role_node_id, part_node_id) in parts {
            let mut current_node_id = part_node_id;
            loop {
                chains.push((role_node_id, current_node_id));
                match self.head(current_node_id) {
                    Some(head_node_id) => current_node_id = head_node_id,
                    None => break,
                }
            }
        }
        chains
    }
    /// `find` : l'ouvert et les calques gelés d'abord, la base ensuite.
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
        for layer in self.layers_top_down() {
            if let Some(compound_node_id) = layer.adds.find(skeleton) {
                return Some(compound_node_id);
            }
        }
        self.base.find(skeleton)
    }
    /// Nouvelle version : geler l'ouvert, en rouvrir un vide.
    pub fn commit(&mut self) {
        if let Some(open_layer) = self.open.take()
            && !open_layer.is_empty()
        {
            self.frozen.push(freeze(open_layer));
        }
        self.open = Some(Layer::new(self.base.layout()));
    }
    /// Rembobiner : jeter l'ouvert ; la base n'a jamais bougé.
    pub fn rewind(&mut self) {
        self.open = Some(Layer::new(self.base.layout()));
    }
}

impl Read for View {
    fn layout(&self) -> Layout {
        self.base.layout()
    }
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        let stats_family = self.families().stats;
        self.merged_out(source_node_id)
            .into_iter()
            .filter(|(key, _)| key.family() == stats_family)
            .map(|(key, count)| (key.role(), key.node, count))
            .collect()
    }
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let stats_family = self.families().stats;
        let mut scores: FxHashMap<NodeId, f32> = FxHashMap::default();
        for (key_sv, w_sv) in self.merged_out(source_node_id) {
            if key_sv.family() != stats_family || w_sv == 0 {
                continue;
            }
            for (key_cv, w_cv) in self.merged_in(key_sv.node) {
                let candidate = key_cv.node;
                if key_cv.famrole != key_sv.famrole || candidate == source_node_id || w_cv == 0 {
                    continue;
                }
                *scores.entry(candidate).or_insert(0.0) += 1.0 / (1.0 / w_sv as f32 + 1.0 / w_cv as f32);
            }
        }
        scores.into_iter().collect()
    }
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        self.base.motif_confidence(role_node_ids, head_node_id)
    }
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        let kind_famrole = Key::famrole(self.families().structure, KIND);
        self.merged_out(compound_node_id)
            .into_iter()
            .find(|(key, _)| key.famrole == kind_famrole)
            .map(|(key, _)| key.node)
    }
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        let structure_family = self.families().structure;
        self.merged_out(compound_node_id)
            .into_iter()
            .filter(|(key, _)| key.family() == structure_family && key.role() != KIND)
            .map(|(key, _)| (key.role(), key.node))
            .collect()
    }
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        self.fold_out(compound_node_id, Key::new(self.families().structure, KIND, self.head(compound_node_id)?))
    }
    fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.base.numeric(node_id).or_else(|| {
            self.layers_top_down()
                .iter()
                .find_map(|layer| layer.adds.numeric(node_id))
        })
    }
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        let derived_famrole = Key::famrole(self.families().derived, role_node_id);
        self.merged_out(source_node_id)
            .into_iter()
            .filter(|(key, _)| key.famrole == derived_famrole)
            .map(|(key, count)| (key.node, count))
            .collect()
    }
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        let part_famrole = Key::famrole(self.families().structure, role_node_id);
        self.merged_in(part_node_id)
            .into_iter()
            .filter(|(key, _)| key.famrole == part_famrole)
            .map(|(key, _)| key.node)
            .collect()
    }
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        if constraints.is_empty() {
            return Vec::new();
        }
        let structure_family = self.families().structure;
        let mut candidate_sets: Vec<Vec<NodeId>> = constraints
            .iter()
            .map(|&(family, role_node_id, part_node_id)| {
                let famrole = Key::famrole(family, role_node_id);
                let mut candidates: Vec<NodeId> = self
                    .merged_in(part_node_id)
                    .into_iter()
                    .filter(|(key, _)| key.famrole == famrole)
                    .map(|(key, _)| key.node)
                    .collect();
                if family == structure_family {
                    for group_node_id in self.occurrences(part_node_id, KIND) {
                        candidates.extend(
                            self.merged_in(group_node_id)
                                .into_iter()
                                .filter(|(key, _)| key.famrole == famrole)
                                .map(|(key, _)| key.node),
                        );
                    }
                }
                candidates.sort_unstable();
                candidates.dedup();
                candidates
            })
            .collect();
        candidate_sets.sort_by_key(|candidates| candidates.len());
        let (smallest_set, other_sets) = candidate_sets.split_first().unwrap();
        let _ = other_sets;
        smallest_set
            .iter()
            .copied()
            .filter(|compound_node_id| {
                !forbidden
                    .iter()
                    .any(|&(role_node_id, part_node_id)| self.parts(*compound_node_id).contains(&(role_node_id, part_node_id)))
            })
            .collect()
    }
}

/// La consolidation : rejouer une liste de calques (du plus ancien au plus récent) dans UN calque de la
/// disposition `layout` — la liste vide n'en aurait pas (D58).
pub fn consolidate(layout: Layout, layers: &[Arc<Layer>]) -> Result<Layer, MemoryError> {
    let mut merged = Layer::new(layout);
    for layer in layers {
        replay_into(&layer.sets, &mut merged.sets, true)?;
        replay_into(&layer.adds, &mut merged.adds, false)?;
        // un `sets` efface les `adds` du dessous : on les retire du résultat
        for source_node_id in layer.sets.ids() {
            let Some(adjacency) = layer.sets.out(source_node_id) else { continue };
            for (key, _) in adjacency.iter() {
                if let Some(merged_adds) = merged.adds.out_mut(source_node_id) {
                    merged_adds.remove(*key);
                }
                if let Some(merged_adds) = merged.adds.in_mut(key.node) {
                    merged_adds.remove(Key { famrole: key.famrole, node: source_node_id });
                }
            }
        }
    }
    Ok(merged)
}

/// Recopier toutes les arêtes d'une mémoire dans une autre, en ajout (`link_raw`) ou en pose (`set_raw`).
fn replay_into(source: &Memory, target: &mut Memory, as_set: bool) -> Result<(), MemoryError> {
    for source_node_id in source.ids() {
        let Some(adjacency) = source.out(source_node_id) else { continue };
        for (key, edge) in adjacency.iter() {
            target.touch(source_node_id);
            target.touch(key.node);
            target.touch(key.role());
            if as_set {
                target.set_raw(source_node_id, *key, edge.count)?;
            } else {
                target.link_raw(source_node_id, *key, edge.count)?;
            }
        }
    }
    Ok(())
}

/// La consolidation dans une base neuve : les calques rejoués avec HASH-CONSING — un composé dont le
/// squelette existe déjà dans la base neuve devient un ALIAS de l'existant, comptes sommés. Rend la base
/// neuve et la table des alias (id fusionné → id survivant).
pub fn consolidate_into_base(
    base: &Memory,
    layers: &[Arc<Layer>],
) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError> {
    let mut merged = base.clone_all();
    let structure_family = base.layout().families.structure;
    let mut alias: FxHashMap<NodeId, NodeId> = FxHashMap::default();
    let translate = |alias: &FxHashMap<NodeId, NodeId>, node_id: NodeId| -> NodeId {
        *alias.get(&node_id).unwrap_or(&node_id)
    };
    for layer in layers {
        // 1. les composés du calque, par id croissant (les parties avant les composés)
        let mut compound_node_ids: Vec<NodeId> = layer
            .adds
            .ids()
            .into_iter()
            .filter(|&node_id| layer.adds.is_compound(node_id))
            .collect();
        compound_node_ids.sort();
        for compound_node_id in compound_node_ids {
            let count = layer.adds.compound_count(compound_node_id).unwrap_or(0);
            // déjà composé dans la base neuve : c'est un rappel → on somme
            if merged.is_compound(compound_node_id) {
                merged.bump_raw(compound_node_id, count)?;
                continue;
            }
            let skeleton = layer.adds.skeleton_of(compound_node_id).unwrap();
            let mut translated = Skeleton(
                skeleton
                    .0
                    .iter()
                    .map(|key| Key {
                        famrole: key.famrole,
                        node: translate(&alias, key.node),
                    })
                    .collect(),
            );
            translated.0.sort_unstable();
            match merged.find(&translated) {
                Some(existing_node_id) => {
                    if existing_node_id != compound_node_id {
                        alias.insert(compound_node_id, existing_node_id);
                    }
                    merged.bump_raw(existing_node_id, count)?;
                }
                None => {
                    merged.touch(compound_node_id);
                    for key in &translated.0 {
                        merged.touch(key.node);
                        merged.touch(key.role());
                    }
                    merged.insert_compound_raw(compound_node_id, &translated, count)?;
                }
            }
        }
        // 2. les autres arêtes d'ajout, ids traduits par l'alias
        for node_id in layer.adds.ids() {
            let Some(adjacency) = layer.adds.out(node_id) else { continue };
            for (key, edge) in adjacency.iter() {
                if key.family() == structure_family {
                    continue;
                }
                let (source_node_id, target_node_id) = (translate(&alias, node_id), translate(&alias, key.node));
                if source_node_id == target_node_id {
                    continue;
                }
                merged.touch(source_node_id);
                merged.touch(target_node_id);
                merged.touch(key.role());
                merged.link_raw(source_node_id, Key { famrole: key.famrole, node: target_node_id }, edge.count)?;
            }
        }
        // 3. les poses (`sets`), ids traduits
        for node_id in layer.sets.ids() {
            let Some(adjacency) = layer.sets.out(node_id) else { continue };
            for (key, edge) in adjacency.iter() {
                let (source_node_id, target_node_id) = (translate(&alias, node_id), translate(&alias, key.node));
                merged.touch(source_node_id);
                merged.touch(target_node_id);
                merged.touch(key.role());
                merged.set_raw(source_node_id, Key { famrole: key.famrole, node: target_node_id }, edge.count)?;
            }
        }
    }
    Ok((merged, alias))
}

/// Les conflits de poses entre calques frères : les arêtes écrasées par plus d'un calque (D40.8).
pub fn set_conflicts(layers: &[Arc<Layer>]) -> Vec<(NodeId, Key)> {
    let mut writers: FxHashMap<(NodeId, Key), usize> = FxHashMap::default();
    for layer in layers {
        for source_node_id in layer.sets.ids() {
            let Some(adjacency) = layer.sets.out(source_node_id) else { continue };
            for (key, _) in adjacency.iter() {
                *writers.entry((source_node_id, *key)).or_insert(0) += 1;
            }
        }
    }
    let mut conflicts: Vec<(NodeId, Key)> = writers
        .into_iter()
        .filter(|(_, writer_count)| *writer_count > 1)
        .map(|(edge_address, _)| edge_address)
        .collect();
    conflicts.sort();
    conflicts
}
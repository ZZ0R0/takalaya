//! Le graphe en entiers — une arête, deux tables, des tranches (D51, D52) — et RIEN d'autre (D54) :
//! `memory/` ne connaît le sens d'aucune famille ni d'aucun rôle. Il reçoit des numéros, il compte,
//! il indexe, il calcule des statistiques sur la famille que le `Layout` de la base lui DÉCLARE (D57, D58).
//! Les numéros de famille sont choisis par celui qui remplit la base, à sa création, et sauvés avec elle ;
//! le rôle `kind` et les 55 réservés sont le vocabulaire de la façade (`crate::reserved`).
//!
//! Découpé : `adj` (la forme de l'arête), `nodes` (le nœud, le magasin), `reads` (les lectures d'une
//! famille), `pmi` (la marge, le PMI, `closests` — sur `layout.families.stats`), `compound` (le squelette, l'empreinte, la subsomption —
//! paramétrés par `Layout`), `columns` (les valeurs, les motifs).
use crate::{ALPHA, Count, NodeId, PMI};
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use thiserror::Error;

pub mod adj;
pub mod nodes;
mod compound;
mod pmi;
mod reads;
mod columns;
// mod columns;              ← pas 4 (étape 4)
#[cfg(test)]
mod tests;

pub use adj::{Adj, ArchivedAdj, Edge, Key, PROMOTE_AT};
pub use compound::Skeleton;
pub use nodes::{ArchivedNodeStore, Node, NodeStore};

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]
    Reflexive,
    #[error("noeud inexistant")]
    NENode,
    #[error("composé déjà posé")]
    AlreadyCompound,
}

/// Les familles d'une base (D58) : quatre numéros CHOISIS PAR CELUI QUI LA REMPLIT, à sa création, et sauvés
/// avec elle. takalaya ne connaît aucune de leurs valeurs : il connaît quatre FONCTIONS, et lit ici quel numéro
/// remplit chacune. Toute autre valeur de 0 à 255 est une famille LIBRE : rangée et lue, jamais interprétée.
/// `structure` : la famille où un composé range sa tête et ses parties — son identité (le squelette) ;
/// `stats` : la famille COMPTÉE : les occurrences (`accumulate`, et la projection de chaque composé sur ses
///           parties) ; la seule dont `link` / `set` entretiennent la marge et le `z_alpha`, la seule qui a un PMI ;
/// `nature` : la famille des « est un » (`declare`, `is`, `members`) — `memory/` ne la lit pas, la façade si ;
/// `derived` : la famille où la nuit écrit ses déductions (≈, instance, exception) — `memory/` ne la lit pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Families {
    pub structure: u8,
    pub stats: u8,
    pub nature: u8,
    pub derived: u8,
}

impl Families {
    /// Vrai si `family` remplit une des quatre fonctions ; faux pour une famille libre.
    pub fn declares(&self, family: u8) -> bool {
        family == self.structure || family == self.stats || family == self.nature || family == self.derived
    }
    /// Vrai si les quatre numéros sont différents : deux fonctions dans une même famille mêleraient leurs arêtes.
    pub fn are_distinct(&self) -> bool {
        let numbers = [self.structure, self.stats, self.nature, self.derived];
        (0..4).all(|left| (left + 1..4).all(|right| numbers[left] != numbers[right]))
    }
}

/// La disposition d'une base (D54, D58) : ses familles, et le rôle qui porte la tête d'un composé.
/// `kind` n'est pas un choix de remplissage : c'est un nœud du vocabulaire (le réservé « kind »), que
/// `Takalaya::new` crée avant tout remplissage ; la façade le fournit. Aucune valeur par défaut : une base
/// reçoit sa disposition à sa création, comme sa langue (D55).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Layout {
    pub families: Families,
    pub kind: NodeId,
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Memory {
    pub(crate) nodes: NodeStore,
    pub(crate) layout: Layout,
    skeletons: FxHashMap<u64, NodeId>,       // empreinte → id, VÉRIFIÉE
    collisions: FxHashMap<u64, Vec<NodeId>>, // les rares empreintes partagées
    total_count: Count,
    update_count: Count,
    // ── z_alpha de la famille statistique (D53.2, D57) : Σ marge^α sur tous les nœuds, entretenu PAR DIFFÉRENCE
    //    à chaque écriture de cette famille, resynchronisé par global_pmi_update() ; live_pmi (étape 10) : Edge.pmi rempli à l'écriture
    z_alpha: f64,
    live_pmi: bool,
    // ── étape 4 : les colonnes de valeurs ; étape 5 : les motifs ; étape 8 : la confiance — à leur pas
    numbers: FxHashMap<NodeId, f64>,
    // ── étape 4 : les traits de surface par langue (D4) : (notion, langue, trait) → catégorie → compte
    traits: FxHashMap<(NodeId, u16, u8), FxHashMap<u8, Count>>,
    // ── étape 4 : le temps et la provenance, par composé (D28, D29) : (premier jour lu, dernier jour lu) ; huit documents au plus
    seen: FxHashMap<NodeId, (u32, u32)>,
    provenance: FxHashMap<NodeId, Vec<u32>>,
    // ── étape 4 : la surface, par composé et langue (D25) : la phrase d'origine, la première lue gagne
    surface: FxHashMap<(NodeId, u16), Box<str>>,
    // ── étape 5 : la table des motifs (D24) : (rôles, tête) → confiance ; 1,0 n'est jamais stockée
    motifs: FxHashMap<(Vec<NodeId>, Option<NodeId>), f32>,
    // ── étape 5 : la confiance d'un nœud dérivé (schéma, étape 8) ; les notions lues n'en ont pas
    confidence: FxHashMap<NodeId, f32>,
}

impl Memory {
    /// Une base dense, avec la disposition que l'appelant décide.
    pub fn new(layout: Layout) -> Memory {
        Memory::with_nodes(layout, NodeStore::Dense(Vec::new()))
    }
    /// Une mémoire CREUSE — pour un calque (étape 8, D52.1) — de même disposition.
    pub fn sparse(layout: Layout) -> Memory {
        Memory::with_nodes(layout, NodeStore::Sparse(FxHashMap::default()))
    }
    /// Le constructeur commun : la disposition et le magasin donnés, tout le reste vide. Pas de `Default` (D58) :
    /// un champ ajouté à `Memory` (étapes 4, 5, 8) s'ajoute ici aussi — le compilateur le réclame.
    fn with_nodes(layout: Layout, nodes: NodeStore) -> Memory {
        Memory {
            nodes,
            layout,
            skeletons: FxHashMap::default(),
            collisions: FxHashMap::default(),
            total_count: 0,
            update_count: 0,
            z_alpha: 0.0,
            live_pmi: false,
            numbers: FxHashMap::default(),
            traits: FxHashMap::default(),
            seen: FxHashMap::default(),
            provenance: FxHashMap::default(),
            surface: FxHashMap::default(),
            motifs: FxHashMap::default(),
            confidence: FxHashMap::default(),
        }
    }
    pub fn layout(&self) -> Layout {
        self.layout
    }
    pub fn ids(&self) -> Vec<NodeId> {
        self.nodes.ids().collect()
    }
    /// Le nombre d'arêtes SORTANTES, toutes familles (les miroirs ne comptent pas).
    pub fn edge_count(&self) -> usize {
        self.nodes.ids().filter_map(|node_id| self.out(node_id)).map(|adjacency| adjacency.len()).sum()
    }
    // ── écritures « brutes » et copie totale : étape 8 (calques, consolidation, nuit) ──
    /// `link_raw` — À quoi ça sert : rejouer une arête telle quelle, la famille étant dans la clé (le rejeu d'un
    /// calque ne sait pas dans quelle famille vit une clé, et n'a pas à le savoir).
    /// Exemple : `link_raw(guitare, Key::new(1, assoc, corde), 3)` fait la même chose que
    /// `link(guitare, 1, assoc, corde, 3)`.
    /// Ce qu'elle fait : délègue à `link` avec `key.family()`, `key.role()`, `key.node`.
    pub(crate) fn link_raw(&mut self, source_node_id: NodeId, key: Key, delta: Count) -> Result<(), MemoryError> {
        self.link(source_node_id, key.family(), key.role(), key.node, delta)
    }

    /// `set_raw` — À quoi ça sert : la même chose pour un remplacement.
    /// Exemple : `set_raw(guitare, Key::new(1, assoc, luthier), 0)` pose le compte 0.
    pub(crate) fn set_raw(&mut self, source_node_id: NodeId, key: Key, count: Count) -> Result<(), MemoryError> {
        self.set(source_node_id, key.family(), key.role(), key.node, count)
    }

    /// `insert_compound_raw` — À quoi ça sert : poser un composé SANS projection — dans un calque, la tête d'une
    /// partie peut vivre dans la base : la projection y échouerait (`NENode`) ; la vue écrit elle-même ses têtes.
    /// Exemple : `insert_compound_raw(90, &squelette de eat{cat, mouse}, 1)` écrit la tête et les parties de 90,
    /// mais pas `cat →agent→ eat`.
    /// Ce qu'elle fait : comme `insert_compound` (refus `NENode` si le composé n'existe pas ou le squelette n'a pas
    /// de tête ; `AlreadyCompound` s'il a déjà une tête ou des arêtes), l'arête de tête avec le compte, chaque
    /// partie avec 1, l'empreinte dans `skeletons` ou `collisions` — puis s'arrête, sans `project`.
    pub(crate) fn insert_compound_raw(
        &mut self,
        compound_node_id: NodeId,
        skeleton: &Skeleton,
        count: Count,
    ) -> Result<(), MemoryError> {
        if !self.exists(compound_node_id) {
            return Err(MemoryError::NENode);
        }
        for key in skeleton.0.iter() {
            if !(self.exists(key.node) && self.exists(key.role())) {
                return Err(MemoryError::NENode);
            }
        }
        if self.is_compound(compound_node_id) || !self.out(compound_node_id).unwrap().is_empty() {
            return Err(MemoryError::AlreadyCompound);
        }
        let head_node_id = skeleton.head(&self.layout).ok_or(MemoryError::NENode)?;
        self.link(compound_node_id, self.layout.families.structure, self.layout.kind, head_node_id, count)?;
        for key in skeleton.0.iter() {
            if key.role() != self.layout.kind {
                self.link(compound_node_id, self.layout.families.structure, key.role(), key.node, 1)?;
            }
        }
        let fingerprint = skeleton.fingerprint();
        if let std::collections::hash_map::Entry::Vacant(entry) = self.skeletons.entry(fingerprint) {
            entry.insert(compound_node_id);
        } else {
            self.collisions.entry(fingerprint).or_default().push(compound_node_id)
        }
        Ok(())
    }

    /// `bump_raw` — À quoi ça sert : compter une lecture de plus d'un composé, SANS projection.
    /// Exemple : `bump_raw(90, 1)` : `compound_count(90)` passe de 1 à 2 ; les profils des parties ne bougent pas.
    /// Ce qu'elle fait : la tête (refus `NENode` si ce n'est pas un composé), puis l'arête
    /// (structure, kind, tête) avec `count`.
    pub(crate) fn bump_raw(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        let head_node_id = self.head(compound_node_id).ok_or(MemoryError::NENode)?;
        self.link(compound_node_id, self.layout.families.structure, self.layout.kind, head_node_id, count)
    }

    /// `clone_all` — À quoi ça sert : la base neuve de la nuit part d'une copie ; les lecteurs continuent sur
    /// l'ancienne (T8.10).
    /// Exemple : `let neuve = base.clone_all();` puis un `link` sur `neuve` : `base` n'a pas bougé.
    /// Ce qu'elle fait : une mémoire neuve de même disposition (dense ou creuse) ; chaque nœud existe ; chaque arête
    /// de la table sortante est recopiée telle quelle (`entry`, sans `link` qui écrirait les miroirs deux fois),
    /// avec son miroir entrant ; puis les marges, les compteurs, le `z_alpha`, les squelettes et TOUTES les colonnes.
    pub fn clone_all(&self) -> Memory {
        let mut copy = Memory::with_nodes(
            self.layout,
            match &self.nodes {
                NodeStore::Dense(_) => NodeStore::Dense(Vec::new()),
                NodeStore::Sparse(_) => NodeStore::Sparse(FxHashMap::default()),
            },
        );
        for node_id in self.nodes.ids() {
            copy.nodes.touch(node_id);
        }
        for source_node_id in self.nodes.ids() {
            let Some(adjacency) = self.out(source_node_id) else { continue };
            for (key, edge) in adjacency.iter() {
                *copy.nodes.get_mut(source_node_id).unwrap().out.entry(*key) = *edge;
                *copy.nodes
                    .get_mut(key.node)
                    .unwrap()
                    .r#in
                    .entry(Key { famrole: key.famrole, node: source_node_id }) = edge.count;
            }
        }
        for node_id in self.nodes.ids() {
            if let (Some(source_node), Some(copy_node)) = (self.nodes.get(node_id), copy.nodes.get_mut(node_id)) {
                copy_node.margin = source_node.margin;
            }
        }
        copy.skeletons = self.skeletons.clone();
        copy.collisions = self.collisions.clone();
        copy.total_count = self.total_count;
        copy.update_count = self.update_count;
        copy.z_alpha = self.z_alpha;
        copy.live_pmi = self.live_pmi;
        copy.numbers = self.numbers.clone();
        copy.traits = self.traits.clone();
        copy.seen = self.seen.clone();
        copy.provenance = self.provenance.clone();
        copy.surface = self.surface.clone();
        copy.motifs = self.motifs.clone();
        copy.confidence = self.confidence.clone();
        copy
    }

    /// `copy_columns_from` — À quoi ça sert : après une fusion d'alias, les colonnes suivent les ids survivants.
    /// Exemple : 57 vu du jour 1000 au jour 1000, 56 du jour 2000 au jour 2000, 57 fusionné dans 56 : 56 vu du
    /// jour 1000 au jour 2000.
    /// Ce qu'elle fait : recopie chaque colonne en traduisant l'id — les nombres et la confiance, insérées ; les
    /// dates, premier jour au minimum et dernier au maximum ; la provenance, l'union bornée à huit ; la surface, la
    /// première gagne ; les traits, histogrammes additionnés ; la table des motifs, clonée telle quelle.
    pub(crate) fn copy_columns_from(&mut self, source: &Memory, translate: &dyn Fn(NodeId) -> NodeId) {
        for (&node_id, &value) in &source.numbers {
            self.numbers.insert(translate(node_id), value);
        }
        let mut traits: FxHashMap<(NodeId, u16, u8), FxHashMap<u8, Count>> = FxHashMap::default();
        for (&(node_id, lang_id, trait_id), histogram) in &source.traits {
            let target = traits.entry((translate(node_id), lang_id, trait_id)).or_default();
            for (&category, &count) in histogram {
                *target.entry(category).or_insert(0) += count;
            }
        }
        self.traits = traits;
        for (&node_id, &(first_day, last_day)) in &source.seen {
            let translated_node_id = translate(node_id);
            match self.seen.get_mut(&translated_node_id) {
                Some((first, last)) => {
                    *first = (*first).min(first_day);
                    *last = (*last).max(last_day);
                }
                None => {
                    self.seen.insert(translated_node_id, (first_day, last_day));
                }
            }
        }
        for (&node_id, documents) in &source.provenance {
            let entry = self.provenance.entry(translate(node_id)).or_default();
            for &document in documents {
                if entry.len() < 8 && !entry.contains(&document) {
                    entry.push(document);
                }
            }
        }
        for (&(node_id, lang_id), surface_text) in &source.surface {
            self.surface
                .entry((translate(node_id), lang_id))
                .or_insert_with(|| surface_text.clone());
        }
        for (&node_id, &confidence_value) in &source.confidence {
            self.confidence.insert(translate(node_id), confidence_value);
        }
        self.motifs = source.motifs.clone();
    }

    /// Crée le nœud (vide). La façade l'appelle après chaque `ids.next()`.
    pub fn touch(&mut self, node_id: NodeId) {
        self.nodes.touch(node_id)
    }
    pub fn exists(&self, node_id: NodeId) -> bool {
        self.nodes.contains(node_id)
    }
    pub fn out(&self, node_id: NodeId) -> Option<&Adj<Edge>> {
        self.nodes.get(node_id).map(|node| &node.out)
    }
    pub fn r#in(&self, node_id: NodeId) -> Option<&Adj<Count>> {
        self.nodes.get(node_id).map(|node| &node.r#in)
    }
    /// La table sortante en mutable — pour la consolidation : retirer sous un `sets` un `adds` du dessous.
    pub(crate) fn out_mut(&mut self, node_id: NodeId) -> Option<&mut Adj<Edge>> {
        self.nodes.get_mut(node_id).map(|node| &mut node.out)
    }
    /// La table entrante en mutable — la consolidation retire aussi le miroir.
    pub(crate) fn in_mut(&mut self, node_id: NodeId) -> Option<&mut Adj<Count>> {
        self.nodes.get_mut(node_id).map(|node| &mut node.r#in)
    }

    // ── les DEUX écritures ─────────────────────────────────────────────────────────
    /// Ajouter `delta` : `out[source]` (compte + PMI) et `in[target]` (le miroir : le compte seul). Puis, si la famille
    /// est la famille statistique déclarée (`layout.families.stats`, D57) : la marge des deux nœuds et le z_alpha.
    /// Le rôle est un nœud : il doit exister.
    pub fn link(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count) -> Result<(), MemoryError> {
        self.validate_source_target(source_node_id, role_node_id, target_node_id)?;
        self.nodes.get_mut(source_node_id).unwrap().out.entry(Key::new(family, role_node_id, target_node_id)).count += delta;
        *self.nodes.get_mut(target_node_id).unwrap().r#in.entry(Key::new(family, role_node_id, source_node_id)) += delta; // un Count, pas un Edge
        self.total_count += delta;
        self.update_count += 1;
        if family == self.layout.families.stats {
            let (m_source_old, m_target_old) = (self.margin(source_node_id), self.margin(target_node_id));
            self.nodes.get_mut(source_node_id).unwrap().margin += delta as u64;
            self.nodes.get_mut(target_node_id).unwrap().margin += delta as u64;
            self.after_stats_write(source_node_id, role_node_id, target_node_id, m_source_old, m_target_old);
        }
        Ok(())
    }
    /// Poser un compte exact (un `replace`) : des deux côtés ; dans la famille statistique, la marge bouge de la
    /// différence (elle peut BAISSER).
    pub fn set(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
        self.validate_source_target(source_node_id, role_node_id, target_node_id)?;
        let previous_count = self.weight(source_node_id, family, role_node_id, target_node_id).unwrap_or(0);
        self.nodes.get_mut(source_node_id).unwrap().out.entry(Key::new(family, role_node_id, target_node_id)).count = count;
        *self.nodes.get_mut(target_node_id).unwrap().r#in.entry(Key::new(family, role_node_id, source_node_id)) = count;
        self.update_count += 1;
        if family == self.layout.families.stats {
            let (m_source_old, m_target_old) = (self.margin(source_node_id), self.margin(target_node_id));
            for node_id in [source_node_id, target_node_id] {
                let node = self.nodes.get_mut(node_id).unwrap();
                node.margin = node.margin + count as u64 - previous_count as u64; // l'addition AVANT la soustraction
            }
            self.after_stats_write(source_node_id, role_node_id, target_node_id, m_source_old, m_target_old);
        }
        Ok(())
    }
    /// Les rejets (D12, D13) : réflexif, ou un des TROIS nœuds inexistant. La famille est un octet de la clé :
    /// toutes ses valeurs sont valides (D57).
    fn validate_source_target(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError> {
        if source_node_id == target_node_id {
            return Err(MemoryError::Reflexive);
        }
        if !self.exists(source_node_id) || !self.exists(target_node_id) || !self.exists(role_node_id) {
            return Err(MemoryError::NENode);
        }
        Ok(())
    }
    /// Après chaque écriture dans la famille statistique : z_alpha ajusté PAR DIFFÉRENCE (m_new^α − m_old^α, deux
    /// nœuds — D53.2), puis, si le PMI vivant est allumé (étape 10), le PMI de l'arête écrite — trois logarithmes.
    fn after_stats_write(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64) {
        let (m_source, m_target) = (self.margin(source_node_id), self.margin(target_node_id));
        self.z_alpha += pow_alpha(m_source) - pow_alpha(m_source_old) + pow_alpha(m_target) - pow_alpha(m_target_old);
        if self.live_pmi {
            let z_alpha = self.z_alpha;
            if let Some(edge) = self.nodes.get_mut(source_node_id).unwrap().out.get_mut(Key::new(self.layout.families.stats, role_node_id, target_node_id)) {
                edge.pmi = Self::pmi_value(edge.count, m_source, m_target, z_alpha);
            }
        }
    }
    /// Activer le PMI vivant (étape 10) : le drapeau ; l'appelant fait un `global_pmi_update()` d'abord.
    pub fn enable_live_pmi(&mut self) {
        self.live_pmi = true;
    }
    pub fn z_alpha(&self) -> f64 {
        self.z_alpha
    }
    /// Le z_alpha recompté depuis zéro — la valeur exacte, pour resynchroniser et vérifier.
    pub fn z_alpha_recount(&self) -> f64 {
        self.nodes.ids().map(|node_id| pow_alpha(self.margin(node_id))).sum()
    }
}

/// m^α avec α = 0,75 : m^(1/2) · m^(1/4), deux racines carrées (une instruction chacune) au lieu d'un `powf`
/// (~80 ns) — c'est sur le chemin de CHAQUE écriture. Vérifié à la compilation : ALPHA vaut bien 0,75.
#[inline]
pub(crate) fn pow_alpha(margin: u64) -> f64 {
    const _: () = assert!(ALPHA == 0.75);
    let square_root = (margin as f64).sqrt();
    square_root * square_root.sqrt()
}

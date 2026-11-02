//! Le graphe en entiers — une arête, deux tables, des tranches (D51, D52) — et RIEN d'autre (D54) :
//! `memory/` ne connaît le sens d'aucune famille ni d'aucun rôle. Il reçoit des numéros, il compte,
//! il indexe, il calcule des statistiques sur la famille que le `Layout` de la base lui DÉCLARE (D57, D58).
//! Les numéros de famille sont choisis par celui qui remplit la base, à sa création, et sauvés avec elle ;
//! le rôle `kind` et les 55 réservés sont le vocabulaire de la façade (`crate::reserved`).
//!
//! Découpé : `adj` (la forme de l'arête), `nodes` (le nœud, le magasin), `reads` (les lectures d'une
//! famille), `pmi` (la marge, le PMI, `closests` — sur `layout.families.stats`), `compound` (le squelette, l'empreinte, la subsomption —
//! paramétrés par `Layout`), `columns` (les valeurs, les motifs, la confiance), `archived` (les mêmes lectures sur la forme
//! archivée, mappée en mémoire — étape 8, D60).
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
mod archived;
#[cfg(test)]
mod tests;

pub use adj::{Adj, AdjIter, ArchivedAdj, Edge, Key, PROMOTE_AT};
pub use compound::Skeleton;
pub use nodes::{ArchivedNode, ArchivedNodeStore, Node, NodeStore};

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

/// La disposition d'une base (D54, D58) : ses familles, le rôle qui porte la tête d'un composé, et le rôle d'ancrage (D64).
/// `kind` n'est pas un choix de remplissage : c'est un nœud du vocabulaire (le réservé « kind »), que
/// `Takalaya::new` crée avant tout remplissage ; la façade le fournit. Aucune valeur par défaut : une base
/// reçoit sa disposition à sa création, comme sa langue (D55).
/// `anchor` (étape 11) : le rôle de la partie qui ancre un composé dans un calque (le réservé « dans », 56). Cette partie fait
/// l'identité du composé (deux `retour{valeur: 0}` dans deux fonctions sont deux nœuds) mais ne se projette pas : `project` la saute.
/// `occurrence` (D74) : le rôle de la partie qui distingue deux occurrences de la même forme dans le même calque (le réservé
/// « octet », 69 : l'octet où l'occurrence commence dans son texte). Elle fait l'identité et ne se projette pas, comme l'ancrage :
/// les deux `n` lus dans `est_annee` sont deux nœuds, et le profil compte toujours « `n` lu 2 fois ».
/// `rule` (D79) : la tête d'une règle de schéma (le réservé « règle », 18). Un composé de cette tête est une donnée du schéma, pas
/// un fait lu : il ne se projette pas (sinon chaque règle `contient` écrirait `contient →sorte→ règle` dans le profil, et les marges
/// de toute la base bougeraient pour des données de schéma).
/// 0 veut dire « aucun » (l'id 0 n'est jamais un nœud).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Layout {
    pub families: Families,
    pub kind: NodeId,
    pub anchor: NodeId,
    pub occurrence: NodeId,
    pub rule: NodeId,
}

impl Layout {
    /// projects — À quoi ça sert : la règle commune des trois projections (`Memory::project`, `Fold::head_chains`,
    /// `calque::projection_of`) : une partie d'identité (l'ancrage `dans`, l'occurrence `octet`) n'écrit rien dans le profil.
    /// Exemple : `projects(agent)` vrai ; `projects(DANS)` faux ; `projects(OCTET)` faux.
    /// Ce qu'elle fait : vrai si le rôle n'est ni `anchor` ni `occurrence`.
    pub fn projects(&self, role_node_id: NodeId) -> bool {
        role_node_id != self.anchor && role_node_id != self.occurrence
    }

    /// projects_head — À quoi ça sert (D79) : la règle des trois projections pour la tête : un composé de tête `rule` (une règle de
    /// schéma) n'écrit rien dans le profil.
    /// Exemple : `projects_head(manger)` vrai ; `projects_head(REGLE)` faux.
    /// Ce qu'elle fait : vrai si la tête n'est pas `rule`.
    pub fn projects_head(&self, head_node_id: NodeId) -> bool {
        head_node_id != self.rule
    }
}

/// Une lecture gardée par le cache de `Memory` : un résultat quelconque, rangé sous un nœud (D86).
pub type CachedRead = std::sync::Arc<dyn std::any::Any + Send + Sync>;

/// Le cache de lecture d'une base (D86) : des résultats calculés par la façade à partir des règles de schéma (les joueurs d'un office,
/// D83 ; les rôles à valeurs fermées, D82), rangés sous un nœud. `memory/` ne sait pas ce qu'ils valent ; il sait seulement quand les vider : à toute écriture de l'arête
/// de tête d'une règle (`layout.rule` : une règle créée, retirée, réactivée). Pas sauvé, pas copié par `clone_all` : un cache, pas une
/// donnée — les octets du fichier n'en dépendent pas.
#[derive(Default)]
pub struct ReadCache {
    /// La lecture la plus demandée (la table des offices et des rôles fermés, lue à chaque `compare` et à chaque écriture) : une case
    /// sans verrou (une lecture atomique).
    main: std::sync::OnceLock<CachedRead>,
    entries: std::sync::Mutex<FxHashMap<NodeId, CachedRead>>,
}

impl ReadCache {
    /// get_or_compute — À quoi ça sert : le résultat rangé sous ce nœud, calculé au premier appel.
    /// Exemple : `cache.get_or_compute(OFFICE_NEGATION, || offices_uncached(m, OFFICE_NEGATION))`.
    /// Ce qu'elle fait : sous le verrou, l'entrée si elle est du bon type ; sinon le calcul (verrou relâché pendant), rangé, rendu.
    pub fn get_or_compute<T: std::any::Any + Send + Sync>(&self, key: NodeId, compute: impl FnOnce() -> T) -> std::sync::Arc<T> {
        if let Some(found) = self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&key).cloned()
            && let Ok(typed) = found.downcast::<T>()
        {
            return typed;
        }
        let computed = std::sync::Arc::new(compute());
        self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(key, computed.clone());
        computed
    }

    /// get_or_compute_main — À quoi ça sert : la case sans verrou, pour la lecture la plus demandée.
    /// Exemple : `cache.get_or_compute_main(|| OfficeTable::read(m))`. Ce qu'elle fait : `OnceLock::get_or_init`, puis le type vérifié
    /// (un autre type dans la case : le calcul, sans le ranger).
    pub fn get_or_compute_main<T: std::any::Any + Send + Sync>(&self, compute: impl FnOnce() -> T) -> std::sync::Arc<T> {
        let mut computed: Option<std::sync::Arc<T>> = None;
        let stored = self.main.get_or_init(|| {
            let fresh = std::sync::Arc::new(compute());
            computed = Some(fresh.clone());
            fresh
        });
        if let Some(fresh) = computed {
            return fresh;
        }
        match stored.clone().downcast::<T>() {
            Ok(typed) => typed,
            Err(_) => unreachable!("la case principale ne garde qu'un type de lecture"),
        }
    }

    /// clear — Ce qu'elle fait : vide le cache (sans verrou : l'appelant tient la mémoire en écriture).
    fn clear(&mut self) {
        self.main.take();
        let entries = self.entries.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner());
        if !entries.is_empty() {
            entries.clear();
        }
    }
}

/// by_score_then_id — À quoi ça sert (D95) : l'ordre de présentation des listes à score (`closests`, les similaires) : score décroissant
/// (`total_cmp`), puis id croissant. C'est un ordre total sur une liste où chaque id paraît une fois : ses `k` premiers sont uniques.
/// Exemple : `[(7, 0.5), (3, 0.9), (2, 0.5)]` se range `[(3, 0.9), (2, 0.5), (7, 0.5)]`.
pub fn by_score_then_id(left: &(NodeId, f32), right: &(NodeId, f32)) -> std::cmp::Ordering {
    right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0))
}

/// by_count_then_id — À quoi ça sert (D95) : l'ordre de présentation des listes à compte (D19) : compte décroissant, puis id croissant.
/// Exemple : `[(7, 2), (3, 9), (2, 2)]` se range `[(3, 9), (2, 2), (7, 2)]`.
pub fn by_count_then_id(left: &(NodeId, Count), right: &(NodeId, Count)) -> std::cmp::Ordering {
    right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0))
}

/// top_ranked — À quoi ça sert (D95) : les `limit` premiers d'une liste dans un ordre total, sans trier le reste : ce que rendent
/// `closests_top` et `sources_all_top`, qui donnent exactement le début de `closests` et de `sources_all` triés.
/// Exemple : `top_ranked(vec![(7, 2), (3, 9), (2, 2)], 2, by_count_then_id)` rend `[(3, 9), (2, 2)]`.
/// Ce qu'elle fait : si la liste est plus longue que `limit`, `select_nth_unstable_by` place les `limit` premiers devant (l'ordre est
/// total : ce sont toujours les mêmes), la coupe ; puis le tri de ce qui reste.
pub fn top_ranked<T>(mut results: Vec<(NodeId, T)>, limit: usize, order: fn(&(NodeId, T), &(NodeId, T)) -> std::cmp::Ordering) -> Vec<(NodeId, T)> {
    if results.len() > limit {
        if limit == 0 {
            return Vec::new();
        }
        results.select_nth_unstable_by(limit - 1, order);
        results.truncate(limit);
    }
    results.sort_by(order);
    results
}

thread_local! {
    /// Le tableau de scores de `closests_top` (D95), un par fil, réutilisé d'un appel à l'autre (toutes ses cases à 0 entre deux
    /// appels) : 4 octets par nœud de la plus grande base lue par ce fil (3,6 Mo pour la canonique de Cortex).
    static CLOSEST_SCORES: std::cell::RefCell<(Vec<f32>, Vec<NodeId>)> = const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

/// accumulate_scores — À quoi ça sert (D95) : le cumul des scores de `closests`, dans un tableau indexé par id au lieu d'une table de
/// hachage, pour `closests_top` sur la base et sur l'archive.
/// Exemple : `accumulate_scores(820_637, |add| { add(5, 0.5); add(9, 1.0); add(5, 0.25) })` rend `[(5, 0.75), (9, 1.0)]` (l'ordre
/// des premières visites).
/// Ce qu'elle fait : prête le tableau du fil (agrandi à `capacity`) à `visit`, qui appelle `add(candidat, part)` dans l'ordre où
/// `closests` additionne (le même ordre : la même somme flottante) ; chaque case touchée est rendue avec son score, puis remise à 0.
/// Une part est toujours positive (un harmonique de deux comptes positifs) : une case à 0 n'a jamais été touchée.
pub fn accumulate_scores(capacity: usize, visit: impl FnOnce(&mut dyn FnMut(NodeId, f32))) -> Vec<(NodeId, f32)> {
    CLOSEST_SCORES.with(|cell| {
        let mut borrowed = cell.borrow_mut();
        let (scores, touched) = &mut *borrowed;
        if scores.len() < capacity {
            scores.resize(capacity, 0.0);
        }
        visit(&mut |candidate_node_id: NodeId, part: f32| {
            let score = &mut scores[candidate_node_id as usize];
            if *score == 0.0 {
                touched.push(candidate_node_id);
            }
            *score += part;
        });
        touched.drain(..).map(|candidate_node_id| (candidate_node_id, std::mem::take(&mut scores[candidate_node_id as usize]))).collect()
    })
}

thread_local! {
    /// Le tableau de comptes de `sources_all_top` (D95), un par fil, comme `CLOSEST_SCORES`.
    static SOURCE_COUNTS: std::cell::RefCell<(Vec<Count>, Vec<NodeId>)> = const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

/// accumulate_counts — À quoi ça sert (D95) : le cumul de `sources_all` (la somme, tous rôles, des comptes de chaque source) dans un
/// tableau indexé par id, pour `sources_all_top`. Exemple : `accumulate_counts(9, |add| { add(5, 2); add(3, 1); add(5, 4) })` rend
/// `[(5, 6), (3, 1)]`. Ce qu'elle fait : comme `accumulate_scores`, sur des entiers ; une source de compte 0 est rendue aussi
/// (`sources_all` la rend), d'où le drapeau « touchée » tenu par la liste et non par la valeur.
pub fn accumulate_counts(capacity: usize, visit: impl FnOnce(&mut dyn FnMut(NodeId, Count))) -> Vec<(NodeId, Count)> {
    SOURCE_COUNTS.with(|cell| {
        let mut borrowed = cell.borrow_mut();
        let (counts, touched) = &mut *borrowed;
        if counts.len() < capacity {
            counts.resize(capacity, Count::MAX);
        }
        visit(&mut |source_node_id: NodeId, count: Count| {
            let slot = &mut counts[source_node_id as usize];
            if *slot == Count::MAX {
                touched.push(source_node_id);
                *slot = 0;
            }
            *slot += count;
        });
        touched
            .drain(..)
            .map(|source_node_id| (source_node_id, std::mem::replace(&mut counts[source_node_id as usize], Count::MAX)))
            .collect()
    })
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Memory {
    pub(crate) nodes: NodeStore,
    pub(crate) layout: Layout,
    #[rkyv(with = crate::sorted::Sorted)]
    skeletons: FxHashMap<u64, NodeId>,       // empreinte → id, VÉRIFIÉE
    #[rkyv(with = crate::sorted::Sorted)]
    collisions: FxHashMap<u64, Vec<NodeId>>, // les rares empreintes partagées
    total_count: Count,
    update_count: Count,
    // ── z_alpha de la famille statistique (D53.2, D57) : Σ marge^α sur tous les nœuds, entretenu PAR DIFFÉRENCE
    //    à chaque écriture de cette famille, resynchronisé par global_pmi_update() ; live_pmi (étape 10) : Edge.pmi rempli à l'écriture
    z_alpha: f64,
    live_pmi: bool,
    // ── étape 4 : les colonnes de valeurs (à côté du graphe, indexées par id ; le défaut n'est jamais stocké) ;
    //    étape 5 : les motifs ; étape 8 : la confiance — à leur pas
    #[rkyv(with = crate::sorted::Sorted)]
    numbers: FxHashMap<NodeId, f64>,                              // notion-nombre → sa valeur (pas 2)
    #[rkyv(with = crate::sorted::SortedOfSorted)]
    traits: FxHashMap<(NodeId, u16, u8), FxHashMap<u8, Count>>,  // (notion, langue, trait) → histogramme des catégories (pas 3)
    #[rkyv(with = crate::sorted::Sorted)]
    seen: FxHashMap<NodeId, (u32, u32)>,                         // composé → (premier jour, dernier jour) (pas 4)
    #[rkyv(with = crate::sorted::Sorted)]
    provenance: FxHashMap<NodeId, Vec<u32>>,                     // composé → ses documents, huit au plus (pas 4)
    #[rkyv(with = crate::sorted::Sorted)]
    surface: FxHashMap<(NodeId, u16), Box<str>>,                 // (composé, langue) → la première phrase lue (pas 5)
    // ── étape 5 : la table des motifs (D24) et la confiance d'un schéma (remplie par la nuit, étape 8)
    #[rkyv(with = crate::sorted::Sorted)]
    motifs: FxHashMap<(Vec<NodeId>, Option<NodeId>), f32>,       // (suite de rôles, tête ou aucune) → confiance ; 1,0 jamais stocké
    #[rkyv(with = crate::sorted::Sorted)]
    confidence: FxHashMap<NodeId, f32>,                          // nœud dérivé → confiance
    // ── étape 11 (D70, D72) : les étendues dans un texte source, les textes sources des calques fichiers, les comptes par sous-arbre
    #[rkyv(with = crate::sorted::Sorted)]
    spans: FxHashMap<NodeId, (NodeId, u32, u32)>,                // nœud → (calque fichier, octet de début, octet de fin)
    #[rkyv(with = crate::sorted::Sorted)]
    sources: FxHashMap<NodeId, Box<str>>,                        // calque fichier → son texte source
    #[rkyv(with = crate::sorted::Sorted)]
    pub(crate) subtree_counts: FxHashMap<NodeId, Vec<(NodeId, Key, Count)>>, // calque racine → (source, clé, compte), trié (la nuit)
    // ── D86 : le cache de lecture (les offices des schémas), vidé à toute écriture d'une règle ; ni sauvé ni copié
    #[rkyv(with = rkyv::with::Skip)]
    pub(crate) read_cache: ReadCache,
}

impl Clone for Memory {
    /// clone — À quoi ça sert (D158) : copier une mémoire creuse : la fourche d'une version (`fork_version`) copie le calque ouvert de la
    /// version fourchée (ses deux mémoires de deltas) pour que les deux versions divergent sans se voir.
    /// Exemple : l'ouvert d'une version qui a écrit 300 arêtes est copié en quelques microsecondes. Ce qu'elle fait : toutes les tables
    /// copiées telles quelles ; le cache de lecture repart vide (il se refait à la demande, D86).
    fn clone(&self) -> Memory {
        Memory {
            nodes: self.nodes.clone(),
            layout: self.layout,
            skeletons: self.skeletons.clone(),
            collisions: self.collisions.clone(),
            total_count: self.total_count,
            update_count: self.update_count,
            z_alpha: self.z_alpha,
            live_pmi: self.live_pmi,
            numbers: self.numbers.clone(),
            traits: self.traits.clone(),
            seen: self.seen.clone(),
            provenance: self.provenance.clone(),
            surface: self.surface.clone(),
            motifs: self.motifs.clone(),
            confidence: self.confidence.clone(),
            spans: self.spans.clone(),
            sources: self.sources.clone(),
            subtree_counts: self.subtree_counts.clone(),
            read_cache: ReadCache::default(),
        }
    }
}

impl Memory {
    /// sorted_jobs — À quoi ça sert (D136) : les préparations des grandes tables de hachage de la mémoire, dans l'ordre où rkyv les
    /// écrit (`skeletons`, `collisions`, `numbers`, `traits`, `seen`, `provenance`, `surface`, `motifs`, `confidence`, `spans`, `sources`,
    /// `subtree_counts`), pour le fil de préparation de `Takalaya::save`. Le magasin creux d'un calque n'y est pas (une base est dense) :
    /// il se trie à l'écriture. Exemple : 2wiki-contextes → `skeletons` (498 887 entrées) et `provenance` (461 141), entre autres.
    pub(crate) fn sorted_jobs<'a>(&'a self, jobs: &mut Vec<crate::sorted::Job<'a>>) {
        use crate::sorted::job;
        jobs.extend(job(&self.skeletons));
        jobs.extend(job(&self.collisions));
        jobs.extend(job(&self.numbers));
        jobs.extend(job(&self.traits));
        jobs.extend(job(&self.seen));
        jobs.extend(job(&self.provenance));
        jobs.extend(job(&self.surface));
        jobs.extend(job(&self.motifs));
        jobs.extend(job(&self.confidence));
        jobs.extend(job(&self.spans));
        jobs.extend(job(&self.sources));
        jobs.extend(job(&self.subtree_counts));
    }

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
            spans: FxHashMap::default(),
            sources: FxHashMap::default(),
            subtree_counts: FxHashMap::default(),
            read_cache: ReadCache::default(),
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
    // ════ étape 8 : les écritures brutes (le rejeu des calques), la copie, les colonnes traduites ════

    /// out_mut — À quoi ça sert : la table sortante d'un nœud, en écriture, pour retirer une arête à la consolidation.
    /// Exemple : `out_mut(guitare)` ; `out_mut(0)` rend rien.
    /// Ce qu'elle fait : rend `self.nodes.get_mut(node_id).map(|node| &mut node.out)`.
    pub(crate) fn out_mut(&mut self, node_id: NodeId) -> Option<&mut Adj<Edge>> {
        self.nodes.get_mut(node_id).map(|node| &mut node.out)
    }
    /// in_mut — À quoi ça sert : la table entrante d'un nœud, en écriture (le miroir d'une arête retirée).
    /// Exemple : `in_mut(corde)`.
    /// Ce qu'elle fait : rend `self.nodes.get_mut(node_id).map(|node| &mut node.r#in)`.
    pub(crate) fn in_mut(&mut self, node_id: NodeId) -> Option<&mut Adj<Count>> {
        self.nodes.get_mut(node_id).map(|node| &mut node.r#in)
    }

    /// link_raw — À quoi ça sert : rejouer une arête telle quelle, la famille étant dans la clé (le rejeu d'un calque ne sait
    /// pas à quelle fonction appartient chaque famille, et n'a pas à le savoir).
    /// Exemple : `link_raw(guitare, Key::new(1, assoc, corde), 3)` fait la même chose que `link(guitare, 1, assoc, corde, 3)`.
    /// Ce qu'elle fait : rend `self.link(source_node_id, key.family(), key.role(), key.node, delta)`.
    pub(crate) fn link_raw(&mut self, source_node_id: NodeId, key: Key, delta: Count) -> Result<(), MemoryError> {
        self.link(source_node_id, key.family(), key.role(), key.node, delta)
    }
    /// set_raw — À quoi ça sert : la même chose pour un remplacement.
    /// Exemple : `set_raw(guitare, Key::new(1, assoc, luthier), 0)` pose le compte 0.
    /// Ce qu'elle fait : rend `self.set(source_node_id, key.family(), key.role(), key.node, count)`.
    pub(crate) fn set_raw(&mut self, source_node_id: NodeId, key: Key, count: Count) -> Result<(), MemoryError> {
        self.set(source_node_id, key.family(), key.role(), key.node, count)
    }

    /// erase_zero_edges — À quoi ça sert (D78) : un composé retiré par un remplacement (`fold_into`) n'a plus de liens : ses arêtes
    /// posées à 0 dans la version disparaissent de la base, sortantes et entrantes, avec leur miroir. Les familles gardées (la structure :
    /// son squelette ; la nature) ne sont pas touchées ; une arête de compte non nul reste.
    /// Exemple : l'occurrence `n` remplacée : `n →référence→ symbole` (compte 0) est effacée ; `sources(symbole, stats, référence)` ne la
    /// rend plus.
    /// Ce qu'elle fait : les clés sortantes à 0 hors des familles gardées, retirées de `out[nœud]` et de `in[cible]` ; les clés entrantes
    /// dont l'arête (lue chez la source) vaut 0, retirées de `in[nœud]` et de `out[source]`. Une arête à 0 ne pèse rien : la marge ne
    /// bouge pas.
    pub(crate) fn erase_zero_edges(&mut self, node_id: NodeId, kept_families: &[u8]) {
        let outgoing: Vec<Key> = match self.out(node_id) {
            Some(adjacency) => adjacency.iter().filter(|(key, edge)| edge.count == 0 && !kept_families.contains(&key.family())).map(|(key, _)| *key).collect(),
            None => return,
        };
        for key in outgoing {
            self.out_mut(node_id).unwrap().remove(key);
            if let Some(adjacency) = self.in_mut(key.node) {
                adjacency.remove(key.with_node(node_id));
            }
        }
        let incoming: Vec<Key> = self
            .r#in(node_id)
            .map(|adjacency| {
                adjacency
                    .iter()
                    .filter(|(key, _)| !kept_families.contains(&key.family()))
                    .map(|(key, _)| *key)
                    .filter(|key| self.weight(key.node, key.family(), key.role(), node_id) == Some(0))
                    .collect()
            })
            .unwrap_or_default();
        for key in incoming {
            self.in_mut(node_id).unwrap().remove(key);
            if let Some(adjacency) = self.out_mut(key.node) {
                adjacency.remove(key.with_node(node_id));
            }
        }
    }

    /// remove_edge — À quoi ça sert : retirer une arête des deux tables (la sortante et son miroir), sans toucher aux marges : un fait de
    /// la famille nature qui cesse d'être vrai (le `type→` d'un calque qui change de type, `Takalaya::set_calque_type`).
    /// Exemple : `remove_edge(c, nature, TYPE, fonction)` : `links(c, nature, TYPE)` ne rend plus `fonction`, ni le miroir de `fonction`.
    /// Ce qu'elle fait : retire la clé de la table sortante de la source et la clé inverse de la table entrante de la cible ; rend vrai
    /// si l'arête existait.
    pub(crate) fn remove_edge(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
        let key = Key::new(family, role_node_id, target_node_id);
        let existed = self.out(source_node_id).is_some_and(|adjacency| adjacency.get(key).is_some());
        if let Some(adjacency) = self.out_mut(source_node_id) {
            adjacency.remove(key);
        }
        if let Some(adjacency) = self.in_mut(target_node_id) {
            adjacency.remove(key.with_node(source_node_id));
        }
        existed
    }

    /// clone_all — À quoi ça sert : la base neuve de la nuit part d'une copie ; les lecteurs continuent sur l'ancienne (T8.10).
    /// Exemple : `let neuve = base.clone_all();` puis un `link` sur `neuve` : `base` n'a pas bougé ; avant ce `link`, les deux
    /// rendent les mêmes `weight`, la même marge et le même `z_alpha`.
    /// Ce qu'elle fait : une mémoire neuve de même forme (dense ou creuse) ; pour chaque nœud, le fait exister, puis recopie chaque
    /// arête de sa table sortante et de sa table entrante (en faisant exister la cible avant, et en écrivant l'arête telle quelle
    /// par `entry`, sans passer par `link` qui écrirait les miroirs deux fois) et sa marge ; puis `z_alpha`, les empreintes et
    /// toutes les colonnes.
    pub fn clone_all(&self) -> Memory {
        let mut copy = match self.nodes {
            NodeStore::Dense(_) => Memory::new(self.layout),
            NodeStore::Sparse(_) => Memory::sparse(self.layout),
        };
        for node_id in self.nodes.ids() {
            copy.touch(node_id);
            for (key, edge) in self.out(node_id).unwrap().iter() {
                copy.touch(key.node);
                *copy.nodes.get_mut(node_id).unwrap().out.entry(*key) = *edge;
            }
            for (key, count) in self.r#in(node_id).unwrap().iter() {
                copy.touch(key.node);
                *copy.nodes.get_mut(node_id).unwrap().r#in.entry(*key) = *count;
            }
            copy.nodes.get_mut(node_id).unwrap().margin = self.nodes.get(node_id).unwrap().margin;
        }
        copy.total_count = self.total_count;
        copy.update_count = self.update_count;
        copy.z_alpha = self.z_alpha;
        copy.live_pmi = self.live_pmi;
        copy.skeletons = self.skeletons.clone();
        copy.collisions = self.collisions.clone();
        copy.numbers = self.numbers.clone();
        copy.traits = self.traits.clone();
        copy.seen = self.seen.clone();
        copy.provenance = self.provenance.clone();
        copy.surface = self.surface.clone();
        copy.motifs = self.motifs.clone();
        copy.confidence = self.confidence.clone();
        copy.spans = self.spans.clone();
        copy.sources = self.sources.clone();
        copy.subtree_counts = self.subtree_counts.clone();
        copy
    }

    /// copy_columns_from — À quoi ça sert : après une fusion d'alias, les colonnes (nombres, dates, provenance…) doivent suivre
    /// les ids survivants.
    /// Exemple : 57 vu du jour 1000 au jour 1000, 56 du jour 2000 au jour 2000, 57 fusionné dans 56 : 56 vu du jour 1000 au
    /// jour 2000.
    /// Ce qu'elle fait : `absorb_columns` (chaque colonne recopiée en traduisant l'id), puis la table des motifs, clonée telle quelle.
    pub(crate) fn copy_columns_from(&mut self, source: &Memory, translate: &dyn Fn(NodeId) -> NodeId) {
        self.absorb_columns(source, translate);
        self.motifs = source.motifs.clone();
    }

    /// absorb_columns — À quoi ça sert (étape 11) : verser les colonnes d'une autre mémoire dans celle-ci, ids traduits, SANS toucher à
    /// la table des motifs : c'est ce que fait la consolidation d'une version (`fold_into`) — les colonnes d'un calque (une valeur, une
    /// étendue) entrent dans la base, la table des motifs de la base reste la sienne.
    /// Exemple : un calque où `numeric(rang) = 2.0` et `span(L2) = (dates, 13, 24)` : après `absorb_columns`, la base les a.
    /// Ce qu'elle fait : les nombres, insérés ; les dates, premier jour au minimum et dernier au maximum ; la provenance, l'union bornée
    /// à huit ; la surface, la première gagne ; les traits, histogrammes additionnés ; la confiance, insérée ; les étendues (le nœud et
    /// le calque fichier traduits) et les textes sources, insérés ; les comptes par sous-arbre, laissés (la nuit les refait).
    pub(crate) fn absorb_columns(&mut self, source: &Memory, translate: &dyn Fn(NodeId) -> NodeId) {
        for (&node_id, &value) in &source.numbers {
            self.numbers.insert(translate(node_id), value);
        }
        for (&node_id, &(first_day, last_day)) in &source.seen {
            let (first, last) = self.seen.entry(translate(node_id)).or_insert((first_day, last_day));
            *first = (*first).min(first_day);
            *last = (*last).max(last_day);
        }
        for (&node_id, doc_node_ids) in &source.provenance {
            for &doc_node_id in doc_node_ids {
                self.add_provenance(translate(node_id), doc_node_id);
            }
        }
        for (&(node_id, lang_id), text) in &source.surface {
            self.surface.entry((translate(node_id), lang_id)).or_insert_with(|| text.clone());
        }
        for (&(node_id, lang_id, trait_id), histogram) in &source.traits {
            let target_histogram = self.traits.entry((translate(node_id), lang_id, trait_id)).or_default();
            for (&category, &count) in histogram {
                *target_histogram.entry(category).or_insert(0) += count;
            }
        }
        for (&node_id, &confidence) in &source.confidence {
            self.confidence.insert(translate(node_id), confidence);
        }
        for (&node_id, &(file_node_id, start, end)) in &source.spans {
            self.spans.insert(translate(node_id), (translate(file_node_id), start, end));
        }
        for (&file_node_id, text) in &source.sources {
            self.sources.insert(translate(file_node_id), text.clone());
        }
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

    // ── les DEUX écritures ─────────────────────────────────────────────────────────
    /// Ajouter `delta` : `out[source]` (compte + PMI) et `in[target]` (le miroir : le compte seul). Puis, si la famille
    /// est la famille statistique déclarée (`layout.families.stats`, D57) : la marge des deux nœuds et le z_alpha.
    /// Le rôle est un nœud : il doit exister.
    pub fn link(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count) -> Result<(), MemoryError> {
        self.link_with(source_node_id, family, role_node_id, target_node_id, delta, None)
    }

    /// link_with — Ce qu'elle fait : `link`, la sorte de la règle donnée par l'appelant quand il écrit l'arête de tête d'une règle dont
    /// les parties ne sont pas encore écrites (`insert_compound` : la tête d'abord) — de quoi savoir si le cache de lecture tient (D118).
    pub(crate) fn link_with(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count, rule_sort: Option<NodeId>) -> Result<(), MemoryError> {
        self.validate_source_target(source_node_id, role_node_id, target_node_id)?;
        self.forget_reads_if_rule(source_node_id, family, role_node_id, target_node_id, rule_sort);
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
        self.forget_reads_if_rule(source_node_id, family, role_node_id, target_node_id, None);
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
    /// forget_reads_if_rule — Ce qu'elle fait (D86, D118) : vide le cache de lecture si l'arête écrite est l'arête de tête d'une règle
    /// (famille structure, rôle `kind`, cible `layout.rule`) : une règle créée, retirée ou réactivée — sauf si sa sorte n'est ni `office`
    /// ni `parmi` : le cache ne garde que ce qui se lit dans ces deux sortes (la table des offices, les rôles fermés, `offices_of`). La
    /// sorte : celle que l'appelant donne (une règle en cours d'écriture), sinon la partie `sorte` du composé ; inconnue, le cache est vidé.
    /// Exemple : les 3 238 règles de `schéma:python` (contient, accepte, vers, rendu…) ne vident plus la table des offices, relue
    /// auparavant à chaque écriture d'une règle (`check_values`) : 30 % du temps de `add_rule`.
    fn forget_reads_if_rule(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, rule_sort: Option<NodeId>) {
        if target_node_id == self.layout.rule && role_node_id == self.layout.kind && family == self.layout.families.structure {
            let sort = rule_sort.or_else(|| {
                self.out(source_node_id)
                    .and_then(|adj| adj.slice(Key::famrole(family, crate::reserved::SORTE)).next().map(|(key, _)| key.node))
            });
            if sort.is_some_and(|sort_node_id| sort_node_id != crate::reserved::OFFICE && sort_node_id != crate::reserved::PARMI) {
                return;
            }
            self.read_cache.clear();
        }
    }

    /// cached — À quoi ça sert (D86) : une lecture coûteuse gardée jusqu'à la prochaine écriture d'une règle.
    /// Exemple : `memory.cached(OFFICE_NEGATION, || …)`. Ce qu'elle fait : `ReadCache::get_or_compute`.
    pub fn cached<T: std::any::Any + Send + Sync>(&self, key: NodeId, compute: impl FnOnce() -> T) -> std::sync::Arc<T> {
        self.read_cache.get_or_compute(key, compute)
    }

    /// cached_main — Ce qu'elle fait (D86) : `ReadCache::get_or_compute_main` : la lecture la plus demandée, sans verrou.
    pub fn cached_main<T: std::any::Any + Send + Sync>(&self, compute: impl FnOnce() -> T) -> std::sync::Arc<T> {
        self.read_cache.get_or_compute_main(compute)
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

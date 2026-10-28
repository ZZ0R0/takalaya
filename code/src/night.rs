//! La nuit (étape 8, D50) : chaque travail lit la base et écrit un calque DÉRIVÉ, dans l'ordre —
//! alias → pmi → similaires → schémas → exceptions → motifs. `Takalaya::night` (lib.rs) les enchaîne et verse les calques.
//! Chaque travail lit les familles dans la base qu'il traite (`memory.layout().families`, D58) : aucun numéro de famille ici. Aucun
//! rôle d'un corpus non plus (D83) : la négation et le rôle « est une sorte de » sont lus par les offices des schémas de la base
//! (`negation_pairs`, `office_roles(…, OFFICE_HYPERONYME)` : `polarité: non` et `is_a` pour la prose) ; une règle de schéma (tête
//! `layout.rule`, D79) n'est ni une tête de schéma ni un composé testé.
use crate::ids::IdSpace;
use crate::layer::Layer;
use crate::memory::{Edge, Key, Memory, MemoryError, Skeleton};
use crate::reserved::{EXCEPTION, INSTANCE, OFFICE_HYPERONYME, SIMILAIRE};
use crate::schema::{is_negated_in, negation_pairs, office_roles};
use crate::{Count, NodeId};
use rayon::prelude::*;
use rustc_hash::FxHashMap;

/// Garde (D49) : on ne fusionne que des profils assez riches — deux notions à trois voisins identiques sont indistinguables
/// sans être la même chose (T8.16 l'a montré : les quatre oiseaux devenaient un).
pub const ALIAS_MIN_PROFILE: usize = 10;

/// Un schéma retenu : son id, son support (nombre d'instances), son numérateur (comptes), sa couverture, son niveau.
#[derive(Debug, Clone, PartialEq)]
pub struct SchemaStats {
    pub id: NodeId,
    pub support: usize,
    pub num: Count,
    pub coverage: f32,
    pub level: usize,
}

/// resolve_alias — À quoi ça sert : suivre une chaîne d'alias jusqu'au survivant (le pas commun de `merge_aliases` et de la façade).
/// Exemple : `{voiture → auto}` : `resolve_alias(&table, voiture)` rend auto ; `resolve_alias(&table, vélo)` rend vélo.
/// Ce qu'elle fait : avance tant que la table a une entrée pour le nœud courant, avec une garde à 64 pas.
pub fn resolve_alias(alias: &FxHashMap<NodeId, NodeId>, node_id: NodeId) -> NodeId {
    const GUARD: usize = 64;
    let mut current_node_id = node_id;
    let mut steps = 0;
    while let Some(&next_node_id) = alias.get(&current_node_id) {
        current_node_id = next_node_id;
        steps += 1;
        if steps > GUARD {
            break;
        }
    }
    current_node_id
}

/// similarity — À quoi ça sert : « à quel point `b` ressemble-t-il à `a` ? », entre 0 et 1 — le `closests` de l'étape 1, mais
/// normalisé (divisé par le score de `a` avec lui-même) et sur les PMI quand ils existent (le bruit des mots fréquents s'efface).
/// Exemple : `auto` et `voiture` avec 12 voisins identiques de mêmes comptes → `similarity(auto)` contient `(voiture, 1.0)`.
/// Ce qu'elle fait : prend la table sortante de la source (liste vide sinon). Une fonction locale `weight_of` donne le poids d'une
/// arête : son PMI si on travaille sur les PMI et qu'il est positif, sinon son compte. Un `self_score` à 0 et une table `scores`
/// par candidat. Pour chaque arête `edge_sv` de la famille comptée de la source (sa cible est `v`) : son poids `w_sv` (sautée s'il
/// n'est pas positif) ; `self_score` gagne la moitié de `w_sv` (ce que vaudrait un candidat identique à la source sur cette
/// arête) ; dans la table entrante de `v`, la tranche de même famille et même rôle donne les candidats qui pointent aussi vers `v` ;
/// pour chacun, sauf la source : son poids `w_cv` est, sur les comptes, le compte du miroir ; sur les PMI, il faut relire l'arête
/// côté candidat (le PMI est dans la table sortante, pas dans le miroir) ; sauté s'il n'est pas positif ; le score du candidat gagne
/// l'harmonique de `w_sv` et `w_cv`. À la fin, chaque score est divisé par `self_score` et plafonné à 1 ; la liste est triée par
/// score décroissant puis par id. C'est la forme de référence : la nuit appelle `similarity_ranked` (D93), qui rend le même début de
/// liste ; les tests comparent les deux.
pub fn similarity(memory: &Memory, source_node_id: NodeId, use_pmi: bool) -> Vec<(NodeId, f32)> {
    let families = memory.layout().families;
    let Some(source_out) = memory.out(source_node_id) else {
        return Vec::new();
    };
    let weight_of = |edge: &Edge| -> f32 { if use_pmi && edge.pmi > 0.0 { edge.pmi } else { edge.count as f32 } };
    let mut self_score = 0.0f32;
    let mut scores: FxHashMap<NodeId, f32> = FxHashMap::default();
    for (key_sv, edge_sv) in source_out.family(families.stats) {
        let w_sv = weight_of(edge_sv);
        if w_sv <= 0.0 {
            continue;
        }
        self_score += w_sv / 2.0;
        let Some(target_in) = memory.r#in(key_sv.node) else {
            continue;
        };
        for (key_cv, count_cv) in target_in.slice(key_sv.family_role()) {
            let candidate_node_id = key_cv.node;
            if candidate_node_id == source_node_id {
                continue;
            }
            let w_cv = if use_pmi {
                memory
                    .out(candidate_node_id)
                    .and_then(|candidate_out| candidate_out.get(key_sv.with_node(key_sv.node)))
                    .map(weight_of)
                    .unwrap_or(0.0)
            } else {
                *count_cv as f32
            };
            if w_cv <= 0.0 {
                continue;
            }
            *scores.entry(candidate_node_id).or_insert(0.0) += 1.0 / (1.0 / w_sv + 1.0 / w_cv);
        }
    }
    if self_score <= 0.0 {
        return Vec::new();
    }
    let mut results: Vec<(NodeId, f32)> =
        scores.into_iter().map(|(candidate_node_id, score)| (candidate_node_id, (score / self_score).min(1.0))).collect();
    results.sort_by(|left, right| right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    results
}

/// InboundWeights — À quoi ça sert (D93) : les poids des arêtes ENTRANTES de la famille comptée, à plat, calculés une fois par passe
/// de la nuit au lieu d'une fois par paire (source, candidat). `similarity` lit, pour chaque arête `source → v` et chaque candidat `c`
/// de la tranche entrante de `v`, le poids de l'arête `c → v` : sur les PMI, il est dans la table SORTANTE de `c` (le miroir ne porte
/// que le compte), donc une recherche dans une autre table à chaque visite. Sur une base à moyeux, ces visites se comptent par
/// milliards (la somme des carrés des degrés : 1,07 × 10¹⁰ sur la canonique de Cortex) ; ici chaque arête `c → v` est lue une fois.
/// Exemple : `v` = `direct`, 44 883 agents : la tranche (agent) de `direct` devient 44 883 triplets (agent, candidat, poids) contigus.
/// Ce qu'elle fait : pour chaque nœud `v`, dans l'ordre des ids, les entrées de sa table entrante dans la famille comptée, dans l'ordre
/// de la table (rôle, puis candidat) : (rôle, candidat, poids), le poids étant celui que `similarity` calculerait (le PMI de `c → v`
/// s'il est positif et qu'on travaille sur les PMI, sinon son compte ; sur les comptes, le compte du miroir) ; seules les entrées de
/// poids positif sont gardées (`similarity` saute les autres). `starts[v]..starts[v + 1]` est la plage de `v`.
pub struct InboundWeights {
    starts: Vec<usize>,
    entries: Vec<InboundEntry>,
}

/// Une entrée de `InboundWeights` : (rôle, candidat, poids).
type InboundEntry = (NodeId, NodeId, f32);

impl InboundWeights {
    /// build — Ce qu'elle fait : la table à plat, construite par blocs de 4 096 nœuds en parallèle (`rayon`), puis mise bout à bout
    /// dans l'ordre des blocs (le résultat ne dépend pas du nombre de fils).
    pub fn build(memory: &Memory, use_pmi: bool) -> InboundWeights {
        const BLOCK: usize = 4_096;
        let stats_family = memory.layout().families.stats;
        let size = memory.ids().into_iter().max().map_or(1, |largest| largest as usize + 1);
        let weight_of = |edge: &Edge| -> f32 { if use_pmi && edge.pmi > 0.0 { edge.pmi } else { edge.count as f32 } };
        let blocks: Vec<(Vec<usize>, Vec<InboundEntry>)> = (0..size.div_ceil(BLOCK))
            .into_par_iter()
            .map(|block| {
                let mut lengths = Vec::with_capacity(BLOCK);
                let mut entries = Vec::new();
                for target_node_id in block * BLOCK..((block + 1) * BLOCK).min(size) {
                    let before = entries.len();
                    if let Some(target_in) = memory.r#in(target_node_id as NodeId) {
                        for (key_cv, count_cv) in target_in.family(stats_family) {
                            let weight = if use_pmi {
                                memory
                                    .out(key_cv.node)
                                    .and_then(|candidate_out| candidate_out.get(Key::new(stats_family, key_cv.role, target_node_id as NodeId)))
                                    .map(weight_of)
                                    .unwrap_or(0.0)
                            } else {
                                *count_cv as f32
                            };
                            if weight > 0.0 {
                                entries.push((key_cv.role, key_cv.node, weight));
                            }
                        }
                    }
                    lengths.push(entries.len() - before);
                }
                (lengths, entries)
            })
            .collect();
        let total: usize = blocks.iter().map(|(_, entries)| entries.len()).sum();
        let mut starts = Vec::with_capacity(size + 1);
        let mut entries = Vec::with_capacity(total);
        starts.push(0);
        for (lengths, block_entries) in blocks {
            for length in lengths {
                starts.push(starts.last().unwrap() + length);
            }
            entries.extend(block_entries);
        }
        InboundWeights { starts, entries }
    }

    /// slice — Ce qu'elle fait : les (rôle, candidat, poids) de la tranche `role` du nœud `target`, par deux recherches binaires dans
    /// la plage du nœud (triée par rôle) ; vide pour un nœud hors de la table.
    fn slice(&self, target_node_id: NodeId, role_node_id: NodeId) -> &[InboundEntry] {
        let index = target_node_id as usize;
        if index + 1 >= self.starts.len() {
            return &[];
        }
        let range = &self.entries[self.starts[index]..self.starts[index + 1]];
        let low = range.partition_point(|entry| entry.0 < role_node_id);
        let high = low + range[low..].partition_point(|entry| entry.0 <= role_node_id);
        &range[low..high]
    }

    /// node_capacity — Ce qu'elle fait : le nombre de cases d'un tableau indexé par id qui couvre tous les nœuds de la table.
    fn node_capacity(&self) -> usize {
        self.starts.len().saturating_sub(1).max(1)
    }
}

/// Ce que `similarity_ranked` garde de la liste (D93) : la nuit n'utilise jamais la liste entière.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keep {
    /// les candidats dont le score atteint le seuil (les alias : seul un score ≥ 0,9 compte, dans les deux sens)
    AtLeast(f32),
    /// les `k` premiers (les similaires : 50 par notion)
    Top(usize),
}

/// SimilarityScratch — Ce qu'elle fait : les scores d'une notion, dans un tableau indexé par id (au lieu d'une table de hachage), et
/// la liste des candidats touchés, remise à zéro après chaque notion. Un par fil de `rayon` (`with_scratch`).
pub struct SimilarityScratch {
    scores: Vec<f32>,
    touched: Vec<NodeId>,
    ranked: Vec<(NodeId, f32)>,
}

impl SimilarityScratch {
    /// new — Ce qu'elle fait : un tableau de `capacity` scores à 0.
    pub fn new(capacity: usize) -> SimilarityScratch {
        SimilarityScratch { scores: vec![0.0; capacity], touched: Vec::new(), ranked: Vec::new() }
    }
}

thread_local! {
    /// Le tableau de scores de ce fil (D93) : alloué une fois par passe et par fil de `rayon`, pas une fois par tâche. Une tâche qui
    /// allouerait son propre tableau (1,1 Mo pour 282 000 nœuds : glibc le prend par `mmap`) ferait ses défauts de page en même temps
    /// que les 79 autres fils, et ces défauts se sérialisent sur le verrou de l'espace mémoire du processus : mesuré, 8,0 s au lieu de
    /// 1,1 s pour les mêmes 1,08 × 10⁹ visites.
    static SCRATCH: std::cell::RefCell<SimilarityScratch> = std::cell::RefCell::new(SimilarityScratch::new(0));
}

/// with_scratch — Ce qu'elle fait : prête à `run` le tableau de scores du fil courant, agrandi à `capacity` cases si besoin (toutes à
/// 0 : `similarity_ranked` remet à 0 chaque case qu'il touche).
fn with_scratch<T>(capacity: usize, run: impl FnOnce(&mut SimilarityScratch) -> T) -> T {
    SCRATCH.with(|cell| {
        let mut scratch = cell.borrow_mut();
        if scratch.scores.len() < capacity {
            scratch.scores.resize(capacity, 0.0);
        }
        run(&mut scratch)
    })
}

/// release_scratch — Ce qu'elle fait : rend la mémoire des tableaux de scores de tous les fils de `rayon` (`broadcast`), à la fin
/// d'une passe : sans elle, un processus Python qui a fait une nuit garderait 80 tableaux de la taille de la base.
fn release_scratch() {
    rayon::broadcast(|_| SCRATCH.with(|cell| *cell.borrow_mut() = SimilarityScratch::new(0)));
}

/// by_score_then_id — Ce qu'elle fait : l'ordre de `similarity` : score décroissant (`total_cmp`), puis id croissant. C'est un ordre
/// total (deux candidats n'ont jamais le même id) : les `k` premiers sont uniques, quel que soit l'algorithme qui les choisit.
fn by_score_then_id(left: &(NodeId, f32), right: &(NodeId, f32)) -> std::cmp::Ordering {
    right.1.total_cmp(&left.1).then_with(|| left.0.cmp(&right.0))
}

/// similarity_ranked — À quoi ça sert (D93) : `similarity`, sans jamais construire la liste entière : seulement ce que la nuit garde.
/// Exemple : `similarity_ranked(m, &weights, auto, true, &mut scratch, Keep::Top(50))` rend les 50 premiers de `similarity(m, auto,
/// true)`, dans le même ordre, aux mêmes bits près ; `Keep::AtLeast(0.9)` rend les éléments de `similarity` dont le score atteint 0,9.
/// Ce qu'elle fait : le calcul de `similarity`, dans le même ordre d'opérations (chaque score est la même somme flottante, dans le
/// même ordre : les arêtes de la source, puis les candidats de la tranche par id croissant), mais le poids `w_cv` vient de
/// `InboundWeights` et le score s'accumule dans le tableau de `scratch`. Puis : le score normalisé de chaque candidat touché (et sa case
/// remise à 0) ; selon `keep`, le filtre au seuil, ou la sélection des `k` premiers (`select_nth_unstable_by`, l'ordre total
/// `by_score_then_id`), dans le tampon `ranked` du fil (réutilisé : aucune grande allocation par notion) ; enfin le tri dans cet ordre,
/// et la copie de ce qui est gardé.
pub fn similarity_ranked(
    memory: &Memory,
    weights: &InboundWeights,
    source_node_id: NodeId,
    use_pmi: bool,
    scratch: &mut SimilarityScratch,
    keep: Keep,
) -> Vec<(NodeId, f32)> {
    let families = memory.layout().families;
    let Some(source_out) = memory.out(source_node_id) else {
        return Vec::new();
    };
    let weight_of = |edge: &Edge| -> f32 { if use_pmi && edge.pmi > 0.0 { edge.pmi } else { edge.count as f32 } };
    let mut self_score = 0.0f32;
    for (key_sv, edge_sv) in source_out.family(families.stats) {
        let w_sv = weight_of(edge_sv);
        if w_sv <= 0.0 {
            continue;
        }
        self_score += w_sv / 2.0;
        for &(_, candidate_node_id, w_cv) in weights.slice(key_sv.node, key_sv.role) {
            if candidate_node_id == source_node_id {
                continue;
            }
            let score = &mut scratch.scores[candidate_node_id as usize];
            if *score == 0.0 {
                scratch.touched.push(candidate_node_id);
            }
            *score += 1.0 / (1.0 / w_sv + 1.0 / w_cv);
        }
    }
    let SimilarityScratch { scores, touched, ranked } = scratch;
    ranked.clear();
    let keep_all_scores = self_score > 0.0;
    for candidate_node_id in touched.drain(..) {
        let score = std::mem::take(&mut scores[candidate_node_id as usize]);
        if !keep_all_scores {
            continue;
        }
        let normalized = (score / self_score).min(1.0);
        if let Keep::AtLeast(threshold) = keep
            && normalized < threshold
        {
            continue;
        }
        ranked.push((candidate_node_id, normalized));
    }
    if let Keep::Top(count) = keep
        && ranked.len() > count
    {
        if count == 0 {
            return Vec::new();
        }
        ranked.select_nth_unstable_by(count - 1, by_score_then_id);
        ranked.truncate(count);
    }
    ranked.sort_by(by_score_then_id);
    ranked.to_vec()
}

/// alias — À quoi ça sert : décider quelles notions sont la même chose (deux étiquettes, une notion : `auto`/`voiture`, une faute
/// de frappe) — sans les toucher encore : une table `b → a`.
/// Exemple : `alias(&memory, 0.9, true, &allowed)` → `{voiture → auto}` (le plus petit id survit) ; deux notions à 3 voisins
/// identiques → rien (la garde des 10).
/// Ce qu'elle fait : une fonction locale `is_rich` dit si un nœud a au moins `ALIAS_MIN_PROFILE` arêtes de profil (la garde D49).
/// Les candidats sont les notions (pas les composés) riches. Pour chacune, sa liste `similarity` réduite aux scores qui atteignent le
/// seuil (`similarity_ranked`, `Keep::AtLeast`, D93 : un score sous le seuil ne décide jamais rien, ni à l'aller ni au retour), calculée
/// en parallèle (`rayon`) sur les poids entrants à plat (`InboundWeights`).
/// Puis, pour chaque candidat `survivor` et chaque `(other, score aller)` de sa liste : on saute si `other` a un id plus petit ou
/// égal (chaque paire n'est regardée qu'une fois, dans le sens qui garde le plus petit id), si le score aller est sous le seuil, si
/// `allowed(survivor, other)` est faux, ou si `other` n'est pas riche ; le score retour est celui de `survivor` dans la liste de
/// `other` (0 s'il n'y est pas) ; s'il atteint le seuil aussi, on inscrit `other` vers `survivor`, sans écraser une inscription
/// précédente.
pub fn alias(memory: &Memory, threshold: f32, use_pmi: bool, allowed: &(dyn Fn(NodeId, NodeId) -> bool + Sync)) -> FxHashMap<NodeId, NodeId> {
    let families = memory.layout().families;
    let is_rich = |node_id: NodeId| -> bool {
        memory.out(node_id).map(|adjacency| adjacency.family(families.stats).count() >= ALIAS_MIN_PROFILE).unwrap_or(false)
    };
    let notion_node_ids: Vec<NodeId> =
        memory.ids().into_iter().filter(|&node_id| !memory.is_compound(node_id) && is_rich(node_id)).collect();
    let weights = InboundWeights::build(memory, use_pmi);
    let similar_by_node: FxHashMap<NodeId, Vec<(NodeId, f32)>> = notion_node_ids
        .par_iter()
        .map(|&node_id| {
            let similar = with_scratch(weights.node_capacity(), |scratch| similarity_ranked(memory, &weights, node_id, use_pmi, scratch, Keep::AtLeast(threshold)));
            (node_id, similar)
        })
        .collect();
    release_scratch();
    let mut alias: FxHashMap<NodeId, NodeId> = FxHashMap::default();
    for &survivor_node_id in &notion_node_ids {
        for &(other_node_id, forward_score) in &similar_by_node[&survivor_node_id] {
            if other_node_id <= survivor_node_id
                || forward_score < threshold
                || !allowed(survivor_node_id, other_node_id)
                || !is_rich(other_node_id)
            {
                continue;
            }
            let backward_score = similar_by_node
                .get(&other_node_id)
                .and_then(|similar| similar.iter().find(|(candidate_node_id, _)| *candidate_node_id == survivor_node_id))
                .map(|&(_, score)| score)
                .unwrap_or(0.0);
            if backward_score >= threshold {
                alias.entry(other_node_id).or_insert(survivor_node_id);
            }
        }
    }
    alias
}

/// merge_aliases — À quoi ça sert : appliquer la table : une base neuve où `voiture` n'existe plus, ses arêtes sommées sur `auto`, et
/// les composés qui en parlaient réempreints (`conduire{voiture}` et `conduire{auto}` deviennent un seul, compte 2).
/// Exemple : après, `weight_all_s("auto", "roue") == 20` (10 + 10). Rend aussi la table étendue aux composés fusionnés, pour
/// `Symbols::redirect`.
/// Ce qu'elle fait : une base neuve, vide ; une table `compound_alias` qui part d'une copie de la table d'alias ; tous les ids triés.
///   1. Les notions (pas les composés) : la source résolue, qu'on fait exister ; chaque arête hors `families.structure` de sa table
///      sortante : la cible résolue, sautée si elle devient égale à la source, les nœuds existants, `link_raw` : les comptes des deux
///      anciennes notions s'additionnent naturellement.
///   2. Les composés, par id croissant : le squelette traduit (chaque partie passée par `compound_alias` puis `resolve_alias`,
///      retrié) ; si `find` le trouve dans la base neuve, deux composés sont devenus égaux : inscrire l'alias et `bump_raw` sur
///      l'existant ; sinon faire exister le composé, ses parties et ses rôles, et `insert_compound_raw` ; puis ses arêtes hors
///      `families.structure`, avec pour source son alias s'il en a un, sinon lui.
///   3. Les colonnes, recopiées avec la traduction qui applique `compound_alias` puis `resolve_alias`. Rend la base neuve et
///      `compound_alias`.
pub fn merge_aliases(memory: &Memory, alias: &FxHashMap<NodeId, NodeId>) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError> {
    let families = memory.layout().families;
    let resolve = |node_id: NodeId| -> NodeId { resolve_alias(alias, node_id) };
    let mut merged_memory = Memory::new(memory.layout());
    let mut compound_alias: FxHashMap<NodeId, NodeId> = alias.clone();
    let mut node_ids = memory.ids();
    node_ids.sort_unstable();
    // 1. les notions et leurs arêtes (profil, natures, dérivées), ids traduits
    for &node_id in &node_ids {
        if memory.is_compound(node_id) {
            continue;
        }
        let source_node_id = resolve(node_id);
        merged_memory.touch(source_node_id);
        for (key, edge) in memory.out(node_id).unwrap().iter() {
            if key.family() == families.structure {
                continue;
            }
            let target_node_id = resolve(key.node);
            if source_node_id == target_node_id {
                continue;
            }
            merged_memory.touch(target_node_id);
            merged_memory.touch(key.role());
            merged_memory.link_raw(source_node_id, key.with_node(target_node_id), edge.count)?;
        }
    }
    // 2. les composés, par id croissant, squelettes traduits — le hash-consing fusionne les égaux
    for &compound_node_id in &node_ids {
        if !memory.is_compound(compound_node_id) {
            continue;
        }
        let skeleton = memory.skeleton_of(compound_node_id).expect("un composé a son squelette");
        let mut translated_skeleton = Skeleton(
            skeleton
                .0
                .iter()
                .map(|key| {
                    let part_node_id = compound_alias.get(&key.node).copied().unwrap_or(key.node);
                    key.with_node(resolve(part_node_id))
                })
                .collect(),
        );
        translated_skeleton.0.sort_unstable();
        let count = memory.compound_count(compound_node_id).unwrap_or(0);
        match merged_memory.find(&translated_skeleton) {
            Some(existing_node_id) => {
                compound_alias.insert(compound_node_id, existing_node_id);
                merged_memory.bump_raw(existing_node_id, count)?;
            }
            None => {
                merged_memory.touch(compound_node_id);
                for key in &translated_skeleton.0 {
                    merged_memory.touch(key.node);
                    merged_memory.touch(key.role());
                }
                merged_memory.insert_compound_raw(compound_node_id, &translated_skeleton, count)?;
            }
        }
        let source_node_id = compound_alias.get(&compound_node_id).copied().unwrap_or(compound_node_id);
        for (key, edge) in memory.out(compound_node_id).unwrap().iter() {
            if key.family() == families.structure {
                continue;
            }
            let target_node_id = resolve(key.node);
            if source_node_id == target_node_id {
                continue;
            }
            merged_memory.touch(target_node_id);
            merged_memory.touch(key.role());
            merged_memory.link_raw(source_node_id, key.with_node(target_node_id), edge.count)?;
        }
    }
    // 3. les colonnes suivent les survivants
    merged_memory.copy_columns_from(memory, &|node_id| resolve(compound_alias.get(&node_id).copied().unwrap_or(node_id)));
    Ok((merged_memory, compound_alias))
}

/// similaires — À quoi ça sert : matérialiser `≈` : pour chaque notion, ses `top` plus proches écrits comme arêtes DÉRIVÉES dans un
/// calque — `fill` (étape 5) les lit au lieu de recalculer `closests`.
/// Exemple : chat ≈ renard avec un compte de 820, c'est-à-dire 0,82 fois 1000.
/// Ce qu'elle fait : pour chaque notion (pas les composés), en parallèle, les `top` premiers de sa liste `similarity`
/// (`similarity_ranked`, `Keep::Top`, D93 : la liste entière n'est jamais construite) ; puis,
/// dans un calque neuf, pour chaque (similaire, score) : le compte est le score fois 1000, tronqué ; sauté s'il est nul ; les trois
/// nœuds existants dans les `adds` ; `link` avec la famille `families.derived` et le rôle `≈`.
pub fn similaires(memory: &Memory, top: usize, use_pmi: bool) -> Layer {
    let families = memory.layout().families;
    let notion_node_ids: Vec<NodeId> = memory.ids().into_iter().filter(|&node_id| !memory.is_compound(node_id)).collect();
    let weights = InboundWeights::build(memory, use_pmi);
    let rows: Vec<(NodeId, Vec<(NodeId, f32)>)> = notion_node_ids
        .par_iter()
        .map(|&source_node_id| {
            let similar = with_scratch(weights.node_capacity(), |scratch| similarity_ranked(memory, &weights, source_node_id, use_pmi, scratch, Keep::Top(top)));
            (source_node_id, similar)
        })
        .collect();
    release_scratch();
    let mut layer = Layer::new(memory.layout());
    for (source_node_id, similar) in rows {
        for (similar_node_id, score) in similar {
            let count = (score * 1000.0) as Count;
            if count == 0 {
                continue;
            }
            layer.adds.touch(source_node_id);
            layer.adds.touch(similar_node_id);
            layer.adds.touch(SIMILAIRE);
            layer.adds.link(source_node_id, families.derived, SIMILAIRE, similar_node_id, count).ok();
        }
    }
    layer
}

/// parents — À quoi ça sert : les parents d'une notion par les rôles qui jouent l'office `hyperonyme` (D83 : `is_a` pour la prose),
/// pour l'abstraction : les plus sûrs d'abord.
/// Exemple : chat is_a félin (PMI 2,1), carnivore (1,4), problème (0,2) : `parents(m, &[is_a], chat, 1.0)` rend `[félin, carnivore]` ;
/// si aucun n'atteignait le seuil, le plus fort resterait (petites bases) ; sans PMI posé, l'ordre est celui des comptes ; sans rôle
/// hyperonyme (une base sans prose ni office), `[]`.
/// Ce qu'elle fait : 1. les arêtes des tranches `(families.stats, r)` de la table sortante, pour chaque rôle hyperonyme r, en (parent,
/// pmi, compte) ; 2. si l'une a un PMI positif : tri par PMI décroissant, puis on garde celles qui atteignent `pmi_min` ; si aucune, on
/// garde la première seule ; 3. sinon (aucun PMI), tri par compte décroissant ; 4. rend les trois premiers parents.
pub fn parents(memory: &Memory, hyper_role_node_ids: &[NodeId], node_id: NodeId, pmi_min: f32) -> Vec<NodeId> {
    const KEPT_PARENTS: usize = 3;
    let families = memory.layout().families;
    let Some(adjacency) = memory.out(node_id) else {
        return Vec::new();
    };
    let mut parent_links: Vec<(NodeId, f32, Count)> = hyper_role_node_ids
        .iter()
        .flat_map(|&hyper_role_node_id| adjacency.slice(Key::famrole(families.stats, hyper_role_node_id)).map(|(key, edge)| (key.node, edge.pmi, edge.count)))
        .collect();
    let any_pmi = parent_links.iter().any(|&(_, pmi, _)| pmi > 0.0);
    if any_pmi {
        parent_links.sort_by(|left, right| right.1.total_cmp(&left.1));
        let kept: Vec<(NodeId, f32, Count)> = parent_links.iter().filter(|&&(_, pmi, _)| pmi >= pmi_min).cloned().collect();
        if kept.is_empty() {
            parent_links.truncate(1); // le parent le plus fort reste toujours (petites bases)
        } else {
            parent_links = kept;
        }
    } else {
        parent_links.sort_by_key(|&(_, _, count)| std::cmp::Reverse(count));
    }
    parent_links.into_iter().take(KEPT_PARENTS).map(|(parent_node_id, _, _)| parent_node_id).collect()
}

/// chain — À quoi ça sert : la chaîne d'ancêtres d'une partie, avec le niveau de chacun : ce que `schemas` généralise.
/// Exemple : pour `chat{attribut: noir}` : `[(le groupe, 0), (chat, 1), (félin, 2), (carnivore, 2), (animal, 3)]` ; pour chat seul :
/// `[(chat, 0), (félin, 1), (carnivore, 1), (animal, 2)]`.
/// Ce qu'elle fait : 1. la liste commence par `(partie, 0)` ; 2. si la partie a une tête (c'est un groupe), `(tête, 1)` est ajoutée
/// et la recherche part de la tête ; 3. puis trois fois au plus : le niveau monte de 1 ; chaque `parents` de la frontière qui n'est
/// pas déjà dans la liste y entre à ce niveau et forme la frontière suivante ; on s'arrête si elle est vide.
fn chain(memory: &Memory, hyper_role_node_ids: &[NodeId], part_node_id: NodeId, pmi_min: f32) -> Vec<(NodeId, usize)> {
    const MAX_CLIMB: usize = 3;
    let mut ancestors = vec![(part_node_id, 0usize)];
    let mut frontier = vec![part_node_id];
    let mut level = 0usize;
    if let Some(head_node_id) = memory.head(part_node_id) {
        level = 1;
        ancestors.push((head_node_id, level));
        frontier = vec![head_node_id];
    }
    for _ in 0..MAX_CLIMB {
        level += 1;
        let mut next_frontier = Vec::new();
        for &node_id in &frontier {
            for parent_node_id in parents(memory, hyper_role_node_ids, node_id, pmi_min) {
                if !ancestors.iter().any(|&(known_node_id, _)| known_node_id == parent_node_id) {
                    ancestors.push((parent_node_id, level));
                    next_frontier.push(parent_node_id);
                }
            }
        }
        if next_frontier.is_empty() {
            break;
        }
        frontier = next_frontier;
    }
    ancestors
}

/// combinations — À quoi ça sert : le produit des chaînes : pour un composé à deux parties dont les chaînes font 3 et 2, les 6 façons
/// de choisir un niveau par partie.
/// Exemple : les longueurs 3 et 2 donnent [0,0], [0,1], [1,0], [1,1], [2,0], [2,1].
/// Ce qu'elle fait : part d'une seule combinaison vide ; pour chaque longueur de chaîne, chaque combinaison existante est prolongée
/// d'un indice pour chaque niveau possible ; après chaque chaîne, la liste est tronquée à 256 (quatre parties à quatre niveaux
/// feraient déjà 256).
fn combinations(chain_lengths: &[usize]) -> Vec<Vec<usize>> {
    const MAX_COMBINATIONS: usize = 256;
    let mut combos: Vec<Vec<usize>> = vec![Vec::new()];
    for &chain_length in chain_lengths {
        let mut next_combos = Vec::new();
        for combo in &combos {
            for level_index in 0..chain_length {
                let mut extended = combo.clone();
                extended.push(level_index);
                next_combos.push(extended);
            }
        }
        combos = next_combos;
        combos.truncate(MAX_COMBINATIONS);
    }
    combos
}

/// Un schéma candidat : squelette, numérateur (comptes), support (instances), niveau, instances (id, compte).
type SchemaCandidate = (Vec<Key>, Count, usize, usize, Vec<(NodeId, Count)>);
/// Ce qu'une tête rapporte : ses candidats par squelette, et les dénominateurs (rôle, classe) → comptes.
type HeadCandidates = (FxHashMap<Vec<Key>, SchemaCandidate>, FxHashMap<(NodeId, NodeId), Count>);

/// schemas — À quoi ça sert : l'abstraction : de phrases `manger{chat, souris}`, `manger{renard, mulot}`… déduire le schéma
/// `manger{carnivore, rongeur}` (un composé comme un autre, avec une confiance = sa couverture) et le relier à ses instances en
/// preuve.
/// Exemple (T8.15) : 4 carnivores × 3 rongeurs, chaque phrase lue 2 fois, parmi 1 000 phrases de bruit : un schéma
/// `manger{carnivore, rongeur}` de support 12, numérateur 24, couverture 1,0, niveau 2, relié à 8 instances ; aucun schéma de
/// support ≥ 3 sur le bruit.
/// Ce qu'elle fait : les têtes candidates sont les notions qui ont au moins une occurrence au rôle `kind`, sauf `règle` (D79). Les
/// ancêtres d'une partie montent par les rôles hyperonymes (D83). Pour chaque tête, en
/// parallèle : une table `candidates` de squelette généralisé vers un candidat, et une table `denominators` de (rôle, classe) vers un
/// total de comptes. Pour chaque instance de la tête, si elle a de 1 à 4 parties : son compte ; la chaîne d'ancêtres de chaque
/// partie ; chaque ancêtre ajoute le compte de l'instance au dénominateur de (son rôle, lui) — « combien de fois a-t-on vu un
/// carnivore comme agent de manger, quoi qu'il mange » ; puis chaque combinaison de niveaux, sauf « tout au niveau 0 » : les parties
/// généralisées, le niveau total, le squelette canonique ; le candidat gagne le compte au numérateur, 1 au support, et l'instance.
/// Puis, hors parallèle, pour chaque candidat dont le support atteint `support_min` : le plus petit dénominateur parmi ses parties
/// (au moins 1) ; la couverture est le numérateur divisé par ce dénominateur ; le schéma est un composé : celui de la base s'il y
/// existe déjà (une phrase générique lue), sinon un id neuf de l'`IdSpace`, existant dans le calque avec ses parties et ses rôles,
/// posé par `insert_compound_raw` avec le numérateur comme compte ; sa confiance dans le calque est la couverture ; ses huit
/// instances les plus comptées reçoivent une arête DÉRIVÉE `instance` depuis le schéma ; et une `SchemaStats` est ajoutée.
pub fn schemas(memory: &Memory, ids: &IdSpace, support_min: usize, pmi_min: f32) -> (Layer, Vec<SchemaStats>) {
    const MAX_PARTS: usize = 4;
    const KEPT_INSTANCES: usize = 8;
    let layout = memory.layout();
    let families = layout.families;
    let hyper_role_node_ids = office_roles(memory, OFFICE_HYPERONYME);
    let head_node_ids: Vec<NodeId> = memory
        .ids()
        .into_iter()
        .filter(|&node_id| node_id != layout.rule && !memory.is_compound(node_id) && !memory.occurrences(node_id, layout.kind).is_empty())
        .collect();
    let per_head: Vec<HeadCandidates> = head_node_ids
        .par_iter()
        .map(|&head_node_id| {
            let mut candidates: FxHashMap<Vec<Key>, SchemaCandidate> = FxHashMap::default();
            let mut denominators: FxHashMap<(NodeId, NodeId), Count> = FxHashMap::default();
            for compound_node_id in memory.occurrences(head_node_id, layout.kind) {
                let parts = memory.parts(compound_node_id);
                if parts.is_empty() || parts.len() > MAX_PARTS {
                    continue;
                }
                let count = memory.compound_count(compound_node_id).unwrap_or(0);
                let chains: Vec<Vec<(NodeId, usize)>> =
                    parts.iter().map(|&(_, part_node_id)| chain(memory, &hyper_role_node_ids, part_node_id, pmi_min)).collect();
                for (part_index, part_chain) in chains.iter().enumerate() {
                    for &(ancestor_node_id, _) in part_chain {
                        *denominators.entry((parts[part_index].0, ancestor_node_id)).or_insert(0) += count;
                    }
                }
                let chain_lengths: Vec<usize> = chains.iter().map(|part_chain| part_chain.len()).collect();
                for combo in combinations(&chain_lengths).into_iter().filter(|combo| combo.iter().any(|&level_index| level_index > 0)) {
                    let generalized_parts: Vec<(NodeId, NodeId)> = parts
                        .iter()
                        .enumerate()
                        .map(|(part_index, &(role_node_id, _))| (role_node_id, chains[part_index][combo[part_index]].0))
                        .collect();
                    let level: usize = combo.iter().enumerate().map(|(part_index, &level_index)| chains[part_index][level_index].1).sum();
                    let schema_skeleton = Skeleton::canonical(&layout, head_node_id, &generalized_parts);
                    let candidate = candidates
                        .entry(schema_skeleton.0.clone())
                        .or_insert_with(|| (schema_skeleton.0.clone(), 0, 0, level, Vec::new()));
                    candidate.1 += count;
                    candidate.2 += 1;
                    candidate.4.push((compound_node_id, count));
                }
            }
            (candidates, denominators)
        })
        .collect();
    let mut layer = Layer::new(layout);
    let mut stats = Vec::new();
    for (candidates, denominators) in per_head {
        for (_, (skeleton_keys, num, support, level, mut instances)) in candidates {
            if support < support_min {
                continue;
            }
            let schema_skeleton = Skeleton(skeleton_keys);
            let min_denominator = schema_skeleton
                .0
                .iter()
                .filter(|key| key.role() != layout.kind)
                .map(|key| denominators.get(&(key.role(), key.node)).copied().unwrap_or(1))
                .min()
                .unwrap_or(1)
                .max(1);
            let coverage = num as f32 / min_denominator as f32;
            let schema_node_id = match memory.find(&schema_skeleton) {
                Some(existing_node_id) => existing_node_id, // une phrase générique déjà lue
                None => {
                    let schema_node_id = ids.next();
                    layer.adds.touch(schema_node_id);
                    for key in &schema_skeleton.0 {
                        layer.adds.touch(key.node);
                        layer.adds.touch(key.role());
                    }
                    layer.adds.insert_compound_raw(schema_node_id, &schema_skeleton, num).ok();
                    schema_node_id
                }
            };
            layer.adds.set_confidence(schema_node_id, coverage);
            instances.sort_by_key(|&(_, instance_count)| std::cmp::Reverse(instance_count));
            for (instance_node_id, _) in instances.into_iter().take(KEPT_INSTANCES) {
                layer.adds.touch(schema_node_id);
                layer.adds.touch(instance_node_id);
                layer.adds.touch(INSTANCE);
                layer.adds.link(schema_node_id, families.derived, INSTANCE, instance_node_id, 1).ok();
            }
            stats.push(SchemaStats { id: schema_node_id, support, num, coverage, level });
        }
    }
    (layer, stats)
}

/// exceptions — À quoi ça sert : repérer les cas particuliers qui contredisent un schéma, pour que `fill` coupe la montée.
/// Exemple (T8.16) : le schéma S = `voler{agent: oiseau}` (couverture ≥ 0,5) et le nié `voler{agent: pingouin, polarité: non}` lu 5
/// fois : le calque rendu contient `pingouin →exception→ S`, compte 5.
/// Ce qu'elle fait : les composés niés sont ceux qui ont une partie de l'office `négation` (D83 : `polarité: non` pour la prose). Pour chaque schéma dont la couverture atteint le
/// seuil : son squelette (dans le calque des schémas, sinon dans la base), sa tête, ses parties. Pour chaque nié de même tête : le
/// schéma s'applique si chacune de ses parties (rôle, classe) est atteinte par une partie du nié de même rôle, soit égale à la
/// classe, soit dont la chaîne d'ancêtres contient la classe à un niveau strictement positif ; dans ce second cas, on retient cette
/// partie du nié comme « le cas particulier » (le pingouin). Si toutes les parties passent et qu'on a un cas particulier : une arête
/// DÉRIVÉE `exception` du cas particulier vers le schéma, avec le compte du nié, dans le calque.
pub fn exceptions(memory: &Memory, schemas: &Layer, stats: &[SchemaStats], coverage_min: f32, pmi_min: f32) -> Layer {
    let layout = memory.layout();
    let families = layout.families;
    let mut layer = Layer::new(layout);
    let hyper_role_node_ids = office_roles(memory, OFFICE_HYPERONYME);
    let pairs = negation_pairs(memory);
    let negated_node_ids: Vec<NodeId> = if pairs.is_empty() {
        Vec::new()
    } else {
        memory.ids().into_iter().filter(|&node_id| memory.is_compound(node_id) && is_negated_in(memory, node_id, &pairs)).collect()
    };
    for schema_stats in stats.iter().filter(|schema_stats| schema_stats.coverage >= coverage_min) {
        let schema_skeleton = schemas
            .adds
            .skeleton_of(schema_stats.id)
            .or_else(|| memory.skeleton_of(schema_stats.id))
            .expect("un schéma retenu a son squelette, dans le calque ou dans la base");
        let Some(schema_head_node_id) = schema_skeleton.head(&layout) else {
            continue;
        };
        let schema_parts = schema_skeleton.parts(&layout);
        for &negated_node_id in &negated_node_ids {
            if memory.head(negated_node_id) != Some(schema_head_node_id) {
                continue;
            }
            let negated_parts = memory.parts(negated_node_id);
            let mut specific_node_id: Option<NodeId> = None;
            let all_parts_reached = schema_parts.iter().all(|&(role_node_id, class_node_id)| {
                negated_parts.iter().any(|&(negated_role_node_id, negated_part_node_id)| {
                    if negated_role_node_id != role_node_id {
                        return false;
                    }
                    if negated_part_node_id == class_node_id {
                        return true;
                    }
                    let is_descendant = chain(memory, &hyper_role_node_ids, negated_part_node_id, pmi_min)
                        .iter()
                        .any(|&(ancestor_node_id, level)| ancestor_node_id == class_node_id && level > 0);
                    if is_descendant {
                        specific_node_id = Some(negated_part_node_id);
                    }
                    is_descendant
                })
            });
            if all_parts_reached && let Some(specific_node_id) = specific_node_id {
                layer.adds.touch(specific_node_id);
                layer.adds.touch(schema_stats.id);
                layer.adds.touch(EXCEPTION);
                let negated_count = memory.compound_count(negated_node_id).unwrap_or(1);
                layer.adds.link(specific_node_id, families.derived, EXCEPTION, schema_stats.id, negated_count).ok();
            }
        }
    }
    layer
}

/// best_vote — À quoi ça sert : parmi les composés trouvés, la partie au rôle masqué qui revient le plus, pondérée par les comptes.
/// Exemple : `manger{chat, souris}` ×3 et `manger{chat, mulot}` ×1 trouvés, rôle masqué patient : souris (3 voix contre 1).
/// Ce qu'elle fait : pour chaque composé trouvé, sa partie au rôle masqué reçoit le compte du composé dans une table de votes ; rend
/// la partie la plus votée (à égalité, le plus petit id), ou rien.
fn best_vote(memory: &Memory, hits: &[NodeId], masked_role_node_id: NodeId) -> Option<NodeId> {
    let mut votes: FxHashMap<NodeId, Count> = FxHashMap::default();
    for &hit_node_id in hits {
        if let Some(part_node_id) = memory.part(hit_node_id, masked_role_node_id) {
            *votes.entry(part_node_id).or_insert(0) += memory.compound_count(hit_node_id).unwrap_or(1);
        }
    }
    votes.into_iter().max_by(|left, right| left.1.cmp(&right.1).then_with(|| right.0.cmp(&left.0))).map(|(part_node_id, _)| part_node_id)
}

/// motifs — À quoi ça sert : mesurer la fiabilité de chaque façon de raisonner (les motifs de `fill`) par prédiction masquée :
/// cacher une partie d'une phrase connue, la re-deviner, compter les réussites. La confiance obtenue pondère ensuite les chemins de
/// `fill`. La réussite est « à la classe près » (D50 amendée) : deux composés qui partagent toutes leurs autres parties ET la
/// partie masquée seraient le même composé, donc la prédiction exacte est impossible par construction.
/// Exemple : T8.17 : le motif lecture/patient pour `manger` → ≥ 12 tentatives, précision ≥ 0,6.
/// Ce qu'elle fait : les composés testés sont les premiers `sample` composés de premier plan lus au moins deux fois. Une table
/// `attempts` de (motif, tête) vers (réussites, tentatives). Une fonction locale `same_class` dit si deux nœuds sont égaux ou ont un
/// parent `is_a` commun. Pour chaque composé et chaque partie à masquer : les autres parties deviennent des contraintes de la famille
/// `families.structure`. Motif lecture : `matching` avec la tête et ces contraintes, en excluant le composé lui-même ; `best_vote`
/// sur les résultats ; une tentative pour (kind, rôle masqué, tête), une réussite si le vote est de la même classe que la vraie
/// valeur. Motif ≈ : on prend une autre partie et son premier `≈` dérivé (s'il n'y en a pas, on passe) ; on remplace cette partie
/// par le similaire dans les contraintes ; `matching`, `best_vote`, et une tentative pour (≈, rôle masqué, tête). Rend, pour chaque
/// clé, la confiance (réussites divisées par tentatives, 1,0 si aucune tentative) et le nombre de tentatives.
pub fn motifs(memory: &Memory, sample: usize) -> Vec<((Vec<NodeId>, NodeId), f32, usize)> {
    const PMI_MIN: f32 = 1.0;
    let layout = memory.layout();
    let families = layout.families;
    let hyper_role_node_ids = office_roles(memory, OFFICE_HYPERONYME);
    let top_level_node_ids: Vec<NodeId> = memory
        .ids()
        .into_iter()
        .filter(|&node_id| {
            memory.is_compound(node_id)
                && memory.head(node_id) != Some(layout.rule)
                && memory.is_top_level(node_id)
                && memory.compound_count(node_id).unwrap_or(0) >= 2
        })
        .take(sample)
        .collect();
    let mut attempts: FxHashMap<(Vec<NodeId>, NodeId), (usize, usize)> = FxHashMap::default();
    let same_class = |left_node_id: NodeId, right_node_id: NodeId| -> bool {
        left_node_id == right_node_id
            || parents(memory, &hyper_role_node_ids, left_node_id, PMI_MIN)
                .iter()
                .any(|parent_node_id| parents(memory, &hyper_role_node_ids, right_node_id, PMI_MIN).contains(parent_node_id))
    };
    let derived_similar = |node_id: NodeId| -> Option<NodeId> {
        memory.links(node_id, families.derived, SIMILAIRE).first().map(|&(similar_node_id, _)| similar_node_id)
    };
    for compound_node_id in top_level_node_ids {
        let Some(head_node_id) = memory.head(compound_node_id) else {
            continue;
        };
        let parts = memory.parts(compound_node_id);
        for (masked_index, &(masked_role_node_id, truth_node_id)) in parts.iter().enumerate() {
            let other_constraints: Vec<(u8, NodeId, NodeId)> = parts
                .iter()
                .enumerate()
                .filter(|&(part_index, _)| part_index != masked_index)
                .map(|(_, &(role_node_id, part_node_id))| (families.structure, role_node_id, part_node_id))
                .collect();
            // motif « lecture » : les composés de même tête et mêmes autres parties, hors celui-ci
            let mut read_constraints = vec![(families.structure, layout.kind, head_node_id)];
            read_constraints.extend(other_constraints.iter().cloned());
            let hits: Vec<NodeId> =
                memory.matching(&read_constraints, &[]).into_iter().filter(|&hit_node_id| hit_node_id != compound_node_id).collect();
            let attempt = attempts.entry((vec![layout.kind, masked_role_node_id], head_node_id)).or_insert((0, 0));
            attempt.1 += 1;
            if best_vote(memory, &hits, masked_role_node_id).is_some_and(|best_node_id| same_class(best_node_id, truth_node_id)) {
                attempt.0 += 1;
            }
            // motif « ≈ » : substituer une AUTRE partie par sa plus similaire, puis lire
            let Some(&(other_role_node_id, other_part_node_id)) =
                parts.iter().enumerate().find(|&(part_index, _)| part_index != masked_index).map(|(_, part)| part)
            else {
                continue;
            };
            let Some(similar_node_id) = derived_similar(other_part_node_id) else {
                continue;
            };
            let mut similar_constraints =
                vec![(families.structure, layout.kind, head_node_id), (families.structure, other_role_node_id, similar_node_id)];
            similar_constraints.extend(other_constraints.iter().filter(|&&(_, role_node_id, _)| role_node_id != other_role_node_id).cloned());
            let similar_hits: Vec<NodeId> =
                memory.matching(&similar_constraints, &[]).into_iter().filter(|&hit_node_id| hit_node_id != compound_node_id).collect();
            let similar_attempt = attempts.entry((vec![SIMILAIRE, masked_role_node_id], head_node_id)).or_insert((0, 0));
            similar_attempt.1 += 1;
            if best_vote(memory, &similar_hits, masked_role_node_id).is_some_and(|best_node_id| same_class(best_node_id, truth_node_id)) {
                similar_attempt.0 += 1;
            }
        }
    }
    attempts
        .into_iter()
        .map(|(motif_key, (successes, tries))| (motif_key, if tries == 0 { 1.0 } else { successes as f32 / tries as f32 }, tries))
        .collect()
}

//! La nuit (étape 8, D50) : chaque travail lit la base et écrit un calque DÉRIVÉ, dans l'ordre —
//! alias → pmi → similaires → schémas → exceptions → motifs.
//! Chaque travail lit les familles dans la base qu'il traite (`memory.layout().families`, D58) : aucun numéro ici.
use crate::ids::IdSpace;
use crate::layer::{Layer, Read};
use crate::memory::{Edge, Key, Memory, MemoryError, Skeleton};
use crate::reserved::{EXCEPTION, INSTANCE, IS_A, KIND, NON, POLARITE, SIMILAIRE};
use crate::{Count, NodeId};
use rayon::prelude::*;
use rustc_hash::FxHashMap;

/// La similarité normalisée s(a, b) ∈ [0, 1] : l'harmonique de D21, sur les PMI si la nuit les a
/// posés (sinon sur les comptes), divisée par le score de `a` avec lui-même.
pub fn similarity(memory: &Memory, source_node_id: NodeId, use_pmi: bool) -> Vec<(NodeId, f32)> {
    let families = memory.layout().families;
    let Some(s_out) = memory.out(source_node_id) else {
        return Vec::new();
    };
    let weight_of = |edge: &Edge| -> f32 {
        if use_pmi && edge.pmi > 0.0 {
            edge.pmi
        } else {
            edge.count as f32
        }
    };
    let mut self_score = 0.0f32;
    let mut scores: FxHashMap<NodeId, f32> = FxHashMap::default();
    for (key_sv, edge_sv) in s_out.family(families.stats) {
        let w_sv = weight_of(edge_sv);
        if w_sv <= 0.0 {
            continue;
        }
        self_score += w_sv / 2.0;
        let Some(v_in) = memory.r#in(key_sv.node) else { continue };
        for (key_cv, count_cv) in v_in.slice(key_sv.famrole) {
            let candidate = key_cv.node;
            if candidate == source_node_id {
                continue;
            }
            // le poids côté source (une seule vérité) — sur les PMI il faut relire out[candidate]
            let w_cv = if use_pmi {
                memory
                    .out(candidate)
                    .and_then(|c_out| c_out.get(Key { famrole: key_sv.famrole, node: key_sv.node }))
                    .map(&weight_of)
                    .unwrap_or(0.0)
            } else {
                *count_cv as f32
            };
            if w_cv <= 0.0 {
                continue;
            }
            *scores.entry(candidate).or_insert(0.0) += 1.0 / (1.0 / w_sv + 1.0 / w_cv);
        }
    }
    if self_score <= 0.0 {
        return Vec::new();
    }
    let mut results: Vec<(NodeId, f32)> = scores
        .into_iter()
        .map(|(candidate, score)| (candidate, (score / self_score).min(1.0)))
        .collect();
    results.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0)));
    results
}

/// `similaires` : les `top` plus proches de chaque notion, écrits `a →≈→ b` (⌊1000·s⌋) dans un calque.
pub fn similaires(memory: &Memory, top: usize, use_pmi: bool) -> Layer {
    let families = memory.layout().families;
    let notion_node_ids: Vec<NodeId> = memory
        .ids()
        .into_iter()
        .filter(|&node_id| !memory.is_compound(node_id))
        .collect();
    let rows: Vec<(NodeId, Vec<(NodeId, f32)>)> = notion_node_ids
        .par_iter()
        .map(|&source_node_id| {
            (
                source_node_id,
                similarity(memory, source_node_id, use_pmi).into_iter().take(top).collect(),
            )
        })
        .collect();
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
            layer
                .adds
                .link(source_node_id, families.derived, SIMILAIRE, similar_node_id, count)
                .ok();
        }
    }
    layer
}

/// Garde (D49) : on ne fusionne que des notions aux profils RICHES — deux notions à trois voisins sont
/// indistinguables sans être la même chose.
pub const ALIAS_MIN_PROFILE: usize = 10;

/// `alias` : fusion si s ≥ seuil dans les deux sens (la condition « même langue ou une ancre » est
/// vérifiée par la façade, qui seule voit les étiquettes) → `b → a` (le plus petit id gagne).
pub fn alias(
    memory: &Memory,
    threshold: f32,
    use_pmi: bool,
    allowed: &dyn Fn(NodeId, NodeId) -> bool,
) -> FxHashMap<NodeId, NodeId> {
    let families = memory.layout().families;
    let is_rich = |node_id: NodeId| -> bool {
        memory
            .out(node_id)
            .map(|adjacency| adjacency.family(families.stats).count() >= ALIAS_MIN_PROFILE)
            .unwrap_or(false)
    };
    let notion_node_ids: Vec<NodeId> = memory
        .ids()
        .into_iter()
        .filter(|&node_id| !memory.is_compound(node_id) && is_rich(node_id))
        .collect();
    let similar_by_node: FxHashMap<NodeId, Vec<(NodeId, f32)>> = notion_node_ids
        .par_iter()
        .map(|&node_id| (node_id, similarity(memory, node_id, use_pmi)))
        .collect();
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
                .and_then(|similar| similar.iter().find(|(candidate, _)| *candidate == survivor_node_id))
                .map(|(_, score)| *score)
                .unwrap_or(0.0);
            if backward_score >= threshold {
                alias.entry(other_node_id).or_insert(survivor_node_id);
            }
        }
    }
    alias
}

/// Fusion PHYSIQUE des alias : une base neuve où chaque id est traduit, les profils sommés, les
/// composés réempreints (deux composés devenus égaux fusionnent à leur tour). Rend aussi la table des
/// composés fusionnés — la façade la donne aux symboles (`redirect`).
pub fn merge_aliases(
    memory: &Memory,
    alias: &FxHashMap<NodeId, NodeId>,
) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError> {
    let families = memory.layout().families;
    let resolve = |node_id: NodeId| -> NodeId {
        let mut current_node_id = node_id;
        let mut guard = 0;
        while let Some(&next_node_id) = alias.get(&current_node_id) {
            current_node_id = next_node_id;
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        current_node_id
    };
    let mut merged_memory = Memory::new(memory.layout());
    let mut compound_alias: FxHashMap<NodeId, NodeId> = alias.clone();
    let mut node_ids = memory.ids();
    node_ids.sort();
    // 1. les nœuds atomiques et leurs arêtes (ids traduits)
    for &node_id in &node_ids {
        if memory.is_compound(node_id) {
            continue;
        }
        let source_node_id = resolve(node_id);
        merged_memory.touch(source_node_id);
        let Some(adjacency) = memory.out(node_id) else { continue };
        for (key, edge) in adjacency.iter() {
            if key.family() == families.structure {
                continue;
            }
            let target_node_id = resolve(key.node);
            if source_node_id == target_node_id {
                continue;
            }
            merged_memory.touch(target_node_id);
            merged_memory.touch(key.role());
            merged_memory.link_raw(source_node_id, Key { famrole: key.famrole, node: target_node_id }, edge.count)?;
        }
    }
    // 2. les composés, par id croissant, squelettes traduits — le hash-consing fusionne les égaux
    for &compound_node_id in &node_ids {
        if !memory.is_compound(compound_node_id) {
            continue;
        }
        let skeleton = memory.skeleton_of(compound_node_id).unwrap();
        let mut translated_skeleton = Skeleton(
            skeleton
                .0
                .iter()
                .map(|key| {
                    let part_node_id = compound_alias.get(&key.node).copied().unwrap_or(key.node);
                    Key {
                        famrole: key.famrole,
                        node: resolve(part_node_id),
                    }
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
        // ses arêtes non structurelles
        let Some(adjacency) = memory.out(compound_node_id) else { continue };
        for (key, edge) in adjacency.iter() {
            if key.family() == families.structure {
                continue;
            }
            let (source_node_id, target_node_id) = (
                *compound_alias.get(&compound_node_id).unwrap_or(&compound_node_id),
                resolve(key.node),
            );
            if source_node_id == target_node_id {
                continue;
            }
            merged_memory.touch(target_node_id);
            merged_memory.touch(key.role());
            merged_memory.link_raw(source_node_id, Key { famrole: key.famrole, node: target_node_id }, edge.count)?;
        }
    }
    merged_memory.copy_columns_from(memory, &|node_id| {
        resolve(compound_alias.get(&node_id).copied().unwrap_or(node_id))
    });
    Ok((merged_memory, compound_alias))
}

/// Les parents d'une notion : ses `is_a` de PMI ≥ seuil (ou de compte, si la nuit n'a pas posé de PMI),
/// trois au plus.
pub fn parents(memory: &Memory, node_id: NodeId, pmi_min: f32) -> Vec<NodeId> {
    let families = memory.layout().families;
    let Some(adjacency) = memory.out(node_id) else {
        return Vec::new();
    };
    let mut parent_links: Vec<(NodeId, f32, Count)> = adjacency
        .slice(Key::famrole(families.stats, IS_A))
        .map(|(key, edge)| (key.node, edge.pmi, edge.count))
        .collect();
    let any_pmi = parent_links.iter().any(|(_, pmi, _)| *pmi > 0.0);
    if any_pmi {
        parent_links.sort_by(|left, right| right.1.total_cmp(&left.1));
        // le seuil filtre ; mais le parent le plus fort reste toujours
        let kept: Vec<(NodeId, f32, Count)> = parent_links
            .iter()
            .filter(|(_, pmi, _)| *pmi >= pmi_min)
            .cloned()
            .collect();
        if !kept.is_empty() {
            parent_links = kept;
        } else {
            parent_links.truncate(1);
        }
    } else {
        parent_links.sort_by_key(|parent_link| std::cmp::Reverse(parent_link.2));
    }
    parent_links
        .into_iter()
        .take(3)
        .map(|(parent_node_id, _, _)| parent_node_id)
        .collect()
}

/// La chaîne d'ancêtres d'une partie : elle-même (niveau 0), sa tête si c'est un groupe, puis is_a ≤ 3.
fn chain(memory: &Memory, part_node_id: NodeId, pmi_min: f32) -> Vec<(NodeId, usize)> {
    let mut ancestors = vec![(part_node_id, 0usize)];
    let mut frontier = vec![part_node_id];
    let mut level = 0usize;
    if let Some(head_node_id) = memory.head(part_node_id) {
        // un groupe : sa tête, un niveau
        level = 1;
        ancestors.push((head_node_id, 1));
        frontier = vec![head_node_id];
    }
    for _ in 0..3 {
        level += 1;
        let mut next_frontier = Vec::new();
        for &node_id in &frontier {
            for parent_node_id in parents(memory, node_id, pmi_min) {
                if !ancestors.iter().any(|(known_node_id, _)| *known_node_id == parent_node_id) {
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

/// Ce que la nuit sait d'un schéma candidat.
#[derive(Debug)]
pub struct SchemaStats {
    pub id: NodeId,
    pub support: usize,
    pub num: Count,
    pub coverage: f32,
    pub level: usize,
}

/// Un schéma candidat : clés du squelette, numérateur (comptes), support, niveau, instances.
type SchemaCandidate = (Vec<Key>, Count, usize, usize, Vec<(NodeId, Count)>);
/// Ce qu'une tête rapporte : ses candidats par squelette, et les dénominateurs (rôle, classe) → comptes.
type HeadCandidates = (FxHashMap<Vec<Key>, SchemaCandidate>, FxHashMap<(NodeId, NodeId), Count>);

/// Les combinaisons d'indices (un par chaîne), bornées à 256 : le produit des chaînes.
fn combinations(chain_lengths: &[usize]) -> Vec<Vec<usize>> {
    let mut combos: Vec<Vec<usize>> = vec![Vec::new()];
    for &chain_length in chain_lengths {
        let mut next_combos = Vec::new();
        for combo in &combos {
            for level_index in 0..chain_length {
                let mut extended_combo = combo.clone();
                extended_combo.push(level_index);
                next_combos.push(extended_combo);
            }
        }
        combos = next_combos;
        if combos.len() > 256 {
            combos.truncate(256);
        }
    }
    combos
}

/// Les schémas : par tête, les généralisations des instances (produit borné des chaînes d'ancêtres),
/// gardées si support ≥ support_min ; couverture = num / dénominateur minimal ; écrites dans un calque
/// (composé neuf ou existant, confiance, jusqu'à huit instances en `instance`).
pub fn schemas(memory: &Memory, ids: &IdSpace, support_min: usize, pmi_min: f32) -> (Layer, Vec<SchemaStats>) {
    let families = memory.layout().families;
    let head_node_ids: Vec<NodeId> = memory
        .ids()
        .into_iter()
        .filter(|&node_id| !memory.is_compound(node_id) && !memory.occurrences(node_id, KIND).is_empty())
        .collect();
    let per_head: Vec<HeadCandidates> = head_node_ids
        .par_iter()
        .map(|&head_node_id| {
            let mut candidates: FxHashMap<Vec<Key>, SchemaCandidate> = FxHashMap::default();
            let mut denominators: FxHashMap<(NodeId, NodeId), Count> = FxHashMap::default();
            for compound_node_id in memory.occurrences(head_node_id, KIND) {
                let parts = memory.parts(compound_node_id);
                if parts.is_empty() || parts.len() > 4 {
                    continue;
                }
                let count = memory.compound_count(compound_node_id).unwrap_or(0);
                let chains: Vec<Vec<(NodeId, usize)>> = parts
                    .iter()
                    .map(|&(_, part_node_id)| chain(memory, part_node_id, pmi_min))
                    .collect();
                for (part_index, part_chain) in chains.iter().enumerate() {
                    for &(ancestor_node_id, _) in part_chain {
                        *denominators.entry((parts[part_index].0, ancestor_node_id)).or_insert(0) += count;
                    }
                }
                let chain_lengths: Vec<usize> = chains.iter().map(|part_chain| part_chain.len()).collect();
                for combo in combinations(&chain_lengths)
                    .into_iter()
                    .filter(|combo| combo.iter().any(|&level_index| level_index > 0))
                {
                    let generalized_parts: Vec<(NodeId, NodeId)> = parts
                        .iter()
                        .enumerate()
                        .map(|(part_index, &(role_node_id, _))| {
                            (role_node_id, chains[part_index][combo[part_index]].0)
                        })
                        .collect();
                    let level: usize = combo
                        .iter()
                        .enumerate()
                        .map(|(part_index, &level_index)| chains[part_index][level_index].1)
                        .sum();
                    let schema_skeleton = Skeleton::canonical(&memory.layout(), head_node_id, &generalized_parts);
                    let candidate = candidates
                        .entry(schema_skeleton.0.clone())
                        .or_insert((schema_skeleton.0.clone(), 0, 0, level, Vec::new()));
                    candidate.1 += count;
                    candidate.2 += 1;
                    candidate.4.push((compound_node_id, count));
                }
            }
            (candidates, denominators)
        })
        .collect();
    let mut layer = Layer::new(memory.layout());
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
                .filter(|key| key.role() != KIND)
                .map(|key| *denominators.get(&(key.role(), key.node)).unwrap_or(&1))
                .min()
                .unwrap_or(1)
                .max(1);
            let coverage = num as f32 / min_denominator as f32;
            // le schéma est un composé : dans la base s'il y est déjà, sinon neuf dans le calque
            let schema_node_id = match memory.find(&schema_skeleton) {
                Some(existing_node_id) => existing_node_id,
                None => {
                    let schema_node_id = ids.next();
                    layer.adds.touch(schema_node_id);
                    for key in &schema_skeleton.0 {
                        layer.adds.touch(key.node);
                        layer.adds.touch(key.role());
                    }
                    layer
                        .adds
                        .insert_compound_raw(schema_node_id, &schema_skeleton, num)
                        .ok();
                    schema_node_id
                }
            };
            layer.adds.set_confidence(schema_node_id, coverage);
            // le calque est épars : les nœuds des liens dérivés doivent exister dans SES mémoires
            layer.adds.touch(schema_node_id);
            layer.adds.touch(INSTANCE);
            instances.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
            for (instance_node_id, _) in instances.into_iter().take(8) {
                layer.adds.touch(instance_node_id);
                layer
                    .adds
                    .link(schema_node_id, families.derived, INSTANCE, instance_node_id, 1)
                    .ok();
            }
            stats.push(SchemaStats {
                id: schema_node_id,
                support,
                num,
                coverage,
                level,
            });
        }
    }
    (layer, stats)
}

/// Les exceptions : pour chaque schéma de couverture ≥ seuil, chaque composé NIÉ dont une partie est un
/// descendant de la classe (chaîne ≤ 3) et dont les autres parties passent → `x →exception→ S`.
pub fn exceptions(
    memory: &Memory,
    schemas_layer: &Layer,
    stats: &[SchemaStats],
    coverage_min: f32,
    pmi_min: f32,
) -> Layer {
    let families = memory.layout().families;
    let mut layer = Layer::new(memory.layout());
    let negated_node_ids: Vec<NodeId> = memory
        .ids()
        .into_iter()
        .filter(|&node_id| memory.is_compound(node_id) && memory.has_part(node_id, POLARITE, NON))
        .collect();
    for schema_stats in stats.iter().filter(|schema_stats| schema_stats.coverage >= coverage_min) {
        let schema_skeleton = match schemas_layer.adds.skeleton_of(schema_stats.id) {
            Some(skeleton) => skeleton,
            None => match memory.skeleton_of(schema_stats.id) {
                Some(skeleton) => skeleton,
                None => continue,
            },
        };
        let schema_head_node_id = schema_skeleton.head(&memory.layout()).unwrap();
        let schema_parts: Vec<(NodeId, NodeId)> = schema_skeleton
            .0
            .iter()
            .filter(|key| key.role() != KIND)
            .map(|key| (key.role(), key.node))
            .collect();
        for &negated_node_id in &negated_node_ids {
            if memory.head(negated_node_id) != Some(schema_head_node_id) {
                continue;
            }
            let negated_parts = memory.parts(negated_node_id);
            // chaque partie du schéma doit être atteinte par une partie du nié (même rôle) :
            // identique, ou descendant par is_a ≤ 3 — et si c'est un descendant, c'est LUI l'exception
            let mut specific_node_id: Option<NodeId> = None;
            let all_parts_reached = schema_parts.iter().all(|&(role_node_id, class_node_id)| {
                negated_parts.iter().any(|&(negated_role_node_id, negated_part_node_id)| {
                    if negated_role_node_id != role_node_id {
                        return false;
                    }
                    if negated_part_node_id == class_node_id {
                        return true;
                    }
                    let is_descendant = chain(memory, negated_part_node_id, pmi_min)
                        .iter()
                        .any(|&(ancestor_node_id, level)| ancestor_node_id == class_node_id && level > 0);
                    if is_descendant {
                        specific_node_id = Some(negated_part_node_id);
                    }
                    is_descendant
                })
            });
            if all_parts_reached
                && let Some(specific_node_id) = specific_node_id
            {
                // le calque est épars : la source, le rôle et la cible doivent exister dans SES mémoires
                layer.adds.touch(specific_node_id);
                layer.adds.touch(EXCEPTION);
                layer.adds.touch(schema_stats.id);
                layer
                    .adds
                    .link(
                        specific_node_id,
                        families.derived,
                        EXCEPTION,
                        schema_stats.id,
                        memory.compound_count(negated_node_id).unwrap_or(1),
                    )
                    .ok();
            }
        }
    }
    layer
}

/// Le vote : la partie du rôle masqué la plus comptée parmi les composés trouvés.
fn best_vote(memory: &Memory, hits: &[NodeId], masked_role_node_id: NodeId) -> Option<NodeId> {
    let mut votes: FxHashMap<NodeId, Count> = FxHashMap::default();
    for &hit_node_id in hits {
        if let Some(part_node_id) = memory.part(hit_node_id, masked_role_node_id) {
            *votes.entry(part_node_id).or_insert(0) += memory.compound_count(hit_node_id).unwrap_or(1);
        }
    }
    votes
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(part_node_id, _)| part_node_id)
}

/// La prédiction masquée : pour chaque composé de premier plan, cacher une partie et la re-deviner par
/// chaque motif ; rend ((rôles, tête), confiance, tentatives).
pub fn motifs(memory: &Memory, sample: usize) -> Vec<((Vec<NodeId>, NodeId), f32, usize)> {
    let families = memory.layout().families;
    let top_level_node_ids: Vec<NodeId> = memory
        .ids()
        .into_iter()
        .filter(|&node_id| {
            memory.is_compound(node_id)
                && memory.is_top_level(node_id)
                && memory.compound_count(node_id).unwrap_or(0) >= 2
        })
        .take(sample)
        .collect();
    let mut attempts: FxHashMap<(Vec<NodeId>, NodeId), (usize, usize)> = FxHashMap::default();
    for compound_node_id in top_level_node_ids {
        let head_node_id = memory.head(compound_node_id).unwrap();
        let parts = memory.parts(compound_node_id);
        for (masked_index, &(masked_role_node_id, truth_node_id)) in parts.iter().enumerate() {
            let other_constraints: Vec<(u8, NodeId, NodeId)> = parts
                .iter()
                .enumerate()
                .filter(|(part_index, _)| *part_index != masked_index)
                .map(|(_, &(role_node_id, part_node_id))| (families.structure, role_node_id, part_node_id))
                .collect();
            // motif « lecture » : même tête, toutes les autres parties, la partie masquée devinée
            let mut read_constraints = vec![(families.structure, KIND, head_node_id)];
            read_constraints.extend(other_constraints.iter().cloned());
            let hits: Vec<NodeId> = Read::matching(memory, &read_constraints, &[])
                .into_iter()
                .filter(|&hit_node_id| hit_node_id != compound_node_id)
                .collect();
            let attempt = attempts.entry((vec![KIND, masked_role_node_id], head_node_id)).or_insert((0, 0));
            attempt.1 += 1;
            // la prédiction « à la classe près » : deux composés qui partagent toutes les autres parties
            // ET la partie masquée seraient le même composé — la classe est la cible atteignable
            let same_class = |candidate_node_id: NodeId| -> bool {
                candidate_node_id == truth_node_id
                    || parents(memory, candidate_node_id, 1.0)
                        .iter()
                        .any(|parent_node_id| parents(memory, truth_node_id, 1.0).contains(parent_node_id))
            };
            if best_vote(memory, &hits, masked_role_node_id)
                .is_some_and(|guessed_node_id| same_class(guessed_node_id))
            {
                attempt.0 += 1;
            }
            // motif « similarité » : remplacer une AUTRE partie par un proche, puis lire
            let Some(&(other_role_node_id, other_part_node_id)) = parts
                .iter()
                .enumerate()
                .find(|(part_index, _)| *part_index != masked_index)
                .map(|(_, part)| part)
            else {
                continue;
            };
            let Some((similar_node_id, _)) = memory.derived(other_part_node_id, SIMILAIRE).first().copied() else {
                continue;
            };
            let mut similar_constraints = vec![
                (families.structure, KIND, head_node_id),
                (families.structure, other_role_node_id, similar_node_id),
            ];
            similar_constraints.extend(
                other_constraints
                    .iter()
                    .filter(|(_, role_node_id, _)| *role_node_id != other_role_node_id)
                    .cloned(),
            );
            let similar_hits: Vec<NodeId> = Read::matching(memory, &similar_constraints, &[])
                .into_iter()
                .filter(|&hit_node_id| hit_node_id != compound_node_id)
                .collect();
            let similar_attempt = attempts
                .entry((vec![SIMILAIRE, masked_role_node_id], head_node_id))
                .or_insert((0, 0));
            similar_attempt.1 += 1;
            if best_vote(memory, &similar_hits, masked_role_node_id)
                .is_some_and(|guessed_node_id| same_class(guessed_node_id))
            {
                similar_attempt.0 += 1;
            }
        }
    }
    attempts
        .into_iter()
        .map(|(motif_key, (successes, tries))| {
            (
                motif_key,
                if tries == 0 { 1.0 } else { successes as f32 / tries as f32 },
                tries,
            )
        })
        .collect()
}
//! Le parcours : les primitives du raisonneur (étape 5, SPEC 3.5.11). Ne fait que LIRE la mémoire
//! à travers le trait `Read` ; la politique (quelle opération, quand s'arrêter) appartient à l'appelant.
use crate::layer::Read;
use crate::memory::{Key, Skeleton};
use crate::reserved::{AXE, EXCEPTION, INFERIEUR, IS_A, KIND, NON, POLARITE, SIMILAIRE, SUPERIEUR, VALEUR};
use crate::{Count, Depth, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};

pub type Score = f32;

/// Un chemin partiel : où il est, sa profondeur, son score, les rôles parcourus.
#[derive(Clone, Debug, PartialEq)]
pub struct Partial {
    pub node: NodeId,
    pub depth: Depth,
    pub score: Score,
    pub motif: Vec<NodeId>,
}

/// Les partiels du pas, et d'où vient chaque nœud.
#[derive(Clone, Debug, Default)]
pub struct Frontier {
    pub partials: Vec<Partial>,
    pub parent: FxHashMap<NodeId, NodeId>,
}

impl Frontier {
    /// Le départ : un seul partiel, de score infini (le premier pas rend le poids du lien :
    /// `1/(1/∞ + 1/w) = w`).
    pub fn start(start_node_id: NodeId) -> Frontier {
        Frontier {
            partials: vec![Partial { node: start_node_id, depth: 0, score: Score::INFINITY, motif: Vec::new() }],
            parent: FxHashMap::default(),
        }
    }
}

/// Ce que fait un pas : suivre un rôle (ou tous), les plus proches voisins, diffuse, ou comparer.
#[derive(Clone, Debug)]
pub enum Operation {
    Follow(Option<NodeId>),
    Closest(usize),
    Diffuse,
    Compare(NodeId),
}

/// Les curseurs : largeur, profondeur maximale, seuil de score.
#[derive(Clone, Copy, Debug)]
pub struct Cursors {
    pub width: usize,
    pub max_depth: Depth,
    pub threshold: Score,
}

/// Le score d'un chemin de deux pas, comme deux résistances en série : le chemin vaut moins que
/// son maillon le plus faible. `series(∞, w) = w`.
pub fn series(accumulated_score: Score, link_weight: Score) -> Score {
    1.0 / (1.0 / accumulated_score + 1.0 / link_weight)
}

/// Le résultat d'un pas sous budget : la frontière, le nombre d'arêtes examinées, et si le
/// résultat est tronqué (budget atteint, candidats écartés ou partiels limités).
#[derive(Clone, Debug)]
pub struct StepReport {
    pub frontier: Frontier,
    pub edges_examined: usize,
    pub incomplete: bool,
}

/// Un budget d'arêtes réellement examinées (contrôle propre à Cerebro) : le parcours s'arrête à
/// la limite et le rapporte. Un hub de 10 000 voisins ne doit pas tout trier pour retenir un.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub max_edges: usize,
}

/// UN pas de recherche, sous budget : avancer d'un lien selon `operation`, agréger les chemins
/// parallèles, tronquer aux curseurs — en comptant les arêtes examinées et en s'arrêtant quand le
/// budget est épuisé. `incomplete` signale un résultat tronqué. Ne décide rien.
pub fn step_budgeted<R: Read + ?Sized>(memory: &R, frontier: &Frontier, operation: &Operation, cursors: &Cursors, budget: Budget) -> StepReport {
    let mut reached: FxHashMap<NodeId, Partial> = FxHashMap::default();
    let mut edges_examined = 0usize;
    let mut incomplete = false;
    // Chaque arrivée multiplie le score par la confiance du motif accumulé (D24) ; un nœud déjà
    // atteint ADDITIONNE le score (les chemins parallèles se renforcent), garde la plus petite
    // profondeur, et prend le motif du nouveau chemin s'il est plus fort.
    let mut push = |node_id: NodeId, depth: Depth, score: Score, motif: Vec<NodeId>| {
        let score = score * memory.motif_confidence(&motif, None);
        match reached.get_mut(&node_id) {
            Some(partial) => {
                if score > partial.score {
                    partial.motif = motif;
                }
                partial.score += score;
                partial.depth = partial.depth.min(depth);
            }
            None => {
                reached.insert(node_id, Partial { node: node_id, depth, score, motif });
            }
        }
    };
    for partial in &frontier.partials {
        if partial.depth >= cursors.max_depth {
            continue;
        }
        match operation {
            Operation::Follow(wanted_role_node_id) => {
                for (role_node_id, target_node_id, count) in memory.links_typed(partial.node) {
                    if edges_examined >= budget.max_edges {
                        incomplete = true;
                        break;
                    }
                    edges_examined += 1;
                    if count == 0 || wanted_role_node_id.is_some_and(|wanted| wanted != role_node_id) {
                        continue;
                    }
                    let mut motif = partial.motif.clone();
                    motif.push(role_node_id);
                    push(target_node_id, partial.depth + 1, series(partial.score, count as Score), motif);
                }
            }
            Operation::Diffuse => {
                let total = memory.out_count(partial.node).max(1) as Score;
                for (role_node_id, target_node_id, count) in memory.links_typed(partial.node) {
                    if edges_examined >= budget.max_edges {
                        incomplete = true;
                        break;
                    }
                    edges_examined += 1;
                    if count == 0 {
                        continue;
                    }
                    let mut motif = partial.motif.clone();
                    motif.push(role_node_id);
                    push(target_node_id, partial.depth + 1, series(partial.score, count as Score) / total, motif);
                }
            }
            Operation::Closest(keep) => {
                let mut candidates = memory.closests(partial.node);
                // score décroissant, puis id croissant : un ordre total, pour un résultat reproductible
                let order = |left: &(NodeId, f32), right: &(NodeId, f32)| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0));
                if candidates.len() > *keep {
                    // c'est ICI qu'on tronque (D20) : sélection partielle, jamais le tri complet
                    if *keep > 0 {
                        candidates.select_nth_unstable_by(*keep - 1, order);
                    }
                    candidates.truncate(*keep);
                    incomplete = true;
                }
                candidates.sort_by(order);
                for (candidate_node_id, score) in candidates {
                    edges_examined += 1;
                    let mut motif = partial.motif.clone();
                    motif.push(SIMILAIRE);
                    push(candidate_node_id, partial.depth + 1, series(partial.score, score), motif);
                }
            }
            Operation::Compare(_) => {} // la comparaison vit dans `compare` (pas 4)
        }
        if edges_examined >= budget.max_edges {
            incomplete = true;
            break;
        }
    }
    let mut partials: Vec<Partial> = reached.into_values().filter(|partial| partial.score >= cursors.threshold).collect();
    if partials.len() > cursors.width {
        incomplete = true;
    }
    partials.sort_by(|left, right| right.score.total_cmp(&left.score).then(left.node.cmp(&right.node)));
    partials.truncate(cursors.width);
    // le premier chemin qui atteint un nœud est le plus court : `parent` ne s'écrase jamais
    let mut parent = frontier.parent.clone();
    for new_partial in &partials {
        if parent.contains_key(&new_partial.node) {
            continue;
        }
        let from_node_id = frontier
            .partials
            .iter()
            .find(|partial| reaches(memory, partial.node, new_partial.node))
            .map(|partial| partial.node)
            .unwrap_or(frontier.partials[0].node);
        parent.insert(new_partial.node, from_node_id);
    }
    StepReport { frontier: Frontier { partials, parent }, edges_examined, incomplete }
}

/// UN pas de recherche, sans budget : `step_budgeted` avec un budget illimité.
pub fn step<R: Read + ?Sized>(memory: &R, frontier: &Frontier, operation: &Operation, cursors: &Cursors) -> Frontier {
    step_budgeted(memory, frontier, operation, cursors, Budget { max_edges: usize::MAX }).frontier
}

/// « Ce partiel mène-t-il à ce nœud en un pas ? » : un lien direct ou un candidat `closests`.
fn reaches<R: Read + ?Sized>(memory: &R, from_node_id: NodeId, to_node_id: NodeId) -> bool {
    memory.links_typed(from_node_id).iter().any(|&(_, target_node_id, _)| target_node_id == to_node_id)
        || memory.closests(from_node_id).iter().any(|&(candidate_node_id, _)| candidate_node_id == to_node_id)
}

/// « Par où est-on passé pour arriver là ? » : du départ vers l'arrivée. Une garde arrête après
/// 10 000 pas, même sur un cycle de `parent`.
pub fn trace(frontier: &Frontier, node_id: NodeId) -> Vec<NodeId> {
    let mut path = vec![node_id];
    let mut current_node_id = node_id;
    let mut guard = 0;
    while let Some(&parent_node_id) = frontier.parent.get(&current_node_id) {
        if path.contains(&parent_node_id) {
            break; // un cycle de `parent` : la trace déjà rassemblée reste explicable
        }
        path.push(parent_node_id);
        current_node_id = parent_node_id;
        guard += 1;
        if guard > 10_000 {
            break;
        }
    }
    path.reverse();
    path
}

/// La même trace, avec le rôle de chaque pas, relu dans le graphe ; un pas sans lien vient de
/// `Closest` et porte `SIMILAIRE`.
pub fn trace_roles<R: Read + ?Sized>(memory: &R, frontier: &Frontier, node_id: NodeId) -> Vec<(NodeId, NodeId, NodeId)> {
    trace(frontier, node_id)
        .windows(2)
        .map(|pair| {
            let (from_node_id, to_node_id) = (pair[0], pair[1]);
            let role_node_id = memory
                .links_typed(from_node_id)
                .into_iter()
                .find(|&(_, target_node_id, _)| target_node_id == to_node_id)
                .map(|(role_node_id, _, _)| role_node_id)
                .unwrap_or(SIMILAIRE);
            (from_node_id, role_node_id, to_node_id)
        })
        .collect()
}

/// « Ce nœud est-il proche de ce groupe ? » : la somme, sur les membres de la région, de son
/// score `closests` (0 s'il n'y est pas) et des comptes des liens directs vers le membre.
pub fn proximity<R: Read + ?Sized>(memory: &R, node_id: NodeId, region: &[NodeId]) -> Score {
    let candidates = memory.closests(node_id);
    let links = memory.links_typed(node_id);
    region
        .iter()
        .map(|member_node_id| {
            candidates
                .iter()
                .find(|(candidate_node_id, _)| candidate_node_id == member_node_id)
                .map(|(_, score)| *score)
                .unwrap_or(0.0)
                + links
                    .iter()
                    .filter(|&&(_, target_node_id, _)| target_node_id == *member_node_id)
                    .map(|&(_, _, count)| count as Score)
                    .sum::<Score>()
        })
        .sum()
}

/// Un ordre qui peut ne pas savoir.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Ordering3 {
    Greater,
    Less,
    Equal,
    Unknown,
}

/// Les quantités atteintes par `node →axe→ …` : (valeur, unité, compte) ; les cibles sans tête
/// ni valeur ne sont pas des quantités et sont sautées.
fn quantities<R: Read + ?Sized>(memory: &R, node_id: NodeId, axis_role_node_id: NodeId) -> Vec<(f64, NodeId, Count)> {
    memory
        .links(node_id, axis_role_node_id)
        .into_iter()
        .filter_map(|(quantity_node_id, count)| {
            let unit_node_id = memory.head(quantity_node_id)?;
            let value = memory.numeric(memory.part(quantity_node_id, VALEUR)?)?;
            Some((value, unit_node_id, count))
        })
        .collect()
}

/// « Lequel des deux est le plus … ? » : d'abord par les quantités (mêmes unités), sinon par un
/// composé `compare{supérieur, inférieur, axe}` atteint par `is_a` et ≈ dérivés, ≤ max_depth.
pub fn compare<R: Read + ?Sized>(memory: &R, left_node_id: NodeId, right_node_id: NodeId, axis_role_node_id: NodeId, max_depth: Depth) -> Ordering3 {
    let (left_quantities, right_quantities) = (quantities(memory, left_node_id, axis_role_node_id), quantities(memory, right_node_id, axis_role_node_id));
    if let (Some(left_quantity), Some(right_quantity)) = (left_quantities.first(), right_quantities.first()) {
        if left_quantity.1 != right_quantity.1 {
            return Ordering3::Unknown; // unités différentes : la conversion est à Cortex
        }
        return if left_quantity.0 > right_quantity.0 {
            Ordering3::Greater
        } else if left_quantity.0 < right_quantity.0 {
            Ordering3::Less
        } else {
            Ordering3::Equal
        };
    }
    // les ancêtres : le nœud, puis les parents `is_a` et les ≈ dérivés, niveau par niveau
    let ancestors = |start_node_id: NodeId| -> Vec<NodeId> {
        let mut seen = vec![start_node_id];
        let mut frontier = vec![start_node_id];
        for _ in 0..max_depth {
            let mut next_frontier = Vec::new();
            for &node_id in &frontier {
                for (parent_node_id, _) in memory.links(node_id, IS_A) {
                    if !seen.contains(&parent_node_id) {
                        seen.push(parent_node_id);
                        next_frontier.push(parent_node_id);
                    }
                }
                for (similar_node_id, _) in memory.derived(node_id, SIMILAIRE) {
                    if !seen.contains(&similar_node_id) {
                        seen.push(similar_node_id);
                        next_frontier.push(similar_node_id);
                    }
                }
            }
            frontier = next_frontier;
        }
        seen
    };
    let (left_ancestors, right_ancestors) = (ancestors(left_node_id), ancestors(right_node_id));
    for &left_ancestor_node_id in &left_ancestors {
        for compare_node_id in memory.occurrences(left_ancestor_node_id, SUPERIEUR) {
            if memory.part(compare_node_id, AXE) != Some(axis_role_node_id) {
                continue;
            }
            if let Some(lower_node_id) = memory.part(compare_node_id, INFERIEUR)
                && right_ancestors.contains(&lower_node_id)
            {
                return Ordering3::Greater;
            }
        }
        for compare_node_id in memory.occurrences(left_ancestor_node_id, INFERIEUR) {
            if memory.part(compare_node_id, AXE) != Some(axis_role_node_id) {
                continue;
            }
            if let Some(upper_node_id) = memory.part(compare_node_id, SUPERIEUR)
                && right_ancestors.contains(&upper_node_id)
            {
                return Ordering3::Less;
            }
        }
    }
    Ordering3::Unknown
}

/// Un plan : un nœud et ses sous-étapes.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    pub node: NodeId,
    pub children: Vec<Tree>,
}

/// La forme « procédure » : « pour faire X, il faut Y et Z ; pour Y, il faut… ». Les enfants par
/// compte décroissant ; `visited` coupe les cycles du profil.
pub fn plan<R: Read + ?Sized>(memory: &R, goal_node_id: NodeId, role_node_ids: &[NodeId], max_depth: Depth) -> Tree {
    fn go<R: Read + ?Sized>(memory: &R, node_id: NodeId, role_node_ids: &[NodeId], depth: Depth, max_depth: Depth, visited: &mut FxHashSet<NodeId>) -> Tree {
        let mut children = Vec::new();
        if depth < max_depth && visited.insert(node_id) {
            let mut sub_steps: Vec<(NodeId, NodeId, Count)> = memory
                .links_typed(node_id)
                .into_iter()
                .filter(|(role_node_id, _, _)| role_node_ids.contains(role_node_id))
                .collect();
            sub_steps.sort_by(|left, right| right.2.cmp(&left.2).then(left.1.cmp(&right.1)));
            for (_, target_node_id, _) in sub_steps {
                if !visited.contains(&target_node_id) {
                    children.push(go(memory, target_node_id, role_node_ids, depth + 1, max_depth, visited));
                }
            }
        }
        Tree { node: node_id, children }
    }
    let mut visited = FxHashSet::default();
    go(memory, goal_node_id, role_node_ids, 0, max_depth, &mut visited)
}

/// Le verdict d'un `fill`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Verdict {
    Yes,
    No,
    Unknown,
}

/// Un chemin de preuve : ses arêtes, son score, oui ou non.
#[derive(Debug)]
pub struct Path {
    pub edges: Vec<(NodeId, NodeId, NodeId)>,
    pub score: Score,
    pub polarity: bool,
}

/// La réponse d'un `fill` : verdict, chemins, masses oui/non.
#[derive(Debug)]
pub struct Answer {
    pub verdict: Verdict,
    pub paths: Vec<Path>,
    pub yes: Score,
    pub no: Score,
}

/// Les contraintes de `matching` d'un squelette : chaque clé porte déjà sa famille (D58).
fn constraints_of(skeleton: &Skeleton) -> Vec<(u8, NodeId, NodeId)> {
    skeleton.0.iter().map(|key| (key.family(), key.role(), key.node)).collect()
}

/// Les parents `is_a` d'une notion : les trois plus comptés.
fn parents<R: Read + ?Sized>(memory: &R, node_id: NodeId) -> Vec<(NodeId, Count)> {
    let mut parent_links = memory.links(node_id, IS_A);
    parent_links.sort_by_key(|parent_link| std::cmp::Reverse(parent_link.1));
    parent_links.truncate(3);
    parent_links
}

/// Un maillon de la chaîne d'ancêtres d'une partie : (nœud, score série, arêtes parcourues).
type ChainLink = (NodeId, Score, Vec<(NodeId, NodeId, NodeId)>);

/// Combler un trou : répondre à une question qui n'a pas été lue telle quelle. Lecture directe,
/// négatif direct, latéral (≈ dérivé ou `closests`), montée (`is_a`, produit des chaînes borné à
/// 256), agrégation série/parallèle, verdict à 1,5 (l'étape 8 calibrera).
pub fn fill<R: Read + ?Sized>(memory: &R, question: &Skeleton, cursors: &Cursors) -> Answer {
    let layout = memory.layout();
    let head_node_id = question.head(&layout).unwrap_or(0);
    let forbidden_negation = [(POLARITE, NON)];
    let mut paths: Vec<Path> = Vec::new();
    let hit_score = |hit_node_ids: &[NodeId]| -> Score {
        hit_node_ids.iter().map(|&hit_node_id| memory.compound_count(hit_node_id).unwrap_or(0) as Score).sum()
    };
    // 1. LECTURE : la question telle quelle, hors composés niés ; puis le négatif direct.
    let exact_hits = memory.matching(&constraints_of(question), &forbidden_negation);
    if !exact_hits.is_empty() {
        paths.push(Path {
            edges: exact_hits.iter().map(|&hit_node_id| (hit_node_id, KIND, head_node_id)).collect(),
            score: hit_score(&exact_hits),
            polarity: true,
        });
    }
    let mut negated_keys = question.0.clone();
    negated_keys.push(Key::new(layout.families.structure, POLARITE, NON));
    negated_keys.sort_unstable();
    let negated_hits = memory.matching(&constraints_of(&Skeleton(negated_keys)), &[]);
    if !negated_hits.is_empty() {
        paths.push(Path {
            edges: negated_hits.iter().map(|&hit_node_id| (hit_node_id, POLARITE, NON)).collect(),
            score: hit_score(&negated_hits),
            polarity: false,
        });
    }
    // 2. LATÉRAL : pour chaque partie, ses ≈ dérivés (compte / 1000), sinon ses `closests`
    // normalisés par le meilleur ; la question avec la partie remplacée, puis `matching`.
    let parts: Vec<(NodeId, NodeId)> = question.0.iter().filter(|key| key.role() != KIND).map(|key| (key.role(), key.node)).collect();
    for (part_index, &(role_node_id, part_node_id)) in parts.iter().enumerate() {
        let substitute = |replacement_node_id: NodeId| -> Skeleton {
            let mut substituted_parts = parts.clone();
            substituted_parts[part_index] = (role_node_id, replacement_node_id);
            Skeleton::canonical(&layout, head_node_id, &substituted_parts)
        };
        let mut lateral: Vec<(NodeId, Score)> = memory
            .derived(part_node_id, SIMILAIRE)
            .into_iter()
            .map(|(similar_node_id, count)| (similar_node_id, count as Score / 1000.0))
            .collect();
        if lateral.is_empty() {
            let mut candidates = memory.closests(part_node_id);
            candidates.sort_by(|left, right| right.1.total_cmp(&left.1));
            let best_score = candidates.first().map(|candidate| candidate.1).unwrap_or(1.0).max(1e-9);
            lateral = candidates.into_iter().map(|(candidate_node_id, score)| (candidate_node_id, score / best_score)).collect();
        }
        for (similar_node_id, similarity) in lateral.into_iter().take(cursors.width) {
            let hits = memory.matching(&constraints_of(&substitute(similar_node_id)), &forbidden_negation);
            if hits.is_empty() {
                continue;
            }
            let motif = vec![SIMILAIRE, role_node_id];
            let score = series(similarity * 1000.0, hit_score(&hits)) * memory.motif_confidence(&motif, Some(head_node_id));
            paths.push(Path {
                edges: vec![(part_node_id, SIMILAIRE, similar_node_id), (hits[0], KIND, head_node_id)],
                score,
                polarity: true,
            });
        }
    }
    // 3. MONTÉE : chaîne d'ancêtres par partie (elle-même au niveau 0, puis ≤ 3 niveaux de
    // `is_a`) ; le produit des chaînes, borné à 256, sauf « tout au niveau 0 » (déjà lu).
    let chains: Vec<Vec<ChainLink>> = parts
        .iter()
        .map(|&(_, part_node_id)| {
            let mut chain: Vec<ChainLink> = vec![(part_node_id, Score::INFINITY, Vec::new())];
            let mut frontier: Vec<ChainLink> = vec![(part_node_id, Score::INFINITY, Vec::new())];
            for _ in 0..3 {
                let mut next_frontier: Vec<ChainLink> = Vec::new();
                for (node_id, score, edges) in &frontier {
                    for (parent_node_id, count) in parents(memory, *node_id) {
                        if chain.iter().any(|(known_node_id, _, _)| *known_node_id == parent_node_id) {
                            continue;
                        }
                        let mut parent_edges = edges.clone();
                        parent_edges.push((*node_id, IS_A, parent_node_id));
                        next_frontier.push((parent_node_id, series(*score, count as Score), parent_edges));
                    }
                }
                if next_frontier.is_empty() {
                    break;
                }
                chain.extend(next_frontier.iter().cloned());
                frontier = next_frontier;
            }
            chain
        })
        .collect();
    let mut combos: Vec<Vec<usize>> = vec![Vec::new()];
    for chain in &chains {
        let mut next_combos = Vec::new();
        for combo in &combos {
            for level_index in 0..chain.len() {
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
    for combo in combos.into_iter().filter(|combo| combo.iter().any(|&level_index| level_index > 0)) {
        let generalized_parts: Vec<(NodeId, NodeId)> = parts
            .iter()
            .enumerate()
            .map(|(part_index, &(role_node_id, _))| (role_node_id, chains[part_index][combo[part_index]].0))
            .collect();
        let hits = memory.matching(&constraints_of(&Skeleton::canonical(&layout, head_node_id, &generalized_parts)), &forbidden_negation);
        if hits.is_empty() {
            continue;
        }
        // une exception dérivée d'une partie, sur un schéma trouvé, coupe la montée
        let cut = parts
            .iter()
            .any(|&(_, part_node_id)| memory.derived(part_node_id, EXCEPTION).iter().any(|(schema_node_id, _)| hits.contains(schema_node_id)));
        if cut {
            continue;
        }
        let mut edges: Vec<(NodeId, NodeId, NodeId)> = Vec::new();
        let mut score = Score::INFINITY;
        for (part_index, &level_index) in combo.iter().enumerate() {
            edges.extend(chains[part_index][level_index].2.iter().cloned());
            if level_index > 0 {
                score = series(score, chains[part_index][level_index].1);
            }
        }
        edges.push((hits[0], KIND, head_node_id));
        let motif = vec![IS_A, KIND];
        paths.push(Path {
            edges,
            score: series(score, hit_score(&hits)) * memory.motif_confidence(&motif, Some(head_node_id)),
            polarity: true,
        });
    }
    // 4. AGRÉGER : masses oui/non, chemins par score décroissant, verdict au rapport 1,5.
    let yes: Score = paths.iter().filter(|path| path.polarity).map(|path| path.score).sum();
    let no: Score = paths.iter().filter(|path| !path.polarity).map(|path| path.score).sum();
    paths.sort_by(|left, right| right.score.total_cmp(&left.score));
    let verdict = if yes == 0.0 && no == 0.0 {
        Verdict::Unknown
    } else if yes >= no * 1.5 {
        Verdict::Yes
    } else if no >= yes * 1.5 {
        Verdict::No
    } else {
        Verdict::Unknown
    };
    Answer { verdict, paths, yes, no }
}
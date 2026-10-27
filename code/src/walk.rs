//! Le parcours : les primitives du raisonneur (étape 5, SPEC 3.5.11, REALISATION §5). Ce fichier ne fait que LIRE, à travers le
//! trait `Read` (`layer.rs`) : il accepte la base (`Memory`) comme une vue à calques (`View`, étape 8). Il ne décide rien : quelle
//! opération ensuite, combien de pas, quand s'arrêter, c'est Cortex (la politique). Un `if` sur le SENS d'un nœud ici, c'est Cortex
//! qui déborde. Aucun rôle d'un corpus ici non plus (D83) : la négation, le rôle « est une sorte de », les trois rôles d'une comparaison
//! et le rôle d'une mesure sont lus par les offices des schémas de la base (`polarité: non`, `is_a`, `supérieur`… pour la prose).
use crate::layer::Read;
use crate::memory::{Key, Skeleton};
use crate::reserved::{EXCEPTION, KIND, SIMILAIRE};
use crate::{Count, Depth, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};

/// Un score calculé, jamais stocké.
pub type Score = f32;

/// Un chemin partiel : où il est, sa profondeur, son score, ses rôles (le motif).
#[derive(Clone, Debug, PartialEq)]
pub struct Partial {
    pub node: NodeId,
    pub depth: Depth,
    pub score: Score,
    pub motif: Vec<NodeId>,
}

/// Les partiels d'un pas, et d'où vient chaque nœud atteint (pour la trace).
#[derive(Clone, Debug, Default)]
pub struct Frontier {
    pub partials: Vec<Partial>,
    pub parent: FxHashMap<NodeId, NodeId>,
}

/// Ce que fait un pas : suivre un rôle (ou tous), prendre les plus proches, diffuser, comparer.
#[derive(Clone, Debug)]
pub enum Operation {
    Follow(Option<NodeId>),
    Closest(usize),
    Diffuse,
    Compare(NodeId),
}

/// Les bornes d'une recherche : largeur (partiels gardés par pas), profondeur maximale, seuil de score.
#[derive(Clone, Copy, Debug)]
pub struct Cursors {
    pub width: usize,
    pub max_depth: Depth,
    pub threshold: Score,
}

/// Un ordre qui peut ne pas savoir.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Ordering3 {
    Greater,
    Less,
    Equal,
    Unknown,
}

/// Un plan : un nœud et ses sous-étapes.
#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    pub node: NodeId,
    pub children: Vec<Tree>,
}

/// La réponse à une question comblée : oui, non, ou on ne sait pas.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Verdict {
    Yes,
    No,
    Unknown,
}

/// Un chemin de preuve : ses arêtes (source, rôle, cible), son score, et s'il dit oui (`true`) ou non (`false`).
#[derive(Debug)]
pub struct Path {
    pub edges: Vec<(NodeId, NodeId, NodeId)>,
    pub score: Score,
    pub polarity: bool,
}

/// Le verdict, les chemins qui le portent, et les deux masses : celle des « oui », celle des « non ».
#[derive(Debug)]
pub struct Answer {
    pub verdict: Verdict,
    pub paths: Vec<Path>,
    pub yes: Score,
    pub no: Score,
}

/// Un maillon de la chaîne d'ancêtres d'une partie : (nœud, score série, arêtes parcourues).
type ChainLink = (NodeId, Score, Vec<(NodeId, NodeId, NodeId)>);

impl Frontier {
    /// start — À quoi ça sert : la frontière de départ d'une recherche : un seul partiel, sur le nœud de départ.
    /// Exemple : `Frontier::start(lynx)` rend `{ partials: [{lynx, depth 0, score ∞, motif []}], parent: {} }`.
    /// Ce qu'elle fait : construit un `Partial` de profondeur 0, de score `Score::INFINITY` et de motif vide ; la table `parent` est
    /// vide. PIÈGE : partir de 0.0 fait tout tomber à 0, puisque `series(0, w)` vaut 0 ; avec l'infini, le premier pas rend le poids.
    pub fn start(start_node_id: NodeId) -> Frontier {
        Frontier {
            partials: vec![Partial { node: start_node_id, depth: 0, score: Score::INFINITY, motif: Vec::new() }],
            parent: FxHashMap::default(),
        }
    }
}

/// series — À quoi ça sert : le score d'un chemin de deux pas, comme deux résistances en série : le chemin vaut moins que son maillon
/// le plus faible.
/// Exemple : `series(∞, 8)` vaut 8 ; `series(8, 2)` vaut 1,6 ; `series(3.42, 7)` vaut 2,30.
/// Ce qu'elle fait : rend `1.0 / (1.0 / accumulated_score + 1.0 / link_weight)`.
pub fn series(accumulated_score: Score, link_weight: Score) -> Score {
    1.0 / (1.0 / accumulated_score + 1.0 / link_weight)
}

/// step — À quoi ça sert : UN pas de recherche : à partir des nœuds atteints, avancer d'un lien selon `operation`, agréger, tronquer,
/// et rendre la nouvelle frontière. Elle ne décide rien : quelle opération, combien de pas, c'est Cortex.
/// Exemple (mesuré sur la base lynx) : depuis `Frontier::start(lynx)`, `Closest(2)` rend `[cat 3.42, wolf 3.14]` ; puis
/// `Follow(Some(agent))` depuis cette frontière rend `[hunt 4.11, motif [≈, agent]]` : deux chemins atteignent hunt, cat (6 lectures)
/// et wolf (5), et leurs scores s'additionnent : `series(3.42, 6)` = 2,18 plus `series(3.14, 5)` = 1,93.
/// Ce qu'elle fait :
///   1. une table `reached`, de nœud vers `Partial`, et une fermeture `push(node, depth, score, motif)` : elle multiplie le score par
///      `memory.motif_confidence(&motif, None)` ; si le nœud est déjà dans la table, AJOUTE le score au sien (deux chemins parallèles
///      se renforcent), garde la plus petite profondeur, et prend le motif du nouveau chemin s'il est plus fort ; sinon crée l'entrée ;
///   2. pour chaque partiel de la frontière, sauté si sa profondeur atteint `cursors.max_depth`, selon l'opération :
///      `Follow(rôle)` — pour chaque (rôle, cible, compte) de `links_typed`, sauf les comptes nuls et, si un rôle est demandé, les
///      autres rôles : `push(cible, depth + 1, series(score, compte), motif + rôle)` ;
///      `Diffuse` — pareil sans filtre de rôle, chaque score divisé par `out_count` du nœud (au moins 1) : un hub diffuse peu à chacun ;
///      `Closest(keep)` — `closests` du nœud, trié par score décroissant puis id, coupé aux `keep` premiers (c'est ICI qu'on tronque,
///      D20) ; chaque candidat : `push(candidat, depth + 1, series(score, similarité), motif + SIMILAIRE)` ;
///      `Compare` — rien (voir `compare`) ;
///   3. les partiels de `reached` dont le score atteint `cursors.threshold`, triés par score décroissant puis id, coupés à
///      `cursors.width` : la nouvelle liste ;
///   4. la table `parent`, copiée de l'ancienne frontière, puis complétée : pour chaque nouveau partiel dont le nœud n'a PAS encore de
///      parent (ne jamais écraser : le premier chemin qui atteint un nœud est le plus court), le premier partiel de l'ancienne frontière
///      qui l'atteint (`reaches`), à défaut le premier partiel ;
///   5. rend `Frontier { partials, parent }`.
pub fn step<R: Read + ?Sized>(memory: &R, frontier: &Frontier, operation: &Operation, cursors: &Cursors) -> Frontier {
    let mut reached: FxHashMap<NodeId, Partial> = FxHashMap::default();
    let mut push = |node_id: NodeId, depth: Depth, score: Score, motif: Vec<NodeId>| {
        let score = score * memory.motif_confidence(&motif, None);
        match reached.get_mut(&node_id) {
            Some(partial) => {
                if score > partial.score {
                    partial.motif = motif;
                }
                partial.score += score; // parallèle : les chemins se renforcent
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
                    let other_role = wanted_role_node_id.is_some_and(|wanted| wanted != role_node_id);
                    if count == 0 || other_role {
                        continue;
                    }
                    let mut motif = partial.motif.clone();
                    motif.push(role_node_id);
                    push(target_node_id, partial.depth + 1, series(partial.score, count as Score), motif);
                }
            }
            Operation::Diffuse => {
                let total_mass = (memory.out_count(partial.node) as Score).max(1.0);
                for (role_node_id, target_node_id, count) in memory.links_typed(partial.node) {
                    if count == 0 {
                        continue;
                    }
                    let mut motif = partial.motif.clone();
                    motif.push(role_node_id);
                    push(target_node_id, partial.depth + 1, series(partial.score, count as Score) / total_mass, motif);
                }
            }
            Operation::Closest(keep) => {
                let mut candidates = memory.closests(partial.node);
                candidates.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0)));
                for (candidate_node_id, similarity) in candidates.into_iter().take(*keep) {
                    // c'est ICI qu'on tronque (D20)
                    let mut motif = partial.motif.clone();
                    motif.push(SIMILAIRE);
                    push(candidate_node_id, partial.depth + 1, series(partial.score, similarity), motif);
                }
            }
            Operation::Compare(_) => {} // voir `compare`
        }
    }
    let mut partials: Vec<Partial> = reached.into_values().filter(|partial| partial.score >= cursors.threshold).collect();
    partials.sort_by(|left, right| right.score.total_cmp(&left.score).then(left.node.cmp(&right.node)));
    partials.truncate(cursors.width);
    let mut parent = frontier.parent.clone();
    for new_partial in &partials {
        if parent.contains_key(&new_partial.node) {
            continue; // le premier chemin qui atteint un nœud est le plus court : ne jamais écraser
        }
        let from_node_id = frontier
            .partials
            .iter()
            .find(|old_partial| reaches(memory, old_partial.node, new_partial.node))
            .map(|old_partial| old_partial.node)
            .unwrap_or(frontier.partials[0].node);
        parent.insert(new_partial.node, from_node_id);
    }
    Frontier { partials, parent }
}

/// reaches — À quoi ça sert : « ce partiel mène-t-il à ce nœud en un pas ? », pour remplir `parent`.
/// Exemple : `reaches(lynx, cat)` est vrai (cat est dans `closests(lynx)`) ; `reaches(cat, hunt)` est vrai (un lien) ; `reaches(lynx,
/// hunt)` est faux.
/// Ce qu'elle fait : vrai si une cible de `links_typed(from)` vaut `to`, ou si un candidat de `closests(from)` vaut `to`.
fn reaches<R: Read + ?Sized>(memory: &R, from_node_id: NodeId, to_node_id: NodeId) -> bool {
    memory.links_typed(from_node_id).iter().any(|&(_, target_node_id, _)| target_node_id == to_node_id)
        || memory.closests(from_node_id).iter().any(|&(candidate_node_id, _)| candidate_node_id == to_node_id)
}

/// trace — À quoi ça sert : « par où est-on passé pour arriver là ? » : la trace lisible que Cortex montre.
/// Exemple : `trace(&frontier, hunt)` rend `[lynx, cat, hunt]`.
/// Ce qu'elle fait : part du nœud demandé ; tant que `frontier.parent` a une entrée pour le nœud courant, ajoute ce parent à la liste
/// et avance dessus (une garde arrête après 10 000 pas) ; retourne la liste (`reverse`), pour la lire du départ vers l'arrivée.
pub fn trace(frontier: &Frontier, node_id: NodeId) -> Vec<NodeId> {
    const GUARD: usize = 10_000;
    let mut path = vec![node_id];
    let mut current_node_id = node_id;
    while let Some(&parent_node_id) = frontier.parent.get(&current_node_id) {
        path.push(parent_node_id);
        current_node_id = parent_node_id;
        if path.len() > GUARD {
            break;
        }
    }
    path.reverse();
    path
}

/// trace_roles — À quoi ça sert : la même trace, avec le rôle de chaque pas.
/// Exemple : `trace_roles(memory, &frontier, hunt)` rend `[(lynx, ≈, cat), (cat, agent, hunt)]`.
/// Ce qu'elle fait : prend `trace` ; pour chaque paire de nœuds consécutifs (`windows(2)`), cherche dans `links_typed` du premier le
/// lien qui mène au second et prend son rôle ; s'il n'y en a pas, le pas venait de `Closest` : le rôle est `SIMILAIRE` (≈).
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

/// proximity — À quoi ça sert : « ce nœud est-il proche de ce groupe de nœuds ? » : un score pour trier des candidats par contexte.
/// Exemple : `proximity(paris, &[capital, france])` vaut 11 (les liens directs 5 + 6 ; ni capital ni france ne partagent de voisin
/// avec paris) ; `proximity(paris, &[guitar])` vaut 0.
/// Ce qu'elle fait : calcule une fois `closests` du nœud et `links_typed` du nœud ; pour chaque membre de la région, additionne son
/// score dans `closests` (0 s'il n'y est pas) et les comptes des liens directs vers ce membre ; rend la somme sur tous les membres.
pub fn proximity<R: Read + ?Sized>(memory: &R, node_id: NodeId, region: &[NodeId]) -> Score {
    let candidates = memory.closests(node_id);
    let links = memory.links_typed(node_id);
    region
        .iter()
        .map(|&member_node_id| {
            let similarity = candidates
                .iter()
                .find(|&&(candidate_node_id, _)| candidate_node_id == member_node_id)
                .map(|&(_, score)| score)
                .unwrap_or(0.0);
            let direct: Score = links
                .iter()
                .filter(|&&(_, target_node_id, _)| target_node_id == member_node_id)
                .map(|&(_, _, count)| count as Score)
                .sum();
            similarity + direct
        })
        .sum()
}

/// quantities — À quoi ça sert : les quantités atteintes par un rôle d'axe, pour `compare` : (valeur, unité, compte).
/// Exemple : `quantities(m, &[valeur], lynx, weight)` rend `[(20.0, kg, 1)]`.
/// Ce qu'elle fait : pour chaque (cible, compte) de `memory.links(node_id, axis_role_node_id)` : l'unité est `head(cible)`, la valeur
/// est le nombre de sa partie à un rôle de mesure (l'office `mesure`, D83) ; une cible sans l'un ou l'autre est sautée (`filter_map`,
/// `?`) ; rend (valeur, unité, compte).
fn quantities<R: Read + ?Sized>(memory: &R, measure_role_node_ids: &[NodeId], node_id: NodeId, axis_role_node_id: NodeId) -> Vec<(f64, NodeId, Count)> {
    memory
        .links(node_id, axis_role_node_id)
        .into_iter()
        .filter_map(|(quantity_node_id, count)| {
            let unit_node_id = memory.head(quantity_node_id)?;
            let value = measure_role_node_ids.iter().find_map(|&measure_role_node_id| memory.numeric(memory.part(quantity_node_id, measure_role_node_id)?))?;
            Some((value, unit_node_id, count))
        })
        .collect()
}

/// first_part — Ce qu'elle fait : la première partie d'un composé à un des rôles donnés (un office joué par plusieurs schémas).
fn first_part<R: Read + ?Sized>(memory: &R, compound_node_id: NodeId, role_node_ids: &[NodeId]) -> Option<NodeId> {
    role_node_ids.iter().find_map(|&role_node_id| memory.part(compound_node_id, role_node_id))
}

/// compare — À quoi ça sert : « lequel des deux est le plus … ? » sur un axe (weight, speed, lethality) : d'abord par les nombres,
/// sinon par une comparaison lue (« les chiens sont plus rapides que les chats »), héritée par `is_a` et `≈`.
/// Exemple : `compare(lynx, cat, weight, 3)` rend `Greater` (20 > 5) ; `compare(gun, claw, lethality, 3)` rend `Greater` (claw is_a
/// blade ≈ knife, et gun est supérieur à knife) ; sans le composé `compare{…}`, `Unknown`.
/// Ce qu'elle fait :
///   1. les quantités des deux côtés ; s'il y en a des deux côtés : unités différentes → `Unknown` (la conversion est à Cortex) ;
///      sinon la comparaison des deux premières valeurs → `Greater`, `Less` ou `Equal` ;
///   2. sinon, une fermeture `ancestors(nœud)` : le nœud, puis, `max_depth` fois, les parents par les rôles hyperonymes et les ≈
///      dérivés (`derived(·, SIMILAIRE)`) de la frontière, sans doublon ; les ancêtres de chaque côté ;
///   3. pour chaque ancêtre de gauche : chaque composé où il tient un rôle `supérieur` (`occurrences`) dont l'axe (un rôle `axe`) est le
///      bon et dont l'inférieur est un ancêtre de droite → `Greater` ; chaque composé où il tient un rôle `inférieur`, même axe, dont le
///      supérieur est un ancêtre de droite → `Less` ;
///
/// Les rôles (mesure, hyperonyme, supérieur, inférieur, axe) sont ceux qui jouent ces offices dans les schémas de la base (D83), lus
/// une fois au début.
///   4. sinon `Unknown`.
pub fn compare<R: Read + ?Sized>(
    memory: &R,
    left_node_id: NodeId,
    right_node_id: NodeId,
    axis_role_node_id: NodeId,
    max_depth: Depth,
) -> Ordering3 {
    let offices = memory.office_table();
    let left_quantities = quantities(memory, &offices.measure, left_node_id, axis_role_node_id);
    let right_quantities = quantities(memory, &offices.measure, right_node_id, axis_role_node_id);
    if let (Some(&(left_value, left_unit, _)), Some(&(right_value, right_unit, _))) = (left_quantities.first(), right_quantities.first()) {
        if left_unit != right_unit {
            return Ordering3::Unknown; // unités différentes : la conversion est à Cortex
        }
        return if left_value > right_value {
            Ordering3::Greater
        } else if left_value < right_value {
            Ordering3::Less
        } else {
            Ordering3::Equal
        };
    }
    // les ancêtres par les rôles hyperonymes (et ≈ dérivés) de chaque côté, jusqu'à max_depth, sans doublon
    let hyper_role_node_ids = &offices.hyperonym;
    let ancestors = |start_node_id: NodeId| -> Vec<NodeId> {
        let mut known = vec![start_node_id];
        let mut frontier = vec![start_node_id];
        for _ in 0..max_depth {
            let mut next_frontier = Vec::new();
            for &node_id in &frontier {
                let parents = hyper_role_node_ids
                    .iter()
                    .flat_map(|&hyper_role_node_id| memory.links(node_id, hyper_role_node_id))
                    .chain(memory.derived(node_id, SIMILAIRE));
                for (ancestor_node_id, _) in parents {
                    if !known.contains(&ancestor_node_id) {
                        known.push(ancestor_node_id);
                        next_frontier.push(ancestor_node_id);
                    }
                }
            }
            frontier = next_frontier;
        }
        known
    };
    let (upper_role_node_ids, lower_role_node_ids, axis_role_node_ids) = (&offices.upper, &offices.lower, &offices.axis);
    if upper_role_node_ids.is_empty() || lower_role_node_ids.is_empty() || axis_role_node_ids.is_empty() {
        return Ordering3::Unknown; // aucun schéma ne déclare de comparaison lue
    }
    let left_ancestors = ancestors(left_node_id);
    let right_ancestors = ancestors(right_node_id);
    for &left_ancestor_node_id in &left_ancestors {
        for &upper_role_node_id in upper_role_node_ids {
            for compare_node_id in memory.occurrences(left_ancestor_node_id, upper_role_node_id) {
                if first_part(memory, compare_node_id, axis_role_node_ids) != Some(axis_role_node_id) {
                    continue;
                }
                if first_part(memory, compare_node_id, lower_role_node_ids).is_some_and(|lower_node_id| right_ancestors.contains(&lower_node_id)) {
                    return Ordering3::Greater;
                }
            }
        }
        for &lower_role_node_id in lower_role_node_ids {
            for compare_node_id in memory.occurrences(left_ancestor_node_id, lower_role_node_id) {
                if first_part(memory, compare_node_id, axis_role_node_ids) != Some(axis_role_node_id) {
                    continue;
                }
                if first_part(memory, compare_node_id, upper_role_node_ids).is_some_and(|upper_node_id| right_ancestors.contains(&upper_node_id)) {
                    return Ordering3::Less;
                }
            }
        }
    }
    Ordering3::Unknown
}

/// plan — À quoi ça sert : la forme « procédure » : « pour faire X, il faut Y et Z ; pour Y, il faut… » : un arbre suivi le long des
/// rôles donnés (`requires`, `sequence`), les enfants par compte décroissant.
/// Exemple : `plan(mean_col, &[requires, sequence], 4)` rend mean_col avec trois enfants, read_rows d'abord (5), puis sum, puis
/// divide ; read_rows a trois enfants, open d'abord ; open n'a pas d'enfant : le lien open →requires→ mean_col est coupé (cycle).
/// Ce qu'elle fait : une fonction interne récursive `go(memory, node, roles, depth, max_depth, visited)`, `visited` étant un
/// `FxHashSet` des nœuds déjà développés :
///   1. si `depth < max_depth` et que `visited.insert(node)` rend vrai (le nœud n'avait pas été visité) : prend les liens de
///      `links_typed(node)` dont le rôle est dans la liste, les trie par compte décroissant puis par cible ; pour chaque cible pas
///      encore visitée, ajoute comme enfant `go(cible, depth + 1)` ;
///   2. rend `Tree { node, children }`.
///
/// `plan` crée l'ensemble vide et rend `go(goal, 0)`. Le profil peut avoir des cycles : `visited` les coupe.
pub fn plan<R: Read + ?Sized>(memory: &R, goal_node_id: NodeId, role_node_ids: &[NodeId], max_depth: Depth) -> Tree {
    fn go<R: Read + ?Sized>(
        memory: &R,
        node_id: NodeId,
        role_node_ids: &[NodeId],
        depth: Depth,
        max_depth: Depth,
        visited: &mut FxHashSet<NodeId>,
    ) -> Tree {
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

/// constraints_of — À quoi ça sert : les contraintes de `matching` d'un squelette.
/// Exemple : le squelette de `manger{agent: renard, patient: souris}` rend `[(0, kind, manger), (0, agent, renard), (0, patient,
/// souris)]` (0 : la famille des structures de la base).
/// Ce qu'elle fait : pour chaque clé, `(key.family(), key.role(), key.node)` : la clé porte déjà sa famille (D58).
fn constraints_of(skeleton: &Skeleton) -> Vec<(u8, NodeId, NodeId)> {
    skeleton.0.iter().map(|key| (key.family(), key.role(), key.node)).collect()
}

/// parents — À quoi ça sert : les parents d'une notion par les rôles hyperonymes (D83), pour la montée : les trois plus comptés, chacun
/// avec le rôle qui y mène (il entre dans les arêtes du chemin de preuve).
/// Exemple : `parents(m, &[is_a], renard)` rend `[(is_a, carnivore, 40)]`.
/// Ce qu'elle fait : les liens de chaque rôle hyperonyme, en (rôle, parent, compte) ; tri par compte décroissant (stable : l'ordre des
/// rôles, puis des cibles, à compte égal) ; coupe à 3.
fn parents<R: Read + ?Sized>(memory: &R, hyper_role_node_ids: &[NodeId], node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
    const KEPT_PARENTS: usize = 3;
    let mut parent_links: Vec<(NodeId, NodeId, Count)> = hyper_role_node_ids
        .iter()
        .flat_map(|&hyper_role_node_id| memory.links(node_id, hyper_role_node_id).into_iter().map(move |(parent_node_id, count)| (hyper_role_node_id, parent_node_id, count)))
        .collect();
    parent_links.sort_by_key(|&(_, _, count)| std::cmp::Reverse(count));
    parent_links.truncate(KEPT_PARENTS);
    parent_links
}

/// fill — À quoi ça sert : combler un trou : la question, ses chemins de preuve, et un verdict.
/// Exemple : sur la base de T5.16, la question renard/souris rend `Yes` avec au moins deux chemins : le latéral (renard ≈ chat, puis
/// `manger{chat, souris}`) et la montée (renard is_a carnivore, souris is_a rongeur, puis `manger{carnivore, rongeur}`) ; après 800
/// lectures de `manger{renard, souris, polarité: non}`, `No` ; une question sans rien, `Unknown`.
/// Ce qu'elle fait :
///   1. `let layout = memory.layout();` ; la tête de la question, `question.head(&layout)` ; l'interdit : les paires de l'office
///      `négation` (D83 : `[(polarité, non)]` pour la prose) ; une fermeture `hit_score(hits)` = la somme des `compound_count` des
///      composés trouvés ;
///   2. LECTURE : `matching(constraints_of(question), interdit)` ; s'il y a des résultats, un chemin « oui » de score `hit_score`. Le
///      NÉGATIF DIRECT : pour chaque paire de négation, la même question plus sa clé (triée), sans interdit ; les composés trouvés,
///      réunis (sans doublon, dans l'ordre), font un chemin « non » ;
///   3. LATÉRAL, pour chaque partie (rôle, partie) hors `kind` : les ≈ dérivés de la partie (`derived(partie, SIMILAIRE)`, compte / 1000),
///      ou à défaut `closests(partie)` divisés par le meilleur score ; les `cursors.width` premiers ; pour chacun, la question où la
///      partie est remplacée (`Skeleton::canonical(&layout, tête, …)`), puis `matching` avec l'interdit ; s'il y a des résultats, un
///      chemin `[(partie, ≈, similaire), (premier résultat, kind, tête)]` de score `series(similarité × 1000, hit_score) ×
///      motif_confidence(&[SIMILAIRE, rôle], Some(tête))` ;
///   4. MONTÉE : pour chaque partie, sa chaîne d'ancêtres (`Vec<ChainLink>`) : elle-même au niveau 0, puis jusqu'à 3 niveaux de
///      `parents`, chaque maillon avec son score série et ses arêtes `is_a` ; les combinaisons = le produit des chaînes (un indice de
///      niveau par partie), borné à 256, sauf « tout au niveau 0 » (déjà lu) ; pour chacune : le squelette généralisé, `matching` avec
///      l'interdit ; une exception dérivée d'une partie (`derived(partie, EXCEPTION)`) qui contient un des résultats coupe ; sinon un
///      chemin des arêtes hyperonymes plus `(premier résultat, kind, tête)`, de score `series(score des niveaux, hit_score) ×
///      motif_confidence(&[le premier rôle hyperonyme, KIND], Some(tête))` ;
///   5. AGRÉGER : `yes` = la somme des scores des chemins « oui », `no` = celle des « non » ; les chemins triés par score décroissant ;
///      le verdict : `Unknown` si les deux sont nuls, `Yes` si `yes ≥ 1,5 × no`, `No` si `no ≥ 1,5 × yes`, sinon `Unknown` (1,5 est
///      une première valeur : l'étape 8 la calibre) ; rend `Answer`.
pub fn fill<R: Read + ?Sized>(memory: &R, question: &Skeleton, cursors: &Cursors) -> Answer {
    const MAX_COMBINATIONS: usize = 256;
    const MAX_CLIMB: usize = 3;
    const VERDICT_RATIO: Score = 1.5; // une première valeur : l'étape 8 la calibre
    let layout = memory.layout();
    let head_node_id = question.head(&layout).unwrap_or(0);
    let offices = memory.office_table();
    let (forbidden_negation, hyper_role_node_ids) = (&offices.negation, &offices.hyperonym);
    let mut paths: Vec<Path> = Vec::new();
    let hit_score = |hit_node_ids: &[NodeId]| -> Score {
        hit_node_ids.iter().map(|&hit_node_id| memory.compound_count(hit_node_id).unwrap_or(0) as Score).sum()
    };

    // 2. LECTURE : la question telle quelle (les niés exclus), puis le négatif direct
    let exact_hits = memory.matching(&constraints_of(question), forbidden_negation);
    if !exact_hits.is_empty() {
        paths.push(Path {
            edges: exact_hits.iter().map(|&hit_node_id| (hit_node_id, KIND, head_node_id)).collect(),
            score: hit_score(&exact_hits),
            polarity: true,
        });
    }
    let mut negated_edges: Vec<(NodeId, NodeId, NodeId)> = Vec::new();
    for &(negation_role_node_id, negation_value_node_id) in forbidden_negation.iter() {
        let mut negated_keys = question.0.clone();
        negated_keys.push(Key::new(layout.families.structure, negation_role_node_id, negation_value_node_id));
        negated_keys.sort_unstable();
        for hit_node_id in memory.matching(&constraints_of(&Skeleton(negated_keys)), &[]) {
            if !negated_edges.iter().any(|&(known_node_id, _, _)| known_node_id == hit_node_id) {
                negated_edges.push((hit_node_id, negation_role_node_id, negation_value_node_id));
            }
        }
    }
    if !negated_edges.is_empty() {
        let negated_hits: Vec<NodeId> = negated_edges.iter().map(|&(hit_node_id, _, _)| hit_node_id).collect();
        paths.push(Path { edges: negated_edges, score: hit_score(&negated_hits), polarity: false });
    }

    // 3. LATÉRAL : une partie remplacée par un semblable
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
            let hits = memory.matching(&constraints_of(&substitute(similar_node_id)), forbidden_negation);
            if hits.is_empty() {
                continue;
            }
            let motif = [SIMILAIRE, role_node_id];
            let score = series(similarity * 1000.0, hit_score(&hits)) * memory.motif_confidence(&motif, Some(head_node_id));
            paths.push(Path {
                edges: vec![(part_node_id, SIMILAIRE, similar_node_id), (hits[0], KIND, head_node_id)],
                score,
                polarity: true,
            });
        }
    }

    // 4. MONTÉE : chaque partie remplacée par un ancêtre is_a
    let chains: Vec<Vec<ChainLink>> = parts
        .iter()
        .map(|&(_, part_node_id)| {
            let mut chain: Vec<ChainLink> = vec![(part_node_id, Score::INFINITY, Vec::new())];
            let mut frontier: Vec<ChainLink> = chain.clone();
            for _ in 0..MAX_CLIMB {
                let mut next_frontier: Vec<ChainLink> = Vec::new();
                for (node_id, score, edges) in &frontier {
                    for (hyper_role_node_id, parent_node_id, count) in parents(memory, hyper_role_node_ids, *node_id) {
                        if chain.iter().any(|(known_node_id, _, _)| *known_node_id == parent_node_id) {
                            continue;
                        }
                        let mut parent_edges = edges.clone();
                        parent_edges.push((*node_id, hyper_role_node_id, parent_node_id));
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
    let mut combinations: Vec<Vec<usize>> = vec![Vec::new()];
    for chain in &chains {
        let mut next_combinations = Vec::new();
        for combination in &combinations {
            for level_index in 0..chain.len() {
                let mut extended = combination.clone();
                extended.push(level_index);
                next_combinations.push(extended);
            }
        }
        combinations = next_combinations;
        combinations.truncate(MAX_COMBINATIONS);
    }
    for combination in combinations.into_iter().filter(|combination| combination.iter().any(|&level_index| level_index > 0)) {
        let generalized_parts: Vec<(NodeId, NodeId)> = parts
            .iter()
            .enumerate()
            .map(|(part_index, &(role_node_id, _))| (role_node_id, chains[part_index][combination[part_index]].0))
            .collect();
        let generalized_skeleton = Skeleton::canonical(&layout, head_node_id, &generalized_parts);
        let hits = memory.matching(&constraints_of(&generalized_skeleton), forbidden_negation);
        if hits.is_empty() {
            continue;
        }
        // une exception plus proche coupe : une partie →exception→ le schéma trouvé
        let cut = parts.iter().any(|&(_, part_node_id)| {
            memory.derived(part_node_id, EXCEPTION).iter().any(|&(schema_node_id, _)| hits.contains(&schema_node_id))
        });
        if cut {
            continue;
        }
        let mut edges: Vec<(NodeId, NodeId, NodeId)> = Vec::new();
        let mut climb_score = Score::INFINITY;
        for (part_index, &level_index) in combination.iter().enumerate() {
            let (_, level_score, level_edges) = &chains[part_index][level_index];
            edges.extend(level_edges.iter().cloned());
            if level_index > 0 {
                climb_score = series(climb_score, *level_score);
            }
        }
        edges.push((hits[0], KIND, head_node_id));
        let motif = [hyper_role_node_ids.first().copied().unwrap_or(0), KIND];
        paths.push(Path {
            edges,
            score: series(climb_score, hit_score(&hits)) * memory.motif_confidence(&motif, Some(head_node_id)),
            polarity: true,
        });
    }

    // 5. AGRÉGER
    let yes: Score = paths.iter().filter(|path| path.polarity).map(|path| path.score).sum();
    let no: Score = paths.iter().filter(|path| !path.polarity).map(|path| path.score).sum();
    paths.sort_by(|left, right| right.score.total_cmp(&left.score));
    let verdict = if yes == 0.0 && no == 0.0 {
        Verdict::Unknown
    } else if yes >= no * VERDICT_RATIO {
        Verdict::Yes
    } else if no >= yes * VERDICT_RATIO {
        Verdict::No
    } else {
        Verdict::Unknown
    };
    Answer { verdict, paths, yes, no }
}

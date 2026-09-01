//! Le graphe en entiers — et le gardien de SES invariants.
//!
//! `Memory` refuse lui-même ce qui viole le graphe : lien réflexif, poids négatif
//! (`MemoryError`, fusionnée dans `TakalayaError` par `#[from]`). Aucune chaîne ici :
//! les noms vivent dans `Symbols`, la traduction dans la façade `Takalaya` (lib.rs).
//!
//! À écrire en suivant `../roadmap/01-noyau.md` (pas 2 à 5).

use std::collections::{HashMap, HashSet};
use thiserror::Error;

type NodeId = u32;
type Depth = u32;
type Count = u32;
type PMI = f32;

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]
    Reflexive,
    #[error("noeud inexistant")]
    NENode,
}
struct Edge {
    pub node: NodeId,
    pub depth: Depth,
    pub count: Count,
    pub pmi: PMI,
}

#[derive(Default)]
struct Node {
    outbound: HashMap<NodeId, Edge>,
    inbound: HashSet<NodeId>,
    count: Count,
}

#[derive(Default)]
struct Memory {
    nodes: HashMap<NodeId, Node>,
    update_count: Count,
}

impl Memory {
    pub fn new() -> Memory {
        Memory::default()
    }

    fn validate_source_target(source: NodeId, target: NodeId) -> Result<(), MemoryError> {
        if source == target {
            return Err(MemoryError::Reflexive);
        }
        Ok(())
    }

    pub fn set(
        &mut self,
        s_node: NodeId,
        t_node: NodeId,
        count: Count,
    ) -> Result<(), MemoryError> {
        Self::validate_source_target(s_node, t_node)?;
        self.nodes.entry(s_node).or_default().outbound.insert(
            t_node,
            Edge {
                node: t_node,
                depth: 1,
                count,
                pmi: 0.0,
            },
        );
        self.nodes.entry(t_node).or_default().inbound.insert(s_node);
        self.nodes.entry(s_node).or_default().count += count;
        self.nodes.entry(t_node).or_default().count += count;
        Ok(())
    }

    pub fn accumulate(
        &mut self,
        s_node: NodeId,
        t_node: NodeId,
        count: Count
    ) -> Result<(), MemoryError> {
        Self::validate_source_target(s_node, t_node)?;
        let actual_weight = self
            .nodes
            .get(&s_node)
            .and_then(|n| n.outbound.get(&t_node))
            .map(|e| e.count)
            .unwrap_or(0);
        self.set(s_node, t_node, actual_weight + count)
    }

    pub fn update_pmi(&mut self, s_node_id: NodeId, t_node_id: NodeId) -> Result<(), MemoryError> {
        let Some(s_node) = self.nodes.get(&s_node_id) else { return Err(MemoryError::NENode) };
        let Some(edge) = s_node.outbound.get(&t_node_id) else {return Err(MemoryError::NENode)};
        edge.pmi = 
        Ok(())
    }


    pub fn global_pmi_update(&mut self) -> Result<(), MemoryError> {

    }


    
    pub fn weight(&self, source: NodeId, target: NodeId) -> Option<Score> {
        self.nodes
            .get(&source)?
            .outbound
            .get(&target)
            .map(|e| e.score)
    }

    pub fn links(&self, source: NodeId) -> Vec<(NodeId, Score)> {
        match self.nodes.get(&source) {
            Some(n) => n.outbound.values().map(|e| (e.node, e.score)).collect(),
            None => Vec::new(),
        }
    }

    pub fn link_count(&self) -> usize {
        self.nodes.values().map(|n| n.outbound.len()).sum()
    }

    pub fn closest(&self, source: NodeId) -> Vec<(NodeId, Score)> {
        let Some(s_node) = self.nodes.get(&source) else { return Vec::new() };
        let outbound : Vec<(u32, f32)> = s_node.outbound.values().map(|e| (e.node, e.score)).collect();
        let mut closest = Vec::new();
        for (i_node_id, i_score) in outbound.iter() {
            let Some(i_node) = self.nodes.get(i_node_id) else {return Vec::new() };
            let Some(c_edge) = i_node.outbound.get(&source) else {return Vec::new()};
            closest.push((*i_node_id, i_score * c_edge.score));
        }
        closest
    }

    pub fn closest_corrected(&self, source: NodeId) -> Vec<(NodeId, Score)> {
        let Some(s_node) = self.nodes.get(&source) else { return Vec::new() };
        let mut scores: HashMap<NodeId, Score> = HashMap::new();
        for edge_sv in s_node.outbound.values() {
            if edge_sv.score <= 0.0 {
                continue; // un lien à 0 ne contribue rien (1/0 n'a pas de sens)
            }
            // les voisins communs : qui d'autre pointe vers ce voisin-là ?
            for &candidate in &self.nodes[&edge_sv.node].inbound {
                if candidate == source {
                    continue;
                }
                let w_cv = self.nodes[&candidate].outbound[&edge_sv.node].score;
                if w_cv <= 0.0 {
                    continue;
                }
                // série (harmonique) sur le chemin source → voisin ← candidat,
                // parallèle (somme) entre voisins communs — via l'accumulateur
                *scores.entry(candidate).or_insert(0.0) +=
                    1.0 / (1.0 / edge_sv.score + 1.0 / w_cv);
            }
        }
        scores.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_writes_both_directions_and_validates() {
        let mut m = Memory::new();
        assert_eq!(m.set(0, 0, 1.0), Err(MemoryError::Reflexive));
        assert_eq!(m.set(0, 1, -1.0), Err(MemoryError::NegativeWeight));
        m.set(0, 1, 2.0).unwrap();
        m.set(0, 1, 5.0).unwrap(); // écrase
        assert_eq!(m.weight(0, 1), Some(5.0)); // ← passera au pas 4
    }

    #[test]
    fn accumulate_adds_up() {
        let mut m = Memory::new();
        m.accumulate(0, 1, 2.0).unwrap();
        m.accumulate(0, 1, 3.0).unwrap();
        assert_eq!(m.weight(0, 1), Some(5.0));
        assert_eq!(m.weight(1, 0), None); // dirigé (D11)
        assert_eq!(m.link_count(), 1);
    }

    #[test]
    fn closest_is_harmonic() {
        let mut m = Memory::new(); // 0=math 1=science 2=calcul 3=physique
        m.accumulate(0, 1, 2.0).unwrap();
        m.accumulate(0, 2, 3.0).unwrap();
        m.accumulate(3, 1, 4.0).unwrap();
        m.accumulate(3, 2, 1.0).unwrap();
        let close = m.closest_corrected(0);
        assert_eq!(close.len(), 1); // physique, une seule fois — pas une entrée par voisin commun
        assert_eq!(close[0].0, 3);
        assert!((close[0].1 - (4.0 / 3.0 + 0.75)).abs() < 1e-5); // 1,333 + 0,75 = 2,083
    }
}

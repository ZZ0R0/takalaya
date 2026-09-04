//! Le graphe en entiers — et le gardien de SES invariants.
//!
//! `Memory` refuse lui-même ce qui viole le graphe : lien réflexif, nœud inexistant
//! (`MemoryError`, fusionnée dans `TakalayaError` par `#[from]`). Le poids est un
//! compte `u32` (D38) — le négatif et NaN sont impossibles par le type. Aucune chaîne ici :
//! les noms vivent dans `Symbols`, la traduction dans la façade `Takalaya` (lib.rs).
//!
//! À écrire en suivant `../roadmap/01-noyau.md` (pas 2 à 5).

use crate::{ALPHA, Count, Depth, NodeId, PMI};
// D41 : FxHashMap — hachage rapide pour nos clés entières (SipHash 87 ns → Fx 23 ns par get).
// Pas de résistance aux clés hostiles, sans objet : les clés sont nos ids.
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use rkyv::{Archive, Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]
    Reflexive,
    #[error("noeud inexistant")]
    NENode,
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Edge {
    pub node: NodeId,
    pub depth: Depth,
    pub count: Count,
    pub pmi: PMI,
}

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node {
    outbound: HashMap<NodeId, Edge>,
    inbound: HashSet<NodeId>,
    outbound_count: Count,
    inbound_count: Count,
}

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Memory {
    nodes: HashMap<NodeId, Node>,
    total_count: Count,
    update_count: Count,
}

impl Memory {
    pub fn new() -> Memory {
        Memory::default()
    }

    fn validate_source_target(
        source_node_id: NodeId,
        target_node_id: NodeId,
    ) -> Result<(), MemoryError> {
        if source_node_id == target_node_id {
            return Err(MemoryError::Reflexive);
        }
        Ok(())
    }

    pub fn set(
        &mut self,
        source_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), MemoryError> {
        Self::validate_source_target(source_node_id, target_node_id)?;
        // l'ancien compte de l'arête écrasée (0 si neuve) — sans lui, chaque écrasement
        // et chaque accumulate (qui passe la SOMME à set) double-comptait les marges
        let previous_count = self
            .nodes
            .get(&source_node_id)
            .and_then(|n| n.outbound.get(&target_node_id))
            .map(|e| e.count)
            .unwrap_or(0);
        self.nodes
            .entry(source_node_id)
            .or_default()
            .outbound
            .insert(
                target_node_id,
                Edge {
                    node: target_node_id,
                    depth: 1,
                    count,
                    pmi: 0.0,
                },
            );
        self.nodes
            .entry(target_node_id)
            .or_default()
            .inbound
            .insert(source_node_id);
        // += nouveau puis −= ancien : le compteur contient déjà `ancien`, pas de passage sous zéro
        let s = self.nodes.entry(source_node_id).or_default();
        s.outbound_count += count;
        s.outbound_count -= previous_count;
        let t = self.nodes.entry(target_node_id).or_default();
        t.inbound_count += count;
        t.inbound_count -= previous_count;
        Ok(())
    }

    pub fn accumulate(
        &mut self,
        source_node_id: NodeId,
        target_node_id: NodeId,
        count: Count,
    ) -> Result<(), MemoryError> {
        Self::validate_source_target(source_node_id, target_node_id)?;
        let actual_weight = self
            .nodes
            .get(&source_node_id)
            .and_then(|n| n.outbound.get(&target_node_id))
            .map(|e| e.count)
            .unwrap_or(0);
        self.set(source_node_id, target_node_id, actual_weight + count)
    }

    /// La formule du cours 09 §5, avec ses gardes — f64 dedans, f32 au rangement.
    fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI {
        if count == 0 || m_source == 0 || m_target == 0 || z_alpha <= 0.0 {
            return 0.0;
        }
        let v = (count as f64).ln() + z_alpha.ln()
            - (m_source as f64).ln()
            - ALPHA * (m_target as f64).ln();
        v.max(0.0) as PMI
    }

    pub fn update_pmi(
        &mut self,
        source_node_id: NodeId,
        target_node_id: NodeId,
    ) -> Result<(), MemoryError> {
        // 1) Les LECTURES d'abord — on copie des nombres, on ne garde aucun emprunt.
        let s_node = self.nodes.get(&source_node_id).ok_or(MemoryError::NENode)?;
        let count = s_node
            .outbound
            .get(&target_node_id)
            .ok_or(MemoryError::NENode)?
            .count;
        let m_source = s_node.outbound_count as u64 + s_node.inbound_count as u64;
        let t_node = self.nodes.get(&target_node_id).ok_or(MemoryError::NENode)?;
        let m_target = t_node.outbound_count as u64 + t_node.inbound_count as u64;
        // Z_α = Σ m(x)^0,75 (cours 09 §6) — calculé sur place tant que Memory ne porte
        // pas de z_alpha entretenu ; global_pmi_update en fera la version cachée.
        let z_alpha: f64 = self
            .nodes
            .values()
            .map(|n| (n.outbound_count as f64 + n.inbound_count as f64).powf(ALPHA))
            .sum();

        // 2) Le calcul — la formule partagée avec global_pmi_update.
        let pmi = Self::pmi_value(count, m_source, m_target, z_alpha);

        // 3) L'ÉCRITURE — l'emprunt exclusif, une fois les lectures terminées.
        self.nodes
            .get_mut(&source_node_id)
            .ok_or(MemoryError::NENode)?
            .outbound
            .get_mut(&target_node_id)
            .ok_or(MemoryError::NENode)?
            .pmi = pmi;
        Ok(())
    }

    /// Le « sommeil » (cours 09 §6) : recompte les marges exactes depuis les arêtes,
    /// remet les compteurs des nœuds à la vérité (efface toute dérive), puis remplit
    /// chaque Edge.pmi. Deux passes, O(arêtes) — jamais Z_α recalculé par arête.
    /// Rien ne peut échouer ici : pas de Result.
    pub fn global_pmi_update(&mut self) {
        // Passe 1 — les sommes exactes par sens, recomptées depuis les arêtes
        // (indépendantes des compteurs cachés, qu'elles vont réparer).
        let mut out_sums: HashMap<NodeId, u64> = HashMap::default();
        let mut in_sums: HashMap<NodeId, u64> = HashMap::default();
        for (source_node_id, node) in &self.nodes {
            for edge in node.outbound.values() {
                *out_sums.entry(*source_node_id).or_insert(0) += edge.count as u64;
                *in_sums.entry(edge.node).or_insert(0) += edge.count as u64;
            }
        }
        // La marge (monde A) = sortant + entrant ; Z_α = Σ m(x)^0,75 — UNE fois.
        let margin = |id: &NodeId| -> u64 {
            out_sums.get(id).copied().unwrap_or(0) + in_sums.get(id).copied().unwrap_or(0)
        };
        let z_alpha: f64 = self
            .nodes
            .keys()
            .map(|id| (margin(id) as f64).powf(ALPHA))
            .sum();

        // Passe 2 — réécrire les compteurs exacts et remplir chaque Edge.pmi.
        // (out_sums/in_sums/z_alpha sont des locales : aucun conflit d'emprunt.)
        let margins: HashMap<NodeId, u64> = self.nodes.keys().map(|id| (*id, margin(id))).collect();
        for (source_node_id, node) in self.nodes.iter_mut() {
            node.outbound_count = out_sums.get(source_node_id).copied().unwrap_or(0) as Count;
            node.inbound_count = in_sums.get(source_node_id).copied().unwrap_or(0) as Count;
            let m_source = margins[source_node_id];
            for edge in node.outbound.values_mut() {
                edge.pmi = Self::pmi_value(edge.count, m_source, margins[&edge.node], z_alpha);
            }
        }
    }

    /// Le COMPTE stocké du lien (D20/D38) — ce que le contrat appelle « weight ».
    pub fn weight(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.nodes
            .get(&source_node_id)?
            .outbound
            .get(&target_node_id)
            .map(|e| e.count)
    }

    /// Le PMI en cache du lien (D38.5) — 0.0 tant que update_pmi/global_pmi_update
    /// n'ont pas tourné. Lecture dédiée : le compte et le PMI sont deux objets.
    pub fn pmi(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
        self.nodes
            .get(&source_node_id)?
            .outbound
            .get(&target_node_id)
            .map(|e| e.pmi)
    }

    pub fn links(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
        match self.nodes.get(&source_node_id) {
            Some(n) => n.outbound.values().map(|e| (e.node, e.count)).collect(),
            None => Vec::new(),
        }
    }

    pub fn global_links_count(&self) -> usize {
        self.nodes.values().map(|n| n.outbound.len()).sum()
    }

    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let Some(s_node) = self.nodes.get(&source_node_id) else {
            return Vec::new();
        };
        let mut scores: HashMap<NodeId, f32> = HashMap::default();
        for edge_sv in s_node.outbound.values() {
            if edge_sv.count == 0 {
                continue; // un lien à 0 ne contribue rien (1/0 n'a pas de sens)
            }
            // les voisins communs : qui d'autre pointe vers ce voisin-là ?
            for &candidate in &self.nodes[&edge_sv.node].inbound {
                if candidate == source_node_id {
                    continue;
                }
                let w_cv = self.nodes[&candidate].outbound[&edge_sv.node].count;
                if w_cv == 0 {
                    continue;
                }
                // série (harmonique) sur le chemin source → voisin ← candidat,
                // parallèle (somme) entre voisins communs — via l'accumulateur.
                // c'est ICI que l'entier devient flottant : le score est du calculé
                *scores.entry(candidate).or_insert(0.0) +=
                    1.0 / (1.0 / edge_sv.count as f32 + 1.0 / w_cv as f32);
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
        assert_eq!(m.set(0, 0, 1), Err(MemoryError::Reflexive));
        m.set(0, 1, 2).unwrap();
        m.set(0, 1, 5).unwrap(); // écrase
        assert_eq!(m.weight(0, 1), Some(5));
    }

    #[test]
    fn accumulate_adds_up() {
        let mut m = Memory::new();
        m.accumulate(0, 1, 2).unwrap();
        m.accumulate(0, 1, 3).unwrap();
        assert_eq!(m.weight(0, 1), Some(5));
        assert_eq!(m.weight(1, 0), None); // dirigé (D11)
        assert_eq!(m.global_links_count(), 1);
    }

    #[test]
    fn closest_is_harmonic() {
        let mut m = Memory::new(); // 0=math 1=science 2=calcul 3=physique
        m.accumulate(0, 1, 2).unwrap();
        m.accumulate(0, 2, 3).unwrap();
        m.accumulate(3, 1, 4).unwrap();
        m.accumulate(3, 2, 1).unwrap();
        let close = m.closests(0);
        assert_eq!(close.len(), 1); // physique, une seule fois — pas une entrée par voisin commun
        assert_eq!(close[0].0, 3);
        assert!((close[0].1 - (4.0 / 3.0 + 0.75)).abs() < 1e-5); // 1,333 + 0,75 = 2,083
    }
}

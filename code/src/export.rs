//! L'export (étape 9) : un sous-graphe et une trace en JSON pour un outil externe ; la Snapshot
//! plate, triée, DÉTERMINISTE, pour le diff et l'archivage (D18 bis A : `save` reste le fichier de travail).
use crate::memory::Families;
use crate::reserved::KIND;
use crate::walk::Frontier;
use crate::{Count, NodeId, Takalaya, TakalayaError};
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::{FxHashMap, FxHashSet};
use std::path::Path;

pub struct Subgraph {
    pub nodes: Vec<(NodeId, String)>,
    pub edges: Vec<(NodeId, String, NodeId, Count)>,
}

fn json_string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

impl Takalaya {
    /// Le voisinage à `hops` sauts, borné par `max_nodes` (arrêt strict : un hub ferait exploser l'export).
    pub fn neighborhood(&self, start_node_id: NodeId, hops: usize, max_nodes: usize) -> Subgraph {
        let mut nodes: Vec<(NodeId, String)> = Vec::new();
        let mut visited: FxHashSet<NodeId> = FxHashSet::default();
        let mut edges = Vec::new();
        if !self.memory.exists(start_node_id) { return Subgraph { nodes, edges } }
        let mut frontier = vec![start_node_id];
        visited.insert(start_node_id);
        nodes.push((start_node_id, self.render(start_node_id)));
        for _ in 0..hops {
            let mut next_frontier = Vec::new();
            for &node_id in &frontier {
                for (role_node_id, target_node_id, count) in self.memory.links_typed(node_id, self.families().stats) {
                    if !visited.contains(&target_node_id) {
                        if nodes.len() >= max_nodes {
                            break;
                        }
                        visited.insert(target_node_id);
                        nodes.push((target_node_id, self.render(target_node_id)));
                        next_frontier.push(target_node_id);
                    }
                    if visited.contains(&target_node_id) {
                        edges.push((node_id, self.render(role_node_id), target_node_id, count));
                    }
                }
            }
            frontier = next_frontier;
            if nodes.len() >= max_nodes {
                break;
            }
        }
        Subgraph { nodes, edges }
    }
    pub fn to_json(&self, subgraph: &Subgraph) -> String {
        let node_entries: Vec<String> = subgraph.nodes.iter().map(|(node_id, name)| format!("{{\"id\":{node_id},\"name\":{}}}", json_string(name))).collect();
        let edge_entries: Vec<String> = subgraph.edges.iter()
            .map(|(source_node_id, role_name, target_node_id, count)| format!("{{\"source\":{source_node_id},\"role\":{},\"target\":{target_node_id},\"count\":{count}}}", json_string(role_name))).collect();
        format!("{{\"nodes\":[{}],\"edges\":[{}]}}", node_entries.join(","), edge_entries.join(","))
    }
    /// La trace d'un parcours : les pas ordonnés, le motif, le score — le raisonnement, pas un sous-graphe.
    pub fn trace_to_json(&self, frontier: &Frontier, node_id: NodeId) -> String {
        let steps = crate::walk::trace_roles(&self.memory, frontier, node_id);
        let path = crate::walk::trace(frontier, node_id);
        let partial = frontier.partials.iter().find(|partial| partial.node == node_id);
        let step_entries: Vec<String> = path.iter().enumerate()
            .map(|(index, &step_node_id)| format!("{{\"order\":{},\"id\":{step_node_id},\"name\":{}}}", index + 1, json_string(&self.render(step_node_id)))).collect();
        let edge_entries: Vec<String> = steps.iter()
            .map(|(from_node_id, role_node_id, to_node_id)| format!("{{\"from\":{from_node_id},\"role\":{},\"to\":{to_node_id}}}", json_string(&self.render(*role_node_id)))).collect();
        let motif_entries: Vec<String> = partial.map(|partial| partial.motif.iter().map(|&role_node_id| json_string(&self.render(role_node_id))).collect()).unwrap_or_default();
        format!("{{\"steps\":[{}],\"edges\":[{}],\"motif\":[{}],\"score\":{}}}", step_entries.join(","), edge_entries.join(","), motif_entries.join(","), partial.map(|partial| partial.score).unwrap_or(0.0))
    }
}

/// Une étiquette exportée : (langue, chaîne, ce qu'elle dénote : (id, compte)…).
pub type SnapshotLabel = (u16, String, Vec<(u32, u32)>);

/// La Snapshot : plate, sans pmi/confiance/miroirs — deux exports des mêmes données = les mêmes octets.
#[derive(Archive, Serialize, Deserialize)]
pub struct Snapshot {
    pub langs: Vec<String>,
    pub text_lang: String, // la langue des textes : l'import reconstruit la base avec elle
    pub families: Families, // les familles de la base (D58) : l'import reconstruit la base avec elles
    pub labels: Vec<SnapshotLabel>, // triées par (langue, chaîne)
    pub heads: Vec<(u32, u32, u32)>, // (composé, tête, compte) — par composé croissant
    pub parts: Vec<(u32, u32, u32)>, // (composé, rôle, partie) — triées
    pub edges: Vec<(u8, u32, u32, u32, u32)>, // (famille, source, rôle, cible, compte) — triées
    pub numbers: Vec<(u32, f64)>,
}

impl Takalaya {
    pub fn snapshot(&self) -> Snapshot {
        let mut labels: Vec<SnapshotLabel> = Vec::new();
        for (lang_index, language) in self.symbols.langs.iter().enumerate() {
            for label in &language.labels {
                labels.push((lang_index as u16, label.text.to_string(), label.denotes.clone()));
            }
        }
        labels.sort();
        let mut heads = Vec::new();
        let mut parts = Vec::new();
        let mut edges = Vec::new();
        let families = self.families();
        for node_id in self.memory.ids() {
            for (key, edge) in self.memory.out(node_id).unwrap().iter() {
                let (family, role_node_id, target_node_id) = (key.family(), key.role(), key.node);
                if family == families.structure && role_node_id == KIND {
                    heads.push((node_id, target_node_id, edge.count)); // (composé, tête, compte)
                } else if family == families.structure {
                    parts.push((node_id, role_node_id, target_node_id)); // (composé, rôle, partie)
                } else {
                    edges.push((family, node_id, role_node_id, target_node_id, edge.count)); // toute autre, libres comprises
                }
            }
        }
        heads.sort();
        parts.sort();
        edges.sort();
        let mut numbers: Vec<(u32, f64)> = self.memory.ids().into_iter().filter_map(|node_id| self.memory.numeric(node_id).map(|value| (node_id, value))).collect();
        numbers.sort_by_key(|left| left.0);
        Snapshot { langs: self.symbols.langs.iter().map(|language| language.name.clone()).collect(), text_lang: self.text_lang().to_string(), families, labels, heads, parts, edges, numbers }
    }
    pub fn export_snapshot(&self, path: &Path) -> Result<(), TakalayaError> {
        let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&self.snapshot()).map_err(|error| TakalayaError::Corrupt(error.to_string()))?;
        std::fs::write(path, &bytes).map_err(|error| TakalayaError::Io(error.to_string()))
    }
    /// Rejouer une Snapshot par l'API : les couches revalident ; les ids sont RECRÉÉS (pas conservés).
    pub fn import_snapshot(path: &Path) -> Result<Takalaya, TakalayaError> {
        let raw_bytes = std::fs::read(path).map_err(|error| TakalayaError::Io(error.to_string()))?;
        let mut aligned_bytes = rkyv::util::AlignedVec::<16>::new();
        aligned_bytes.extend_from_slice(&raw_bytes);
        let snapshot = rkyv::from_bytes::<Snapshot, rkyv::rancor::Error>(&aligned_bytes).map_err(|error| TakalayaError::Corrupt(error.to_string()))?;
        let mut takalaya = Takalaya::new(&snapshot.text_lang, snapshot.families);
        let mut id_map: FxHashMap<u32, u32> = FxHashMap::default(); // ancien id → nouvel id
        for reserved_node_id in 1..=crate::reserved::RESERVED_COUNT {
            id_map.insert(reserved_node_id, reserved_node_id);
        }
        // 1. les notions atomiques, par leur première étiquette
        for (lang_index, text, denotes) in &snapshot.labels {
            let lang_id = takalaya.symbols.lang_id_or_create(&snapshot.langs[*lang_index as usize]);
            for (old_node_id, count) in denotes {
                if let Some(&new_node_id) = id_map.get(old_node_id) {
                    match takalaya.symbols.label_of(lang_id, text) {
                        Some(label_id) => takalaya.symbols.denote(lang_id, label_id, new_node_id, *count),
                        None => { takalaya.symbols.bind(lang_id, text, new_node_id)?; }
                    }
                    continue;
                }
                let new_node_id = match takalaya.symbols.id_in(lang_id, text) {
                    Some(existing_node_id) => existing_node_id,
                    None => {
                        let new_node_id = takalaya.ids.next();
                        takalaya.memory.touch(new_node_id);
                        takalaya.symbols.bind(lang_id, text, new_node_id)?;
                        takalaya.declare(new_node_id, crate::reserved::NOTION)?;
                        new_node_id
                    }
                };
                id_map.insert(*old_node_id, new_node_id);
            }
        }
        for (old_node_id, value) in &snapshot.numbers {
            if let Some(&new_node_id) = id_map.get(old_node_id) {
                takalaya.memory.set_numeric(new_node_id, *value);
            }
        }
        // 2. les composés, par id croissant (les parties avant les contenants)
        for (old_compound_node_id, old_head_node_id, count) in &snapshot.heads {
            let part_node_ids: Vec<(u32, u32)> = snapshot.parts.iter()
                .filter(|(compound_node_id, _, _)| compound_node_id == old_compound_node_id)
                .map(|(_, role_node_id, part_node_id)| (id_map[role_node_id], id_map[part_node_id])).collect();
            let (new_compound_node_id, _) = takalaya.compound(id_map[old_head_node_id], &part_node_ids, *count)?;
            id_map.insert(*old_compound_node_id, new_compound_node_id);
        }
        // 3. les autres arêtes : une nature se déclare ; toute autre (comptée, dérivée, libre) reçoit ce qui lui manque
        for (family, old_source_node_id, old_role_node_id, old_target_node_id, count) in &snapshot.edges {
            let (source_node_id, role_node_id, target_node_id) = (id_map[old_source_node_id], id_map[old_role_node_id], id_map[old_target_node_id]);
            if *family == snapshot.families.nature {
                if !takalaya.has_nature(source_node_id, target_node_id) {
                    takalaya.declare(source_node_id, target_node_id)?;
                }
            } else {
                let existing_count = takalaya.memory.weight(source_node_id, *family, role_node_id, target_node_id).unwrap_or(0);
                if existing_count < *count {
                    takalaya.memory.link(source_node_id, *family, role_node_id, target_node_id, count - existing_count)?;
                }
            }
        }
        Ok(takalaya)
    }
}
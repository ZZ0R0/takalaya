//! Un nœud = deux tables et sa marge ; la base est dense, un calque est creux (D52.1, D54, D57).
use super::adj::{Adj, Edge, Frozen};
use crate::{Count, NodeId};
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;

#[derive(Clone, Default, Archive, Serialize, Deserialize)]
pub struct Node {
    /// La table sortante : (clé, compte + PMI). Gelée à la sauvegarde (D92) : un tableau trié sur le disque.
    #[rkyv(with = Frozen)]
    pub(crate) out: Adj<Edge>,
    /// La table entrante, le miroir : (clé, compte) — le PMI d'un miroir n'est lu par personne (D57).
    #[rkyv(with = Frozen)]
    pub(crate) r#in: Adj<Count>,
    /// La marge : Σ des comptes sortants + entrants de la famille statistique (`families.stats` du `Layout`), entretenue par
    /// `link` / `set` quand c'est cette famille qu'on écrit (D53, D57). C'est le `m(x)` du PMI.
    pub(crate) margin: u64,
}

/// La base est DENSE (ids 1, 2, 3… → un Vec indexé par id) ; un calque (étape 8) est CREUX.
#[derive(Clone, Archive, Serialize, Deserialize)]
pub enum NodeStore {
    Dense(Vec<Node>),
    Sparse(#[rkyv(with = crate::sorted::Sorted)] FxHashMap<NodeId, Node>),
}

impl Default for NodeStore {
    fn default() -> Self {
        NodeStore::Dense(Vec::new())
    }
}

impl NodeStore {
    /// PIÈGE : l'id 0 n'existe pas — la case 0 du Vec est un trou, pas un nœud.
    pub fn get(&self, node_id: NodeId) -> Option<&Node> {
        if node_id == 0 {
            return None;
        }
        match self {
            NodeStore::Dense(nodes) => nodes.get(node_id as usize),
            NodeStore::Sparse(nodes) => nodes.get(&node_id),
        }
    }
    pub fn get_mut(&mut self, node_id: NodeId) -> Option<&mut Node> {
        if node_id == 0 {
            return None;
        }
        match self {
            NodeStore::Dense(nodes) => nodes.get_mut(node_id as usize),
            NodeStore::Sparse(nodes) => nodes.get_mut(&node_id),
        }
    }
    pub fn contains(&self, node_id: NodeId) -> bool {
        self.get(node_id).is_some()
    }
    /// Crée le nœud (vide) s'il n'existe pas.
    pub fn touch(&mut self, node_id: NodeId) {
        match self {
            NodeStore::Dense(nodes) => {
                if nodes.len() <= node_id as usize {
                    nodes.resize_with(node_id as usize + 1, Node::default)
                }
            }
            NodeStore::Sparse(nodes) => {
                nodes.entry(node_id).or_default();
            }
        }
    }
    /// dense_len — Ce qu'elle fait : la longueur du tableau d'un magasin dense (le plus grand id + 1), rien pour un magasin creux : la
    /// taille d'un tableau indexé par id qui couvre tous les nœuds (`closests_top`).
    pub fn dense_len(&self) -> Option<usize> {
        match self {
            NodeStore::Dense(nodes) => Some(nodes.len()),
            NodeStore::Sparse(_) => None,
        }
    }
    /// Les ids existants (Dense : 1..len ; l'id 0 n'existe jamais).
    pub fn ids(&self) -> Box<dyn Iterator<Item = NodeId> + '_> {
        match self {
            NodeStore::Dense(nodes) => Box::new(1..nodes.len() as NodeId),
            NodeStore::Sparse(nodes) => Box::new(nodes.keys().copied()),
        }
    }
}

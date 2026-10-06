//! Aides de test, étape 9 : le voisinage, par le nom du nœud de départ.
#![allow(dead_code)]
use takalaya::export::Subgraph;
use takalaya::Takalaya;

pub trait Export {
    /// Le voisinage d'un mot ; un mot inconnu donne un sous-graphe vide (l'id 0 n'existe jamais).
    fn neighborhood_s(&self, word: &str, hops: usize, max_nodes: usize) -> Subgraph;
}

impl Export for Takalaya {
    fn neighborhood_s(&self, word: &str, hops: usize, max_nodes: usize) -> Subgraph {
        self.neighborhood(self.id(word).unwrap_or(0), hops, max_nodes)
    }
}

//! Aides de test, étape 3 : les détours et le premier plan, par les noms.
#![allow(dead_code)]
use takalaya::{NodeId, Takalaya};

pub trait Reification {
    /// Les détours d'un composé : (nom du rôle, rendu de la partie).
    fn detours_s(&self, compound: NodeId) -> Vec<(&str, String)>;
    fn top_level_s(&self, verb: &str) -> Vec<NodeId>;
}

impl Reification for Takalaya {
    fn detours_s(&self, compound: NodeId) -> Vec<(&str, String)> {
        self.detours(compound).into_iter().map(|(role, part)| (self.name(role).unwrap_or("?"), self.render(part))).collect()
    }
    fn top_level_s(&self, verb: &str) -> Vec<NodeId> {
        self.id(verb).map(|verb| self.top_level(verb)).unwrap_or_default()
    }
}

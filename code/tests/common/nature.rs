//! Aides de test, pas 4 (étape 2) : la nature, par les noms. N'utilise que `is` et `members` (pas 4).
#![allow(dead_code)]
use takalaya::{NodeId, Takalaya};

pub trait Nature {
    /// Le MOT `word` a-t-il la nature `nature` (un nom du vocabulaire) ?
    fn is_s(&self, word: &str, nature: &str) -> bool;
    /// Le nœud `node` a-t-il la nature `nature` ?
    fn is_id_s(&self, node: NodeId, nature: &str) -> bool;
    /// Les noms des nœuds de cette nature, triés par nom.
    fn members_s(&self, nature: &str) -> Vec<&str>;
}

impl Nature for Takalaya {
    fn is_s(&self, word: &str, nature: &str) -> bool {
        match (self.id(word), self.vocabulary_id(nature)) {
            (Some(id), Some(nature)) => self.is(id, nature),
            _ => false,
        }
    }
    fn is_id_s(&self, node: NodeId, nature: &str) -> bool {
        self.vocabulary_id(nature).is_some_and(|nature| self.is(node, nature))
    }
    fn members_s(&self, nature: &str) -> Vec<&str> {
        let Some(nature) = self.vocabulary_id(nature) else { return Vec::new() };
        let mut names: Vec<&str> = self.members(nature).into_iter().filter_map(|id| self.name(id)).collect();
        names.sort();
        names
    }
}

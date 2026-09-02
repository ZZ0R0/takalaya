use std::collections::HashMap;
use thiserror::Error;

use crate::NodeId;

#[derive(Debug, Error, PartialEq)]
pub enum SymbolError {
    #[error("nom de notion vide")]
    EmptyName,
}

#[derive(Default)]
pub struct Symbols {
    to_id: HashMap<String, NodeId>,   // "guitar" -> 4271
    to_name: Vec<String>,          // to_name[4271] = "guitar"
}

impl Symbols {
    pub fn new() -> Self {
        Symbols::default()
    }

    pub fn intern(&mut self, name: &str) -> Result<NodeId, SymbolError> {
        if name.is_empty() {
            return Err(SymbolError::EmptyName);
        }
        if let Some(&id) = self.to_id.get(name) {
            return Ok(id);                    
        }
        let id = self.to_name.len() as u32;
        self.to_id.insert(name.to_string(), id);
        self.to_name.push(name.to_string());
        Ok(id)
    }

    pub fn id(&self, name: &str) -> Option<NodeId> {
        self.to_id.get(name).copied()
    }


    pub fn name(&self, id: u32) -> Option<&str> {
        self.to_name.get(id as usize).map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.to_name.len()
    }

    pub fn is_empty(&self) -> bool {
        self.to_name.is_empty()
    }

}

#[cfg(test)]
mod tests {
    use super::*; // rend Symbols visible ici

    #[test]
    fn same_string_returns_same_id() {
        let mut s = Symbols::new();
        let a = s.intern("math").unwrap();
        let b = s.intern("math").unwrap(); // deuxième fois : déjà connu
        assert_eq!(a, b);
    }

    #[test]
    fn different_strings_get_different_ids() {
        let mut s = Symbols::new();
        let math = s.intern("math").unwrap();
        let science = s.intern("science").unwrap();
        assert_ne!(math, science);
    }

    #[test]
    fn ids_are_contiguous_from_zero() {
        let mut s = Symbols::new();
        assert_eq!(s.intern("first").unwrap(), 0); // le tout premier -> 0
        assert_eq!(s.intern("second").unwrap(), 1); // le deuxième -> 1
        assert_eq!(s.intern("first").unwrap(), 0); // déjà connu -> toujours 0
    }

    #[test]
    fn ten_thousand_distinct_symbols() {
        let mut s = Symbols::new();
        for i in 0..10_000u32 {
            let id = s.intern(&format!("symbol_{i}")).unwrap();
            assert_eq!(id, i); // le i-ème symbole distinct reçoit l'id i
        }
    }

    #[test]
    fn read_name_back_from_id() {
        let mut s = Symbols::new();
        let id = s.intern("guitar").unwrap();
        assert_eq!(s.name(id), Some("guitar")); // aller-retour
        assert_eq!(s.name(999), None);          // id inexistant -> None, pas de panique
    }
    
    #[test]
    fn count_ignores_duplicates() {
        let mut s = Symbols::new();
        s.intern("a").unwrap();
        s.intern("b").unwrap();
        s.intern("a").unwrap(); // doublon : ne compte pas deux fois
        assert_eq!(s.len(), 2);
    }

    #[test]
    fn empty_name_rejected() {
        let mut s = Symbols::new();
        assert_eq!(s.intern(""), Err(SymbolError::EmptyName));
        assert_eq!(s.len(), 0); // rien n'a été créé
        assert_eq!(s.id(""), None);
    }
}

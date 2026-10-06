//! Aides de test, étape 7 : le son, par les noms.
#![allow(dead_code)]
use takalaya::Takalaya;

pub trait Langues {
    /// Les homophones d'un mot, par nom, triés.
    fn sounds_like_s(&self, word: &str) -> Vec<&str>;
}

impl Langues for Takalaya {
    fn sounds_like_s(&self, word: &str) -> Vec<&str> {
        let Some(id) = self.id(word) else { return Vec::new() };
        let mut names: Vec<&str> = self.sounds_like(id).into_iter().filter_map(|id| self.name(id)).collect();
        names.sort();
        names
    }
}

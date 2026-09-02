//! takalaya — la mémoire longue durée de Cortex.
//!
//! Trois couches, du bas vers le haut :
//! - `symbols` : la table chaîne ↔ entier (B1). FAIT.
//! - `memory`  : le graphe, **en entiers uniquement**, gardien de SES invariants
//!               (réflexif, poids négatif → `MemoryError`). À ÉCRIRE.
//! - `Takalaya` (ici, dans lib.rs) : la **fusion** des deux, MINCE — elle traduit
//!   chaîne ↔ id, délègue, présente (tri lisible, forme texte, disque). Aucune
//!   validation en propre : `TakalayaError` fusionne `SymbolError` et `MemoryError`
//!   par `#[from]`, plus Io/Corrupt (le disque). À ÉCRIRE.
//!
//! Le contrat public est dans `tests/takalaya.rs` (T1.1 à T1.21) ; la marche à suivre
//! pour le remplir, pas à pas, dans `../roadmap/01-noyau.md`.

pub mod memory;
pub mod symbols;



pub type NodeId = u32;
pub type Depth = u32;
pub type Count = u32;
pub type PMI = f32;

pub const ALPHA: f64 = 0.75;


// La struct `Takalaya { symbols, memory }`, l'enum `TakalayaError` (la fusion) et la
// persistance s'écrivent ici — roadmap/01-noyau.md, pas 6 à 9.

pub enum TakalayaError {
    Symbol(symbols::SymbolError),   // #[from] — fusion
    Memory(memory::MemoryError),   // #[from] — fusion
    Io(String),            // le disque : le seul travail en propre de la façade
    Corrupt(String),
}

pub struct Takalaya{

}

// impl Takalaya {
//     pub fn new() -> Self;
//     pub fn accumulate(&mut self, source: &str, target: &str, weight: f32) -> Result<(), TakalayaError>;
//     pub fn replace(&mut self, source: &str, target: &str, weight: f32) -> Result<(), TakalayaError>;
//     pub fn weight(&self, source: &str, target: &str) -> Option<f32>;
//     pub fn links(&self, source: &str) -> Vec<(&str, f32)>;
//     pub fn closest(&self, notion: &str, k: usize) -> Vec<(&str, f32)>;
//     pub fn notion_count(&self) -> usize;
//     pub fn link_count(&self) -> usize;
//     pub fn to_text(&self) -> String;
//     pub fn save(&self, path: &std::path::Path) -> Result<(), TakalayaError>;
//     pub fn load(path: &std::path::Path) -> Result<Takalaya, TakalayaError>;
// }
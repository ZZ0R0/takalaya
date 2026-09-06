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

pub mod ids;
pub mod symbols;
pub mod memory;

use rkyv::{Archive, Deserialize, Serialize, to_bytes, from_bytes};
use std::fs::{read, write};
use std::path::Path;

use memory::{Memory, MemoryError};
use symbols::{SymbolError, Symbols};
use thiserror::Error;

pub type NodeId = u32;
pub type Depth = u32;
pub type Count = u32;
pub type PMI = f32;

pub const ALPHA: f64 = 0.75;

// La struct `Takalaya { symbols, memory }`, l'enum `TakalayaError` (la fusion) et la
// persistance s'écrivent ici — roadmap/01-noyau.md, pas 6 à 9.

#[derive(Debug, Error, PartialEq)]
pub enum TakalayaError {
    #[error(transparent)]
    Symbol(#[from] SymbolError),
    #[error(transparent)]
    Memory(#[from] MemoryError),
    #[error("entrée/sortie : {0}")]
    Io(String),
    #[error("fichier illisible : {0}")]
    Corrupt(String),
}

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Takalaya {
    symbols: Symbols,
    memory: Memory,
}

impl Takalaya {
    pub fn new() -> Takalaya {
        Takalaya::default()
    }

    pub fn accumulate(&mut self, source_symbol: &str, target_symbol: &str, count: Count) -> Result<(), TakalayaError> {
        let source_node_id = self.symbols.intern(source_symbol)?;
        let target_node_id = self.symbols.intern(target_symbol)?;
        self.memory.accumulate(source_node_id, target_node_id, count)?;
        Ok(())
    }

    pub fn replace(&mut self, source_symbol: &str, target_symbol: &str, count: Count) -> Result<(), TakalayaError> {
        let source_node_id = self.symbols.intern(source_symbol)?;
        let target_node_id = self.symbols.intern(target_symbol)?;
        self.memory.set(source_node_id, target_node_id, count)?;
        Ok(())
    }

    /// Le COMPTE du lien. Une lecture ne crée rien : `id()`, jamais `intern()` —
    /// sinon weight("inconnu", …) fabriquerait des notions fantômes (T1.5, T1.10).
    /// Et l'absence est une valeur (None), pas une panique : pas de unwrap.
    pub fn weight(&self, source_symbol: &str, target_symbol: &str) -> Option<Count> {
        self.memory
            .weight(self.symbols.id(source_symbol)?, self.symbols.id(target_symbol)?)
    }

    /// Le PMI en cache du lien — la lecture dédiée, séparée de weight (deux objets).
    pub fn pmi(&self, source_symbol: &str, target_symbol: &str) -> Option<PMI> {
        self.memory
            .pmi(self.symbols.id(source_symbol)?, self.symbols.id(target_symbol)?)
    }

    // --- Squelettes des pas 7 à 9 : le binaire de tests compile, chaque todo!()
    // --- panique proprement jusqu'à ce que tu le remplaces.
    pub fn links(&self, source_symbol: &str) -> Vec<(&str, Count)> {
        let Some(source_node_id) = self.symbols.id(source_symbol) else {
            return Vec::new();
        };
        let mut result: Vec<(&str, Count)> = self
            .memory
            .links(source_node_id)
            .into_iter()
            // name() rend Option — mais un id sorti de Memory vient toujours
            // d'intern, donc a un nom : unwrap = l'invariant, pas un pari
            .map(|(target_node_id, count)| (self.symbols.name(target_node_id).unwrap(), count))
            .collect();
        // le tri vit ici (D19) : compte décroissant, puis nom croissant —
        // le départage par nom exige les noms, que Memory n'a pas
        result.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        result
    }

    /// Tous les candidats, triés — la LIMITE appartient à l'appelant (décision du
    /// 04/09, D20 amendée) : c'est le curseur `largeur` de l'étape 5 qui tronquera.
    pub fn closests(&self, source_symbol: &str) -> Vec<(&str, f32)> {
        let Some(source_node_id) = self.symbols.id(source_symbol) else {
            return Vec::new();
        };
        let mut result: Vec<(&str, f32)> = self
            .memory
            .closests(source_node_id)
            .into_iter()
            .map(|(candidate_node_id, score)| (self.symbols.name(candidate_node_id).unwrap(), score))
            .collect();
        // f32 n'a pas d'Ord (NaN) → total_cmp, l'ordre total IEEE — c'est LA
        // différence avec le tri des comptes de links (cmp)
        result.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        result
    }

    pub fn notion_count(&self) -> usize {
        self.symbols.len()
    }
    pub fn global_links_count(&self) -> usize {
        self.memory.global_links_count()
    }
    /// La forme lisible (pas 8, T1.12) : TOUTES les notions (via symbols, pas via
    /// memory — les notions sans lien comptent aussi), triées par nom ; dessous,
    /// les liens triés par compte décroissant puis nom, un par ligne.
    pub fn to_text(&self) -> String {
        let mut names: Vec<&str> = (0..self.symbols.len() as u32)
            .map(|id| self.symbols.name(id).unwrap())
            .collect();
        names.sort();
        let mut result = String::new();
        for name in names {
            result.push_str(name);
            result.push('\n');
            let id = self.symbols.id(name).unwrap();
            let mut links: Vec<(&str, Count)> = self
                .memory
                .links(id)
                .into_iter()
                .map(|(t, c)| (self.symbols.name(t).unwrap(), c))
                .collect();
            links.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            for (t, c) in links {
                result.push_str(&format!("  {t} {c}\n"));
            }
        }
        result
    }

    pub fn save(&self, path: &Path) -> Result<(), TakalayaError> {
        let octets = to_bytes::<rkyv::rancor::Error>(self).map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
        write(path, &octets).map_err(|e| TakalayaError::Io(e.to_string()))?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Takalaya, TakalayaError> {
        let raw = read(path).map_err(|e| TakalayaError::Io(e.to_string()))?;

        let mut aligned = rkyv::util::AlignedVec::<16>::new();
        aligned.extend_from_slice(&raw);

        let snap = from_bytes::<Takalaya, rkyv::rancor::Error>(&aligned)
            .map_err(|e| TakalayaError::Corrupt(e.to_string()))?;
        Ok(snap)
    }
}


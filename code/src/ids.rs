use crate::NodeId;
use rkyv::with::{AtomicLoad, Relaxed};
use rkyv::{Archive, Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Archive, Serialize, Deserialize)]
pub struct IdSpace {
    #[rkyv(with = AtomicLoad<Relaxed>)]
    next: AtomicU32,
}

impl Default for IdSpace {
    fn default() -> Self {
        IdSpace {
            next: AtomicU32::new(1),
        }
    }
}

impl IdSpace {
    pub fn new() -> Self {
        IdSpace::default()
    }

    /// starting_at — À quoi ça sert : un compteur qui reprend au même point qu'un autre (une vue ou la nuit créent des
    /// composés hors de la façade, étape 8).
    /// Exemple : `IdSpace::starting_at(90).next()` rend 90, puis 91.
    /// Ce qu'elle fait : rend `IdSpace { next: AtomicU32::new(next) }`.
    pub fn starting_at(next: u32) -> Self {
        IdSpace { next: AtomicU32::new(next) }
    }

    pub fn next(&self) -> NodeId {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    pub fn allocated(&self) -> u32 {
        self.next.load(Ordering::Relaxed)
    }
}

impl ArchivedIdSpace {
    /// allocated — À quoi ça sert : le prochain id libre d'une base ARCHIVÉE, lu dans le fichier mappé (étape 8, D60) : la borne des
    /// parcours « pour chaque id de 1 à allocated() » de Cortex, sans charger la base.
    /// Exemple : une base sauvée après 5 mots rend 61 (les 55 réservés, puis 56 à 60).
    /// Ce qu'elle fait : rend `self.next.to_native()` : le compteur atomique est archivé comme un simple `u32` (`AtomicLoad`).
    pub fn allocated(&self) -> u32 {
        self.next.to_native()
    }
}

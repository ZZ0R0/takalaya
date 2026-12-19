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

    pub fn next(&self) -> NodeId {
        self.next.fetch_add(1, Ordering::Relaxed)
    }

    /// Une allouette qui continue au même point — la copie partagée de l'étape 8 (les calques).
    pub fn starting_at(next: u32) -> Self {
        IdSpace {
            next: AtomicU32::new(next),
        }
    }

    pub fn allocated(&self) -> u32 {
        self.next.load(Ordering::Relaxed)
    }
}

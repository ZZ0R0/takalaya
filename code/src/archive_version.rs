//! Les versions posées sur une `Archive` (D149) — le corps arrive au pas suivant ; ici la table des versions d'une archive.
use crate::NodeId;

/// Les versions ouvertes sur une archive, et le compteur d'ids qu'elles partagent (il repart du premier id libre de l'archive : la base
/// ne grandit pas, aucun id n'est repris par la base).
pub struct ArchiveVersions {
    pub(crate) ids: crate::ids::IdSpace,
}

impl ArchiveVersions {
    /// new — Ce qu'elle fait : un compteur qui repart de `allocated` (le premier id libre de l'archive).
    pub fn new(allocated: NodeId) -> ArchiveVersions {
        ArchiveVersions { ids: crate::ids::IdSpace::starting_at(allocated) }
    }
}

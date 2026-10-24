//! Ce que le raisonneur lit (étape 5), à travers un trait : `walk.rs` ne sait pas s'il lit la base (`Memory`) ou une vue à
//! calques (`View`, étape 8). `step(&memory, …)` et `step(&view, …)` sont le même code. L'étape 8 ajoute ici `Layer`, `View`,
//! `freeze` et `impl Read for View`, sans toucher à `walk.rs`.
use crate::memory::{Layout, Memory};
use crate::{Count, NodeId};

/// Ce que le raisonneur lit — `Memory` et `View` l'implémentent ; `walk.rs` accepte les deux. Toutes les lectures portent sur la
/// famille comptée de la base lue, que `layout()` désigne (D58). Quatre méthodes ont un corps par défaut : `View` n'aura pas à les écrire.
pub trait Read {
    /// layout — À quoi ça sert : la disposition de la base lue, pour que le raisonneur trouve ses familles (D58).
    /// Exemple : `layout().families.structure` vaut 0 dans les bases de test. Ce qu'elle fait : à fournir par chaque implémentation.
    fn layout(&self) -> Layout;

    /// links_typed — À quoi ça sert : les liens comptés d'un nœud, avec leur rôle : ce que `Follow` suit.
    /// Exemple : `links_typed(cat)` contient `(assoc, fur, 5)` et `(agent, hunt, 6)`. Ce qu'elle fait : à fournir.
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)>;

    /// links — À quoi ça sert : les cibles d'un seul rôle. Exemple : `links(cat, agent)` rend `[(hunt, 6)]`.
    /// Ce qu'elle fait, par défaut : filtre `links_typed` sur le rôle demandé et garde (cible, compte).
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        self.links_typed(source_node_id)
            .into_iter()
            .filter(|&(link_role_node_id, _, _)| link_role_node_id == role_node_id)
            .map(|(_, target_node_id, count)| (target_node_id, count))
            .collect()
    }

    /// out_count — À quoi ça sert : la masse sortante d'un nœud, ce par quoi `Diffuse` divise. Exemple : `out_count(lynx)` vaut 11.
    /// Ce qu'elle fait, par défaut : somme les comptes de `links_typed`.
    fn out_count(&self, source_node_id: NodeId) -> Count {
        self.links_typed(source_node_id).iter().map(|&(_, _, count)| count).sum()
    }

    /// closests — À quoi ça sert : les nœuds qui partagent ses voisins dans le même rôle (D21), avec leur score : ce que `Closest`
    /// lit. Exemple : `closests(lynx)` contient `(cat, 3.42)` et `(wolf, 3.14)`. Ce qu'elle fait : à fournir.
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)>;

    /// motif_confidence — À quoi ça sert : la confiance d'une suite de rôles, appliquée à chaque pas (D24). Exemple : 1,0 pour un
    /// motif inconnu ; 0,8 après `set_motif(&[≈, agent], None, 0.8)`. Ce qu'elle fait : à fournir.
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32;

    /// head — À quoi ça sert : la tête d'un composé. Exemple : `head(e)` rend `Some(hunt)`. Ce qu'elle fait : à fournir.
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId>;

    /// parts — À quoi ça sert : les (rôle, partie) d'un composé, sans la tête. Exemple : `parts(e)` rend `[(agent, cat), (patient,
    /// mouse)]`. Ce qu'elle fait : à fournir.
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)>;

    /// part — À quoi ça sert : la partie d'un rôle. Exemple : `part(e, agent)` rend `Some(cat)`.
    /// Ce qu'elle fait, par défaut : cherche dans `parts` la première paire de ce rôle et rend sa partie.
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        self.parts(compound_node_id)
            .into_iter()
            .find(|&(part_role_node_id, _)| part_role_node_id == role_node_id)
            .map(|(_, part_node_id)| part_node_id)
    }

    /// compound_count — À quoi ça sert : combien de fois un composé a été lu. Exemple : `compound_count(e)` rend `Some(6)`.
    /// Ce qu'elle fait : à fournir.
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count>;

    /// numeric — À quoi ça sert : la valeur d'une notion-nombre (étape 4), pour `compare`. Exemple : `numeric(n20)` rend `Some(20.0)`.
    /// Ce qu'elle fait : à fournir.
    fn numeric(&self, node_id: NodeId) -> Option<f64>;

    /// derived — À quoi ça sert : les arêtes écrites par la nuit (≈, exception), avec leur compte en millièmes de confiance.
    /// Exemple : après `link_derived(renard, ≈, chat, 0.82)`, `derived(renard, ≈)` rend `[(chat, 820)]`. Ce qu'elle fait : à fournir.
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;

    /// occurrences — À quoi ça sert : les composés où ce nœud tient ce rôle. Exemple : `occurrences(cat, agent)` rend `[e]`.
    /// Ce qu'elle fait : à fournir.
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;

    /// matching — À quoi ça sert : la subsomption, sur des contraintes (famille, rôle, nœud). Exemple : `matching(&[(0, kind, hunt),
    /// (0, agent, cat)], &[])` rend `[e]`. Ce qu'elle fait : à fournir.
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>;

    /// is_compound — À quoi ça sert : « est-ce un composé ? ». Exemple : `is_compound(e)` est vrai, `is_compound(cat)` faux.
    /// Ce qu'elle fait, par défaut : vrai si `head` rend quelque chose.
    fn is_compound(&self, node_id: NodeId) -> bool {
        self.head(node_id).is_some()
    }
}

/// La base elle-même : chaque méthode appelle la méthode de `Memory` du même nom, sur la famille que la base déclare
/// (`self.layout.families.stats`, ou `.derived`), jamais un numéro. On redéfinit aussi les quatre méthodes par défaut : les versions de
/// `Memory` lisent une tranche au lieu de filtrer une liste. L'écriture `Memory::links(self, …)` est obligatoire : `self.links(…)`
/// appellerait la méthode du trait, qui porte le même nom, et l'appel tournerait en rond.
impl Read for Memory {
    fn layout(&self) -> Layout {
        Memory::layout(self)
    }
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> {
        Memory::links_typed(self, source_node_id, self.layout.families.stats)
    }
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        Memory::links(self, source_node_id, self.layout.families.stats, role_node_id)
    }
    fn out_count(&self, source_node_id: NodeId) -> Count {
        Memory::out_count(self, source_node_id, self.layout.families.stats)
    }
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        Memory::closests(self, source_node_id)
    }
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        Memory::motif_confidence(self, role_node_ids, head_node_id)
    }
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        Memory::head(self, compound_node_id)
    }
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        Memory::parts(self, compound_node_id)
    }
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        Memory::part(self, compound_node_id, role_node_id)
    }
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        Memory::compound_count(self, compound_node_id)
    }
    fn numeric(&self, node_id: NodeId) -> Option<f64> {
        Memory::numeric(self, node_id)
    }
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        Memory::links(self, source_node_id, self.layout.families.derived, role_node_id)
    }
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        Memory::occurrences(self, part_node_id, role_node_id)
    }
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        Memory::matching(self, constraints, forbidden)
    }
    fn is_compound(&self, node_id: NodeId) -> bool {
        Memory::is_compound(self, node_id)
    }
}

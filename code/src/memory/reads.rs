//! Les lectures d'une famille — n'importe laquelle : l'appelant la désigne (D54).
use super::*;

impl Memory {
    /// Le compte d'UNE arête : « combien de fois cette source a-t-elle eu ce rôle vers cette cible, dans cette famille ? »
    /// La famille et le rôle sont des arguments : `Memory` ne sait pas ce que veut dire une famille (D54) ; c'est
    /// `Takalaya::weight` qui passe la famille comptée de la base (`families.stats`, D58) et le rôle qu'on lui a donné.
    /// Exemple, dans une base dont la famille comptée est 1 et celle des natures 2 : (army, 1, agent, build) rend
    /// `Some(3)` ; (army, 1, lieu, build) rend `None` ; (army, 2, est, notion) rend `Some(1)`.
    /// Ce qu'elle fait : prend la table sortante de la source (`None` si le nœud n'existe pas), y cherche l'arête
    /// (famille, rôle, cible) par `get`, rend son compte.
    pub fn weight(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        self.out(source_node_id)?.get(Key::new(family, role_node_id, target_node_id)).map(|edge| edge.count)
    }
    /// La somme sur les rôles (`None` si aucune arête vers la cible dans cette famille).
    pub fn weight_all(&self, source_node_id: NodeId, family: u8, target_node_id: NodeId) -> Option<Count> {
        let mut sum: Count = 0;
        let mut found = false;
        for (key, edge) in self.out(source_node_id)?.family(family) {
            if key.node == target_node_id {
                sum += edge.count;
                found = true;
            }
        }
        if found { Some(sum) } else { None }
    }
    /// Le PMI d'une arête de la famille statistique (`families.stats` du `Layout`) : le cache posé par `global_pmi_update` ou le PMI vivant.
    pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
        self.out(source_node_id)?.get(Key::new(self.layout.families.stats, role_node_id, target_node_id)).map(|edge| edge.pmi)
    }
    /// « Cette arête existe-t-elle ? »
    pub fn has(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
        self.weight(source_node_id, family, role_node_id, target_node_id).is_some()
    }
    /// La tranche (famille, rôle) : les cibles, non triées par compte (le tri lisible est à la façade).
    pub fn links(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        match self.out(source_node_id) {
            Some(adjacency) => adjacency.slice(Key::famrole(family, role_node_id)).map(|(key, edge)| (key.node, edge.count)).collect(),
            None => Vec::new(),
        }
    }
    /// Tous les rôles d'une famille, fusionnés par cible.
    pub fn links_all(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, Count)> {
        let Some(adjacency) = self.out(source_node_id) else { return Vec::new() };
        let mut sums: FxHashMap<NodeId, Count> = FxHashMap::default();
        for (key, edge) in adjacency.family(family) {
            *sums.entry(key.node).or_insert(0) += edge.count;
        }
        sums.into_iter().collect()
    }
    /// Une famille entière, typée : (rôle, cible, compte).
    pub fn links_typed(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, NodeId, Count)> {
        match self.out(source_node_id) {
            Some(adjacency) => adjacency.family(family).map(|(key, edge)| (key.role(), key.node, edge.count)).collect(),
            None => Vec::new(),
        }
    }
    /// sources_all — À quoi ça sert : qui pointe vers ce nœud dans une famille, TOUS rôles confondus, avec la somme des comptes :
    /// le miroir de `links_all`.
    /// Exemple : `sources_all(eat, stats)` rend `[(cat, 6), (mouse, 6)]` si cat →agent→ eat 6 et mouse →patient→ eat 6.
    /// Ce qu'elle fait : parcourt la famille de la table entrante, additionne les comptes par source.
    pub fn sources_all(&self, target_node_id: NodeId, family: u8) -> Vec<(NodeId, Count)> {
        let Some(adjacency) = self.r#in(target_node_id) else { return Vec::new() };
        let mut sums: FxHashMap<NodeId, Count> = FxHashMap::default();
        for (key, count) in adjacency.family(family) {
            *sums.entry(key.node).or_insert(0) += *count;
        }
        sums.into_iter().collect()
    }
    /// sources_all_top — À quoi ça sert (D95) : les `limit` premières sources de `sources_all`, dans l'ordre de présentation (compte
    /// décroissant, puis id) : `compose.py` et `couverture.py` lisent `sources_all(n)[:200]` sur des moyeux de 81 876 sources.
    /// Exemple : `sources_all_top(eat, 1, stats)` rend `[(cat, 6)]`. Ce qu'elle fait : les mêmes sommes que `sources_all`, cumulées dans
    /// le tableau du fil (`accumulate_counts`) pour une base dense, puis `top_ranked(…, limit, by_count_then_id)`.
    pub fn sources_all_top(&self, target_node_id: NodeId, family: u8, limit: usize) -> Vec<(NodeId, Count)> {
        let Some(capacity) = self.nodes.dense_len() else {
            return top_ranked(self.sources_all(target_node_id, family), limit, by_count_then_id);
        };
        let Some(adjacency) = self.r#in(target_node_id) else { return Vec::new() };
        let sums = accumulate_counts(capacity, |add| {
            for (key, count) in adjacency.family(family) {
                add(key.node, *count);
            }
        });
        top_ranked(sums, limit, by_count_then_id)
    }
    /// La tranche ENTRANTE (famille, rôle) : qui pointe vers ce nœud avec ce rôle.
    pub fn sources(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        match self.r#in(target_node_id) {
            Some(adjacency) => adjacency.slice(Key::famrole(family, role_node_id)).map(|(key, _)| key.node).collect(),
            None => Vec::new(),
        }
    }
    /// La somme des comptes sortants d'une famille (pour `Diffuse`, étape 5).
    pub fn out_count(&self, source_node_id: NodeId, family: u8) -> Count {
        self.out(source_node_id).map(|adjacency| adjacency.family(family).map(|(_, edge)| edge.count).sum()).unwrap_or(0)
    }
    /// Le NOMBRE d'arêtes sortantes d'une famille, toute la base (pas la somme des comptes, pas les miroirs).
    pub fn global_links_count(&self, family: u8) -> usize {
        self.nodes.ids().filter_map(|node_id| self.out(node_id)).map(|adjacency| adjacency.family(family).count()).sum()
    }
}

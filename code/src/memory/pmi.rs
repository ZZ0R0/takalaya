//! Le PMI (cours 09) sur la famille statistique déclarée par le `Layout` (D57) : marge stockée (D53), z_alpha entretenu (D53.2) ; `closests` (D21).
use super::*;

impl Memory {
    /// La marge d'un nœud dans la famille statistique : une lecture de champ (entretenue par `link` / `set`).
    pub fn margin(&self, node_id: NodeId) -> u64 {
        self.nodes.get(node_id).map(|node| node.margin).unwrap_or(0)
    }

    pub(crate) fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI {
        if count == 0 || m_source == 0 || m_target == 0 || z_alpha <= 0.0 {
            return 0.0;
        }
        let v = (count as f64).ln() + z_alpha.ln() - (m_source as f64).ln() - ALPHA * (m_target as f64).ln();
        v.max(0.0) as PMI
    }

    /// Le PMI d'UNE arête de la famille statistique, depuis les marges stockées et le z_alpha entretenu — aucun parcours.
    pub fn update_pmi(
        &mut self,
        source_node_id: NodeId,
        role_node_id: NodeId,
        target_node_id: NodeId,
    ) -> Result<(), MemoryError> {
        // 0) La clé : la famille est celle que le Layout déclare statistique (D57), pas un argument.
        let key = Key::new(self.layout.families.stats, role_node_id, target_node_id);
        // 1) Les LECTURES d'abord — on copie des nombres, on ne garde aucun emprunt.
        let count = self.out(source_node_id).and_then(|adjacency| adjacency.get(key)).map(|edge| edge.count).ok_or(MemoryError::NENode)?;
        let m_source = self.margin(source_node_id);
        let m_target = self.margin(target_node_id);
        // 2) Le calcul — la formule partagée avec global_pmi_update ; z_alpha est le champ entretenu (D53.2).
        let pmi = Self::pmi_value(count, m_source, m_target, self.z_alpha);
        // 3) L'ÉCRITURE — l'emprunt exclusif, une fois les lectures terminées. `get_mut`, pas `entry` : on ne crée rien.
        self.nodes
            .get_mut(source_node_id)
            .ok_or(MemoryError::NENode)?
            .out
            .get_mut(key)
            .ok_or(MemoryError::NENode)?
            .pmi = pmi;
        Ok(())
    }

    /// Le « sommeil » : z_alpha resynchronisé (la valeur exacte), puis chaque arête de la famille statistique, O(E).
    pub fn global_pmi_update(&mut self) {
        self.z_alpha = self.z_alpha_recount();
        let source_node_ids: Vec<NodeId> = self.nodes.ids().collect();
        for source_node_id in source_node_ids {
            // copier les CLÉS (Key est Copy) : un Vec de références garderait l'emprunt pendant update_pmi (E0502)
            let keys: Vec<Key> = self.nodes.get(source_node_id).unwrap().out.family(self.layout.families.stats).map(|(key, _)| *key).collect();
            for key in keys {
                self.update_pmi(source_node_id, key.role(), key.node).expect("une arête de out a toujours un compte");
            }
        }
    }

    /// Voisins communs dans le MÊME (famille, rôle), harmonique (D21), dans la famille statistique — roadmap 02 §3.3.
    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let Some(source_node) = self.nodes.get(source_node_id) else { return Vec::new() };
        let mut scores: FxHashMap<NodeId, f32> = FxHashMap::default();
        for (outbound_key, outbound_edge) in source_node.out.family(self.layout.families.stats) {
            if outbound_edge.count == 0 {
                continue;
            }
            let Some(neighbour_node) = self.nodes.get(outbound_key.node) else { continue };
            // la table entrante est une Adj<Count> : chaque entrée est (clé, &compte), pas (clé, &Edge)
            for (inbound_key, &inbound_count) in neighbour_node.r#in.slice(outbound_key.family_role()) {   // même famille ET même rôle
                let candidate = inbound_key.node;
                if candidate == source_node_id || inbound_count == 0 {
                    continue;
                }
                *scores.entry(candidate).or_insert(0.0) += 1.0 / (1.0 / outbound_edge.count as f32 + 1.0 / inbound_count as f32);
            }
        }
        scores.into_iter().collect()
    }

    /// closests_top — À quoi ça sert (D95) : les `k` premiers voisins de `closests`, sans construire ni trier la liste entière (les
    /// appelants de Cortex en gardent 5 sur 14 555 en moyenne).
    /// Exemple : `closests_top(lynx, 2)` rend `[(cat, 3.42), (wolf, 3.14)]`, le début de `closests(lynx)` trié par score décroissant
    /// puis id.
    /// Ce qu'elle fait : le calcul de `closests`, dans le même ordre (les mêmes sommes flottantes), cumulé dans le tableau du fil
    /// (`accumulate_scores`) pour une base dense ; puis `top_ranked` avec l'ordre `by_score_then_id`. Une base creuse (un calque) passe
    /// par `closests`.
    pub fn closests_top(&self, source_node_id: NodeId, k: usize) -> Vec<(NodeId, f32)> {
        let Some(capacity) = self.nodes.dense_len() else {
            return top_ranked(self.closests(source_node_id), k, by_score_then_id);
        };
        let Some(source_node) = self.nodes.get(source_node_id) else { return Vec::new() };
        let scores = accumulate_scores(capacity, |add| {
            for (outbound_key, outbound_edge) in source_node.out.family(self.layout.families.stats) {
                if outbound_edge.count == 0 {
                    continue;
                }
                let Some(neighbour_node) = self.nodes.get(outbound_key.node) else { continue };
                for (inbound_key, &inbound_count) in neighbour_node.r#in.slice(outbound_key.family_role()) {
                    let candidate = inbound_key.node;
                    if candidate == source_node_id || inbound_count == 0 {
                        continue;
                    }
                    add(candidate, 1.0 / (1.0 / outbound_edge.count as f32 + 1.0 / inbound_count as f32));
                }
            }
        });
        top_ranked(scores, k, by_score_then_id)
    }
}

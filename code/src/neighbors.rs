//! Le voisinage par lots (D148, plan de fusion F1) : pour N nœuds en une requête, toutes leurs arêtes — sortantes (les parties d'un
//! composé, `dans`, `est`, `type`, les liens comptés, `alias`, les dérivées) et, à la demande, entrantes (les composés qui contiennent le
//! nœud : les appels d'une fonction ; les calques qu'il contient ; les lecteurs d'une variable) — avec le rôle et la famille de chaque
//! arête. C'est le graphe que le réseau de Cortex propage (PLAN-FUSION §2.3) : aujourd'hui `code_etat.py` pose une dizaine de questions
//! par nœud (`parts`, `links_typed`, `callers`, `calque_members`…) et aplatit ; ici une lecture, générique sur le trait `Read` (la base,
//! une version, l'archive mappée), rend les arêtes dans l'ordre des tables.
//!
//! Le cas du plan : une fonction `f` avec 12 appelants dans 4 fichiers. `neighbors(&[f], None, None, true)` rend d'abord les arêtes
//! sortantes de `f` (`f →dans→ fichier`, `f →est→ calque`, `f →type→ fonction`, `f →corps#1→ instruction`…), puis les entrantes : les 12
//! `appel{fonction: f}` sous la forme `(appel_k, fonction, f, structure)`, et les nœuds rangés dans `f` sous la forme `(x, dans, f,
//! nature)`. Le réseau voit « 12 appels », pas 12 traits « appelant » recalculés par Python.
use crate::layer::Read;
use crate::NodeId;

/// Une arête rendue : (source, rôle, cible, famille). Pour une arête sortante du nœud demandé, il est la source ; pour une entrante, la
/// cible : le lecteur retrouve toujours son nœud à l'une des deux places.
pub type Neighbor = (NodeId, NodeId, NodeId, u8);

/// neighbors_of — À quoi ça sert : le voisinage de N nœuds en une lecture, à travers n'importe quel lecteur.
/// Exemple : `build{agent: army, patient: dam}` (composé `e`, compte 3) et `army →assoc→ cat 1` : `neighbors_of(&m, &[army], None, None,
/// true)` rend `[(army, agent, build, stats), (army, assoc, cat, stats), (e, agent, army, structure)]` — la projection D44 en sortante, le
/// composé en entrante. `families = Some(&[structure])` ne garde que la dernière ; `limit = Some(1)` garde une sortante et une entrante.
/// Ce qu'elle fait : pour chaque nœud, dans l'ordre donné : ses arêtes sortantes (`Read::edges_out`, l'ordre des clés : famille, rôle,
/// cible), de compte positif, de l'une des familles demandées (toutes si rien), au plus `limit` ; puis, si `incoming`, ses arêtes
/// entrantes (`Read::edges_in`, même ordre : famille, rôle, source), mêmes filtres, même borne, rendues (source, rôle, nœud, famille).
/// La borne vaut par nœud et par sens. Les arêtes de structure d'un composé retiré (compte 0) ne sont pas rendues, comme dans `exits`.
/// Un nœud inconnu rend rien ; un nœud répété est rendu deux fois.
pub fn neighbors_of<R: Read + ?Sized>(reader: &R, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Vec<Neighbor> {
    let structure_family = reader.layout().families.structure;
    let keeps = |family: u8| families.is_none_or(|wanted| wanted.contains(&family));
    // une arête de structure appartient à un composé (sa source) : celles d'un composé retiré (compte 0, `version_retire`) ne comptent
    // pas, comme dans `exits_of` ; le compte de chaque composé est lu une fois par requête
    let mut alive: rustc_hash::FxHashMap<NodeId, bool> = rustc_hash::FxHashMap::default();
    let mut live = |compound_node_id: NodeId| -> bool {
        *alive.entry(compound_node_id).or_insert_with(|| reader.compound_count(compound_node_id).unwrap_or(0) > 0)
    };
    let mut neighbors: Vec<Neighbor> = Vec::new();
    for &node_id in node_ids {
        let outgoing = reader
            .edges_out(node_id)
            .into_iter()
            .filter(|&(family, _, _, count)| count > 0 && keeps(family) && (family != structure_family || live(node_id)));
        neighbors.extend(outgoing.take(limit.unwrap_or(usize::MAX)).map(|(family, role_node_id, target_node_id, _)| (node_id, role_node_id, target_node_id, family)));
        if incoming {
            let entering = reader
                .edges_in(node_id)
                .into_iter()
                .filter(|&(family, _, source_node_id, count)| count > 0 && keeps(family) && (family != structure_family || live(source_node_id)));
            neighbors.extend(entering.take(limit.unwrap_or(usize::MAX)).map(|(family, role_node_id, source_node_id, _)| (source_node_id, role_node_id, node_id, family)));
        }
    }
    neighbors
}

/// pack — À quoi ça sert : la forme compacte pour Python / numpy : 16 octets par arête (quatre `u32` petit-boutiens : source, rôle,
/// cible, famille), à relire par `numpy.frombuffer(octets, dtype=numpy.uint32).reshape(-1, 4)` sans construire 20 000 tuples.
/// Exemple : `pack(&[(5, 7, 9, 1)])` rend `[5,0,0,0, 7,0,0,0, 9,0,0,0, 1,0,0,0]`. Ce qu'elle fait : chaque champ en `to_le_bytes`.
pub fn pack(neighbors: &[Neighbor]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(neighbors.len() * 16);
    for &(source_node_id, role_node_id, target_node_id, family) in neighbors {
        bytes.extend_from_slice(&source_node_id.to_le_bytes());
        bytes.extend_from_slice(&role_node_id.to_le_bytes());
        bytes.extend_from_slice(&target_node_id.to_le_bytes());
        bytes.extend_from_slice(&(family as u32).to_le_bytes());
    }
    bytes
}

/// pack_global — Ce qu'elle fait : la même forme pour des ids globaux de `Archives` (D60, `base << 40 | id`) : 32 octets par arête,
/// quatre `u64` petit-boutiens.
pub fn pack_global(neighbors: &[(u64, u64, u64, u8)]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(neighbors.len() * 32);
    for &(source_id, role_id, target_id, family) in neighbors {
        bytes.extend_from_slice(&source_id.to_le_bytes());
        bytes.extend_from_slice(&role_id.to_le_bytes());
        bytes.extend_from_slice(&target_id.to_le_bytes());
        bytes.extend_from_slice(&(family as u64).to_le_bytes());
    }
    bytes
}

impl crate::Takalaya {
    /// neighbors — À quoi ça sert (D148) : le voisinage de N nœuds de la base en une lecture (voir `neighbors_of`).
    /// Exemple : `neighbors(&[army, dam], Some(&[families.structure]), None, true)`. Ce qu'elle fait : `neighbors_of` sur la mémoire.
    pub fn neighbors(&self, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Vec<Neighbor> {
        neighbors_of(&self.memory, node_ids, families, limit, incoming)
    }

    /// version_neighbors — À quoi ça sert (D148) : le même voisinage à travers une version : les arêtes qu'elle a écrites s'y voient,
    /// celles qu'elle a retirées (compte 0) n'y sont plus. Exemple : après `version_occurrence_in(v, f, appel, {fonction: g})`,
    /// `version_neighbors(v, &[g], None, None, true)` contient `(appel_neuf, fonction, g, structure)`. Ce qu'elle fait : `neighbors_of`
    /// sur le pli de la version.
    pub fn version_neighbors(&self, version_id: crate::version::VersionId, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Result<Vec<Neighbor>, crate::TakalayaError> {
        Ok(neighbors_of(&self.version_reader(version_id)?, node_ids, families, limit, incoming))
    }
}

impl crate::archive::ArchivedView {
    /// neighbors — À quoi ça sert (D148) : le voisinage lu dans le fichier mappé, rien n'est chargé : sur `code-stdlib.rkyv`, 2 000 nœuds
    /// en un tour (chiffre dans le rapport). Ce qu'elle fait : `neighbors_of` sur l'archive.
    pub fn neighbors(&self, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Vec<Neighbor> {
        neighbors_of(self, node_ids, families, limit, incoming)
    }
}

impl crate::archive::Archives {
    /// neighbors — À quoi ça sert (D148) : le voisinage de nœuds de plusieurs bases, en ids globaux : chaque nœud est lu dans sa base, les
    /// rôles du vocabulaire (la table 0 : `agent`, `assoc`…) et les réservés (`dans`, `est`) accordés par leur nom (D60) ; un rôle ou un
    /// type de SCHÉMA (`fonction`, `argument#1`) garde l'id de sa base, comme toute lecture rendue par `Archives` (D137 : comparer par
    /// `name`). Exemple : `neighbors(&[3 << 40 | f], None, None, true)` rend `(3 << 40 | appel, 3 << 40 | fonction, 3 << 40 | f, structure)`
    /// et `(x, dans, 3 << 40 | f, structure)` avec `dans` nu. Ce qu'elle fait : par id, `ArchivedView::neighbors` dans sa base, puis
    /// `globalize` sur les trois nœuds ; un id hors des bases rend rien.
    pub fn neighbors(&self, global_ids: &[u64], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Vec<(u64, u64, u64, u8)> {
        let mut neighbors: Vec<(u64, u64, u64, u8)> = Vec::new();
        for &global_id in global_ids {
            let Some((base_index, view, local_id)) = self.home(global_id) else { continue };
            for (source_node_id, role_node_id, target_node_id, family) in view.neighbors(&[local_id], families, limit, incoming) {
                neighbors.push((self.globalize(base_index, source_node_id), self.globalize(base_index, role_node_id), self.globalize(base_index, target_node_id), family));
            }
        }
        neighbors
    }
}

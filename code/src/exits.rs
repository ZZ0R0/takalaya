//! Les sorties d'un nœud (D116) : en un appel, tout ce qu'on peut suivre depuis un nœud — ses liens comptés, par rôle, et les
//! événements où il tient un rôle, par (tête, son rôle, le rôle d'une autre partie) — avec leurs comptes.
//!
//! Le cas : le pilote du plan 4 (Cortex `poc/pilote/etat.py`, `Disponibles.calculer`) présente au réseau, pour chaque nœud, les relations
//! qu'il peut vraiment suivre (« Xawery Żuławski » a un `father`, une `occupation`, pas d'`award received`). Calculé en Python sur
//! `links`, `occurrences_all` et `parts`, c'est ~4 ms par nœud ; la même lecture, faite une fois dans takalaya, rend la matière brute
//! (les sorties) et laisse à Cortex sa table (quelle sortie est quelle relation) : takalaya ne connaît pas `father` (D56).
//!
//! La lecture est générique sur le trait `Read` : la base (`Memory`), une version (`Fold`), l'archive mappée (`ArchivedView`) ; seule
//! change la liste des composés qui contiennent le nœud, que chaque lecteur sait rendre.
use crate::layer::Read;
use crate::reserved::{DANS, OCTET};
use crate::{Count, NodeId};
use std::collections::{BTreeMap, BTreeSet};

/// Un rôle de lien compté : combien de cibles vivantes (compte > 0), et la somme de leurs comptes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkExit {
    pub role: NodeId,
    pub targets: u32,
    pub count: Count,
}

/// Une sortie par un événement : les composés vivants de tête `head` où le nœud tient le rôle `role` et une AUTRE partie le rôle
/// `other_role` ; combien de composés, et la somme de leurs comptes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EventExit {
    pub head: NodeId,
    pub role: NodeId,
    pub other_role: NodeId,
    pub compounds: u32,
    pub count: Count,
}

/// Les sorties d'un nœud, triées : les liens par rôle, les événements par (tête, rôle, autre rôle).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exits {
    pub links: Vec<LinkExit>,
    pub events: Vec<EventExit>,
}

/// exits_of — À quoi ça sert (D116) : les sorties d'un nœud, lues à travers n'importe quel lecteur, `containing` étant les composés qui
/// ont le nœud en partie (rendus par le lecteur : `occurrences_all` de la base ou de l'archive, la table entrante du pli d'une version).
/// Exemple : `army →assoc→ dam 2`, `army →assoc→ cat 1`, `build{agent: army, patient: dam}` (compte 3), `build{agent: army, patient:
/// bridge}` (1), `destroy{patient: army}` (1) : `links = [(agent, 1 cible, 4), (patient, 1, 1), (assoc, 2 cibles, 3)]` (les deux premiers
/// sont la projection des événements, D44) ; `events = [(build, agent, patient, 2 composés, 4)]` — `destroy` n'a pas d'autre partie :
/// aucune sortie d'événement. `limit` : au plus les `limit` premiers composés (par id), comme le pilote borne ses
/// occurrences (`OCCURRENCES_MAX`) ; rien : tous.
/// Ce qu'elle fait :
///   1. les liens comptés du nœud (`links_typed`) de compte positif, regroupés par rôle : le nombre de cibles, la somme des comptes ;
///   2. les composés de `containing`, triés, sans doublon, bornés à `limit` ; pour chacun de compte positif : sa tête, ses parties ; les
///      rôles où le nœud est la partie (ni l'ancrage `dans` ni l'`octet`) ; les rôles des autres parties (mêmes exclusions) ; chaque
///      couple (rôle du nœud, rôle de l'autre) compté une fois par composé, avec le compte du composé ;
///   3. les deux listes triées par clé.
pub fn exits_of<R: Read + ?Sized>(reader: &R, node_id: NodeId, containing: Vec<NodeId>, limit: Option<usize>) -> Exits {
    let mut links: BTreeMap<NodeId, (u32, Count)> = BTreeMap::new();
    for (role_node_id, _, count) in reader.links_typed(node_id) {
        if count > 0 {
            let entry = links.entry(role_node_id).or_insert((0, 0));
            entry.0 += 1;
            entry.1 += count;
        }
    }
    let mut compounds = containing;
    compounds.sort_unstable();
    compounds.dedup();
    if let Some(limit) = limit {
        compounds.truncate(limit);
    }
    let identity = |role_node_id: NodeId| role_node_id == DANS || role_node_id == OCTET;
    let mut events: BTreeMap<(NodeId, NodeId, NodeId), (u32, Count)> = BTreeMap::new();
    for compound_node_id in compounds {
        let count = reader.compound_count(compound_node_id).unwrap_or(0);
        if count == 0 {
            continue;
        }
        let Some(head_node_id) = reader.head(compound_node_id) else { continue };
        let parts = reader.parts(compound_node_id);
        let own: BTreeSet<NodeId> = parts.iter().filter(|&&(role, part)| part == node_id && !identity(role)).map(|&(role, _)| role).collect();
        if own.is_empty() {
            continue;
        }
        let others: BTreeSet<NodeId> = parts.iter().filter(|&&(role, part)| part != node_id && !identity(role)).map(|&(role, _)| role).collect();
        for &role_node_id in &own {
            for &other_role_node_id in &others {
                let entry = events.entry((head_node_id, role_node_id, other_role_node_id)).or_insert((0, 0));
                entry.0 += 1;
                entry.1 += count;
            }
        }
    }
    Exits {
        links: links.into_iter().map(|(role, (targets, count))| LinkExit { role, targets, count }).collect(),
        events: events
            .into_iter()
            .map(|((head, role, other_role), (compounds, count))| EventExit { head, role, other_role, compounds, count })
            .collect(),
    }
}

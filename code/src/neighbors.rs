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
/// Un nœud inconnu rend rien ; un nœud répété est rendu deux fois. C'est `neighbors_filtered` sans sous-arbre ni borne entrante.
pub fn neighbors_of<R: Read + ?Sized>(reader: &R, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Vec<Neighbor> {
    neighbors_filtered(reader, node_ids, families, limit, incoming, None, None)
}

/// Le sous-arbre d'un calque, avec mémo (D152) : « ce nœud est-il dans ce calque, à un étage quelconque ? » posé des milliers de fois
/// par requête. Deux raccourcis par les étendues (`Read::span`) : un nœud dont l'étendue est dans le FICHIER `within` est dedans ; quand
/// `within` a lui-même une étendue (une fonction, une classe), un nœud du même fichier est dedans si son étendue est contenue dans la sienne ;
/// un nœud d'un autre fichier remonte depuis ce FICHIER (mémo par fichier : quelques dizaines de remontées pour 80 000 arêtes). Sans
/// étendue (une notion, un calque sans étendue, un nœud neuf d'une version), la règle de `form::in_calque_many` : remonter par
/// `calque::parent` jusqu'au calque, à un nœud déjà jugé ou à la racine, chaque nœud de la chaîne gardant la réponse.
pub struct Subtree {
    calque_node_id: NodeId,
    calque_span: Option<(NodeId, u32, u32)>,
    verdicts: rustc_hash::FxHashMap<NodeId, bool>,
    chain: Vec<NodeId>,
}

impl Subtree {
    /// new — Exemple : `Subtree::new(&view, dates_py)`. Ce qu'elle fait : garde le calque et son étendue (rien pour un fichier, un dossier).
    pub fn new<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId) -> Subtree {
        Subtree { calque_node_id, calque_span: reader.span(calque_node_id), verdicts: rustc_hash::FxHashMap::default(), chain: Vec::new() }
    }

    /// contains — Exemple : `contains(&view, appel)` vrai pour un appel écrit dans `dates.py` quand le sous-arbre est `dates.py` ou le projet,
    /// faux quand il est `vers_takalaya.py`. Ce qu'elle fait : les raccourcis par les étendues, sinon `climb`.
    pub fn contains<R: Read + ?Sized>(&mut self, reader: &R, node_id: NodeId) -> bool {
        if node_id == self.calque_node_id {
            return true;
        }
        match reader.span(node_id) {
            Some((file_node_id, start, end)) => {
                if file_node_id == self.calque_node_id {
                    return true;
                }
                match self.calque_span {
                    Some((calque_file_node_id, calque_start, calque_end)) if calque_file_node_id == file_node_id => calque_start <= start && end <= calque_end,
                    Some(_) => false, // le calque a une étendue dans un autre fichier : rien de ce fichier-ci n'est dedans
                    None => self.climb(reader, file_node_id),
                }
            }
            None => self.climb(reader, node_id),
        }
    }

    /// climb — Ce qu'elle fait : la remontée par `calque::parent` avec mémo (la règle de `form::in_calque_many`).
    fn climb<R: Read + ?Sized>(&mut self, reader: &R, node_id: NodeId) -> bool {
        self.chain.clear();
        let mut current_node_id = node_id;
        let verdict = loop {
            if current_node_id == self.calque_node_id {
                break true;
            }
            if let Some(&known) = self.verdicts.get(&current_node_id) {
                break known;
            }
            if self.chain.len() >= crate::calque::PATH_GUARD || self.chain.contains(&current_node_id) {
                break false;
            }
            self.chain.push(current_node_id);
            match crate::calque::parent(reader, current_node_id) {
                Some(parent_node_id) => current_node_id = parent_node_id,
                None => break false,
            }
        };
        for &seen_node_id in &self.chain {
            self.verdicts.insert(seen_node_id, verdict);
        }
        verdict
    }
}

/// neighbors_filtered — À quoi ça sert (D152, D153) : `neighbors_of` avec deux filtres de plus. `within` (D152) : seules les arêtes dont
/// l'AUTRE bout (la cible d'une sortante, la source d'une entrante) est dans le sous-arbre de ce calque — le sous-arbre où la version est
/// posée : ce que le masque refuserait n'est pas offert (F2 : 1 511 refus `délier` hors sous-arbre). `incoming_limit` (D153) : au plus k
/// arêtes entrantes par nœud, les k premières dans l'ordre des clés (famille, rôle, source croissante), lues par `edges_in_visit` qui
/// s'arrête : les 14 millions de `référence` entrantes d'un natif ne sont jamais construites ; `incoming_counts` dit à côté combien il y en
/// avait. Les deux bornes entrantes (`limit`, `incoming_limit`) se cumulent : la plus petite vaut.
/// Exemple (la fixture) : `neighbors_filtered(&[f], Some(&[structure]), None, true, Some(a_py), None)` rend `(x_read, dans, f)` et les trois
/// appels de `a.py`, pas celui de `b.py` ; `(…, None, Some(2))` rend `(x_read, dans, f)` et le premier appel. Un `within` qui n'est pas un
/// calque filtre tout (rien n'est dans son sous-arbre, sauf lui-même).
/// Ce qu'elle fait : la règle de `neighbors_of`, chaque arête passant en plus par `Subtree::contains` (mémo par requête) ; les entrantes par
/// rappel, arrêté à la borne.
pub fn neighbors_filtered<R: Read + ?Sized>(reader: &R, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool, within: Option<NodeId>, incoming_limit: Option<usize>) -> Vec<Neighbor> {
    let structure_family = reader.layout().families.structure;
    let keeps = |family: u8| families.is_none_or(|wanted| wanted.contains(&family));
    // une arête de structure appartient à un composé (sa source) : celles d'un composé retiré (compte 0, `version_retire`) ne comptent
    // pas, comme dans `exits_of` ; le compte de chaque composé est lu une fois par requête
    let mut alive: rustc_hash::FxHashMap<NodeId, bool> = rustc_hash::FxHashMap::default();
    let mut live = |compound_node_id: NodeId| -> bool {
        *alive.entry(compound_node_id).or_insert_with(|| reader.compound_count(compound_node_id).unwrap_or(0) > 0)
    };
    let mut subtree = within.map(|calque_node_id| Subtree::new(reader, calque_node_id));
    let mut inside = |node_id: NodeId| -> bool { subtree.as_mut().is_none_or(|subtree| subtree.contains(reader, node_id)) };
    let out_limit = limit.unwrap_or(usize::MAX);
    let in_limit = limit.unwrap_or(usize::MAX).min(incoming_limit.unwrap_or(usize::MAX));
    let mut neighbors: Vec<Neighbor> = Vec::new();
    for &node_id in node_ids {
        let mut kept = 0usize;
        for (family, role_node_id, target_node_id, count) in reader.edges_out(node_id) {
            if kept >= out_limit {
                break;
            }
            if count > 0 && keeps(family) && (family != structure_family || live(node_id)) && inside(target_node_id) {
                neighbors.push((node_id, role_node_id, target_node_id, family));
                kept += 1;
            }
        }
        if incoming && in_limit > 0 {
            let mut kept = 0usize;
            reader.edges_in_visit(node_id, &mut |family, role_node_id, source_node_id, count| {
                if count > 0 && keeps(family) && (family != structure_family || live(source_node_id)) && inside(source_node_id) {
                    neighbors.push((source_node_id, role_node_id, node_id, family));
                    kept += 1;
                }
                kept < in_limit
            });
        }
    }
    neighbors
}

/// incoming_counts — À quoi ça sert (D153) : le nombre d'entrées de la table entrante de chaque nœud, dans les familles demandées (toutes si
/// rien), SANS parcourir la table (`Read::in_slices` : une recherche dichotomique par tranche sur l'archive) : Python compare ce compte aux
/// arêtes rendues sous `incoming_limit` et sait qu'il y a eu coupe. Les comptes à 0 et les composés retirés sont comptés (la table les garde).
/// Exemple : `incoming_counts(&[f, army], None)` rend `[5, 1]`. Ce qu'elle fait : la somme des tailles des tranches retenues.
pub fn incoming_counts<R: Read + ?Sized>(reader: &R, node_ids: &[NodeId], families: Option<&[u8]>) -> Vec<usize> {
    node_ids
        .iter()
        .map(|&node_id| reader.in_slices(node_id).into_iter().filter(|&(family, _, _)| families.is_none_or(|wanted| wanted.contains(&family))).map(|(_, _, size)| size).sum())
        .collect()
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

    /// neighbors_filtered — Ce qu'elle fait (D152, D153) : `neighbors_filtered` sur la mémoire (sous-arbre, borne entrante).
    pub fn neighbors_filtered(&self, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool, within: Option<NodeId>, incoming_limit: Option<usize>) -> Vec<Neighbor> {
        neighbors_filtered(&self.memory, node_ids, families, limit, incoming, within, incoming_limit)
    }

    /// version_neighbors_filtered — Ce qu'elle fait (D152, D153) : `neighbors_filtered` sur le pli de la version.
    #[allow(clippy::too_many_arguments)] // les sept paramètres de `neighbors_filtered` plus la version
    pub fn version_neighbors_filtered(&self, version_id: crate::version::VersionId, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool, within: Option<NodeId>, incoming_limit: Option<usize>) -> Result<Vec<Neighbor>, crate::TakalayaError> {
        Ok(neighbors_filtered(&self.version_reader(version_id)?, node_ids, families, limit, incoming, within, incoming_limit))
    }

    /// incoming_counts — Ce qu'elle fait (D153) : `incoming_counts` sur la mémoire.
    pub fn incoming_counts(&self, node_ids: &[NodeId], families: Option<&[u8]>) -> Vec<usize> {
        incoming_counts(&self.memory, node_ids, families)
    }
}

impl crate::archive::ArchivedView {
    /// neighbors — À quoi ça sert (D148) : le voisinage lu dans le fichier mappé, rien n'est chargé : sur `code-stdlib.rkyv`, 2 000 nœuds
    /// en un tour (chiffre dans le rapport). Ce qu'elle fait : `neighbors_of` sur l'archive.
    pub fn neighbors(&self, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool) -> Vec<Neighbor> {
        neighbors_of(self, node_ids, families, limit, incoming)
    }

    /// neighbors_filtered — Ce qu'elle fait (D152, D153) : `neighbors_filtered` sur l'archive.
    pub fn neighbors_filtered(&self, node_ids: &[NodeId], families: Option<&[u8]>, limit: Option<usize>, incoming: bool, within: Option<NodeId>, incoming_limit: Option<usize>) -> Vec<Neighbor> {
        neighbors_filtered(self, node_ids, families, limit, incoming, within, incoming_limit)
    }

    /// incoming_counts — Ce qu'elle fait (D153) : `incoming_counts` sur l'archive (les tranches par recherche dichotomique, D150).
    pub fn incoming_counts(&self, node_ids: &[NodeId], families: Option<&[u8]>) -> Vec<usize> {
        incoming_counts(self, node_ids, families)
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
        self.neighbors_filtered(global_ids, families, limit, incoming, None, None)
    }

    /// neighbors_filtered — Ce qu'elle fait (D152, D153) : la règle de `neighbors`, avec le sous-arbre (`within`, un id global : seuls les nœuds de
    /// SA base peuvent y être) et la borne entrante.
    pub fn neighbors_filtered(&self, global_ids: &[u64], families: Option<&[u8]>, limit: Option<usize>, incoming: bool, within: Option<u64>, incoming_limit: Option<usize>) -> Vec<(u64, u64, u64, u8)> {
        let mut neighbors: Vec<(u64, u64, u64, u8)> = Vec::new();
        let within_home = within.and_then(|global_within| self.home(global_within).map(|(base_index, _, local_id)| (base_index, local_id)));
        for &global_id in global_ids {
            let Some((base_index, view, local_id)) = self.home(global_id) else { continue };
            let local_within = match (within, within_home) {
                (None, _) => None,
                (Some(_), Some((within_base, local_within))) if within_base == base_index => Some(local_within),
                _ => continue, // le sous-arbre est dans une autre base : aucune arête de ce nœud n'y mène
            };
            for (source_node_id, role_node_id, target_node_id, family) in view.neighbors_filtered(&[local_id], families, limit, incoming, local_within, incoming_limit) {
                neighbors.push((self.globalize(base_index, source_node_id), self.globalize(base_index, role_node_id), self.globalize(base_index, target_node_id), family));
            }
        }
        neighbors
    }

    /// incoming_counts — Ce qu'elle fait (D153) : le compte entrant de chaque id global, dans sa base ; un id hors des bases rend 0.
    pub fn incoming_counts(&self, global_ids: &[u64], families: Option<&[u8]>) -> Vec<usize> {
        global_ids.iter().map(|&global_id| self.home(global_id).map(|(_, view, local_id)| view.incoming_counts(&[local_id], families)[0]).unwrap_or(0)).collect()
    }
}

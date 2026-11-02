//! Les lectures de la mémoire ARCHIVÉE (étape 8, pas 5, étendu pour Wikipédia entier — D60) : les mêmes lectures que `reads.rs`,
//! `compound.rs`, `pmi.rs` et `columns.rs`, mais sur les octets du fichier mappé, SANS reconstruire `Memory`. Chaque entier archivé
//! se relit par `to_native` ; un tuple archivé est un `ArchivedTuple2` dont on lit `.0` et `.1` ; une table archivée se consulte par
//! `get_with` (une clé native et une fonction de comparaison avec la clé archivée). Un `ArchivedBTreeMap` n'a pas de recherche par
//! plage : une tranche d'une grande table (`Large`, plus de 8 arêtes) se lit en parcourant la table triée (`skip_while` /
//! `take_while`) ; une lecture ponctuelle (`get`) y reste une recherche binaire (`get_key_value_with`).
//!
//! Pourquoi deux fois les mêmes lectures : la forme native (`Adj<V>`, `Vec`, `BTreeMap`) et la forme archivée (`ArchivedAdj<V>`,
//! `ArchivedVec`, `ArchivedBTreeMap`) n'ont pas les mêmes types ni les mêmes méthodes ; un trait commun demanderait de réécrire les
//! lectures natives sur des itérateurs boîtés et de remesurer T5.7 et T8.7. Ce qui est partagé : le trait `Read` (`layer.rs`), donc
//! tout `walk.rs`, et la présentation de la façade (`archive.rs`, le tri `sorted_by_count`).
use super::adj::{ArchivedEdge, ArchivedKey};
use super::*;
use rkyv::rend::u32_le;

/// Ce qu'une valeur archivée d'arête sait dire : son compte, et son PMI (0 pour un miroir, qui n'en porte pas — D57).
pub(crate) trait ArchivedValue {
    fn count(&self) -> Count;
    fn pmi(&self) -> PMI;
}

impl ArchivedValue for ArchivedEdge {
    fn count(&self) -> Count {
        self.count.to_native()
    }
    fn pmi(&self) -> PMI {
        self.pmi.to_native()
    }
}

impl ArchivedValue for u32_le {
    fn count(&self) -> Count {
        self.to_native()
    }
    fn pmi(&self) -> PMI {
        0.0
    }
}

/// native_key — Ce qu'elle fait : une `Key` native depuis une clé archivée (un `u8` se lit tel quel, deux `to_native`).
fn native_key(archived_key: &ArchivedKey) -> Key {
    Key { family: archived_key.family, role: archived_key.role.to_native(), node: archived_key.node.to_native() }
}

/// archived_family_role — Ce qu'elle fait : la paire (famille, rôle) d'une clé archivée, en natif, pour les recherches binaires.
fn archived_family_role(archived_key: &ArchivedKey) -> (u8, NodeId) {
    (archived_key.family, archived_key.role.to_native())
}

/// famrole_range — À quoi ça sert : la plage d'une table archivée dont la paire (famille, rôle) est entre deux bornes incluses : une
/// tranche (famille, rôle) quand les bornes sont égales, une famille entière sinon (D61 : la paire, plus un `u32` empaqueté).
/// Exemple : `famrole_range(table, (1, agent), (1, agent))` rend les cibles du rôle agent dans la famille 1.
/// Ce qu'elle fait : deux `partition_point` sur le tableau trié (D92 : toute table archivée est un tableau trié, le gel à la
/// sauvegarde), puis la plage, chaque clé reconvertie en natif. `A` est la valeur archivée (`ArchivedEdge` ou `u32_le`).
fn famrole_range<A>(entries: &ArchivedEntries<A>, low_famrole: (u8, NodeId), high_famrole: (u8, NodeId)) -> impl Iterator<Item = (Key, &A)> + '_ {
    let low = entries.partition_point(|entry| archived_family_role(&entry.0) < low_famrole);
    let high = low + entries[low..].partition_point(|entry| archived_family_role(&entry.0) <= high_famrole);
    entries[low..high].iter().map(|entry| (native_key(&entry.0), &entry.1))
}

/// Une table archivée vue par ses entrées : (clé archivée, valeur archivée), triées (D92). `ArchivedAdj<Edge>` et `ArchivedAdj<Count>`
/// sont ce type pour `A = ArchivedEdge` et `A = u32_le` ; l'écrire par sa valeur archivée laisse le compilateur déduire `A`.
type ArchivedEntries<A> = rkyv::vec::ArchivedVec<rkyv::tuple::ArchivedTuple2<ArchivedKey, A>>;

/// slice_entries — Ce qu'elle fait : `famrole_range` avec les deux bornes égales : la tranche d'un (famille, rôle).
fn slice_entries<A>(entries: &ArchivedEntries<A>, famrole: (u8, NodeId)) -> impl Iterator<Item = (Key, &A)> + '_ {
    famrole_range(entries, famrole, famrole)
}

/// family_entries — Ce qu'elle fait : `famrole_range` sur toute une famille : de (famille, 0) à (famille, `u32::MAX`).
fn family_entries<A>(entries: &ArchivedEntries<A>, family: u8) -> impl Iterator<Item = (Key, &A)> + '_ {
    famrole_range(entries, (family, 0), (family, NodeId::MAX))
}

/// slice_count — Ce qu'elle fait (D102) : le nombre d'arêtes de la tranche d'un (famille, rôle), par deux recherches binaires, sans les lire.
fn slice_count<A>(entries: &ArchivedEntries<A>, famrole: (u8, NodeId)) -> usize {
    let low = entries.partition_point(|entry| archived_family_role(&entry.0) < famrole);
    low.max(entries.partition_point(|entry| archived_family_role(&entry.0) <= famrole)) - low
}

/// get — À quoi ça sert : une lecture ponctuelle : la valeur d'une clé dans une table archivée.
/// Exemple : `get(table de guitare, Key::new(1, assoc, corde))` rend l'arête de compte 12 400.
/// Ce qu'elle fait : une recherche binaire qui compare le triplet (famille, rôle, cible) de chaque entrée, reconverti en natif, à
/// celui de la clé.
fn get<A>(entries: &ArchivedEntries<A>, key: Key) -> Option<&A> {
    entries.binary_search_by(|entry| native_key(&entry.0).cmp(&key)).ok().map(|index| &entries[index].1)
}

impl ArchivedMemory {
    /// layout — À quoi ça sert : la disposition de la base archivée (D58), lue dans le fichier.
    /// Exemple : une base sauvée avec `stats: 1` rend `stats: 1` ; `kind` vaut 1 (le réservé « kind »).
    /// Ce qu'elle fait : recopie les quatre familles (un `u8` archivé est un `u8`), `kind`, `anchor`, `occurrence` et `rule` par `to_native`.
    pub fn layout(&self) -> Layout {
        let archived = &self.layout.families;
        Layout {
            families: Families { structure: archived.structure, stats: archived.stats, nature: archived.nature, derived: archived.derived },
            kind: self.layout.kind.to_native(),
            anchor: self.layout.anchor.to_native(),
            occurrence: self.layout.occurrence.to_native(),
            rule: self.layout.rule.to_native(),
        }
    }

    /// node — Ce qu'elle fait : le nœud archivé d'un id ; rien pour l'id 0 (la case 0 est un trou, D52.1) ; dans un magasin dense, la
    /// case à cet index ; dans un creux, l'entrée de la table archivée (la clé convertie en `u32_le`).
    fn node(&self, node_id: NodeId) -> Option<&ArchivedNode> {
        if node_id == 0 {
            return None;
        }
        match &self.nodes {
            ArchivedNodeStore::Dense(nodes) => nodes.get(node_id as usize),
            ArchivedNodeStore::Sparse(nodes) => nodes.get(&u32_le::from_native(node_id)),
        }
    }

    /// exists — Exemple : vrai pour un id alloué, faux pour 0 et au-delà. Ce qu'elle fait : `self.node(node_id).is_some()`.
    pub fn exists(&self, node_id: NodeId) -> bool {
        self.node(node_id).is_some()
    }

    /// node_out — À quoi ça sert : la table sortante archivée d'un nœud. Exemple : `node_out(guitare)` ; `node_out(0)` rend rien.
    /// Ce qu'elle fait : `self.node(node_id).map(|node| &node.out)`.
    pub fn node_out(&self, node_id: NodeId) -> Option<&ArchivedAdj<Edge>> {
        self.node(node_id).map(|node| &node.out)
    }

    /// node_in — À quoi ça sert : la table entrante archivée (le miroir : des comptes seuls, D57). Exemple : `node_in(corde)`.
    /// Ce qu'elle fait : `self.node(node_id).map(|node| &node.r#in)`.
    pub fn node_in(&self, node_id: NodeId) -> Option<&ArchivedAdj<Count>> {
        self.node(node_id).map(|node| &node.r#in)
    }

    /// margin — Ce qu'elle fait : la marge archivée du nœud (le `m(x)` du PMI, D53), 0 s'il n'existe pas.
    pub fn margin(&self, node_id: NodeId) -> u64 {
        self.node(node_id).map(|node| node.margin.to_native()).unwrap_or(0)
    }

    /// ids — À quoi ça sert : les ids existants, pour les parcours de toute la base (un magasin dense : 1..len).
    /// Exemple : une base de 60 nœuds rend 1 à 60. Ce qu'elle fait : la plage du dense, ou les clés du creux (en natif).
    pub fn ids(&self) -> Vec<NodeId> {
        match &self.nodes {
            ArchivedNodeStore::Dense(nodes) => (1..nodes.len() as NodeId).collect(),
            ArchivedNodeStore::Sparse(nodes) => nodes.keys().map(|key| key.to_native()).collect(),
        }
    }

    // ════ les lectures d'une famille (le miroir de `reads.rs`) ════

    /// weight — Exemple : `weight(army, 1, agent, build)` rend `Some(3)`. Ce qu'elle fait : `get` de la clé (famille, rôle, cible) dans
    /// la table sortante, le compte en natif.
    pub fn weight(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        get(self.node_out(source_node_id)?, Key::new(family, role_node_id, target_node_id)).map(ArchivedValue::count)
    }

    /// pmi — Exemple : après `sleep()` puis `save`, `pmi(army, agent, build)` rend le PMI calculé. Ce qu'elle fait : `get` de la clé
    /// dans la famille comptée du `Layout`, le PMI en natif.
    pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
        get(self.node_out(source_node_id)?, Key::new(self.layout().families.stats, role_node_id, target_node_id)).map(ArchivedValue::pmi)
    }

    /// has — Ce qu'elle fait : `self.weight(…).is_some()`.
    pub fn has(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
        self.weight(source_node_id, family, role_node_id, target_node_id).is_some()
    }

    /// weight_all — Exemple : `weight_all(army, 1, build)` rend `Some(5)` (3 en agent + 2 en patient) ; vers une cible sans lien, rien.
    /// Ce qu'elle fait : parcourt la famille de la table sortante, somme les comptes dont la cible est demandée ; rien s'il n'y en a aucun.
    pub fn weight_all(&self, source_node_id: NodeId, family: u8, target_node_id: NodeId) -> Option<Count> {
        let mut sum: Count = 0;
        let mut found = false;
        for (key, edge) in family_entries(self.node_out(source_node_id)?, family) {
            if key.node == target_node_id {
                sum += edge.count();
                found = true;
            }
        }
        found.then_some(sum)
    }

    /// links — Exemple : `links(army, 1, agent)` rend `[(build, 3)]`. Ce qu'elle fait : la tranche (famille, rôle) de la table
    /// sortante, en (cible, compte), dans l'ordre des cibles (le tri par compte est à la façade).
    pub fn links(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        match self.node_out(source_node_id) {
            Some(adjacency) => slice_entries(adjacency, Key::famrole(family, role_node_id)).map(|(key, edge)| (key.node, edge.count())).collect(),
            None => Vec::new(),
        }
    }

    /// links_all — Exemple : `links_all(army, 1)` rend `[(build, 5)]`. Ce qu'elle fait : une table de cible vers somme, remplie par
    /// toute la famille de la table sortante ; rendue en liste (non triée).
    pub fn links_all(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, Count)> {
        let Some(adjacency) = self.node_out(source_node_id) else {
            return Vec::new();
        };
        let mut sums: FxHashMap<NodeId, Count> = FxHashMap::default();
        for (key, edge) in family_entries(adjacency, family) {
            *sums.entry(key.node).or_insert(0) += edge.count();
        }
        sums.into_iter().collect()
    }

    /// links_typed — Exemple : `links_typed(army, 1)` rend `[(agent, build, 3), (patient, destroy, 1)]`. Ce qu'elle fait : toute la
    /// famille de la table sortante en (rôle, cible, compte).
    pub fn links_typed(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, NodeId, Count)> {
        match self.node_out(source_node_id) {
            Some(adjacency) => family_entries(adjacency, family).map(|(key, edge)| (key.role(), key.node, edge.count())).collect(),
            None => Vec::new(),
        }
    }

    /// edges_with_pmi — À quoi ça sert : les arêtes d'une famille avec leur compte ET leur PMI : ce dont `links_pmi` et `links_lmi`
    /// (la façade) font leurs sommes par cible.
    /// Exemple : `edges_with_pmi(water, 1)` contient `(1‖assoc, oxygen, 12, 3.1)`.
    /// Ce qu'elle fait : toute la famille de la table sortante en (clé, compte, PMI).
    pub fn edges_with_pmi(&self, source_node_id: NodeId, family: u8) -> Vec<(Key, Count, PMI)> {
        match self.node_out(source_node_id) {
            Some(adjacency) => family_entries(adjacency, family).map(|(key, edge)| (key, edge.count(), edge.pmi())).collect(),
            None => Vec::new(),
        }
    }

    /// out_range_visit — Ce qu'elle fait (D149) : la plage (famille, rôle) de la table sortante, dans l'ordre des clés, par rappel (ce que
    /// `FoldBase::base_out_range` demande d'une archive).
    pub fn out_range_visit(&self, source_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(Key, Count)) {
        if let Some(adjacency) = self.node_out(source_node_id) {
            for (key, edge) in famrole_range(adjacency, low, high) {
                visit(key, edge.count());
            }
        }
    }

    /// in_range_visit — Ce qu'elle fait (D149) : la même plage de la table entrante.
    pub fn in_range_visit(&self, target_node_id: NodeId, low: (u8, NodeId), high: (u8, NodeId), visit: &mut dyn FnMut(Key, Count)) {
        if let Some(adjacency) = self.node_in(target_node_id) {
            for (key, count) in famrole_range(adjacency, low, high) {
                visit(key, count.count());
            }
        }
    }

    /// out_get — Ce qu'elle fait (D149) : le compte d'une arête sortante, ou rien.
    pub fn out_get(&self, source_node_id: NodeId, key: Key) -> Option<Count> {
        self.node_out(source_node_id).and_then(|adjacency| get(adjacency, key)).map(|edge| edge.count())
    }

    /// all_out — À quoi ça sert (D148) : toute la table sortante d'un nœud, toutes familles, dans l'ordre des clés, en (clé, compte).
    /// Exemple : `all_out(e)` rend la tête, les parties et l'ancrage de `e`. Ce qu'elle fait : chaque entrée reconvertie en natif.
    pub fn all_out(&self, source_node_id: NodeId) -> Vec<(Key, Count)> {
        match self.node_out(source_node_id) {
            Some(adjacency) => adjacency.iter().map(|entry| (native_key(&entry.0), entry.1.count())).collect(),
            None => Vec::new(),
        }
    }

    /// first_link — Ce qu'elle fait (D152) : la première cible d'une tranche (famille, rôle) de la table sortante, sans construire de liste (le
    /// `dans` d'un calque, le `rang` d'un rôle : les lectures que `calque::parent` et `general_role` posent à chaque remontée).
    pub fn first_link(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.node_out(source_node_id).and_then(|adjacency| slice_entries(adjacency, (family, role_node_id)).next().map(|(key, _)| key.node))
    }

    /// in_degree — Ce qu'elle fait (D150) : la longueur de la table entrante archivée, sans la parcourir (0 pour un nœud inconnu).
    pub fn in_degree(&self, target_node_id: NodeId) -> usize {
        self.node_in(target_node_id).map(|adjacency| adjacency.len()).unwrap_or(0)
    }

    /// in_visit — Ce qu'elle fait (D153) : la table entrante parcourue en place, dans l'ordre des clés, arrêtée quand le rappel rend faux.
    pub fn in_visit(&self, target_node_id: NodeId, visit: &mut dyn FnMut(u8, NodeId, NodeId, Count) -> bool) {
        if let Some(adjacency) = self.node_in(target_node_id) {
            for entry in adjacency.iter() {
                let key = native_key(&entry.0);
                if !visit(key.family(), key.role(), key.node, entry.1.count()) {
                    return;
                }
            }
        }
    }

    /// in_slices — Ce qu'elle fait (D150, D153) : les tranches (famille, rôle, nombre d'entrées) de la table entrante, de tranche en tranche
    /// par `partition_point` (une table de 14 millions d'entrées sur une dizaine de rôles se résume en une dizaine de recherches dichotomiques).
    pub fn in_slices(&self, target_node_id: NodeId) -> Vec<(u8, NodeId, usize)> {
        let mut slices: Vec<(u8, NodeId, usize)> = Vec::new();
        let Some(adjacency) = self.node_in(target_node_id) else { return slices };
        let mut start = 0usize;
        while start < adjacency.len() {
            let famrole = archived_family_role(&adjacency[start].0);
            let end = start + adjacency[start..].partition_point(|entry| archived_family_role(&entry.0) <= famrole);
            slices.push((famrole.0, famrole.1, end - start));
            start = end;
        }
        slices
    }

    /// first_source — Ce qu'elle fait (D150) : la première source de la tranche (famille, rôle) de la table entrante, ou rien.
    pub fn first_source(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Option<NodeId> {
        self.node_in(target_node_id).and_then(|adjacency| slice_entries(adjacency, (family, role_node_id)).next().map(|(key, _)| key.node))
    }

    /// all_in — Ce qu'elle fait (D148) : toute la table entrante (le miroir) d'un nœud, en (clé, compte), dans l'ordre des clés.
    pub fn all_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)> {
        match self.node_in(target_node_id) {
            Some(adjacency) => adjacency.iter().map(|entry| (native_key(&entry.0), entry.1.count())).collect(),
            None => Vec::new(),
        }
    }

    /// sources — Exemple : `sources(build, 1, agent)` rend `[army]`. Ce qu'elle fait : la tranche (famille, rôle) de la table entrante,
    /// en ids de sources, dans l'ordre des ids.
    pub fn sources(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        match self.node_in(target_node_id) {
            Some(adjacency) => slice_entries(adjacency, Key::famrole(family, role_node_id)).map(|(key, _)| key.node).collect(),
            None => Vec::new(),
        }
    }

    /// sources_all — Exemple : `sources_all(eat, 1)` rend `[(cat, 6), (mouse, 6)]`. Ce qu'elle fait : la famille de la table entrante,
    /// les comptes additionnés par source.
    pub fn sources_all(&self, target_node_id: NodeId, family: u8) -> Vec<(NodeId, Count)> {
        let Some(adjacency) = self.node_in(target_node_id) else {
            return Vec::new();
        };
        let mut sums: FxHashMap<NodeId, Count> = FxHashMap::default();
        for (key, count) in family_entries(adjacency, family) {
            *sums.entry(key.node).or_insert(0) += count.count();
        }
        sums.into_iter().collect()
    }

    /// sources_all_top — Ce qu'elle fait (D95) : les sommes de `sources_all`, cumulées dans le tableau du fil (`accumulate_counts`)
    /// pour une archive dense, puis `top_ranked(…, limit, by_count_then_id)`.
    pub fn sources_all_top(&self, target_node_id: NodeId, family: u8, limit: usize) -> Vec<(NodeId, Count)> {
        let capacity = match &self.nodes {
            ArchivedNodeStore::Dense(nodes) => nodes.len(),
            ArchivedNodeStore::Sparse(_) => return top_ranked(self.sources_all(target_node_id, family), limit, by_count_then_id),
        };
        let Some(adjacency) = self.node_in(target_node_id) else { return Vec::new() };
        let sums = accumulate_counts(capacity, |add| {
            for (key, count) in family_entries(adjacency, family) {
                add(key.node, count.count());
            }
        });
        top_ranked(sums, limit, by_count_then_id)
    }

    /// out_count — Ce qu'elle fait : la somme des comptes sortants d'une famille (ce par quoi `Diffuse` divise).
    pub fn out_count(&self, source_node_id: NodeId, family: u8) -> Count {
        self.node_out(source_node_id).map(|adjacency| family_entries(adjacency, family).map(|(_, edge)| edge.count()).sum()).unwrap_or(0)
    }

    // ════ les composés (le miroir de `compound.rs`) ════

    /// kind_famrole — Ce qu'elle fait : `Key::famrole(families.structure, kind)` lu dans le `Layout` archivé : la paire de la tête.
    fn kind_famrole(&self) -> (u8, NodeId) {
        let layout = self.layout();
        Key::famrole(layout.families.structure, layout.kind)
    }

    /// head — Exemple : `head(61)` rend `Some(56)` ; `head(57)` rend rien. Ce qu'elle fait : la cible de la première arête de la tranche
    /// (structure, kind) de la table sortante.
    pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
        slice_entries(self.node_out(compound_node_id)?, self.kind_famrole()).next().map(|(key, _)| key.node)
    }

    /// is_compound — Ce qu'elle fait : `self.head(node_id).is_some()`.
    pub fn is_compound(&self, node_id: NodeId) -> bool {
        self.head(node_id).is_some()
    }

    /// compound_count — Exemple : `compound_count(61)` rend `Some(2)` ; `compound_count(57)`, rien. Ce qu'elle fait : le compte de la
    /// première arête de la tranche (structure, kind).
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
        slice_entries(self.node_out(compound_node_id)?, self.kind_famrole()).next().map(|(_, edge)| edge.count())
    }

    /// parts — Exemple : `parts(61)` rend `[(agent, army), (patient, dam)]`. Ce qu'elle fait : la famille des structures de la table
    /// sortante, sans l'arête `kind`, en (rôle, partie).
    pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        let layout = self.layout();
        match self.node_out(compound_node_id) {
            Some(adjacency) => family_entries(adjacency, layout.families.structure)
                .filter(|(key, _)| key.role() != layout.kind)
                .map(|(key, _)| (key.role(), key.node))
                .collect(),
            None => Vec::new(),
        }
    }

    /// part — Exemple : `part(61, agent)` rend `Some(army)`. Ce qu'elle fait : la première arête de la tranche (structure, rôle).
    pub fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        slice_entries(self.node_out(compound_node_id)?, Key::famrole(self.layout().families.structure, role_node_id)).next().map(|(key, _)| key.node)
    }

    /// has_part — Ce qu'elle fait : `self.has(composé, structure, rôle, partie)`.
    pub fn has_part(&self, compound_node_id: NodeId, role_node_id: NodeId, part_node_id: NodeId) -> bool {
        self.has(compound_node_id, self.layout().families.structure, role_node_id, part_node_id)
    }

    /// occurrences — Exemple : `occurrences(army, agent)` rend `[61]`. Ce qu'elle fait : `self.sources(partie, structure, rôle)`.
    pub fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
        self.sources(part_node_id, self.layout().families.structure, role_node_id)
    }

    /// skeleton_of — Ce qu'elle fait : les clés de la famille des structures de la table sortante, en `Skeleton` ; rien si aucune.
    pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton> {
        let keys: Vec<Key> = family_entries(self.node_out(compound_node_id)?, self.layout().families.structure).map(|(key, _)| key).collect();
        if keys.is_empty() { None } else { Some(Skeleton(keys)) }
    }

    /// find — À quoi ça sert : le hash-consing en lecture : « ce composé existe-t-il ? », par l'empreinte archivée.
    /// Exemple : `find(&canonical(&layout, build, &[(agent, army), (patient, dam)]))` rend `Some(61)`.
    /// Ce qu'elle fait : l'empreinte ; l'id de la table `skeletons` archivée (`get_with` sur un `u64`), vérifié par `skeleton_of` ; sinon
    /// la liste des collisions de cette empreinte, le premier id dont le squelette est le bon.
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
        let fingerprint = skeleton.fingerprint();
        let matches = |node_id: NodeId| self.skeleton_of(node_id).as_ref() == Some(skeleton);
        if let Some(node_id) = self.skeletons.get_with(&fingerprint, |query, archived| archived.to_native() == *query).map(|id| id.to_native())
            && matches(node_id)
        {
            return Some(node_id);
        }
        self.collisions
            .get_with(&fingerprint, |query, archived| archived.to_native() == *query)?
            .iter()
            .map(|id| id.to_native())
            .find(|&collided| matches(collided))
    }

    /// is_top_level — Ce qu'elle fait : un composé dont la famille des structures de la table entrante est vide.
    pub fn is_top_level(&self, compound_node_id: NodeId) -> bool {
        self.is_compound(compound_node_id)
            && self
                .node_in(compound_node_id)
                .map(|adjacency| family_entries(adjacency, self.layout().families.structure).next().is_none())
                .unwrap_or(true)
    }

    /// depth — Ce qu'elle fait : l'algorithme de `Memory::depth` : 0 sans contenant, sinon 1 + la plus petite profondeur des contenants.
    pub fn depth(&self, compound_node_id: NodeId) -> Option<usize> {
        if !self.is_compound(compound_node_id) {
            return None;
        }
        let container_node_ids: Vec<NodeId> =
            family_entries(self.node_in(compound_node_id)?, self.layout().families.structure).map(|(key, _)| key.node).collect();
        if container_node_ids.is_empty() {
            return Some(0);
        }
        container_node_ids.iter().filter_map(|&container_node_id| self.depth(container_node_id)).min().map(|depth| depth + 1)
    }

    /// matching — Ce qu'elle fait : l'algorithme de `Memory::matching` (roadmap 02 §8.2) sur les tables archivées : les candidats de
    /// chaque contrainte (les sources de la tranche, plus celles des groupes dont le nœud est la tête pour la famille des structures),
    /// triés, intersectés depuis la liste la plus courte, les interdits écartés par `has_part`.
    pub fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
        if constraints.is_empty() {
            return Vec::new();
        }
        let layout = self.layout();
        let (structure, kind) = (layout.families.structure, layout.kind);
        // D102 : la contrainte la plus petite construit sa liste ; les autres se testent sur chaque candidat (voir `Memory::matching`)
        let slice_len = |node_id: NodeId, family: u8, role_node_id: NodeId| -> usize {
            self.node_in(node_id).map(|entries| slice_count(entries, (family, role_node_id))).unwrap_or(0)
        };
        let estimate = |&(family, role_node_id, node_id): &(u8, NodeId, NodeId)| -> usize {
            slice_len(node_id, family, role_node_id) + if family == structure { slice_len(node_id, structure, kind) } else { 0 }
        };
        let base_index = (0..constraints.len()).min_by_key(|&index| estimate(&constraints[index])).unwrap();
        let (family, role_node_id, node_id) = constraints[base_index];
        let mut candidates = self.sources(node_id, family, role_node_id);
        if family == structure {
            for group_node_id in self.occurrences(node_id, kind) {
                candidates.extend(self.sources(group_node_id, family, role_node_id));
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        let satisfies = |candidate: NodeId, &(family, role_node_id, node_id): &(u8, NodeId, NodeId)| -> bool {
            self.has(candidate, family, role_node_id, node_id)
                || (family == structure
                    && self.node_out(candidate).is_some_and(|entries| {
                        slice_entries(entries, (family, role_node_id)).any(|(key, _)| self.has(key.node, structure, kind, node_id))
                    }))
        };
        candidates
            .into_iter()
            .filter(|&candidate| constraints.iter().enumerate().all(|(index, constraint)| index == base_index || satisfies(candidate, constraint)))
            .filter(|&compound_node_id| !forbidden.iter().any(|&(role_node_id, part_node_id)| self.has_part(compound_node_id, role_node_id, part_node_id)))
            .collect()
    }

    // ════ le PMI et les voisins (le miroir de `pmi.rs`) ════

    /// closests — Ce qu'elle fait : l'algorithme de `Memory::closests` (roadmap 02 §3.3) : pour chaque arête comptée de la source, les
    /// sources de la même tranche (famille, rôle) de la table entrante de la cible, score harmonique additionné par candidat.
    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        let Some(source_out) = self.node_out(source_node_id) else {
            return Vec::new();
        };
        let stats_family = self.layout().families.stats;
        let mut scores: FxHashMap<NodeId, f32> = FxHashMap::default();
        for (outbound_key, outbound_edge) in family_entries(source_out, stats_family) {
            let outbound_count = outbound_edge.count();
            if outbound_count == 0 {
                continue;
            }
            let Some(neighbour_in) = self.node_in(outbound_key.node) else { continue };
            for (inbound_key, inbound_count) in slice_entries(neighbour_in, outbound_key.family_role()) {
                let (candidate_node_id, inbound_count) = (inbound_key.node, inbound_count.count());
                if candidate_node_id == source_node_id || inbound_count == 0 {
                    continue;
                }
                *scores.entry(candidate_node_id).or_insert(0.0) += 1.0 / (1.0 / outbound_count as f32 + 1.0 / inbound_count as f32);
            }
        }
        scores.into_iter().collect()
    }

    /// closests_top — Ce qu'elle fait (D95) : `Memory::closests_top` sur la forme archivée : le même calcul que `closests`, cumulé dans
    /// le tableau du fil, puis les `k` premiers dans l'ordre `by_score_then_id`. Une archive creuse passe par `closests`.
    pub fn closests_top(&self, source_node_id: NodeId, k: usize) -> Vec<(NodeId, f32)> {
        let capacity = match &self.nodes {
            ArchivedNodeStore::Dense(nodes) => nodes.len(),
            ArchivedNodeStore::Sparse(_) => return top_ranked(self.closests(source_node_id), k, by_score_then_id),
        };
        let Some(source_out) = self.node_out(source_node_id) else {
            return Vec::new();
        };
        let stats_family = self.layout().families.stats;
        let scores = accumulate_scores(capacity, |add| {
            for (outbound_key, outbound_edge) in family_entries(source_out, stats_family) {
                let outbound_count = outbound_edge.count();
                if outbound_count == 0 {
                    continue;
                }
                let Some(neighbour_in) = self.node_in(outbound_key.node) else { continue };
                for (inbound_key, inbound_count) in slice_entries(neighbour_in, outbound_key.family_role()) {
                    let (candidate_node_id, inbound_count) = (inbound_key.node, inbound_count.count());
                    if candidate_node_id == source_node_id || inbound_count == 0 {
                        continue;
                    }
                    add(candidate_node_id, 1.0 / (1.0 / outbound_count as f32 + 1.0 / inbound_count as f32));
                }
            }
        });
        top_ranked(scores, k, by_score_then_id)
    }

    // ════ les colonnes (le miroir de `columns.rs`) ════

    /// numeric — Exemple : `numeric(71)` rend `Some(20.0)`. Ce qu'elle fait : `get_with` sur la table archivée des nombres.
    pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
        self.numbers.get_with(&node_id, |query, archived| archived.to_native() == *query).map(|value| value.to_native())
    }

    /// seen — Exemple : `seen(old)` rend `Some((900, 1200))`. Ce qu'elle fait : `get_with` sur la table archivée ; le tuple archivé lu
    /// par `.0` et `.1`.
    pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
        self.seen.get_with(&compound_node_id, |query, archived| archived.to_native() == *query).map(|days| (days.0.to_native(), days.1.to_native()))
    }

    /// provenance — Exemple : `provenance(old)` rend les ids de ses documents (huit au plus) ; sans entrée, une liste vide.
    /// Ce qu'elle fait : `get_with` sur la table archivée, la liste recopiée en natif.
    pub fn provenance(&self, compound_node_id: NodeId) -> Vec<u32> {
        self.provenance
            .get_with(&compound_node_id, |query, archived| archived.to_native() == *query)
            .map(|documents| documents.iter().map(|document| document.to_native()).collect())
            .unwrap_or_default()
    }

    /// surface — Exemple : `surface(e, 1)` rend « Rust is fast ». Ce qu'elle fait : `get_with` avec la clé (composé, langue) ; la
    /// comparaison lit les deux champs du tuple archivé.
    pub fn surface(&self, compound_node_id: NodeId, lang_id: u16) -> Option<&str> {
        self.surface
            .get_with(&(compound_node_id, lang_id), |query, archived| archived.0.to_native() == query.0 && archived.1.to_native() == query.1)
            .map(|text| &**text)
    }

    /// confidence — Ce qu'elle fait : `get_with` sur la table archivée des confiances.
    pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
        self.confidence.get_with(&node_id, |query, archived| archived.to_native() == *query).map(|value| value.to_native())
    }

    /// motif_confidence — Exemple : 0,8 après `set_motif([≈, agent], None, 0.8)` ; 1,0 pour un motif inconnu. Ce qu'elle fait : la règle de
    /// `Memory::motif_confidence` : la clé (rôles, tête), puis (rôles, aucune tête) si une tête était donnée, sinon 1,0 ; chaque
    /// recherche par `get_with` compare la liste des rôles et la tête, archivés, aux natifs.
    pub fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
        let lookup = |head: Option<NodeId>| -> Option<f32> {
            let query = (role_node_ids.to_vec(), head);
            self.motifs
                .get_with(&query, |query, archived| {
                    archived.0.len() == query.0.len()
                        && archived.0.iter().zip(&query.0).all(|(archived_role, &role)| archived_role.to_native() == role)
                        && archived.1.as_ref().map(|archived_head| archived_head.to_native()) == query.1
                })
                .map(|confidence| confidence.to_native())
        };
        if let Some(confidence) = lookup(head_node_id) {
            return confidence;
        }
        if head_node_id.is_some()
            && let Some(confidence) = lookup(None)
        {
            return confidence;
        }
        1.0
    }

    /// motifs — Ce qu'elle fait : toute la table archivée des motifs, en natif, dans l'ordre de la table.
    pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
        self.motifs
            .iter()
            .map(|(key, confidence)| {
                (key.0.iter().map(|role| role.to_native()).collect(), key.1.as_ref().map(|head| head.to_native()), confidence.to_native())
            })
            .collect()
    }

    // ════ étape 11 (D70, D72) : les étendues, les textes sources, les comptes par sous-arbre ════

    /// span — Exemple : `span(littéral)` rend `Some((dates, 13, 35))`. Ce qu'elle fait : `get_with` sur la table archivée des étendues ;
    /// le triplet archivé lu par `.0`, `.1`, `.2`.
    pub fn span(&self, node_id: NodeId) -> Option<(NodeId, u32, u32)> {
        self.spans
            .get_with(&node_id, |query, archived| archived.to_native() == *query)
            .map(|span| (span.0.to_native(), span.1.to_native(), span.2.to_native()))
    }

    /// all_spans — À quoi ça sert (D144) : toutes les étendues archivées, pour l'index par fichier de `ArchivedView::nodes_at`.
    /// Exemple : `all_spans()` rend `[(littéral, dates, 13, 35), …]` dans l'ordre de la table. Ce qu'elle fait : chaque entrée en natif.
    pub fn all_spans(&self) -> Vec<(NodeId, NodeId, u32, u32)> {
        self.spans.iter().map(|(node_id, span)| (node_id.to_native(), span.0.to_native(), span.1.to_native(), span.2.to_native())).collect()
    }

    /// source — Exemple : `source(dates)` rend le texte de `dates.py`, lu en place. Ce qu'elle fait : `get_with` sur la table
    /// archivée des textes, en `&str`.
    pub fn source(&self, file_node_id: NodeId) -> Option<&str> {
        self.sources.get_with(&file_node_id, |query, archived| archived.to_native() == *query).map(|text| &**text)
    }

    /// subtree_count — À quoi ça sert : le compte rangé par la nuit pour un calque racine (D72). Rend rien si la nuit n'a rien rangé
    /// pour ce calque, `Some(None)` si elle l'a rangé et que ce lien n'y est pas.
    /// Exemple : `subtree_count(K, chat, Key::new(1, agent, courir))` rend `Some(Some(3))`.
    /// Ce qu'elle fait : la liste archivée du calque (`get_with`), puis une recherche binaire sur (source, clé) relus en natif.
    pub fn subtree_count(&self, calque_node_id: NodeId, source_node_id: NodeId, key: Key) -> Option<Option<Count>> {
        let entries = self.subtree_counts.get_with(&calque_node_id, |query, archived| archived.to_native() == *query)?;
        Some(
            entries
                .binary_search_by(|entry| (entry.0.to_native(), native_key(&entry.1)).cmp(&(source_node_id, key)))
                .ok()
                .map(|index| entries[index].2.to_native()),
        )
    }
}

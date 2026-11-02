use crate::{Count, NodeId, PMI};
use rkyv::rancor::{Fallible, Source};
use rkyv::ser::{Allocator, Writer};
use rkyv::tuple::ArchivedTuple2;
use rkyv::vec::{ArchivedVec, VecResolver};
use rkyv::with::{ArchiveWith, DeserializeWith, SerializeWith};
use rkyv::{Archive, Deserialize, Place, Serialize};

/// La clé d'une arête (D61, étape 11) : (famille, rôle, cible), trois champs. L'ordre des champs EST l'ordre de tri (`derive(Ord)`
/// compare champ par champ) : une famille, puis une tranche (famille, rôle), sont des plages contiguës d'une table triée.
/// Avant l'étape 11, famille et rôle tenaient dans un `u32` (`famrole = famille << 24 | rôle`) : un rôle devait avoir un id
/// inférieur à 2²⁴ = 16 777 216. Désormais un rôle est un nœud quelconque (D51), d'id quelconque. Taille : 12 octets.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Archive, Serialize, Deserialize)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord, Hash))]
pub struct Key {
    pub family: u8,
    pub role: NodeId,
    pub node: NodeId,
}

/// L'ordre d'une clé (D127) : famille, puis rôle, puis cible — l'ordre lexicographique des trois champs, celui que `derive(Ord)` donnait,
/// calculé en une seule comparaison d'entiers de 128 bits (`famille << 64 | rôle << 32 | cible`) au lieu de trois comparaisons
/// enchaînées. Exemple : `Key::new(0, 9, 1) < Key::new(1, 0, 0)` (la famille d'abord) ; `Key::new(1, 2, 7) < Key::new(1, 3, 0)`.
impl Ord for Key {
    #[inline]
    fn cmp(&self, other: &Key) -> std::cmp::Ordering {
        self.packed().cmp(&other.packed())
    }
}

impl PartialOrd for Key {
    #[inline]
    fn partial_cmp(&self, other: &Key) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Key {
    /// new — À quoi ça sert : la clé d'une arête.
    /// Exemple : `Key::new(1, 20_000_000, 57)` : famille 1, rôle 20 000 000, cible 57 — le rôle n'est plus borné à 2²⁴.
    /// Ce qu'elle fait : rend `Key { family, role: role_node_id, node: node_id }`.
    pub fn new(family: u8, role_node_id: NodeId, node_id: NodeId) -> Key {
        Key { family, role: role_node_id, node: node_id }
    }

    /// famrole — À quoi ça sert : la paire (famille, rôle) qui désigne une tranche, pour `Adj::slice`.
    /// Exemple : `Key::famrole(1, 59)` rend `(1, 59)`.
    /// Ce qu'elle fait : rend le tuple `(family, role_node_id)`.
    /// packed — Ce qu'elle fait (D127) : la clé en un entier de 128 bits dont l'ordre est celui de la clé : `famille << 64 | rôle << 32 |
    /// cible`. Exemple : `Key::new(1, 2, 3).packed()` vaut `(1 << 64) | (2 << 32) | 3`.
    #[inline]
    pub fn packed(&self) -> u128 {
        ((self.family as u128) << 64) | ((self.role as u128) << 32) | self.node as u128
    }

    pub fn famrole(family: u8, role_node_id: NodeId) -> (u8, NodeId) {
        (family, role_node_id)
    }

    /// family_role — À quoi ça sert : la paire (famille, rôle) d'une clé, pour comparer deux tranches (`closests` : « même famille
    /// ET même rôle »).
    /// Exemple : `Key::new(1, 59, 57).family_role()` rend `(1, 59)`.
    /// Ce qu'elle fait : rend `(self.family, self.role)`.
    pub fn family_role(&self) -> (u8, NodeId) {
        (self.family, self.role)
    }

    /// with_node — À quoi ça sert : la même tranche vers une autre cible : le rejeu d'une arête dont la cible est traduite (un
    /// alias, une consolidation).
    /// Exemple : `Key::new(1, 59, 57).with_node(60)` rend `Key::new(1, 59, 60)`.
    /// Ce qu'elle fait : copie la clé et remplace `node`.
    pub fn with_node(&self, node_id: NodeId) -> Key {
        Key { node: node_id, ..*self }
    }

    /// family — Exemple : `Key::new(1, 59, 57).family()` rend 1. Ce qu'elle fait : rend `self.family` (gardée pour les appelants
    /// de l'étape 2, qui lisaient la famille dans `famrole`).
    pub fn family(&self) -> u8 {
        self.family
    }

    /// role — Exemple : `Key::new(1, 20_000_000, 57).role()` rend 20 000 000. Ce qu'elle fait : rend `self.role`.
    pub fn role(&self) -> NodeId {
        self.role
    }
}

/// La valeur d'une arête SORTANTE : le compte, et le PMI (D38 : un cache à côté du compte, un seul accès).
/// Le PMI n'a de sens que dans la famille statistique (`families.stats` du `Layout`) ; ailleurs il reste à 0.0.
#[derive(Clone, Copy, Default, Debug, PartialEq, Archive, Serialize, Deserialize)]
pub struct Edge {
    pub count: Count,
    pub pmi: PMI,
}

/// PROMOTE_AT — À quoi ça sert : jusqu'à ce nombre d'entrées, une table est un seul tableau trié (`Small`) ; au-delà, des morceaux
/// (`Large`, D128). Égal à `CHUNK_MAX` depuis D128 (8 avant) : une table moyenne (les 20 liens d'une notion) se lit en un accès (le
/// tableau), au lieu de trois dans un `Chunked` d'un seul morceau (l'index, la liste des morceaux, le morceau) — mesuré : T8.7 2,5 →
/// 3,2 à 6,4 ms avec des tables de 20 en `Chunked`. Les octets du fichier n'en dépendent pas (D92).
pub const PROMOTE_AT: usize = CHUNK_MAX;

/// Une seule forme d'adjacence, deux dispositions : petit = tableau trié, grand = tableau trié en morceaux (`Chunked`, D128).
/// `V` est la valeur rangée sous la clé : `Edge` dans une table sortante (compte + PMI), `Count` dans une
/// table entrante (le miroir : le compte seul — personne ne lit le PMI d'un miroir, D57).
/// Sur le disque (D92), une table est TOUJOURS un tableau trié (`ArchivedAdj`, le gel à la sauvegarde) : voir `Frozen`.
#[derive(Clone)]
pub enum Adj<V> {
    Small(Vec<(Key, V)>),
    /// En boîte : une `Adj` reste de la taille d'un `Vec` (deux par nœud, sur tous les nœuds ; sans la boîte, 64 octets au lieu de 32 :
    /// +44 Mo pour charger la canonique de 2wiki-contextes).
    Large(Box<Chunked<V>>),
}

impl<V> Default for Adj<V> {
    fn default() -> Self {
        Adj::Small(Vec::new())
    }
}

/// CHUNK_MAX — À quoi ça sert (D128) : la taille la plus grande d'un morceau d'une grande table. Une insertion déplace au plus ce
/// nombre d'entrées (16 à 20 octets chacune : 8 à 10 Kio) ; une recherche coûte deux recherches binaires (l'index des morceaux, puis le
/// morceau). Mesuré sur le flux réel de 2wiki-contextes : 256, 512 et 1 024 dans le bruit l'un de l'autre.
pub const CHUNK_MAX: usize = 512;

/// Chunked — À quoi ça sert (D128) : la disposition d'une grande table (plus de `PROMOTE_AT` entrées) : la table triée, coupée en
/// morceaux contigus d'au plus `CHUNK_MAX` entrées, et l'index des premières clés des morceaux. Avant D128, un arbre B (`BTreeMap`) :
/// sur l'écriture de 2wiki-contextes, sa recherche (six à sept étages de nœuds de 11 clés de 12 octets, chacun un défaut de cache) faisait
/// ~40 % du temps de takalaya ; ici, deux recherches binaires dans de la mémoire contiguë.
/// Exemple : la table entrante de `notion` (319 254 arêtes `est`, toutes écrites en fin de table) : 624 morceaux pleins de 512 ; une
/// clé neuve en fin de table ouvre un morceau neuf quand le dernier est plein (`push`, rien ne se déplace).
/// Ce qu'elle fait : `chunks` (non vides, triés, leur concaténation est la table triée), `firsts[i]` = la première clé de `chunks[i]`,
/// `len` = le nombre d'entrées. Une clé se range dans le dernier morceau dont la première clé est ≤ elle (le premier sinon).
#[derive(Clone)]
pub struct Chunked<V> {
    chunks: Vec<Vec<(Key, V)>>,
    firsts: Vec<Key>,
    len: usize,
}

impl<V: Copy + Default> Chunked<V> {
    /// from_sorted — Exemple : `from_sorted(entrées triées de 152 728 arêtes)` rend 398 morceaux de 384 (le dernier plus court).
    /// Ce qu'elle fait : un tableau trié coupé en morceaux de trois quarts de `CHUNK_MAX` (de la place pour insérer sans couper aussitôt) ;
    /// un tableau plus court que `CHUNK_MAX` reste un seul morceau.
    fn from_sorted(entries: Vec<(Key, V)>) -> Chunked<V> {
        let len = entries.len();
        let chunks: Vec<Vec<(Key, V)>> = if len == 0 {
            Vec::new()
        } else if len <= CHUNK_MAX {
            vec![entries]
        } else {
            entries.chunks(CHUNK_MAX / 4 * 3).map(|part| part.to_vec()).collect()
        };
        let firsts = chunks.iter().map(|chunk| chunk[0].0).collect();
        Chunked { chunks, firsts, len }
    }

    /// locate — Ce qu'elle fait : l'index du morceau où `key` est rangée ou se rangerait : le dernier dont la première clé est ≤ `key`,
    /// le morceau 0 si `key` est plus petite que toutes. L'appelant vérifie que la table n'est pas vide.
    #[inline]
    fn locate(&self, key: Key) -> usize {
        self.firsts.partition_point(|first| *first <= key).saturating_sub(1)
    }

    fn get(&self, key: Key) -> Option<&V> {
        if self.chunks.is_empty() {
            return None;
        }
        let chunk = &self.chunks[self.locate(key)];
        chunk.binary_search_by_key(&key, |(entry_key, _)| *entry_key).ok().map(|index| &chunk[index].1)
    }

    fn get_mut(&mut self, key: Key) -> Option<&mut V> {
        if self.chunks.is_empty() {
            return None;
        }
        let chunk_index = self.locate(key);
        let chunk = &mut self.chunks[chunk_index];
        match chunk.binary_search_by_key(&key, |(entry_key, _)| *entry_key) {
            Ok(index) => Some(&mut chunk[index].1),
            Err(_) => None,
        }
    }

    /// entry — Exemple : sur un morceau plein de 512, une clé neuve en son milieu coupe le morceau en deux moitiés de 256, puis s'insère
    /// dans la bonne ; une clé neuve après sa dernière entrée ouvre un morceau neuf derrière lui (le cas des ajouts en fin de tranche).
    /// Ce qu'elle fait : la valeur de la clé, créée à `V::default()` à sa place triée si elle manque.
    fn entry(&mut self, key: Key) -> &mut V {
        if self.chunks.is_empty() {
            self.chunks.push(vec![(key, V::default())]);
            self.firsts.push(key);
            self.len = 1;
            return &mut self.chunks[0][0].1;
        }
        let chunk_index = self.locate(key);
        // le chemin court : une clé plus grande que la dernière du morceau (un id neuf en fin de tranche, le cas le plus fréquent)
        // se range à la fin, sans recherche dans le morceau
        let chunk = &self.chunks[chunk_index];
        let index = if chunk[chunk.len() - 1].0 < key {
            chunk.len()
        } else {
            match chunk.binary_search_by_key(&key, |(entry_key, _)| *entry_key) {
                Ok(index) => return &mut self.chunks[chunk_index][index].1,
                Err(index) => index,
            }
        };
        self.len += 1;
        let chunk_len = self.chunks[chunk_index].len();
        if chunk_len < CHUNK_MAX {
            if index == 0 {
                self.firsts[chunk_index] = key; // seulement dans le morceau 0 : ailleurs, la clé est ≥ la première du morceau
            }
            self.chunks[chunk_index].insert(index, (key, V::default()));
            return &mut self.chunks[chunk_index][index].1;
        }
        // le morceau est plein : un morceau neuf d'une entrée devant ou derrière lui, ou la coupe en deux moitiés
        if index == chunk_len || index == 0 {
            let fresh_index = if index == 0 { chunk_index } else { chunk_index + 1 };
            let mut fresh = Vec::with_capacity(16);
            fresh.push((key, V::default()));
            self.chunks.insert(fresh_index, fresh);
            self.firsts.insert(fresh_index, key);
            return &mut self.chunks[fresh_index][0].1;
        }
        let middle = chunk_len / 2;
        let tail = self.chunks[chunk_index].split_off(middle);
        self.firsts.insert(chunk_index + 1, tail[0].0);
        self.chunks.insert(chunk_index + 1, tail);
        let (target_index, position) = if index <= middle { (chunk_index, index) } else { (chunk_index + 1, index - middle) };
        self.chunks[target_index].insert(position, (key, V::default()));
        &mut self.chunks[target_index][position].1
    }

    fn remove(&mut self, key: Key) -> Option<V> {
        if self.chunks.is_empty() {
            return None;
        }
        let chunk_index = self.locate(key);
        let index = self.chunks[chunk_index].binary_search_by_key(&key, |(entry_key, _)| *entry_key).ok()?;
        let (_, value) = self.chunks[chunk_index].remove(index);
        self.len -= 1;
        if self.chunks[chunk_index].is_empty() {
            self.chunks.remove(chunk_index);
            self.firsts.remove(chunk_index);
        } else if index == 0 {
            self.firsts[chunk_index] = self.chunks[chunk_index][0].0;
        }
        Some(value)
    }

    /// range — Ce qu'elle fait : les entrées de `low` à `high` incluses, par deux recherches (le début et la fin), puis le parcours des
    /// morceaux entre les deux, sans comparer les clés.
    fn range(&self, low: Key, high: Key) -> ChunkedIter<'_, V> {
        // une plage hors de la table (la tranche `kind` d'un mot, que `head` lit à chaque pas de la projection : un mot n'a pas de tête)
        // se refuse sur la première et la dernière clé, sans recherche
        if self.chunks.is_empty() || high < low || high < self.firsts[0] || self.chunks[self.chunks.len() - 1].last().is_some_and(|(last, _)| *last < low) {
            return ChunkedIter { current: [].iter(), rest: &[], last_end: 0 };
        }
        let start_chunk = self.locate(low);
        let start_index = self.chunks[start_chunk].partition_point(|(entry_key, _)| *entry_key < low);
        let end_chunk = self.locate(high);
        let end_index = self.chunks[end_chunk].partition_point(|(entry_key, _)| *entry_key <= high);
        if start_chunk == end_chunk {
            let end_index = end_index.max(start_index);
            return ChunkedIter { current: self.chunks[start_chunk][start_index..end_index].iter(), rest: &[], last_end: 0 };
        }
        ChunkedIter { current: self.chunks[start_chunk][start_index..].iter(), rest: &self.chunks[start_chunk + 1..=end_chunk], last_end: end_index }
    }

    fn iter(&self) -> ChunkedIter<'_, V> {
        match self.chunks.split_first() {
            None => ChunkedIter { current: [].iter(), rest: &[], last_end: 0 },
            Some((first, rest)) => ChunkedIter { current: first.iter(), rest, last_end: rest.last().map_or(0, |chunk| chunk.len()) },
        }
    }

    /// entries — Ce qu'elle fait : toutes les entrées dans l'ordre, avec leur nombre exact (la sérialisation de `Frozen` le demande).
    fn entries(&self) -> ChunkedEntries<'_, V> {
        ChunkedEntries { inner: self.chunks.iter().flatten(), remaining: self.len }
    }

    fn into_sorted(self) -> Vec<(Key, V)> {
        let mut entries = Vec::with_capacity(self.len);
        for chunk in self.chunks {
            entries.extend(chunk);
        }
        entries
    }
}

/// ChunkedIter — Ce qu'elle fait (D128) : le parcours d'une plage d'une grande table : le reste du morceau courant, puis les morceaux
/// suivants (`rest`), le dernier seulement jusqu'à `last_end`.
pub struct ChunkedIter<'a, V> {
    current: std::slice::Iter<'a, (Key, V)>,
    rest: &'a [Vec<(Key, V)>],
    last_end: usize,
}

impl<'a, V> Iterator for ChunkedIter<'a, V> {
    type Item = &'a (Key, V);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(entry) = self.current.next() {
                return Some(entry);
            }
            let (head, tail) = self.rest.split_first()?;
            self.current = if tail.is_empty() { head[..self.last_end].iter() } else { head.iter() };
            self.rest = tail;
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.current.len(), None)
    }
}

/// ChunkedEntries — Ce qu'elle fait (D128) : toutes les entrées d'une grande table, avec leur nombre exact (`ExactSizeIterator`).
#[derive(Clone)]
pub struct ChunkedEntries<'a, V> {
    inner: std::iter::Flatten<std::slice::Iter<'a, Vec<(Key, V)>>>,
    remaining: usize,
}

impl<'a, V> Iterator for ChunkedEntries<'a, V> {
    type Item = &'a (Key, V);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let entry = self.inner.next()?;
        self.remaining -= 1;
        Some(entry)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl<V> ExactSizeIterator for ChunkedEntries<'_, V> {}

/// AdjIter — À quoi ça sert (D124) : le parcours d'une table, d'une famille ou d'une tranche (`iter`, `family`, `slice`,
/// `famrole_range`), sans allocation. Avant D124, ces quatre lectures rendaient un `Box<dyn Iterator>` : une allocation sur le tas à
/// chaque lecture de tranche — `head` (chaque projection d'un composé), `parts`, `general_role` (chaque valeur vérifiée par
/// `check_values`, chaque `accumulate`) ; sur l'écriture de 2wiki-contextes, 6 des 11,1 millions d'allocations.
/// Exemple : `for (key, edge) in out.slice(Key::famrole(0, KIND)) { … }` s'écrit comme avant ; le type rendu est `AdjIter`.
/// Ce qu'elle fait : un itérateur du tableau trié (`Small`) ou d'une plage des morceaux (`Large`), qui rend les mêmes paires
/// (`&Key`, `&V`) dans le même ordre.
pub enum AdjIter<'a, V> {
    Small(std::slice::Iter<'a, (Key, V)>),
    Large(ChunkedIter<'a, V>),
}

impl<'a, V> Iterator for AdjIter<'a, V> {
    type Item = (&'a Key, &'a V);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            AdjIter::Small(entries) => entries.next(),
            AdjIter::Large(range) => range.next(),
        }
        .map(|(entry_key, value)| (entry_key, value))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            AdjIter::Small(entries) => entries.size_hint(),
            AdjIter::Large(range) => range.size_hint(),
        }
    }
}

// `V: Copy` : une entrée se déplace dans le tableau ; `V: Default` : `entry` crée l'entrée absente à `V::default()`.
impl<V: Copy + Default> Adj<V> {
    pub fn get(&self, key: Key) -> Option<&V> {
        match self {
            Adj::Small(entries) => entries
                .binary_search_by_key(&key, |(entry_key, _)| *entry_key)
                .ok()
                .map(|index| &entries[index].1),
            Adj::Large(chunked) => chunked.get(key),
        }
    }

    pub fn get_mut(&mut self, key: Key) -> Option<&mut V> {
        match self {
            Adj::Small(entries) => match entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key) {
                Ok(index) => Some(&mut entries[index].1),
                Err(_) => None,
            },
            Adj::Large(chunked) => chunked.get_mut(key),
        }
    }

    /// La valeur, créée à sa place triée (`V::default()`) si absente ; promotion en Large au-delà de PROMOTE_AT.
    pub fn entry(&mut self, key: Key) -> &mut V {
        // 1. décider — un booléen : aucun emprunt ne survit à cette ligne
        let must_promote = matches!(self, Adj::Small(entries)
            if entries.len() >= PROMOTE_AT && entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key).is_err());
        // 2. promouvoir
        if must_promote {
            let entries = match std::mem::take(self) {
                Adj::Small(entries) => entries,
                Adj::Large(_) => unreachable!(),
            };
            *self = Adj::Large(Box::new(Chunked::from_sorted(entries)));
        }
        // 3. insérer — à l'index de la recherche binaire, jamais par push : le tableau reste trié
        match self {
            Adj::Small(entries) => match entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key) {
                Ok(index) => &mut entries[index].1,
                Err(index) => {
                    entries.insert(index, (key, V::default()));
                    &mut entries[index].1
                }
            },
            Adj::Large(chunked) => chunked.entry(key),
        }
    }

    pub fn remove(&mut self, key: Key) -> Option<V> {
        match self {
            Adj::Small(entries) => entries
                .binary_search_by_key(&key, |(entry_key, _)| *entry_key)
                .ok()
                .map(|index| entries.remove(index).1),
            Adj::Large(chunked) => chunked.remove(key),
        }
    }

    /// famrole_range — À quoi ça sert (D96) : les arêtes dont la paire (famille, rôle) est entre deux bornes incluses, dans l'ordre de la
    /// table : une tranche (bornes égales), une famille, ou toute la table. Exemple : `famrole_range((0, 0), (255, u32::MAX))` rend tout.
    /// Ce qu'elle fait : dans un `Small`, deux `partition_point` ; dans un `Large`, la plage des morceaux entre les deux clés extrêmes.
    pub fn famrole_range(&self, low: (u8, NodeId), high: (u8, NodeId)) -> AdjIter<'_, V> {
        match self {
            Adj::Small(entries) => {
                let start = entries.partition_point(|(entry_key, _)| entry_key.family_role() < low);
                let end = start + entries[start..].partition_point(|(entry_key, _)| entry_key.family_role() <= high);
                AdjIter::Small(entries[start..end].iter())
            }
            Adj::Large(chunked) => AdjIter::Large(chunked.range(Key::new(low.0, low.1, 0), Key::new(high.0, high.1, NodeId::MAX))),
        }
    }

    /// La tranche d'un (famille, rôle) : une plage contiguë du tableau trié.
    pub fn slice(&self, famrole: (u8, NodeId)) -> AdjIter<'_, V> {
        let (family, role) = famrole;
        match self {
            Adj::Small(entries) => {
                let low = entries.partition_point(|(entry_key, _)| entry_key.family_role() < famrole);
                let high = low + entries[low..].partition_point(|(entry_key, _)| entry_key.family_role() <= famrole);
                AdjIter::Small(entries[low..high].iter())
            }
            Adj::Large(chunked) => AdjIter::Large(chunked.range(Key::new(family, role, 0), Key::new(family, role, NodeId::MAX))),
        }
    }

    /// La plage d'une famille entière : de (famille, rôle 0, cible 0) à (famille, rôle max, cible max).
    pub fn family(&self, family: u8) -> AdjIter<'_, V> {
        match self {
            Adj::Small(entries) => {
                let low = entries.partition_point(|(entry_key, _)| entry_key.family < family);
                let high = low + entries[low..].partition_point(|(entry_key, _)| entry_key.family <= family);
                AdjIter::Small(entries[low..high].iter())
            }
            Adj::Large(chunked) => AdjIter::Large(chunked.range(Key::new(family, 0, 0), Key::new(family, NodeId::MAX, NodeId::MAX))),
        }
    }

    pub fn iter(&self) -> AdjIter<'_, V> {
        match self {
            Adj::Small(entries) => AdjIter::Small(entries.iter()),
            Adj::Large(chunked) => AdjIter::Large(chunked.iter()),
        }
    }

    /// slices — À quoi ça sert (D155) : les tranches (famille, rôle) d'une table avec le nombre d'entrées de chacune, SANS la parcourir entrée
    /// par entrée : de tranche en tranche par recherche dichotomique (la règle de `ArchivedMemory::in_slices`) — la table entrante d'un type
    /// de schéma (100 000 occurrences, une tranche) se résume en une recherche. Exemple : pour `f` : `[((0, dans), 1), ((0, fonction), 4),
    /// ((1, référence), 2)]`. Ce qu'elle fait : par morceau (un seul pour une petite table), `partition_point` sur la famille-rôle de la
    /// première entrée restante ; deux morceaux qui se suivent dans la même tranche s'additionnent.
    pub fn slices(&self) -> Vec<((u8, NodeId), usize)> {
        let mut slices: Vec<((u8, NodeId), usize)> = Vec::new();
        let mut push = |famrole: (u8, NodeId), size: usize| match slices.last_mut() {
            Some((last, last_size)) if *last == famrole => *last_size += size,
            _ => slices.push((famrole, size)),
        };
        let mut scan = |entries: &[(Key, V)]| {
            let mut start = 0usize;
            while start < entries.len() {
                let famrole = entries[start].0.family_role();
                let end = start + entries[start..].partition_point(|(key, _)| key.family_role() <= famrole);
                push(famrole, end - start);
                start = end;
            }
        };
        match self {
            Adj::Small(entries) => scan(entries),
            Adj::Large(chunked) => chunked.chunks.iter().for_each(|chunk| scan(chunk)),
        }
        slices
    }

    pub fn len(&self) -> usize {
        match self {
            Adj::Small(entries) => entries.len(),
            Adj::Large(chunked) => chunked.len,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Large → Small (les morceaux mis bout à bout : le tableau est déjà trié), puis shrink.
    pub fn freeze(&mut self) {
        if let Adj::Large(_) = self {
            let entries = match std::mem::take(self) {
                Adj::Large(chunked) => (*chunked).into_sorted(),
                Adj::Small(_) => unreachable!(),
            };
            *self = Adj::Small(entries);
        }
        if let Adj::Small(entries) = self {
            entries.shrink_to_fit();
        }
    }
}

/// La forme archivée d'une table (D92) : un tableau trié de (clé, valeur), quelle que soit la disposition en mémoire. Une tranche s'y
/// lit par deux recherches binaires (`partition_point`), comme dans un `Small` ; l'arbre B archivé de rkyv 0.8, qui ne sait pas lire une
/// plage, n'est plus jamais écrit.
pub type ArchivedAdj<V> = ArchivedVec<ArchivedTuple2<ArchivedKey, <V as Archive>::Archived>>;

/// Frozen — À quoi ça sert (D92) : le gel des tables à la sauvegarde. Un champ `Adj<V>` marqué `#[rkyv(with = Frozen)]` s'écrit comme
/// le tableau trié de ses entrées, qu'il soit `Small` ou `Large` en mémoire, et se relit en `Small`.
/// Exemple : la table entrante de `direct` (151 528 arêtes, un arbre B en mémoire) est écrite comme 151 528 entrées contiguës ; dans
/// l'archive, sa tranche `origine` (1 arête) se lit en 0,2 µs au lieu de 1,1 ms (le parcours de tout l'arbre). Chargée, elle est un
/// `Small` de 151 528 entrées : la première clé NOUVELLE écrite la repromeut en `Large` (`Adj::entry`, la règle de `PROMOTE_AT`).
/// Ce qu'elle fait : à l'écriture, les entrées dans l'ordre de la table (un arbre B itère trié, un `Small` l'est déjà), par le même
/// chemin pour les deux dispositions : les octets du fichier ne dépendent que du contenu de la table, pas de son histoire ; à la
/// relecture, le tableau devient un `Small`.
pub struct Frozen;

impl<V: Archive + Copy + Default> ArchiveWith<Adj<V>> for Frozen {
    type Archived = ArchivedAdj<V>;
    type Resolver = VecResolver;

    fn resolve_with(field: &Adj<V>, resolver: VecResolver, out: Place<Self::Archived>) {
        ArchivedVec::resolve_from_len(field.len(), resolver, out);
    }
}

impl<V, S> SerializeWith<Adj<V>, S> for Frozen
where
    V: Serialize<S> + Copy + Default,
    S: Fallible + Allocator + Writer + ?Sized,
{
    fn serialize_with(field: &Adj<V>, serializer: &mut S) -> Result<VecResolver, S::Error> {
        match field {
            Adj::Small(entries) => ArchivedVec::serialize_from_iter::<(Key, V), _, _>(entries.iter(), serializer),
            Adj::Large(chunked) => ArchivedVec::serialize_from_iter::<(Key, V), _, _>(chunked.entries(), serializer),
        }
    }
}

impl<V, D> DeserializeWith<ArchivedAdj<V>, Adj<V>, D> for Frozen
where
    V: Archive + Copy + Default,
    ArchivedAdj<V>: Deserialize<Vec<(Key, V)>, D>,
    D: Fallible + ?Sized,
    D::Error: Source,
{
    fn deserialize_with(field: &ArchivedAdj<V>, deserializer: &mut D) -> Result<Adj<V>, D::Error> {
        Ok(Adj::Small(field.deserialize(deserializer)?))
    }
}

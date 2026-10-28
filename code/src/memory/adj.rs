use crate::{Count, NodeId, PMI};
use rkyv::rancor::{Fallible, Source};
use rkyv::ser::{Allocator, Writer};
use rkyv::tuple::ArchivedTuple2;
use rkyv::vec::{ArchivedVec, VecResolver};
use rkyv::with::{ArchiveWith, DeserializeWith, SerializeWith};
use rkyv::{Archive, Deserialize, Place, Serialize};
use std::collections::BTreeMap;

/// La clé d'une arête (D61, étape 11) : (famille, rôle, cible), trois champs. L'ordre des champs EST l'ordre de tri (`derive(Ord)`
/// compare champ par champ) : une famille, puis une tranche (famille, rôle), sont des plages contiguës d'une table triée.
/// Avant l'étape 11, famille et rôle tenaient dans un `u32` (`famrole = famille << 24 | rôle`) : un rôle devait avoir un id
/// inférieur à 2²⁴ = 16 777 216. Désormais un rôle est un nœud quelconque (D51), d'id quelconque. Taille : 12 octets.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Archive, Serialize, Deserialize)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord, Hash))]
pub struct Key {
    pub family: u8,
    pub role: NodeId,
    pub node: NodeId,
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

pub const PROMOTE_AT: usize = 8;

/// Une seule forme d'adjacence, deux dispositions : petit = tableau trié, grand = arbre ordonné.
/// `V` est la valeur rangée sous la clé : `Edge` dans une table sortante (compte + PMI), `Count` dans une
/// table entrante (le miroir : le compte seul — personne ne lit le PMI d'un miroir, D57).
/// Sur le disque (D92), une table est TOUJOURS un tableau trié (`ArchivedAdj`, le gel à la sauvegarde) : voir `Frozen`.
pub enum Adj<V> {
    Small(Vec<(Key, V)>),
    Large(BTreeMap<Key, V>),
}

impl<V> Default for Adj<V> {
    fn default() -> Self {
        Adj::Small(Vec::new())
    }
}

/// AdjIter — À quoi ça sert (D124) : le parcours d'une table, d'une famille ou d'une tranche (`iter`, `family`, `slice`,
/// `famrole_range`), sans allocation. Avant D124, ces quatre lectures rendaient un `Box<dyn Iterator>` : une allocation sur le tas à
/// chaque lecture de tranche — `head` (chaque projection d'un composé), `parts`, `general_role` (chaque valeur vérifiée par
/// `check_values`, chaque `accumulate`) ; sur l'écriture de 2wiki-contextes, 6 des 11,1 millions d'allocations.
/// Exemple : `for (key, edge) in out.slice(Key::famrole(0, KIND)) { … }` s'écrit comme avant ; le type rendu est `AdjIter`.
/// Ce qu'elle fait : un itérateur du tableau trié (`Small`) ou une plage de l'arbre (`Large`), qui rend les mêmes paires
/// (`&Key`, `&V`) dans le même ordre.
pub enum AdjIter<'a, V> {
    Small(std::slice::Iter<'a, (Key, V)>),
    Large(std::collections::btree_map::Range<'a, Key, V>),
}

impl<'a, V> Iterator for AdjIter<'a, V> {
    type Item = (&'a Key, &'a V);

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            AdjIter::Small(entries) => entries.next().map(|(entry_key, value)| (entry_key, value)),
            AdjIter::Large(range) => range.next(),
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            AdjIter::Small(entries) => entries.size_hint(),
            AdjIter::Large(range) => range.size_hint(),
        }
    }
}

impl<V> DoubleEndedIterator for AdjIter<'_, V> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        match self {
            AdjIter::Small(entries) => entries.next_back().map(|(entry_key, value)| (entry_key, value)),
            AdjIter::Large(range) => range.next_back(),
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
            Adj::Large(map) => map.get(&key),
        }
    }

    pub fn get_mut(&mut self, key: Key) -> Option<&mut V> {
        match self {
            Adj::Small(entries) => match entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key) {
                Ok(index) => Some(&mut entries[index].1),
                Err(_) => None,
            },
            Adj::Large(map) => map.get_mut(&key),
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
            *self = Adj::Large(entries.into_iter().collect());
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
            Adj::Large(map) => map.entry(key).or_default(),
        }
    }

    pub fn remove(&mut self, key: Key) -> Option<V> {
        match self {
            Adj::Small(entries) => entries
                .binary_search_by_key(&key, |(entry_key, _)| *entry_key)
                .ok()
                .map(|index| entries.remove(index).1),
            Adj::Large(map) => map.remove(&key),
        }
    }

    /// famrole_range — À quoi ça sert (D96) : les arêtes dont la paire (famille, rôle) est entre deux bornes incluses, dans l'ordre de la
    /// table : une tranche (bornes égales), une famille, ou toute la table. Exemple : `famrole_range((0, 0), (255, u32::MAX))` rend tout.
    /// Ce qu'elle fait : dans un `Small`, deux `partition_point` ; dans un `Large`, `range` de l'arbre entre les deux clés extrêmes.
    pub fn famrole_range(&self, low: (u8, NodeId), high: (u8, NodeId)) -> AdjIter<'_, V> {
        match self {
            Adj::Small(entries) => {
                let start = entries.partition_point(|(entry_key, _)| entry_key.family_role() < low);
                let end = start + entries[start..].partition_point(|(entry_key, _)| entry_key.family_role() <= high);
                AdjIter::Small(entries[start..end].iter())
            }
            Adj::Large(map) => AdjIter::Large(map.range(Key::new(low.0, low.1, 0)..=Key::new(high.0, high.1, NodeId::MAX))),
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
            Adj::Large(map) => AdjIter::Large(map.range(Key::new(family, role, 0)..=Key::new(family, role, NodeId::MAX))),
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
            Adj::Large(map) => AdjIter::Large(map.range(Key::new(family, 0, 0)..=Key::new(family, NodeId::MAX, NodeId::MAX))),
        }
    }

    pub fn iter(&self) -> AdjIter<'_, V> {
        match self {
            Adj::Small(entries) => AdjIter::Small(entries.iter()),
            Adj::Large(map) => AdjIter::Large(map.range(..)),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Adj::Small(entries) => entries.len(),
            Adj::Large(map) => map.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Large → Small (un BTreeMap itère trié : le Vec l'est déjà), puis shrink.
    pub fn freeze(&mut self) {
        if let Adj::Large(map) = self {
            let entries: Vec<(Key, V)> = std::mem::take(map).into_iter().collect();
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
            Adj::Large(map) => ArchivedVec::serialize_from_iter::<(Key, V), _, _>(map.iter().map(|(key, value)| (*key, *value)), serializer),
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

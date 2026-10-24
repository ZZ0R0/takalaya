use crate::{Count, NodeId, PMI};
use rkyv::{Archive, Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Archive, Serialize, Deserialize)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord, Hash))]
pub struct Key {
    pub famrole: u32,
    pub node: NodeId,
}

impl Key {
    pub fn new(family: u8, role_node_id: NodeId, node_id: NodeId) -> Key {
        Key {
            famrole: Key::famrole(family, role_node_id),
            node: node_id,
        }
    }

    pub fn famrole(family: u8, role_node_id: NodeId) -> u32 {
        (family as u32) << 24 | role_node_id
    }

    pub fn family(&self) -> u8 {
        (self.famrole >> 24) as u8
    }

    pub fn role(&self) -> NodeId {
        self.famrole & 0x00FF_FFFF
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
#[derive(Archive, Serialize, Deserialize)]
pub enum Adj<V> {
    Small(Vec<(Key, V)>),
    Large(BTreeMap<Key, V>),
}

impl<V> Default for Adj<V> {
    fn default() -> Self {
        Adj::Small(Vec::new())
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

    /// La tranche d'un (famille, rôle) : une plage contiguë du tableau trié.
    pub fn slice(&self, famrole: u32) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
        match self {
            Adj::Small(entries) => {
                let low = entries.partition_point(|(entry_key, _)| entry_key.famrole < famrole);
                let high = entries.partition_point(|(entry_key, _)| entry_key.famrole <= famrole);
                Box::new(entries[low..high].iter().map(|(entry_key, value)| (entry_key, value)))
            }
            Adj::Large(map) => Box::new(map.range(Key { famrole, node: 0 }..=Key { famrole, node: u32::MAX })),
        }
    }

    /// La plage d'une famille entière.
    pub fn family(&self, family: u8) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
        let low_famrole = (family as u32) << 24;
        let high_famrole = low_famrole | 0x00FF_FFFF;
        match self {
            Adj::Small(entries) => {
                let low = entries.partition_point(|(entry_key, _)| entry_key.famrole < low_famrole);
                let high = entries.partition_point(|(entry_key, _)| entry_key.famrole <= high_famrole);
                Box::new(entries[low..high].iter().map(|(entry_key, value)| (entry_key, value)))
            }
            Adj::Large(map) => Box::new(
                map.range(Key { famrole: low_famrole, node: 0 }..=Key { famrole: high_famrole, node: u32::MAX }),
            ),
        }
    }

    pub fn iter(&self) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
        match self {
            Adj::Small(entries) => Box::new(entries.iter().map(|(entry_key, value)| (entry_key, value))),
            Adj::Large(map) => Box::new(map.iter()),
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

use crate::{Count, NodeId, PMI};
use rkyv::{Archive, Deserialize, Serialize};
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
    pub fn slice(&self, famrole: (u8, NodeId)) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
        let (family, role) = famrole;
        match self {
            Adj::Small(entries) => {
                let low = entries.partition_point(|(entry_key, _)| entry_key.family_role() < famrole);
                let high = entries.partition_point(|(entry_key, _)| entry_key.family_role() <= famrole);
                Box::new(entries[low..high].iter().map(|(entry_key, value)| (entry_key, value)))
            }
            Adj::Large(map) => Box::new(map.range(Key::new(family, role, 0)..=Key::new(family, role, NodeId::MAX))),
        }
    }

    /// La plage d'une famille entière : de (famille, rôle 0, cible 0) à (famille, rôle max, cible max).
    pub fn family(&self, family: u8) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
        match self {
            Adj::Small(entries) => {
                let low = entries.partition_point(|(entry_key, _)| entry_key.family < family);
                let high = entries.partition_point(|(entry_key, _)| entry_key.family <= family);
                Box::new(entries[low..high].iter().map(|(entry_key, value)| (entry_key, value)))
            }
            Adj::Large(map) => Box::new(map.range(Key::new(family, 0, 0)..=Key::new(family, NodeId::MAX, NodeId::MAX))),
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

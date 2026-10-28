//! Le gel des tables de hachage à la sauvegarde (D132) : une table s'écrit dans un ordre qui ne dépend que de ses clés, pour que les octets du fichier ne
//! dépendent que de son contenu, pas de son histoire.
//!
//! Le défaut corrigé (MOY.2) : rkyv écrit un `HashMap` dans l'ordre où il l'itère (`self.iter()`), et range chaque entrée dans la table
//! archivée (une table de hachage « suisse ») à la première case libre de sa suite de sondage — la case d'une entrée dépend donc des
//! entrées écrites avant elle. Or l'ordre d'itération d'une table en mémoire dépend de l'ordre de ses insertions (qui se disputent les
//! mêmes cases) et de ses agrandissements. Une base construite insère dans l'ordre de l'écriture ; une base rechargée insère dans l'ordre
//! de la table archivée : la même table, deux ordres d'itération, deux fichiers. Exemple mesuré : 5 000 mots internés, sauvés, rechargés,
//! resauvés : 995 304 octets des deux côtés, 10 046 octets différents (la table `by_string` des chaînes).
use rayon::slice::ParallelSliceMut;
use rkyv::collections::swiss_table::map::{ArchivedHashMap, HashMapResolver};
use rkyv::hash::{FxHasher64, hash_value};
use rkyv::rancor::{Fallible, Source};
use rkyv::ser::{Allocator, Writer};
use rkyv::with::{ArchiveWith, DeserializeWith, SerializeWith, With};
use rkyv::{Archive, Deserialize, Place, Serialize};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};

/// Le facteur de charge de la table archivée : celui de l'implémentation de rkyv pour `HashMap` (7/8), pour que la forme archivée
/// reste exactement celle d'avant D132 (un lecteur ne voit aucune différence de format).
const LOAD_FACTOR: (usize, usize) = (7, 8);

/// Au-delà de ce nombre d'entrées, le tri se fait sur plusieurs fils (rayon).
const PARALLEL_AT: usize = 100_000;

/// sorted_entries — À quoi ça sert : les entrées d'une table dans un ordre qui ne dépend que de leurs clés : par l'empreinte que la
/// table archivée calcule pour chaque clé (`rkyv::hash::hash_value` avec `FxHasher64`, le hacheur par défaut d'`ArchivedHashMap`), puis
/// par la clé quand deux empreintes sont égales (des clés distinctes : le tri instable est déterministe).
/// Exemple : `{"b": 2, "a": 1}` rend les deux paires dans l'ordre de leurs empreintes, le même quel que soit l'ordre d'itération.
/// Pourquoi l'empreinte et pas la clé seule : la comparaison se fait sur un entier rangé dans le tableau trié, sans aller lire la clé
/// dans la table (un défaut de cache par comparaison) ; mesuré sur la base à moyeux (208 520 chaînes) : 62 ms triées par chaîne.
/// Ce qu'elle fait : recueille (empreinte, clé, valeur), trie par (empreinte, clé), sur plusieurs fils au-delà de `PARALLEL_AT` entrées ;
/// rend les triplets (l'appelant n'en lit que la clé et la valeur, sans recopier le tableau).
fn sorted_entries<K: Hash + Ord + Sync, V: Sync, H>(field: &HashMap<K, V, H>) -> Vec<(u64, &K, &V)> {
    let mut entries: Vec<(u64, &K, &V)> = field.iter().map(|(key, value)| (hash_value::<K, FxHasher64>(key), key, value)).collect();
    let order = |left: &(u64, &K, &V), right: &(u64, &K, &V)| left.0.cmp(&right.0).then_with(|| left.1.cmp(right.1));
    if entries.len() >= PARALLEL_AT {
        entries.par_sort_unstable_by(order);
    } else {
        entries.sort_unstable_by(order);
    }
    entries
}

/// Sorted — À quoi ça sert (D132) : un champ `HashMap<K, V>` marqué `#[rkyv(with = Sorted)]` s'écrit dans un ordre qui ne dépend que de ses clés
/// (`sorted_entries`). Exemple : la table `by_string` d'une langue (« entity0 » → 57, « entity1 » → 58…) : chargée puis resauvée, elle redonne les mêmes
/// octets. Ce qu'elle fait : à l'écriture, les entrées dans cet ordre passent à `ArchivedHashMap::serialize_from_iter`, la fonction que
/// rkyv appelle lui-même pour un `HashMap` (même facteur de charge, même forme archivée) ; à la relecture, la désérialisation de rkyv,
/// inchangée.
pub struct Sorted;

impl<K, V, H> ArchiveWith<HashMap<K, V, H>> for Sorted
where
    K: Archive + Hash + Eq,
    K::Archived: Hash + Eq,
    V: Archive,
{
    type Archived = ArchivedHashMap<K::Archived, V::Archived>;
    type Resolver = HashMapResolver;

    fn resolve_with(field: &HashMap<K, V, H>, resolver: HashMapResolver, out: Place<Self::Archived>) {
        ArchivedHashMap::resolve_from_len(field.len(), LOAD_FACTOR, resolver, out);
    }
}

impl<K, V, H, S> SerializeWith<HashMap<K, V, H>, S> for Sorted
where
    K: Serialize<S> + Hash + Eq + Ord + Sync,
    K::Archived: Hash + Eq,
    V: Serialize<S> + Sync,
    S: Fallible + Writer + Allocator + ?Sized,
    S::Error: Source,
{
    fn serialize_with(field: &HashMap<K, V, H>, serializer: &mut S) -> Result<HashMapResolver, S::Error> {
        let entries = sorted_entries(field);
        ArchivedHashMap::<K::Archived, V::Archived>::serialize_from_iter::<_, _, _, K, V, _>(entries.iter().map(|&(_, key, value)| (key, value)), LOAD_FACTOR, serializer)
    }
}

impl<K, V, H, D> DeserializeWith<ArchivedHashMap<K::Archived, V::Archived>, HashMap<K, V, H>, D> for Sorted
where
    K: Archive + Hash + Eq,
    K::Archived: Hash + Eq,
    V: Archive,
    ArchivedHashMap<K::Archived, V::Archived>: Deserialize<HashMap<K, V, H>, D>,
    D: Fallible + ?Sized,
    H: BuildHasher,
{
    fn deserialize_with(field: &ArchivedHashMap<K::Archived, V::Archived>, deserializer: &mut D) -> Result<HashMap<K, V, H>, D::Error> {
        field.deserialize(deserializer)
    }
}

/// SortedOfSorted — À quoi ça sert (D132) : `Sorted` pour une table dont les valeurs sont elles-mêmes des tables (les histogrammes de
/// traits, `(notion, langue, trait) → {catégorie: compte}`) : les deux niveaux s'écrivent dans l'ordre de `sorted_entries`.
/// Exemple : `{(57, 1, 2): {4: 3, 1: 7}}` s'écrit avec la table intérieure rangée elle aussi. Ce qu'elle fait : comme `Sorted`, mais
/// chaque valeur passe par `With<_, Sorted>` (le même type archivé que la table intérieure : le format ne change pas).
pub struct SortedOfSorted;

impl<K, K2, V2, H, H2> ArchiveWith<HashMap<K, HashMap<K2, V2, H2>, H>> for SortedOfSorted
where
    K: Archive + Hash + Eq,
    K::Archived: Hash + Eq,
    K2: Archive + Hash + Eq,
    K2::Archived: Hash + Eq,
    V2: Archive,
{
    type Archived = ArchivedHashMap<K::Archived, ArchivedHashMap<K2::Archived, V2::Archived>>;
    type Resolver = HashMapResolver;

    fn resolve_with(field: &HashMap<K, HashMap<K2, V2, H2>, H>, resolver: HashMapResolver, out: Place<Self::Archived>) {
        ArchivedHashMap::resolve_from_len(field.len(), LOAD_FACTOR, resolver, out);
    }
}

impl<K, K2, V2, H, H2, S> SerializeWith<HashMap<K, HashMap<K2, V2, H2>, H>, S> for SortedOfSorted
where
    K: Serialize<S> + Hash + Eq + Ord + Sync,
    K::Archived: Hash + Eq,
    K2: Serialize<S> + Hash + Eq + Ord + Sync,
    K2::Archived: Hash + Eq,
    V2: Serialize<S> + Sync,
    H2: Sync,
    S: Fallible + Writer + Allocator + ?Sized,
    S::Error: Source,
{
    fn serialize_with(field: &HashMap<K, HashMap<K2, V2, H2>, H>, serializer: &mut S) -> Result<HashMapResolver, S::Error> {
        let entries = sorted_entries(field);
        ArchivedHashMap::<K::Archived, ArchivedHashMap<K2::Archived, V2::Archived>>::serialize_from_iter::<_, _, _, K, With<HashMap<K2, V2, H2>, Sorted>, _>(
            entries.iter().map(|&(_, key, inner)| (key, With::<HashMap<K2, V2, H2>, Sorted>::cast(inner))),
            LOAD_FACTOR,
            serializer,
        )
    }
}

impl<K, K2, V2, H, H2, D> DeserializeWith<ArchivedHashMap<K::Archived, ArchivedHashMap<K2::Archived, V2::Archived>>, HashMap<K, HashMap<K2, V2, H2>, H>, D>
    for SortedOfSorted
where
    K: Archive + Hash + Eq,
    K::Archived: Hash + Eq,
    K2: Archive + Hash + Eq,
    K2::Archived: Hash + Eq,
    V2: Archive,
    ArchivedHashMap<K::Archived, ArchivedHashMap<K2::Archived, V2::Archived>>: Deserialize<HashMap<K, HashMap<K2, V2, H2>, H>, D>,
    D: Fallible + ?Sized,
    H: BuildHasher,
{
    fn deserialize_with(
        field: &ArchivedHashMap<K::Archived, ArchivedHashMap<K2::Archived, V2::Archived>>,
        deserializer: &mut D,
    ) -> Result<HashMap<K, HashMap<K2, V2, H2>, H>, D::Error> {
        field.deserialize(deserializer)
    }
}

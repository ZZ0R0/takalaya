//! Le gel des tables de hachage à la sauvegarde (D132) : une table s'écrit dans un ordre qui ne dépend que de ses clés, pour que les octets du fichier ne
//! dépendent que de son contenu, pas de son histoire.
//!
//! Le défaut corrigé (MOY.2) : rkyv écrit un `HashMap` dans l'ordre où il l'itère (`self.iter()`), et range chaque entrée dans la table
//! archivée (une table de hachage « suisse ») à la première case libre de sa suite de sondage — la case d'une entrée dépend donc des
//! entrées écrites avant elle. Or l'ordre d'itération d'une table en mémoire dépend de l'ordre de ses insertions (qui se disputent les
//! mêmes cases) et de ses agrandissements. Une base construite insère dans l'ordre de l'écriture ; une base rechargée insère dans l'ordre
//! de la table archivée : la même table, deux ordres d'itération, deux fichiers. Exemple mesuré : 5 000 mots internés, sauvés, rechargés,
//! resauvés : 995 304 octets des deux côtés, 10 046 octets différents (la table `by_string` des chaînes).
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

/// En dessous de ce nombre d'entrées, le tri par comparaison (`sort_unstable_by`) ; au-delà, le tri par seaux (`bucket_sort`).
const BUCKETS_AT: usize = 4096;

/// sorted_entries — À quoi ça sert : les entrées d'une table dans un ordre qui ne dépend que de leurs clés : par l'empreinte que la
/// table archivée calcule pour chaque clé (`rkyv::hash::hash_value` avec `FxHasher64`, le hacheur par défaut d'`ArchivedHashMap`), puis
/// par la clé quand deux empreintes sont égales (des clés distinctes : l'ordre est total, donc le même quel que soit l'algorithme).
/// Exemple : `{"b": 2, "a": 1}` rend les deux paires dans l'ordre de leurs empreintes, le même quel que soit l'ordre d'itération.
/// Pourquoi l'empreinte et pas la clé seule : la comparaison se fait sur un entier rangé dans le tableau trié, sans aller lire la clé
/// dans la table (un défaut de cache par comparaison) ; mesuré sur la base à moyeux (208 520 chaînes) : 62 ms triées par chaîne.
/// Ce qu'elle fait : recueille (empreinte, clé, valeur) ; trie par (empreinte, clé) — par comparaison pour une petite table, par seaux
/// au-delà de `BUCKETS_AT` entrées (D136 ; D132 triait sur plusieurs fils, rayon) ; rend les triplets (l'appelant n'en lit que la clé et
/// la valeur, sans recopier le tableau).
fn sorted_entries<K: Hash + Ord, V, H>(field: &HashMap<K, V, H>) -> Vec<(u64, &K, &V)> {
    let entries: Vec<(u64, &K, &V)> = field.iter().map(|(key, value)| (hash_value::<K, FxHasher64>(key), key, value)).collect();
    let order = |left: &(u64, &K, &V), right: &(u64, &K, &V)| left.0.cmp(&right.0).then_with(|| left.1.cmp(right.1));
    bucket_sort(entries, |entry| entry.0, order)
}

/// bucket_sort — À quoi ça sert (D136) : trier un grand tableau par une empreinte de 64 bits uniforme (puis par `order` à égalité), en
/// deux passages sur le tableau au lieu des ~20 comparaisons par élément d'un tri par comparaison, et sur un seul fil.
/// Exemple : 461 141 entrées (`provenance` de 2wiki-contextes) : 2^16 seaux par les 16 bits du haut de l'empreinte, ~7 entrées par
/// seau ; mesuré sur la base chargée, machine chargée (100 à 170) : 18 à 43 ms, contre 35 à 74 ms pour le tri parallèle de D132.
/// Ce qu'elle fait : en dessous de `BUCKETS_AT` éléments (ou au-delà de 2³² − 1), `sort_unstable_by(order)` ; sinon `bits` = log2(n / 4) (entre 10 et 22) ;
/// compte les éléments de chaque seau (les `bits` bits du haut de l'empreinte), les range dans un tableau neuf à la place de leur seau
/// (dans l'ordre d'arrivée), puis trie chaque seau par `order`. Le seau d'un élément croît avec son empreinte : le tableau final est
/// trié par `order` (qui commence par l'empreinte), donc le même que celui d'un tri par comparaison — l'ordre est total.
fn bucket_sort<T: Copy>(entries: Vec<T>, hash: impl Fn(&T) -> u64, order: impl Fn(&T, &T) -> std::cmp::Ordering) -> Vec<T> {
    let length = entries.len();
    if length < BUCKETS_AT || length > u32::MAX as usize {
        let mut entries = entries;
        entries.sort_unstable_by(order);
        return entries;
    }
    let bits = (usize::BITS - (length / 4).leading_zeros()).clamp(10, 22);
    let shift = 64 - bits;
    let mut starts = vec![0u32; (1usize << bits) + 1];
    for entry in &entries {
        starts[(hash(entry) >> shift) as usize + 1] += 1;
    }
    for index in 1..starts.len() {
        starts[index] += starts[index - 1];
    }
    let mut cursor = starts.clone();
    let mut sorted: Vec<T> = Vec::with_capacity(length);
    let destination = sorted.spare_capacity_mut();
    for entry in &entries {
        let bucket = (hash(entry) >> shift) as usize;
        destination[cursor[bucket] as usize].write(*entry);
        cursor[bucket] += 1;
    }
    // SAFETY : les `length` cases ont été écrites, une fois chacune : les seaux se suivent (`starts`), et chaque seau reçoit autant
    // d'éléments qu'il en a été compté.
    unsafe { sorted.set_len(length) };
    drop(entries);
    for bucket in 0..(1usize << bits) {
        let (from, to) = (starts[bucket] as usize, starts[bucket + 1] as usize);
        if to - from > 1 {
            sorted[from..to].sort_unstable_by(&order);
        }
    }
    sorted
}


// ── D136 : le plan de préparation de `save` ──
// Le tri des grandes tables (`sorted_entries`) se fait d'ordinaire au moment où rkyv sérialise la table, dans le fil de la sérialisation :
// sur 2wiki-contextes chargée, quatre tables de 357 000 à 499 000 entrées, 20 à 60 ms chacune, à la suite. Avec un plan, un fil à part
// (`Takalaya::save`) prépare les tables dans l'ordre où rkyv les écrira, pendant que la sérialisation écrit ce qui les précède (les
// étiquettes, les nœuds) ; `entries_of` prend l'ordre préparé au lieu de le calculer. Le même ordre (celui de `sorted_entries`), donc les
// mêmes octets.

/// Le nombre de tables préparées et pas encore écrites au-delà duquel le fil de préparation attend : borne la mémoire (une table de
/// 500 000 entrées : 12 Mo d'ordre préparé).
const AHEAD_MAX: usize = 2;

/// Un ordre préparé : (empreinte, adresse de la clé, adresse de la valeur) pour chaque entrée, dans l'ordre de `sorted_entries`.
type Order = Vec<(u64, usize, usize)>;

/// Une préparation : l'adresse de la table (son identité pendant `save`, la base n'étant pas modifiée) et le calcul de son ordre.
pub(crate) struct Job<'a> {
    address: usize,
    run: Box<dyn FnOnce() -> Order + Send + 'a>,
}

/// job — À quoi ça sert : la préparation d'une table, si elle est assez grande pour que son tri compte (`BUCKETS_AT` entrées).
/// Exemple : `job(&memory.skeletons)` → `Some(Job)` pour 499 000 entrées ; `None` pour 12 entrées (triées sur place, à l'écriture).
/// Ce qu'elle fait : garde l'adresse de la table et une fermeture qui rend `sorted_entries(table)`, les références écrites en adresses
/// (`entries_of` les relit, la table n'ayant pas bougé).
pub(crate) fn job<'a, K: Hash + Ord + Sync + 'a, V: Sync + 'a, H: Sync + 'a>(field: &'a HashMap<K, V, H>) -> Option<Job<'a>> {
    if field.len() < BUCKETS_AT {
        return None;
    }
    Some(Job {
        address: field as *const HashMap<K, V, H> as usize,
        run: Box::new(move || {
            sorted_entries(field).into_iter().map(|(hash, key, value)| (hash, key as *const K as usize, value as *const V as usize)).collect()
        }),
    })
}

#[derive(Default)]
struct PlanState {
    /// adresse d'une table du plan → son ordre préparé (`None` tant qu'il ne l'est pas)
    slots: std::collections::HashMap<usize, Option<Order>>,
    /// les ordres préparés, pas encore pris
    ahead: usize,
    /// la sérialisation attend une table : le fil de préparation ne s'arrête pas sur `AHEAD_MAX`
    waiting: bool,
    /// la sérialisation est finie (ou a échoué) : le fil de préparation s'arrête
    done: bool,
    /// le fil de préparation est fini (ou a paniqué) : une table encore attendue se trie à l'écriture
    gone: bool,
}

/// PrepareGuard — à la fin de `Plan::prepare`, normale ou par panique : le fil de préparation n'est plus là.
struct PrepareGuard<'a> {
    plan: &'a Plan,
}

impl Drop for PrepareGuard<'_> {
    fn drop(&mut self) {
        let mut state = self.plan.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        state.gone = true;
        self.plan.changed.notify_all();
    }
}

/// Plan — À quoi ça sert (D136) : les ordres que le fil de préparation de `save` calcule d'avance, que `entries_of` prend.
/// Exemple : `Takalaya::save` crée le plan avec les adresses des grandes tables, lance `Plan::prepare` dans un fil, pose le plan pour le
/// fil de la sérialisation (`Plan::install`), sérialise, puis `Plan::finish`.
#[derive(Default)]
pub(crate) struct Plan {
    state: std::sync::Mutex<PlanState>,
    changed: std::sync::Condvar,
}

thread_local! {
    /// le plan du `save` qui tourne dans ce fil (nul hors d'un `save`)
    static CURRENT: std::cell::Cell<*const Plan> = const { std::cell::Cell::new(std::ptr::null()) };
}

impl Plan {
    /// with_jobs — Ce qu'elle fait : un plan qui attend un ordre pour chacune de ces tables.
    pub(crate) fn with_jobs(jobs: &[Job<'_>]) -> Plan {
        let plan = Plan::default();
        plan.state.lock().unwrap().slots = jobs.iter().map(|job| (job.address, None)).collect();
        plan
    }

    /// prepare — Ce qu'elle fait : dans le fil de préparation, calcule les ordres dans l'ordre des préparations ; attend tant que
    /// `AHEAD_MAX` ordres préparés n'ont pas été pris (sauf si la sérialisation attend) ; s'arrête quand la sérialisation est finie.
    pub(crate) fn prepare(&self, jobs: Vec<Job<'_>>) {
        let _gone_at_the_end = PrepareGuard { plan: self };
        for job in jobs {
            {
                let mut state = self.state.lock().unwrap();
                while state.ahead >= AHEAD_MAX && !state.waiting && !state.done {
                    state = self.changed.wait(state).unwrap();
                }
                if state.done {
                    return;
                }
            }
            let order = (job.run)();
            let mut state = self.state.lock().unwrap();
            if state.done {
                return;
            }
            state.slots.insert(job.address, Some(order));
            state.ahead += 1;
            self.changed.notify_all();
        }
    }

    /// take — Ce qu'elle fait : l'ordre préparé de la table à cette adresse, en l'attendant s'il est au plan et pas encore prêt ;
    /// `None` si la table n'est pas au plan, ou si le fil de préparation s'est arrêté sans la préparer (l'appelant la trie lui-même).
    fn take(&self, address: usize) -> Option<Order> {
        let mut state = self.state.lock().unwrap();
        loop {
            match state.slots.get(&address) {
                None => return None,
                Some(Some(_)) => {
                    let order = state.slots.remove(&address).flatten();
                    state.ahead -= 1;
                    state.waiting = false;
                    self.changed.notify_all();
                    return order;
                }
                Some(None) if state.gone => {
                    state.slots.remove(&address);
                    return None;
                }
                Some(None) => {
                    state.waiting = true;
                    self.changed.notify_all();
                    state = self.changed.wait(state).unwrap();
                }
            }
        }
    }

    /// install — Ce qu'elle fait : pose ce plan pour le fil courant (celui qui sérialise) ; rend le garde qui l'enlève et dit au fil
    /// de préparation de s'arrêter (`finish`), même si la sérialisation échoue.
    pub(crate) fn install(&self) -> PlanGuard<'_> {
        CURRENT.with(|current| current.set(self as *const Plan));
        PlanGuard { plan: self }
    }
}

/// PlanGuard — le plan posé pour le fil courant, tant qu'il vit.
pub(crate) struct PlanGuard<'a> {
    plan: &'a Plan,
}

impl Drop for PlanGuard<'_> {
    /// drop — Ce qu'elle fait : enlève le plan du fil courant, et marque la sérialisation finie (le fil de préparation s'arrête).
    fn drop(&mut self) {
        CURRENT.with(|current| current.set(std::ptr::null()));
        let mut state = self.plan.state.lock().unwrap();
        state.done = true;
        self.plan.changed.notify_all();
    }
}

/// entries_of — À quoi ça sert : l'ordre d'écriture d'une table : préparé d'avance par le plan du `save` en cours s'il l'a, sinon
/// `sorted_entries` calculé ici. Exemple : `skeletons` pendant `save` → l'ordre que le fil de préparation a calculé ; une table de
/// 12 entrées, ou toute table hors d'un `save` (`export_snapshot`) → calculé ici. Les deux chemins rendent le même ordre.
fn entries_of<K: Hash + Ord, V, H>(field: &HashMap<K, V, H>) -> Vec<(u64, &K, &V)> {
    let plan = CURRENT.with(|current| current.get());
    if !plan.is_null() {
        // SAFETY : le plan vit plus longtemps que la sérialisation (`Takalaya::save` le garde sur sa pile et ne rend la main qu'après) ;
        // le pointeur est remis à nul par `PlanGuard` avant qu'il ne soit détruit.
        let plan = unsafe { &*plan };
        if let Some(order) = plan.take(field as *const HashMap<K, V, H> as usize) {
            // SAFETY : les adresses sont celles des clés et valeurs de CETTE table (même adresse), prises par `job` pendant le même `save`,
            // sur une base empruntée sans mutation (`&self`) : elles désignent toujours les mêmes entrées.
            return order.into_iter().map(|(hash, key, value)| unsafe { (hash, &*(key as *const K), &*(value as *const V)) }).collect();
        }
    }
    sorted_entries(field)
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
    K: Serialize<S> + Hash + Eq + Ord,
    K::Archived: Hash + Eq,
    V: Serialize<S>,
    S: Fallible + Writer + Allocator + ?Sized,
    S::Error: Source,
{
    fn serialize_with(field: &HashMap<K, V, H>, serializer: &mut S) -> Result<HashMapResolver, S::Error> {
        let entries = entries_of(field);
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
    K: Serialize<S> + Hash + Eq + Ord,
    K::Archived: Hash + Eq,
    K2: Serialize<S> + Hash + Eq + Ord,
    K2::Archived: Hash + Eq,
    V2: Serialize<S>,
    S: Fallible + Writer + Allocator + ?Sized,
    S::Error: Source,
{
    fn serialize_with(field: &HashMap<K, HashMap<K2, V2, H2>, H>, serializer: &mut S) -> Result<HashMapResolver, S::Error> {
        let entries = entries_of(field);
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

#[cfg(test)]
mod tests {
    use super::bucket_sort;

    /// SO.1 — le tri par seaux rend l'ordre du tri par comparaison : 100 000 éléments (au-dessus de `BUCKETS_AT`), des empreintes
    /// uniformes, puis des empreintes qui se répètent (64 valeurs seulement : de grands seaux, des égalités départagées par la clé).
    #[test]
    fn bucket_sort_matches_comparison_sort() {
        let mut state = 0x2545_f491_4f6c_dd1du64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for distinct in [u64::MAX, 64] {
            let entries: Vec<(u64, u32)> = (0..100_000u32).map(|key| (if distinct == u64::MAX { next() } else { (next() % distinct) << 58 }, key)).collect();
            let order = |left: &(u64, u32), right: &(u64, u32)| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1));
            let mut expected = entries.clone();
            expected.sort_unstable_by(order);
            assert_eq!(bucket_sort(entries, |entry| entry.0, order), expected);
        }
    }
}

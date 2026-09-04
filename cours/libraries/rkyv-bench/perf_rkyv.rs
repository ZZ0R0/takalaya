//! Banc d'expérience (copie jetable) : la forme rkyv de la base est-elle
//! « restructurée », lisible en place, et qu'est-ce qu'on y gagne ?
use rkyv::rend::u32_le;
use rkyv::{Archive, Deserialize, Serialize};
use std::time::{Duration, Instant};
use takalaya_perf::{ArchivedTakalaya, Takalaya};

const N: usize = 100_000;
const L: usize = 20;
const LOOKUPS: usize = 200_000;

fn perf_base() -> Takalaya {
    let mut m = Takalaya::new();
    let names: Vec<String> = (0..N).map(|i| format!("n{i}")).collect();
    for i in 0..N {
        for j in 1..=L {
            let t = (i * 7919 + j * 104_729) % N;
            let t = if t == i { (t + 1) % N } else { t };
            let w = ((i + j) % 97) as u32 + 1;
            m.accumulate(&names[i], &names[t], w).unwrap();
        }
    }
    m
}

/// des paires (source, cible) qui EXISTENT, pseudo-aléatoires, hors cache CPU
fn sample_pairs() -> Vec<(usize, usize)> {
    (0..LOOKUPS)
        .map(|r| {
            let i = (r * 6_151 + 17) % N;
            let j = r % L + 1;
            let t = (i * 7919 + j * 104_729) % N;
            let t = if t == i { (t + 1) % N } else { t };
            (i, t)
        })
        .collect()
}

fn rss_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let kb: f64 = s.lines().find(|l| l.starts_with("VmRSS:")).unwrap()
        .split_whitespace().nth(1).unwrap().parse().unwrap();
    kb / 1024.0
}

fn per(d: Duration, n: usize) -> String { format!("{:.0} ns/lecture", d.as_nanos() as f64 / n as f64) }

/// La Snapshot de la roadmap (comptes purs, triée) — pour chiffrer le compromis.
#[derive(Archive, Serialize, Deserialize)]
struct Snapshot { names: Vec<String>, sources: Vec<u32>, targets: Vec<u32>, weights: Vec<u32> }

fn snapshot_of(m: &Takalaya) -> Snapshot {
    let names = m.symbols.to_name.clone();
    let mut sources = Vec::new(); let mut targets = Vec::new(); let mut weights = Vec::new();
    let mut ids: Vec<&u32> = m.memory.nodes.keys().collect();
    ids.sort();
    for s in ids {
        let mut out: Vec<(&u32, u32)> = m.memory.nodes[s].outbound.iter().map(|(t, e)| (t, e.count)).collect();
        out.sort();
        for (t, c) in out { sources.push(*s); targets.push(*t); weights.push(c); }
    }
    Snapshot { names, sources, targets, weights }
}

#[test]
#[ignore]
fn bench_all() {
    let dir = std::env::temp_dir().join("takalaya_perf_bench");
    std::fs::create_dir_all(&dir).unwrap();
    let full = dir.join("full.rkyv");
    let full2 = dir.join("full2.rkyv");
    let snap_p = dir.join("snap.rkyv");
    let snap_p2 = dir.join("snap2.rkyv");
    let pairs = sample_pairs();
    let names: Vec<String> = (0..N).map(|i| format!("n{i}")).collect();

    println!("\n════ 0. La base : {} notions, {} liens", N, N * L);
    let rss_before = rss_mb();
    let t = Instant::now(); let base = perf_base();
    println!("construction : {:?} — RSS de la base vivante : {:.0} Mo", t.elapsed(), rss_mb() - rss_before);
    // l'id d'une notion n'est PAS son indice i : il vient de l'ordre d'internement
    let id: Vec<u32> = names.iter().map(|n| base.symbols.to_id[n]).collect();

    // ── lectures sur la base VIVANTE (référence)
    let t = Instant::now(); let mut acc = 0u64;
    for &(s, tg) in &pairs { acc += base.weight(&names[s], &names[tg]).unwrap() as u64; }
    println!("lecture par NOM sur la base vivante : {}  (somme {})", per(t.elapsed(), LOOKUPS), acc);
    let t = Instant::now(); let mut acc2 = 0u64;
    for &(s, tg) in &pairs { acc2 += base.memory.nodes[&id[s]].outbound[&id[tg]].count as u64; }
    println!("lecture par ID  sur la base vivante : {}", per(t.elapsed(), LOOKUPS));
    assert_eq!(acc, acc2);

    println!("\n════ 1. TON save (Takalaya entière)");
    let t = Instant::now(); base.save(&full).unwrap(); let t_save = t.elapsed();
    base.save(&full2).unwrap();
    let size = std::fs::metadata(&full).unwrap().len();
    let payload = (N * L * 8) as f64; // (cible u32 + compte u32) par lien : la charge utile minimale
    println!("écriture : {:?} — fichier : {:.1} Mo — charge utile nue (cible+compte) : {:.1} Mo → ratio ×{:.2}",
        t_save, size as f64 / 1e6, payload / 1e6, size as f64 / payload);
    let same = std::fs::read(&full).unwrap() == std::fs::read(&full2).unwrap();
    println!("déterminisme (deux save = mêmes octets) : {}", if same { "OUI" } else { "NON" });

    println!("\n════ A. TON load : from_bytes (reconstruction)");
    let r0 = rss_mb();
    let t = Instant::now(); let loaded = Takalaya::load(&full).unwrap(); let t_a = t.elapsed();
    println!("chargement : {:?} — RSS +{:.0} Mo", t_a, rss_mb() - r0);
    let t = Instant::now(); let mut acc_a = 0u64;
    for &(s, tg) in &pairs { acc_a += loaded.weight(&names[s], &names[tg]).unwrap() as u64; }
    println!("lecture par NOM : {}", per(t.elapsed(), LOOKUPS));
    assert_eq!(acc_a, acc);
    drop(loaded);

    println!("\n════ B. access sur fs::read (zéro-copie, en RAM)");
    let r0 = rss_mb();
    let raw = std::fs::read(&full).unwrap();
    let mut aligned = rkyv::util::AlignedVec::<16>::new(); aligned.extend_from_slice(&raw); drop(raw);
    let t = Instant::now();
    let arch = rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&aligned).unwrap();
    let t_b_checked = t.elapsed();
    let t = Instant::now();
    let arch_u = unsafe { rkyv::access_unchecked::<ArchivedTakalaya>(&aligned) };
    let t_b_unchecked = t.elapsed();
    println!("access validé (bytecheck sur tout le fichier) : {:?} — access_unchecked : {:?} — RSS +{:.0} Mo",
        t_b_checked, t_b_unchecked, rss_mb() - r0);
    let t = Instant::now(); let mut acc_b = 0u64;
    for &(s, tg) in &pairs {
        let sid = *arch.symbols.to_id.get(names[s].as_str()).unwrap();
        let tid = *arch.symbols.to_id.get(names[tg].as_str()).unwrap();
        acc_b += arch.memory.nodes.get(&sid).unwrap().outbound.get(&tid).unwrap().count.to_native() as u64;
    }
    println!("lecture par NOM dans l'archive : {}", per(t.elapsed(), LOOKUPS));
    let t = Instant::now(); let mut acc_b2 = 0u64;
    for &(s, tg) in &pairs {
        acc_b2 += arch_u.memory.nodes.get(&u32_le::from_native(id[s])).unwrap()
            .outbound.get(&u32_le::from_native(id[tg])).unwrap().count.to_native() as u64;
    }
    println!("lecture par ID  dans l'archive : {}", per(t.elapsed(), LOOKUPS));
    assert_eq!(acc_b, acc); assert_eq!(acc_b2, acc);
    // links() : parcourir les 20 voisins de 10 000 notions
    let t = Instant::now(); let mut n_links = 0usize;
    for r in 0..10_000 { let i = id[(r * 6_151) % N];
        n_links += arch.memory.nodes.get(&u32_le::from_native(i)).unwrap().outbound.iter().count(); }
    println!("parcours des voisins (10 000 notions, {} liens) dans l'archive : {:?}", n_links, t.elapsed());
    let t = Instant::now(); let mut n_links2 = 0usize;
    for r in 0..10_000 { let i = id[(r * 6_151) % N]; n_links2 += base.memory.nodes[&i].outbound.len(); }
    println!("parcours des voisins (idem) sur la base vivante          : {:?}", t.elapsed());
    assert_eq!(n_links, n_links2);
    drop(aligned);

    println!("\n════ C. mmap + access (le cache de l'étape 8)");
    let r0 = rss_mb();
    let t = Instant::now();
    let file = std::fs::File::open(&full).unwrap();
    let map = unsafe { memmap2::Mmap::map(&file).unwrap() };
    let t_map = t.elapsed();
    let t = Instant::now();
    let arch_m = unsafe { rkyv::access_unchecked::<ArchivedTakalaya>(&map[..]) };
    let t_c = t.elapsed();
    println!("ouverture : mmap {:?} + access_unchecked {:?} — RSS +{:.0} Mo (avant toute lecture)", t_map, t_c, rss_mb() - r0);
    let t = Instant::now(); let mut acc_c = 0u64;
    for &(s, tg) in &pairs {
        acc_c += arch_m.memory.nodes.get(&u32_le::from_native(id[s])).unwrap()
            .outbound.get(&u32_le::from_native(id[tg])).unwrap().count.to_native() as u64;
    }
    println!("lecture par ID (première passe, pages froides) : {} — RSS +{:.0} Mo", per(t.elapsed(), LOOKUPS), rss_mb() - r0);
    let t = Instant::now(); let mut acc_c2 = 0u64;
    for &(s, tg) in &pairs {
        acc_c2 += arch_m.memory.nodes.get(&u32_le::from_native(id[s])).unwrap()
            .outbound.get(&u32_le::from_native(id[tg])).unwrap().count.to_native() as u64;
    }
    println!("lecture par ID (seconde passe, pages chaudes) : {}", per(t.elapsed(), LOOKUPS));
    assert_eq!(acc_c, acc); assert_eq!(acc_c2, acc);
    let t = Instant::now();
    let ok = rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&map[..]).is_ok();
    println!("validation complète sur le mmap (bytecheck) : {:?} → {}", t.elapsed(), ok);
    drop(map);

    println!("\n════ D. La Snapshot de la roadmap (comptes purs, triée)");
    let t = Instant::now(); let snap = snapshot_of(&base); let t_build = t.elapsed();
    let t = Instant::now();
    let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&snap).unwrap();
    std::fs::write(&snap_p, &bytes).unwrap(); let t_write = t.elapsed();
    let bytes2 = rkyv::to_bytes::<rkyv::rancor::Error>(&snapshot_of(&base)).unwrap();
    std::fs::write(&snap_p2, &bytes2).unwrap();
    let ssize = std::fs::metadata(&snap_p).unwrap().len();
    println!("construction {:?} + écriture {:?} — fichier : {:.1} Mo (ratio ×{:.2} de la charge nue) — déterminisme : {}",
        t_build, t_write, ssize as f64 / 1e6, ssize as f64 / payload,
        if std::fs::read(&snap_p).unwrap() == std::fs::read(&snap_p2).unwrap() { "OUI" } else { "NON" });
    let r0 = rss_mb();
    let t = Instant::now();
    let raw = std::fs::read(&snap_p).unwrap();
    let mut al = rkyv::util::AlignedVec::<16>::new(); al.extend_from_slice(&raw);
    let s2 = rkyv::from_bytes::<Snapshot, rkyv::rancor::Error>(&al).unwrap();
    let t_read = t.elapsed();
    let t = Instant::now();
    let mut rebuilt = Takalaya::new();
    for k in 0..s2.sources.len() {
        rebuilt.replace(&s2.names[s2.sources[k] as usize], &s2.names[s2.targets[k] as usize], s2.weights[k]).unwrap();
    }
    let t_rebuild = t.elapsed();
    println!("rechargement : from_bytes {:?} + rejeu par replace() {:?} = {:?} — RSS +{:.0} Mo",
        t_read, t_rebuild, t_read + t_rebuild, rss_mb() - r0);
    assert_eq!(rebuilt.global_links_count(), base.global_links_count());
    assert_eq!(rebuilt.weight("n12345", &names[(12345 * 7919 + 104_729) % N]), base.weight("n12345", &names[(12345 * 7919 + 104_729) % N]));
    // et la Snapshot lue EN PLACE (access) — le tableau plat sert-il à quelque chose sans index ?
    let t = Instant::now();
    let sa = rkyv::access::<ArchivedSnapshot, rkyv::rancor::Error>(&al).unwrap();
    println!("access validé sur la Snapshot : {:?} — mais sans index : retrouver un lien = recherche dans {} lignes",
        t.elapsed(), sa.sources.len());
}

/// Déterminisme ENTRE PROCESSUS : la même base, construite dans deux exécutions
/// séparées (donc deux graines de HashMap différentes), donne-t-elle les mêmes octets ?
#[test]
#[ignore]
fn determinism_cross_process() {
    let dir = std::env::temp_dir().join("takalaya_perf_bench");
    std::fs::create_dir_all(&dir).unwrap();
    let base = perf_base();
    let mine = rkyv::to_bytes::<rkyv::rancor::Error>(&base).unwrap();
    let snap = rkyv::to_bytes::<rkyv::rancor::Error>(&snapshot_of(&base)).unwrap();
    let ref_full = dir.join("ref_full.rkyv");
    let ref_snap = dir.join("ref_snap.rkyv");
    if ref_full.exists() {
        let prev = std::fs::read(&ref_full).unwrap();
        let prev_s = std::fs::read(&ref_snap).unwrap();
        println!("Takalaya entière : identique à l'exécution précédente ? {}", if prev == mine.as_slice() { "OUI" } else { "NON" });
        println!("Snapshot triée   : identique à l'exécution précédente ? {}", if prev_s == snap.as_slice() { "OUI" } else { "NON" });
    } else {
        std::fs::write(&ref_full, &mine).unwrap();
        std::fs::write(&ref_snap, &snap).unwrap();
        println!("référence écrite (première exécution) — relance pour comparer");
    }
}

fn base_n(n: usize) -> Takalaya {
    let mut m = Takalaya::new();
    let names: Vec<String> = (0..n).map(|i| format!("n{i}")).collect();
    for i in 0..n { for j in 1..=L {
        let t = (i * 7919 + j * 104_729) % n; let t = if t == i { (t + 1) % n } else { t };
        m.accumulate(&names[i], &names[t], ((i + j) % 97) as u32 + 1).unwrap();
    } }
    m
}

/// À l'échelle : TK_N notions (défaut 1 000 000), 20 liens chacune.
#[test]
#[ignore]
fn bench_scale() {
    let n: usize = std::env::var("TK_N").ok().and_then(|v| v.parse().ok()).unwrap_or(1_000_000);
    let dir = std::env::temp_dir().join("takalaya_perf_bench"); std::fs::create_dir_all(&dir).unwrap();
    let full = dir.join("scale.rkyv");
    let pairs: Vec<(usize, usize)> = (0..LOOKUPS).map(|r| { let i = (r * 6_151 + 17) % n; let j = r % L + 1;
        let t = (i * 7919 + j * 104_729) % n; (i, if t == i { (t + 1) % n } else { t }) }).collect();
    println!("\n════ ÉCHELLE : {} notions, {} liens", n, n * L);
    let r0 = rss_mb(); let t = Instant::now(); let base = base_n(n);
    println!("construction : {:?} — RSS base vivante : {:.0} Mo", t.elapsed(), rss_mb() - r0);
    let names: Vec<String> = (0..n).map(|i| format!("n{i}")).collect();
    let id: Vec<u32> = names.iter().map(|nm| base.symbols.to_id[nm]).collect();
    let t = Instant::now(); let mut a = 0u64;
    for &(s, tg) in &pairs { a += base.memory.nodes[&id[s]].outbound[&id[tg]].count as u64; }
    println!("lecture par ID, base vivante : {}", per(t.elapsed(), LOOKUPS));
    let t = Instant::now(); base.save(&full).unwrap();
    println!("save : {:?} — fichier {:.0} Mo", t.elapsed(), std::fs::metadata(&full).unwrap().len() as f64 / 1e6);
    drop(base);
    let r0 = rss_mb(); let t = Instant::now(); let loaded = Takalaya::load(&full).unwrap();
    println!("A. load (from_bytes) : {:?} — RSS +{:.0} Mo", t.elapsed(), rss_mb() - r0);
    let t = Instant::now(); let mut b = 0u64;
    for &(s, tg) in &pairs { b += loaded.memory.nodes[&id[s]].outbound[&id[tg]].count as u64; }
    println!("   lecture par ID après load : {}", per(t.elapsed(), LOOKUPS)); assert_eq!(a, b);
    drop(loaded);
    let r0 = rss_mb(); let t = Instant::now();
    let file = std::fs::File::open(&full).unwrap(); let map = unsafe { memmap2::Mmap::map(&file).unwrap() };
    let arch = unsafe { rkyv::access_unchecked::<ArchivedTakalaya>(&map[..]) };
    println!("C. mmap + access_unchecked : {:?} — RSS +{:.0} Mo", t.elapsed(), rss_mb() - r0);
    let t = Instant::now(); let mut c = 0u64;
    for &(s, tg) in &pairs { c += arch.memory.nodes.get(&u32_le::from_native(id[s])).unwrap()
        .outbound.get(&u32_le::from_native(id[tg])).unwrap().count.to_native() as u64; }
    println!("   lecture par ID, 1re passe : {} — RSS +{:.0} Mo", per(t.elapsed(), LOOKUPS), rss_mb() - r0);
    let t = Instant::now(); let mut c2 = 0u64;
    for &(s, tg) in &pairs { c2 += arch.memory.nodes.get(&u32_le::from_native(id[s])).unwrap()
        .outbound.get(&u32_le::from_native(id[tg])).unwrap().count.to_native() as u64; }
    println!("   lecture par ID, 2e passe  : {}", per(t.elapsed(), LOOKUPS)); assert_eq!(a, c); assert_eq!(a, c2);
    let t = Instant::now(); let ok = rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&map[..]).is_ok();
    println!("   validation bytecheck complète : {:?} → {}", t.elapsed(), ok);
}

/// D'où vient l'écart de lecture vivante/archive ? Part de la fonction de hachage.
#[test]
#[ignore]
fn hash_cost() {
    use std::collections::HashMap;
    let n = 2_000_000u32;
    let keys: Vec<u32> = (0..LOOKUPS as u32).map(|r| (r.wrapping_mul(6_151) + 17) % n).collect();
    let mut sip: HashMap<u32, u32> = HashMap::with_capacity(n as usize);
    let mut fx: rustc_hash::FxHashMap<u32, u32> = rustc_hash::FxHashMap::with_capacity_and_hasher(n as usize, Default::default());
    for k in 0..n { sip.insert(k, k ^ 7); fx.insert(k, k ^ 7); }
    let t = Instant::now(); let mut a = 0u64; for k in &keys { a += sip[k] as u64; }
    println!("HashMap std (SipHash-1-3), 2 M d'entrées : {}", per(t.elapsed(), LOOKUPS));
    let t = Instant::now(); let mut b = 0u64; for k in &keys { b += fx[k] as u64; }
    println!("FxHashMap   (rustc-hash),  2 M d'entrées : {}", per(t.elapsed(), LOOKUPS));
    assert_eq!(a, b);
}

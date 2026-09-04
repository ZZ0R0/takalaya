# Banc d'expérience rkyv (04/09/2026)

Le fichier `perf_rkyv.rs` est le banc qui a produit les mesures de `../01-rkyv.md` §8.
Il ne se compile PAS dans `code/` tel quel : il lit des champs privés (`symbols`,
`memory`, `nodes`, `outbound`, `to_id`, `to_name`) et a besoin de `memmap2` et
`rustc-hash`. Pour le relancer, dans une **copie** de `code/` :

```
cp -r code /tmp/perf && cd /tmp/perf
sed -i 's/^name = "takalaya"/name = "takalaya_perf"/' Cargo.toml
cargo add memmap2@0.9 rustc-hash@2
# rendre pub les six champs ci-dessus, copier perf_rkyv.rs dans tests/
cargo test --release --test perf_rkyv -- --ignored --nocapture            # bench_all, hash_cost
cargo test --release --test perf_rkyv determinism -- --ignored --nocapture # à lancer 2 fois
TK_N=1000000 cargo test --release --test perf_rkyv bench_scale -- --ignored --nocapture
```

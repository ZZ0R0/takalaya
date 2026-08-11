# criterion — mesurer le temps sérieusement

> **Pour valider les tests de performance (T1.18–T1.21), et avant toute
> optimisation.** `criterion` mesure le temps d'une fonction de façon fiable —
> statistiquement, pas avec un chrono approximatif. La règle d'or : **mesure avant
> d'optimiser.** Cette bibliothèque te dit où est le temps réel.

---

## 1. Pourquoi pas juste un chrono

```rust
let debut = std::time::Instant::now();
ma_fonction();
println!("{:?}", debut.elapsed());
```

Ça marche, mais c'est **trompeur** : une seule mesure varie énormément (cache
froid, planification de l'OS, fréquence du processeur qui monte). Tu peux conclure
« c'est lent » sur un hasard.

criterion exécute la fonction **des milliers de fois**, écarte les aberrations,
donne une moyenne fiable avec un intervalle de confiance, et **compare aux mesures
précédentes** (« +15 % depuis la dernière fois » — précieux pour détecter une
régression).

---

## 2. Installation

C'est une dépendance de **développement** (pas dans le paquet final) :

```toml
[dev-dependencies]
criterion = "0.5"

[[bench]]
name = "mes_benchs"
harness = false
```

Les benchmarks vont dans `benches/mes_benchs.rs` (à côté de `src/`).

---

## 3. Écrire un benchmark

`benches/mes_benchs.rs` :

```rust
use criterion::{criterion_group, criterion_main, Criterion, black_box};

fn bench_proximite(c: &mut Criterion) {
    // préparation (hors mesure) : construire une base de test
    let base = construire_base_100k();

    // la mesure
    c.bench_function("proximité sur 100k notions", |b| {
        b.iter(|| {
            base.proches(black_box("math"), black_box(10))
        });
    });
}

criterion_group!(benches, bench_proximite);
criterion_main!(benches);
```

- **`b.iter(|| ...)`** : criterion appelle ça en boucle et mesure.
- **`black_box(x)`** : empêche le compilateur d'« optimiser » l'appel en le
  supprimant (il pourrait voir que le résultat n'est pas utilisé et tout enlever,
  faussant la mesure à zéro). Enveloppe tes entrées avec.

Lancer : `cargo bench`. criterion affiche le temps par appel, l'écart, et la
comparaison au run précédent.

---

## 4. Ce que ça te dit pour tes tests de perf

Tes tests T1.18–T1.21 fixent des seuils (« moins d'une milliseconde par lecture »).
criterion te donne le chiffre réel, fiable :

```
proximité sur 100k notions
                        time:   [412.3 µs 415.1 µs 418.2 µs]
```

Tu compares au seuil. Et si un jour tu changes le code et que ça passe à 900 µs,
criterion te le signale (« +117 % »), tu as introduit une régression.

---

## 5. La discipline : mesurer avant d'optimiser

C'est le vrai message de ce cours, plus que l'outil.

> **Ne devine jamais où est le temps. Mesure.**

Cortex l'a prouvé plusieurs fois : le lemmatiseur, le balisage, `fusionner_groupes`
étaient lents à des endroits **différents** de là où on l'imaginait. Chaque fois,
le profil a corrigé l'intuition. En Rust, criterion (et le profileur `perf` pour
aller plus loin) joue ce rôle.

Ordre correct :
1. écris le code **simple et lisible** ;
2. vérifie qu'il **passe les tests** (justesse d'abord) ;
3. **mesure** avec criterion ;
4. optimise **seulement** le point que la mesure désigne comme lent ;
5. re-mesure pour confirmer le gain.

Optimiser à l'aveugle, avant la mesure, fait perdre du temps sur des points qui
n'en valaient pas la peine — et complique le code pour rien.

---

## 6. Ce qu'il faut retenir

- criterion mesure de façon **statistiquement fiable**, pas un chrono unique.
- `b.iter(|| ...)` mesure, `black_box(...)` empêche l'optimisation parasite.
- Dépendance de **développement** (`dev-dependencies`), lancée par `cargo bench`.
- Il **compare au run précédent** → détecte les régressions.
- **Mesure avant d'optimiser** — la discipline vaut plus que l'outil.

---

## Références

- **docs.rs/criterion** et le **Criterion.rs Book** (`bheisler.github.io/criterion.rs`)
- **`perf`** (Linux) et **flamegraph** — pour profiler plus finement quand
  criterion dit « c'est lent » mais pas « où »

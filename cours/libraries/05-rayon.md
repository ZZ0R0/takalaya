# rayon — paralléliser une boucle en une ligne

> **Pas pour l'étape 1.** À lire quand tu voudras accélérer l'ingestion ou la
> proximité en utilisant tes 80 cœurs. rayon transforme une boucle séquentielle en
> boucle parallèle en changeant un seul mot.

---

## 1. Ce qu'il fait

Tu as une boucle qui traite indépendamment chaque élément (compter, transformer,
scorer). rayon la répartit sur tous les cœurs, automatiquement, sans que tu gères
les threads.

```rust
use rayon::prelude::*;

// séquentiel : un cœur
let scores: Vec<f32> = notions.iter().map(|n| calculer_score(n)).collect();

// parallèle : tous les cœurs. Une seule différence : par_iter au lieu de iter
let scores: Vec<f32> = notions.par_iter().map(|n| calculer_score(n)).collect();
```

`iter()` → `par_iter()`. C'est tout. rayon découpe le travail, le distribue,
recolle les résultats dans l'ordre.

---

## 2. Installation

```toml
[dependencies]
rayon = "1"
```

---

## 3. Où ça sert dans takalaya

| Opération | Parallélisable ? |
|---|---|
| Calculer la proximité de 100 000 notions | oui — chaque notion indépendante |
| Compacter le CSR (trier chaque liste de voisins) | oui — chaque liste indépendante |
| Ingérer (accumuler des liens) | **non trivial** — écriture concurrente sur la même structure |

Le piège : rayon marche pour les traitements **sans écriture partagée**. Calculer
mille scores en parallèle : facile. Écrire mille liens dans le même `HashMap` en
parallèle : interdit (Rust refuse l'écriture concurrente non protégée — et il a
raison). Pour l'ingestion parallèle, on compte par lots séparés puis on fusionne —
le motif que Cortex utilise déjà en Python.

---

## 4. Les opérations utiles

```rust
use rayon::prelude::*;

// map parallèle
let v: Vec<_> = data.par_iter().map(|x| f(x)).collect();

// filter parallèle
let grands: Vec<_> = data.par_iter().filter(|&&x| x > 10).collect();

// réduction parallèle (somme, max…)
let total: f32 = data.par_iter().map(|x| x.poids).sum();

// pour chaque, en parallèle (effet de bord, pas de retour)
data.par_iter().for_each(|x| traiter(x));

// trier en parallèle
let mut v = vec![3, 1, 2];
v.par_sort();
```

---

## 5. Le piège de l'écriture partagée

```rust
// CECI NE COMPILE PAS : écriture concurrente sur `resultats`
let mut resultats = HashMap::new();
data.par_iter().for_each(|x| {
    resultats.insert(x.id, f(x));   // ERREUR : plusieurs threads écrivent
});

// SOLUTION : map parallèle qui produit, puis collecte séquentielle
let paires: Vec<_> = data.par_iter().map(|x| (x.id, f(x))).collect();
let resultats: HashMap<_,_> = paires.into_iter().collect();
```

Le principe : **produire en parallèle, assembler en séquentiel.** C'est le motif
sûr, et rayon rend la première moitié gratuite.

---

## 6. Ce qu'il faut retenir

- `iter()` → `par_iter()` : parallélise, sans gérer de threads.
- Pour les traitements **indépendants** (proximité, tri des listes, scores).
- Pas pour l'écriture concurrente : produis en parallèle, assemble en séquentiel.
- À utiliser quand une opération est mesurée trop lente, pas avant (mesure
  d'abord — cours criterion).

---

## Références

- **docs.rs/rayon** — la doc, `par_iter` et ses méthodes
- **The Rayon FAQ** — sur les limites de la parallélisation

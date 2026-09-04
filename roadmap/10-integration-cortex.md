# ÉTAPE 10 — L'intégration à Cortex

> **Amendement du 4 septembre 2026 (D48).** Le pont expose aussi : `candidates(lang,
> texte) -> [(id, count)]` (les notions qu'une chaîne dénote — la désambiguïsation est à
> Cortex), `compound`/`event`/`group`, `matching`, `occurrences_of`, `participants`,
> `resolve`, et la lecture d'un composé par son squelette rendu. Aucune chaîne ne
> traverse le pont pour un composé : un id, et `to_text(id)` à la demande.


**Objectif :** takalaya remplace le stockage actuel de Cortex (`poc/data/…/graphe.npz`
+ `graphe.txt`, lus par `poc/cortex/graph.py`). L'ingestion écrit dedans, le raisonneur
lit dedans. La frontière est fixée dans `../../docs/SPEC-ARCHITECTURE.md` **5.10**.

**Prérequis :** étape 8 verte (l'échelle : Wikipédia rechargé en secondes) ; étape 9
utile mais non bloquante.

**Exercice de l'étape :** rejouer les quatre démonstrations de `poc/penser.py` sur
takalaya — lire une notion, modifier un poids et voir la sortie changer, afficher un
chemin de raisonnement, comparer les formes d'intelligence — enrichies des rôles et de
la portée que l'ancien stockage n'avait pas.

---

## Ce qui remplace quoi (5.10.4)

| Aujourd'hui (Cortex, Python) | Demain (takalaya, Rust via PyO3) |
|---|---|
| `graphe.npz` (CSR numpy : `debuts`, `cibles`, `poids`) + `vocab` | un fichier `.rkyv` (D18) |
| `graphe.txt` | `to_text()` |
| `Graphe.lire(forme, limite)` | `links(source)` tronqué à `limite` |
| `Graphe.modifier(forme, cible, poids)` | `replace(source, target, weight)` |
| `Graphe.liens(id)` (tableaux bruts pour `marche.py`) | `links_role`, `diffuse`, `walk` (étape 5) |
| rien | `closest(notion, k)` |

---

## B10.1 — Le pont PyO3

**Ce que c'est.** Une classe Python `Takalaya` qui appelle le Rust (cours
`08-interconnexion-pyo3`).

**Ce que ça change dans le code.**

- `Cargo.toml` : réactiver `pyo3 = { version = "0.22", features = ["extension-module"] }`
  **derrière une feature** — sinon `cargo test` ne lie plus (l'éditeur de liens cherche
  `libpython` pour les binaires de test) :
  ```toml
  [features]
  python = ["pyo3"]
  [dependencies]
  pyo3 = { version = "0.22", features = ["extension-module"], optional = true }
  [lib]
  crate-type = ["cdylib", "rlib"]    # cdylib pour Python, rlib pour les tests Rust
  ```
- un fichier `src/python.rs`, `#[cfg(feature = "python")]`, avec `#[pyclass] struct PyTakalaya(Takalaya)`
  — le pont enveloppe **la façade**, jamais `Memory` (D33) — et un `#[pymethods]` par
  fonction de l'API D20. Les `TakalayaError` deviennent des
  exceptions Python (cours `libraries/04-thiserror` §6 : `impl From<TakalayaError> for PyErr`).
- `maturin develop --features python` construit et installe le module dans le `.venv`
  de `poc/`.

**Validation :**
- **T10.1** depuis Python : `m = Takalaya(); m.accumulate("math","science",2); m.accumulate("math","science",3); assert m.weight("math","science") == 5`.
- **T10.2** `m.accumulate("", "x", 1)` lève une exception Python nommée
  `TakalayaError` (ne pas la nommer `MemoryError` : ce nom existe déjà dans Python).
- **T10.3** les 20 tests fonctionnels T1.x rejoués **en Python**, dans `poc/tests/test_takalaya.py`.

**Piège.** Ne câble PyO3 **qu'à la fin**, une fois tout vert en Rust. Débugger à travers
la frontière est pénible ; en Rust pur, simple.

---

## B10.2 — La bascule du stockage Cortex

**Ce que ça change dans le code (Python, `poc/`) :**

1. `cortex/comptage.py::ecrire` écrit **aussi** un `.rkyv` via le pont (`save`), à côté
   du `.npz` — les deux coexistent le temps de la bascule.
2. `cortex/graph.py::Graphe` devient une façade sur `Takalaya` : `lire` → `links`,
   `modifier` → `replace`, `lire_dossier` → `load`.
3. L'ingestion ouvre un **calque par document** (`open_layer`, D40) et le raisonneur
   lit des **vues** (base + calques choisis) — les quatre démonstrations gagnent le
   rembobinage : « oublie ce document » = jeter son calque.
4. `cortex/marche.py` devient la **couche de politique** de SPEC 3.5.11 : les six formes de
   raisonnement, le choix de l'opération suivante, l'arrêt, la région cible — au-dessus des
   primitives `step` / `trace` / `compare` / `plan` de `walk.rs` (étape 5). La table des
   motifs est lue et écrite dans takalaya (`set_motif`, B5.3).
5. `penser.py` : les quatre démonstrations tournent sur la façade, **sans changement**
   de leur code.
6. Quand les quatre passent : retirer l'écriture `.npz`.

### B10.3 — La lecture `pmi()` et ses cumulés (D38, tranché le 01/09)

**Ce que c'est.** Le poids dérivé, calculé depuis les comptes — cours complet
(maths, monde A/B, validation chiffrée) : `../cours/09-pmi.md`. Jamais re-stocké
comme vérité (il dépend de `Z` et des marges : stocké, il serait périmé à chaque écriture).

**Ce que ça change dans le code** — c'est ici, et pas avant, que les cumulés entrent :
- `Memory` gagne deux champs, maintenus par `set` (le seul point d'écriture) :
  `totals: HashMap<NodeId, u64>` (la marge sortante `m(a)`) et `z: u64` (le total
  global). `set` ajuste par différence : `total += nouveau ; total −= ancien` (un
  `replace` peut baisser). `accumulate` : `+= n` simplement.
- `Memory::pmi(a, b) -> Option<f32>` — la formule de `comptage.py` (SPEC 5.6.9.1) :
  `ln c(a,b) + ln Z' − ln m(a) − α·ln m(b)` avec `α = 0,75` (lissage sur la marge du
  contexte — c'est lui qui rend le poids **dirigé**), tronquée à `> 0`. `Takalaya::pmi`
  traduit.
- `Snapshot` : rien — les cumulés se **reconstruisent** au `load` en rejouant les
  liens (une somme, gratuite).

**Validation :**
- **T10.7** sur une mini-base construite à la main, `pmi` reproduit la valeur calculée
  par `comptage.py::calculer_poids` sur les mêmes comptes (à 1e-4 près).
- **T10.8** après un `replace` à la baisse, les cumulés sont justes (comparer à un
  recomptage complet).
- **T10.9** perf : 1 000 lectures `pmi` < 1 ms au total.

**Le cache PMI (D38.5) vit dans `Edge.pmi`** : `set` le remplit à l'écriture depuis
les marges vivantes (trois logarithmes) ; la consolidation (B8.2) le **recalcule sur
toutes les arêtes** chaque nuit ; `load` du canonique le reconstruit (une passe). Au
run, lire le couple (compte, PMI) = **un seul accès** — même ligne de cache. Le
fichier cache (B8.3, la `Memory` archivée) l'emporte naturellement ; le canonique
jamais. `Takalaya::pmi(a, b) -> Option<f32>` lit simplement `Edge.pmi`.

**Validation (l'exercice de l'étape) :**
- **T10.4** les quatre démonstrations de `penser.py` produisent les **mêmes sorties**
  qu'avec le `.npz` sur la base V0 (289 441 notions) — c'est le test de non-régression.
- **T10.5** `modifier` → `replace` : la démonstration 2 (« on modifie, la sortie change »)
  passe, et le changement est visible dans `to_text()`.
- **T10.6** les rôles (étape 2) apparaissent dans la démonstration 3 (le chemin affiché
  porte `agent`/`patient`), ce que l'ancien stockage ne pouvait pas montrer.

---

## Fin d'étape — et fin de la roadmap takalaya

- [ ] T10.1–T10.9 verts ; `.npz` retiré ; commit + push des **deux** dépôts.
- [ ] Ce qui reste `⬜` après ça est côté Cortex : la politique de consolidation (5.7.3),
      les valeurs initiales et l'ajustement de la table des motifs (3.5.11.6), la
      réalisation de surface pour la génération (3.6.2).

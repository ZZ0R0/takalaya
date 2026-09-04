# ÉTAPE 10 — L'intégration à Cortex

> **Restructurée le 4 septembre 2026** (D48 : le pont expose `candidates`, `compound`,
> `matching`, `resolve` ; frontière : `../../docs/SPEC-ARCHITECTURE.md` 5.10 et 5.10.5).

**Objectif :** takalaya remplace le stockage du POC (`poc/data/…/graphe.npz` +
`graphe.txt`, lus par `poc/cortex/graph.py`). L'ingestion écrit dedans, le raisonneur
lit dedans, `marche.py` devient la **politique** au-dessus de `walk.rs`. La thèse en
miniature : *les quatre démonstrations de `penser.py` tournent sur takalaya sans
changer leur code — et montrent des rôles que l'ancien stockage n'avait pas.*

**Le contrat, c'est les tests** : `code/tests/pmi.rs` (T10.7–T10.9, Rust) et
`poc/tests/test_takalaya.py` (T10.1–T10.6, Python). **Prérequis :** étape 8.

| Commande | Quoi |
|---|---|
| `cargo test` | tout le Rust, **sans** la feature `python` |
| `maturin develop --features python` (dans `.venv` de `poc/`) | construire le module |
| `pytest poc/tests/test_takalaya.py` | le contrat côté Python |

---

## L'architecture — le pont enveloppe la façade, jamais `Memory`

```
poc/cortex/comptage.py  ──►  Takalaya (Python) ──► PyO3 ──► takalaya::Takalaya (Rust)
poc/cortex/marche.py    ──►  step / fill / compare / plan (walk.rs) — la politique reste en Python
poc/penser.py           ──►  les quatre démonstrations, inchangées
```

| Aujourd'hui (Python) | Demain (takalaya) |
|---|---|
| `graphe.npz` (CSR numpy) + `vocab` | le fichier `.rkyv` (`save`/`load`) |
| `graphe.txt` | `to_text()` |
| `Graphe.lire(forme, limite)` | `links(source)` tronqué par l'appelant |
| `Graphe.modifier(forme, cible, poids)` | `replace(source, target, count)` |
| `Graphe.liens(id)` (tableaux bruts) | `links_role`, `step`, `fill` |
| rien | `closests`, `compound`, `matching`, `candidates`, `resolve` |

Un composé ne traverse le pont que par son **id** ; `render(id)` à la demande.

---

## Pas 1 — `memory.rs` : le PMI, ses marges, son cache (D38, D38.5)

Le cours complet : `../cours/09-pmi.md`. Ce qui existe déjà depuis l'étape 1 :
`pmi_value`, `update_pmi`, `global_pmi_update`, `Edge.pmi`, les marges `outbound_count` /
`inbound_count`. Ce pas les **branche** : `set` remplit `Edge.pmi` à l'écriture depuis
les marges vivantes (trois logarithmes, `z_alpha` entretenu par `set` :
`z += m_new^α − m_old^α` pour les deux nœuds touchés) ; la nuit (B8.4 #2) recalcule tout.
`Takalaya::pmi(s, r, t) -> Option<PMI>` lit `Edge.pmi`.

**Vert quand :** `t10_07` (sur une mini-base à la main, `pmi` reproduit
`comptage.py::calculer_poids` à 1e-4 — les nombres du cours 09 : 0,893 / 0 / 0 / 1,545),
`t10_08` (après un `replace` à la baisse, `z_alpha` et les marges sont justes — comparer
à un recomptage complet), `t10_09` (1 000 lectures `pmi` < 1 ms).

---

## Pas 2 — `python.rs` : le pont PyO3

- `Cargo.toml` : `pyo3` **derrière une feature** (sinon `cargo test` ne lie plus —
  l'éditeur de liens cherche `libpython` pour les binaires de test) :
  ```toml
  [features]  python = ["pyo3"]
  [dependencies]  pyo3 = { version = "0.22", features = ["extension-module"], optional = true }
  [lib]  crate-type = ["cdylib", "rlib"]
  ```
- `src/python.rs`, `#[cfg(feature = "python")]` : `#[pyclass] struct PyTakalaya(Takalaya)`
  et un `#[pymethods]` par fonction de SPEC 5.10.5 ; `impl From<TakalayaError> for PyErr`
  (cours `libraries/04-thiserror` §6) — l'exception Python s'appelle `TakalayaError`
  (**pas** `MemoryError` : ce nom existe déjà dans Python).

**Piège :** ne câble PyO3 **qu'à la fin**, tout vert en Rust d'abord — débugger à
travers la frontière est pénible.

**Vert quand :** `t10_01` (depuis Python : `accumulate` ×2 → `weight == 5`), `t10_02`
(`accumulate("", "x", 1)` lève `TakalayaError`), `t10_03` (les 20 T1.x rejoués en Python).

---

## Pas 3 — `poc/` : la bascule

1. `comptage.py::ecrire` écrit **aussi** un `.rkyv` (`save`) à côté du `.npz`.
2. `graph.py::Graphe` devient une façade sur `Takalaya` : `lire` → `links`, `modifier` →
   `replace`, `lire_dossier` → `load`.
3. L'ingestion ouvre un **calque par document** (`open_layer`) ; le raisonneur lit des
   **vues** — « oublie ce document » = jeter son calque.
4. `marche.py` = la politique de SPEC 3.5.11 (les six formes, le choix de l'opération,
   l'arrêt, la région cible) sur `step` / `fill` / `trace` / `compare` / `plan`.
5. `penser.py` : les quatre démonstrations, **sans changement**.
6. Quand tout passe : retirer l'écriture `.npz`.

**Vert quand :** `t10_04` (les quatre démonstrations produisent les **mêmes sorties**
qu'avec le `.npz` sur la base V0 — 289 441 notions — le test de non-régression), `t10_05`
(« on modifie, la sortie change » passe, visible dans `to_text()`), `t10_06` (les rôles
apparaissent dans la démonstration 3 : le chemin porte `agent`/`patient`).
**L'étape 10 est finie — et la roadmap takalaya avec elle.**

---

## Fin d'étape — et fin de la roadmap

- [ ] T10.1–T10.9 verts · `.npz` retiré · **commit + push des deux dépôts.**
- [ ] Ce qui reste `⬜` est côté Cortex : la politique de consolidation (5.7.3), les
      valeurs initiales de la table des motifs (3.5.11.6), la réalisation de surface
      (3.6.2), les seuils de la nuit ajustés par M1–M3 (SPEC 8.1 #27).

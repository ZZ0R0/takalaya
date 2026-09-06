# ÉTAPE 10 — L'intégration à Cortex

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** : le PMI vivant
> (`code/tests/pmi.rs` 2/2 + T10.9) et le pont PyO3 0.29 (`code/tests/python/test_takalaya.py`
> T10.1–T10.3, sans maturin). La bascule du POC (`poc/`) reste du travail Cortex.

**Objectif :** takalaya remplace le stockage du POC (`poc/data/…/graphe.npz` + `graphe.txt`).
L'ingestion écrit dedans, le raisonneur lit dedans, `marche.py` devient la **politique**
au-dessus de `walk.rs`. La thèse en miniature : *les quatre démonstrations de `penser.py`
tournent sur takalaya sans changer leur code.*

**Le contrat, c'est les tests** : `code/tests/pmi.rs` (T10.7–T10.9, Rust) et
`code/tests/python/test_takalaya.py` (T10.1–T10.3, Python) ; T10.4–T10.6 sont côté `poc/`.

| Commande | Quoi |
|---|---|
| `cargo test` | tout le Rust, **sans** la feature `python` |
| `cargo build --release --features python` puis `cp target/release/libtakalaya.so tests/python/takalaya.so` | le module, sans maturin |
| `python3 tests/python/test_takalaya.py` | le contrat côté Python |

---

## L'architecture — le pont enveloppe la façade, jamais `Memory`

```
poc/cortex/comptage.py  ──►  Takalaya (Python) ──► PyO3 ──► takalaya::Takalaya (Rust)
poc/cortex/marche.py    ──►  step / fill / compare / plan (walk.rs) — la politique reste en Python
poc/penser.py           ──►  les quatre démonstrations, inchangées
```

| Aujourd'hui (Python) | Demain (takalaya) |
|---|---|
| `graphe.npz` (CSR numpy) + `vocab` | le fichier `.rkyv` (`save`/`load`), ou l'archive mappée |
| `graphe.txt` | `to_text()` |
| `Graphe.lire(forme, limite)` | `links(source)` tronqué par l'appelant |
| `Graphe.modifier(forme, cible, poids)` | `replace(source, target, count)` |
| `Graphe.liens(id)` (tableaux bruts) | `links_role`, `step`, `fill` |
| rien | `closests`, `event`/`group`, `matching`, `candidates`, `resolve`, `night` |

Un composé ne traverse le pont que par son **id** ; `render(id)` à la demande.

---

## Pas 1 — `memory/mod.rs` : le PMI vivant (D38, D38.5)

Le cours complet : `../cours/09-pmi.md`. Depuis l'étape 1, `pmi_value`, `update_pmi`,
`global_pmi_update` et `Edge.pmi` existent ; les marges sont **calculées** (D51). Ce pas
branche le **vivant** :

- `live_pmi: bool`, `z_alpha: f64` dans `Memory` ; `enable_live_pmi(&mut self)` : un recomptage de
  `z_alpha` (Σ m^α) et un `global_pmi_update`, une fois ;
- dans `link` et `set_count`, si `live_pmi && family == PROFIL` : lire `m_source_old`, `m_target_old`
  (`margin(source_node_id, PROFIL)`, `margin(target_node_id, PROFIL)`) **avant** l'écriture, écrire, puis `refresh_live_pmi(&mut self, source_node_id: NodeId, role_node_id: NodeId,
  target_node_id: NodeId, m_source_old: u64, m_target_old: u64)` : `z_alpha += m_new^α − m_old^α`
  pour les deux nœuds (un `replace` peut **baisser**), et `Edge.pmi` de l'arête écrite depuis
  les marges vivantes — trois logarithmes, pas de passe globale ;
- `z_alpha(&self) -> f64` et `z_alpha_recount(&self) -> f64` pour vérifier l'entretien par différence ;
  façade : `enable_live_pmi(&mut self)`, `z_alpha(&self) -> (f64, f64)` (entretenu, recompté).

La **dérive** de D38.5 : une arête écrite avant que les marges bougent garde un PMI périmé ;
`sleep()` (= `global_pmi_update`) la remet à zéro chaque nuit (B8.4 #2).

**Vert quand :** `t10_07` (les quatre valeurs du cours 09 : **0,893 / 0 / 0 / 1,545** —
par `sleep`, et par le vivant), `t10_08` (200 liens, deux `replace` dont un à 0, un `is_a` :
`z_alpha` entretenu = recompté à 1e-6 près), `t10_09` en release (400 000 liens avec PMI
vivant : référence **0,46 s** ; 1 000 lectures `pmi` < 1 ms).

---

## Pas 2 — `python.rs` : le pont PyO3

- `Cargo.toml` : `pyo3` **optionnel derrière une feature** (sinon `cargo test` ne lie plus —
  l'éditeur de liens cherche `libpython`) — **PIÈGE** : `cargo add pyo3 --optional` crée une
  feature `pyo3`, pas `python` : la renommer ; et `[lib] crate-type = ["cdylib", "rlib"]`.
  ```toml
  [features]  python = ["dep:pyo3"]
  [dependencies]  pyo3 = { version = "0.29", features = ["extension-module"], optional = true }
  [lib]  crate-type = ["cdylib", "rlib"]
  ```
- `src/python.rs` (`#[cfg(feature = "python")] pub mod python;`) : `#[pyclass(name =
  "Takalaya")] struct PyTakalaya(Takalaya)` — **la façade, jamais `Memory`** ;
  `create_exception!(takalaya, TakalayaException, PyException)` + `impl From<TakalayaError>
  for PyErr` — **PAS `MemoryError`** (ce nom existe en Python) ; un `#[pymethods]` par
  fonction de SPEC 5.10.5 ; `#[pymodule] fn takalaya(module: &Bound<'_, PyModule>)` — **le nom
  de la fonction = le nom du module importé** ; **PIÈGE** : `is` est un mot-clé Python →
  `#[pyo3(name = "has_nature")]`.
- Sans maturin : `cargo build --release --features python`, copier `libtakalaya.so` en
  `takalaya.so` à côté du test, `sys.path.insert`.

**Vert quand :** `t10_01` (depuis Python : `accumulate` ×2 → `weight == 5`), `t10_02`
(`accumulate("", "x", 1)` et le réflexif lèvent `TakalayaError`), `t10_03` (`closests`, les
comptes, `save`/`load`, `to_text`, `event` + `render` + `has_nature` + `matching` +
`weight_role`).

---

## Pas 3 — `poc/` : la bascule (Cortex)

1. `comptage.py::ecrire` écrit **aussi** un `.rkyv` (`save`) à côté du `.npz`.
2. `graph.py::Graphe` devient une façade sur `Takalaya` : `lire` → `links`, `modifier` →
   `replace`, `lire_dossier` → `load`.
3. L'ingestion ouvre un **calque par document** ; le raisonneur lit des **vues** —
   « oublie ce document » = jeter son calque.
4. `marche.py` = la politique de SPEC 3.5.11 sur `step` / `fill` / `trace` / `compare` / `plan`.
5. `penser.py` : les quatre démonstrations, **sans changement**.
6. Quand tout passe : retirer l'écriture `.npz`.

**Vert quand :** `t10_04` (les quatre démonstrations produisent les **mêmes sorties** qu'avec
le `.npz` sur la base V0 — 289 441 notions — le test de non-régression), `t10_05` (« on
modifie, la sortie change »), `t10_06` (les rôles apparaissent dans la démonstration 3).
**L'étape 10 est finie — et la roadmap takalaya avec elle.**

---

## Fin d'étape — et fin de la roadmap

- [ ] T10.1–T10.9 verts · `.npz` retiré · **commit + push des deux dépôts.**
- [ ] Ce qui reste `⬜` est côté Cortex : la politique de consolidation (5.7.3), les valeurs
      initiales de la table des motifs (3.5.11.6), la réalisation de surface (3.6.2), les
      seuils de la nuit ajustés par M1–M3 (SPEC 8.1 #27).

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

## Pas 1 — `memory/profile.rs` : le PMI vivant (D38, D38.5)

Le cours complet : `../cours/09-pmi.md`. Depuis l'étape 1, `pmi_value`, `update_pmi`,
`global_pmi_update` et `Edge.pmi` existent ; la marge de profil est **stockée** dans le nœud et entretenue par `accumulate`/`set` (D53). Ce pas
branche le **vivant** :

- `live_pmi: bool`, `z_alpha: f64` dans `Memory` ; `enable_live_pmi(&mut self)` : un recomptage de
  `z_alpha` (Σ m^α) et un `global_pmi_update`, une fois ;
- dans `accumulate` et `set` (profile.rs — `link`/`set_count` ne connaissent ni les familles ni les marges), si `live_pmi` : lire `m_source_old`, `m_target_old`
  (`margin(source_node_id)`, `margin(target_node_id)`) **avant** l'écriture, écrire, entretenir la marge, puis `refresh_live_pmi(&mut self, source_node_id: NodeId, role_node_id: NodeId,
  target_node_id: NodeId, m_source_old: u64, m_target_old: u64)` : `z_alpha += m_new^α − m_old^α`
  pour les deux nœuds (un `replace` peut **baisser**), et `Edge.pmi` de l'arête écrite depuis
  les marges vivantes — trois logarithmes, pas de passe globale ;
- `z_alpha(&self) -> f64` et `z_alpha_recount(&self) -> f64` pour vérifier l'entretien par différence ;
  façade : `enable_live_pmi(&mut self)`, `z_alpha(&self) -> (f64, f64)` (entretenu, recompté).

**Ce que chaque fonction réalise.** *Le problème* : `pmi()` lit un cache `Edge.pmi` rempli par `sleep()` — entre deux nuits, une arête neuve a un PMI à 0. *La solution* : quand
`live_pmi` est vrai, chaque écriture PROFIL recalcule le PMI de **cette** arête depuis les marges à jour, et entretient `z_alpha` (la somme des marges^α, le terme global de la formule)
**par différence** au lieu de tout recompter. *Exemple* : après `enable_live_pmi()`, `accumulate("chat", "souris", 3)` → `pmi("chat", "souris")` est déjà juste (T10.7 : 0,893) ; sur 200 liens et deux
`replace`, `z_alpha` entretenu = recompté à 1e-6 près (T10.8).

- **`Memory::enable_live_pmi`** — *À quoi ça sert* : allumer le vivant, une fois. *Ce qu'elle fait* : met le drapeau `live_pmi` à vrai ; calcule `z_alpha` en entier par `z_alpha_recount`
  et le mémorise ; fait un `global_pmi_update` pour que toutes les arêtes existantes partent d'un PMI juste.
- **`Memory::z_alpha_recount`** — *À quoi ça sert* : le calcul complet, pour l'initialisation et pour vérifier l'entretien. *Ce qu'elle fait* : pour chaque nœud, sa marge PROFIL élevée
  à la puissance `ALPHA` ; la somme. **`z_alpha`** rend la valeur entretenue.
- `accumulate` et `set` — *ce qui change* : elles lisent déjà les deux marges avant d'écrire (pour les entretenir, étape 2) ; après l'entretien, si `live_pmi`, elles appellent
  `refresh_live_pmi` avec ces deux anciennes marges. `link` et `set_count` ne changent pas d'une ligne.
- `refresh_live_pmi` — *Ce qu'elle fait* : lit les deux marges **après** l'écriture ; ajoute à `z_alpha` la différence entre chaque nouvelle marge à la puissance `ALPHA` et
  l'ancienne à la même puissance (deux nœuds, donc quatre termes) ; copie `z_alpha` dans une variable locale (on va emprunter `self.nodes` en mutable juste après, et on ne
  peut plus lire `self.z_alpha` pendant cet emprunt) ; prend l'arête écrite par `get_mut` sur la table sortante de la source et pose son `pmi` par `pmi_value` avec son compte,
  les deux nouvelles marges et `z_alpha`.
- `global_pmi_update` — *ce qui change* : elle mémorise aussi le `z_alpha` qu'elle a calculé : le recomptage complet redevient la valeur entretenue, ce qui efface toute dérive.
- Façade : `enable_live_pmi` délégué ; `z_alpha` rend la paire (la valeur entretenue, la valeur recomptée) ; `sleep` appelle `global_pmi_update`.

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

**Ce que le pont réalise** — *sert à* : Cortex (Python) appelle takalaya comme un module natif : `import takalaya; t = takalaya.Takalaya(); t.accumulate("math", "science", 2)`.
Chaque méthode `#[pymethods]` traduit les types Python et délègue à `self.0` (la façade) — aucune logique ici ;
une aide `as_str_pairs(pairs: &[(String, String)]) -> Vec<(&str, &str)>` transforme les listes de couples venues de Python :

| méthode Python | délégation |
|---|---|
| `Takalaya()` (`#[new] fn new() -> Self`) | `PyTakalaya(Takalaya::new())` |
| `accumulate(source_symbol, target_symbol, count)`, `replace(…)` | `Ok(self.0.accumulate(…)?)` — le `?` convertit `TakalayaError` en `TakalayaException` |
| `weight`, `pmi`, `notion_count`, `global_links_count`, `to_text`, `weight_role`, `render(node_id)`, `resolve(node_id)` | délégation directe |
| `links(source_symbol) -> Vec<(String, u32)>`, `closests -> Vec<(String, f32)>` | `.map(\|(name, count)\| (name.to_string(), count))` — Python veut des `String` |
| `save(path)`, `load(path)` (`#[staticmethod]`) | `std::path::Path::new(path)` ; `load` rend `PyTakalaya(Takalaya::load(…)?)` |
| `accumulate_role(source_symbol, role_symbol, target_symbol, count)` | délégation |
| `event(verb_symbol, participants: Vec<(String, String)>) -> u32`, `group(noun_symbol, modifiers)` | `self.0.event(verb_symbol, &as_str_pairs(&participants))?` |
| `matching(head_symbol: Option<&str>, parts, forbidden, natures: Vec<String>) -> Vec<u32>` | `as_str_pairs` sur `parts` et `forbidden` ; `natures` en `Vec<&str>` |
| `candidates(lang_name, text) -> Vec<(u32, u32)>` | `self.0.candidates(lang_name, text).to_vec()` |
| `has_nature(symbol, nature_symbol)` (`#[pyo3(name = "has_nature")] fn is`) | `self.0.is(symbol, nature_symbol)` |
| `night() -> str` | `format!("{:?}", self.0.night())` — le `NightReport` en texte |

`#[pymodule] fn takalaya(module: &Bound<'_, PyModule>)` — *Ce qu'elle fait* : enregistre la classe `PyTakalaya` dans le module, puis y ajoute, sous le nom `TakalayaError`, le type
Python de l'exception `TakalayaException` (pris par `module.py().get_type`). C'est tout ce que Python voit.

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

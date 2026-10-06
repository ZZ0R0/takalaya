# ÉTAPE 10 — L'intégration à Cortex

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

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
| `Graphe.lire(forme, limite)` | `links_all(id(forme))` tronqué par l'appelant |
| `Graphe.modifier(forme, cible, poids)` | `replace(source, rôle, cible, count)` |
| `Graphe.liens(id)` (tableaux bruts) | `links(source, rôle)`, `step`, `fill` |
| rien | `closests`, `event`/`group`, `matching`, `candidates`, `resolve`, `night` |

**Tout traverse le pont par ids** (D56) : Cortex résout ses mots (`intern`, `role`, `vocabulary_id`, `candidates`), puis écrit et lit par ids ;
`name(id)` et `render(id)` à la demande, pour afficher.

---

## Pas 1 — `memory/mod.rs` : le PMI vivant (D38, D38.5), pour n'importe quelle famille (D54)

Le cours complet : `../cours/09-pmi.md`. Depuis l'étape 2 (D53, D53.2, D54) : `pmi_value`, `update_pmi`, `global_pmi_update(family)` et `Edge.pmi`
existent ; la marge de chaque famille est **stockée** dans le nœud (`margins[family]`) et `z_alpha[family]` est entretenu par différence, pour toute
famille, par `link` et `set` — qui appellent tous deux `after_write`. Ce pas branche le **vivant** : un drapeau et quatre lignes dans `after_write`.

```rust
// Memory (mod.rs)
live_pmi: bool,                                                     // déclaré à l'étape 2, faux jusqu'ici
pub fn enable_live_pmi(&mut self);                                  // le drapeau
fn after_write(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64);
pub fn z_alpha(&self, family: u8) -> f64;                           // l'entretenu
pub fn z_alpha_recount(&self, family: u8) -> f64;                   // le recompté
// Takalaya
pub fn enable_live_pmi(&mut self);
pub fn z_alpha(&self) -> (f64, f64);                                // (entretenu, recompté) sur PROFIL
```

**Ce que chaque fonction réalise.** *Le problème* : `pmi` lit le cache `Edge.pmi` rempli par `sleep()` — entre deux nuits, une arête neuve a un PMI
à 0. *La solution* : quand `live_pmi` est vrai, chaque écriture recalcule le PMI de **cette** arête depuis les marges à jour et le `z_alpha` entretenu
(la somme des marges^α, le terme global de la formule) — trois logarithmes, pas de passe globale. *Exemple* : après `enable_live_pmi()`,
`accumulate(chat, ASSOC, souris, 3)` → `pmi(chat, ASSOC, souris)` est déjà juste (T10.7 : 0,893) ; sur 200 liens et deux `replace`, `z_alpha` entretenu =
recompté à 1e-6 près (T10.8).

```rust
/// Ce qu'elle fait : met `live_pmi` à vrai. (Les arêtes écrites avant gardent leur cache jusqu'au prochain `sleep`.)
pub fn enable_live_pmi(&mut self) {
    todo!()
}

// dans impl Memory
/// Ce qui change : après l'entretien de `z_alpha[family]` (étape 2), si `live_pmi` : copie `z_alpha[family]` dans une
/// variable locale (on va emprunter `self.nodes` en mutable juste après, et on ne peut plus lire un champ de `self`
/// pendant cet emprunt) ; prend l'arête écrite par `get_mut` sur la table sortante de la source, clé `Key::new(family,
/// rôle, cible)` ; pose son `pmi` par `pmi_value(compte, marge source, marge cible, z_alpha)`. Aucune constante de
/// famille : la famille est celle de l'écriture (D54).
fn after_write(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64) {
    todo!()
}

// dans impl Memory
/// la valeur entretenue de la famille ; la somme, nœud par nœud, de `pow_alpha(margin(node_id, family))`.
pub fn z_alpha(&self, family: u8) -> f64 {
    todo!()
}
pub fn z_alpha_recount(&self, family: u8) -> f64 {
    todo!()
}
```
- `global_pmi_update(family)` — *rappel* : elle remet `z_alpha[family]` à la valeur recomptée, ce qui efface toute dérive.
- Façade : `enable_live_pmi` délégué ; `z_alpha` rend la paire (`memory.z_alpha(PROFIL)`, `memory.z_alpha_recount(PROFIL)`) ; `sleep` appelle
  `global_pmi_update(PROFIL)`.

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

**Ce que le pont réalise** — *sert à* : Cortex (Python) appelle takalaya comme un module natif, en trois temps (D56) :

```python
import takalaya
t = takalaya.Takalaya("fr")                                   # la langue des textes, une fois
army, build, dam = t.intern("army"), t.intern("build"), t.intern("dam")
agent, patient = t.role("agent"), t.role("patient")           # 1. résoudre
e = t.event(build, [(agent, army), (patient, dam)])           # 2. écrire, par ids
t.weight(army, agent, build), t.render(e)                     # 3. lire, par ids ; afficher
```

Chaque méthode `#[pymethods]` traduit les types Python (un `list[tuple[int, int]]` devient un `Vec<(u32, u32)>` sans aide) et délègue à `self.0` (la
façade) — aucune logique ici :

| méthode Python | délégation |
|---|---|
| `Takalaya(lang_name)` (`#[new] fn new(lang_name: &str) -> Self`) | `PyTakalaya(Takalaya::new(lang_name))` |
| **résoudre** : `intern(text)`, `role(name)`, `intern_in(lang, text)` | `Ok(self.0.intern(text)?)` — le `?` convertit `TakalayaError` en `TakalayaException` |
| `id(text)`, `vocabulary_id(name)`, `candidates(lang, text)` | délégation ; `candidates` : `.to_vec()` |
| `name(id) -> Option<str>`, `render(id)` | `self.0.name(id).map(str::to_string)` — Python veut des `String` |
| **écrire** : `accumulate(s, rôle, c, n)`, `replace(s, rôle, c, n)`, `event(verbe, parts)`, `group(nom, parts)`, `night()` | délégation ; `night` : `format!("{:?}", …)` |
| **lire** : `weight(s, rôle, c)`, `weight_all(s, c)`, `pmi(s, rôle, c)`, `links(s, rôle)`, `links_all(s)`, `closests(s)` | délégation directe |
| `matching(tête, parts, interdites, natures)` | `self.0.matching(head, &parts, &forbidden, &natures)` |
| `has_nature(id, nature)` (`#[pyo3(name = "has_nature")] fn is`) | `self.0.is(node_id, nature)` |
| `resolve(id)`, `notion_count()`, `global_links_count()`, `to_text()` | délégation directe |
| `save(path)`, `load(path)` (`#[staticmethod]`) | `std::path::Path::new(path)` ; `load` rend `PyTakalaya(Takalaya::load(…)?)` |

`#[pymodule] fn takalaya(module: &Bound<'_, PyModule>)` — *Ce qu'elle fait* : enregistre la classe `PyTakalaya` dans le module, puis y ajoute, sous le nom `TakalayaError`, le type
Python de l'exception `TakalayaException` (pris par `module.py().get_type`). C'est tout ce que Python voit.

**Vert quand :** `t10_01` (depuis Python : `accumulate(math, assoc, science, …)` ×2 → `weight == 5`,
`links_all`, `name`), `t10_02` (`intern("")` et le réflexif lèvent `TakalayaError`), `t10_03`
(`closests`, les comptes, `save`/`load`, `to_text`, `event` par ids + `render` + `has_nature` +
`matching` + `weight` + `candidates`).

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

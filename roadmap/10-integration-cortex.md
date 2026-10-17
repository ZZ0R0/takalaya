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

**Le contrat, c'est les tests** : `code/tests/pmi.rs` (T10.7–T10.9, Rust), `code/tests/families.rs` (T10.10–T10.12, les familles
libres et l'indépendance aux numéros de famille, D58) et `code/tests/python/test_takalaya.py` (T10.1–T10.3 et T10.10, Python) ;
T10.4–T10.6 sont côté `poc/`.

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

## Pas 1 — `memory/mod.rs` : le PMI vivant (D38, D38.5), sur la famille statistique du `Layout` (D57)

Le cours complet : `../cours/09-pmi.md`. Depuis l'étape 2 (D53, D53.2, D57) : `pmi_value`, `update_pmi`, `global_pmi_update()` et `Edge.pmi`
existent ; la marge de la famille statistique (`layout.families.stats`) est **stockée** dans le nœud (`Node.margin`) et `Memory.z_alpha` est entretenu
par différence par `link` et `set` — qui appellent tous deux `after_stats_write` quand la famille écrite est `layout.families.stats`. Ce pas branche le
**vivant** : un drapeau et quatre lignes dans `after_stats_write`.

```rust
// Memory (mod.rs)
live_pmi: bool,                                                     // déclaré à l'étape 2, faux jusqu'ici
pub fn enable_live_pmi(&mut self);                                  // le drapeau
fn after_stats_write(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64);
pub fn z_alpha(&self) -> f64;                                       // l'entretenu
pub fn z_alpha_recount(&self) -> f64;                               // le recompté
// Takalaya
pub fn enable_live_pmi(&mut self);
pub fn z_alpha(&self) -> (f64, f64);                                // (entretenu, recompté)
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
/// Ce qui change : après l'entretien de `z_alpha` (étape 2), si `live_pmi` : copie `z_alpha` dans une variable locale
/// (on va emprunter `self.nodes` en mutable juste après, et on ne peut plus lire un champ de `self` pendant cet
/// emprunt) ; prend l'arête écrite par `get_mut` sur la table sortante de la source, clé `Key::new(self.layout.families.stats,
/// rôle, cible)` ; pose son `pmi` par `pmi_value(compte, marge source, marge cible, z_alpha)`. Aucune constante de
/// famille : la famille est celle que le `Layout` déclare statistique (D57).
fn after_stats_write(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64) {
    todo!()
}

// dans impl Memory
/// la valeur entretenue ; la somme, nœud par nœud, de `pow_alpha(margin(node_id))`.
pub fn z_alpha(&self) -> f64 {
    todo!()
}
pub fn z_alpha_recount(&self) -> f64 {
    todo!()
}
```
- `global_pmi_update()` — *rappel* : elle remet `z_alpha` à la valeur recomptée, ce qui efface toute dérive.
- Façade : `enable_live_pmi` délégué ; `z_alpha` rend la paire (`memory.z_alpha()`, `memory.z_alpha_recount()`) ; `sleep` appelle
  `global_pmi_update()`.

La **dérive** de D38.5 : une arête écrite avant que les marges bougent garde un PMI périmé ;
`sleep()` (= `global_pmi_update`) la remet à zéro chaque nuit (B8.4 #2).

**Vert quand :** `t10_07` (les quatre valeurs du cours 09 : **0,893 / 0 / 0 / 1,545** —
par `sleep`, et par le vivant), `t10_08` (200 liens, deux `replace` dont un à 0, un `is_a` :
`z_alpha` entretenu = recompté à 1e-6 près), `t10_09` en release (400 000 liens avec PMI
vivant : référence **0,46 s** ; 1 000 lectures `pmi` < 1 ms).

---

## Pas 2 — `lib.rs` : les familles libres (D58)

**Ce qu'est une famille libre.** Une base déclare quatre familles à sa création, une par fonction que takalaya sait servir : `structure`,
`stats`, `nature`, `derived` (`Families`, roadmap 02 pas 2.4). Un octet de famille vaut de 0 à 255 : les 252 autres valeurs sont des
familles que la base ne déclare pas. takalaya les range et les lit comme les autres, mais ne leur applique aucune règle : ni marge, ni PMI,
ni projection, ni règle de valeur des rôles fermés. Le sens est celui que Cortex leur donne.

**Un cas réel.** Cortex veut garder « ce document cite ce mot, 2 fois » sans que ça compte dans le profil du mot (le profil est la co-occurrence
dans les textes ; une citation n'en est pas une). Il choisit la famille 4, non déclarée, et écrit `accumulate_in_family(rapport_2026, 4, cite,
army, 2)`. `weight(rapport_2026, cite, army)` rend rien (la famille comptée ne la voit pas), `weight_in_family(rapport_2026, 4, cite, army)` rend
2, et la marge d'army n'a pas bougé.

**Pourquoi refuser une famille déclarée.** Écrire dans la famille des structures par cette porte modifierait un composé sans passer par
`compound` : son empreinte ne correspondrait plus à sa tranche. Écrire dans la famille comptée contournerait `check_value`. Chaque famille
déclarée s'écrit par sa fonction (`accumulate`, `event`, `declare`, la nuit). Les lectures, elles, acceptent toute famille : lire ne casse rien.

D'abord, une variante de plus dans `TakalayaError` :

```rust
    #[error("famille déclarée par la base, à écrire par sa fonction : {0}")]
    DeclaredFamily(u8),
```

Puis le bloc à copier dans ton `impl Takalaya` :

```rust
impl Takalaya {
    /// check_free_family — À quoi ça sert : le refus commun des deux écritures libres : une famille déclarée s'écrit par sa
    /// fonction, qui porte sa règle.
    /// Exemple : avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }`, `check_free_family(4)` rend `Ok(())` ;
    /// `check_free_family(1)` rend `Err(DeclaredFamily(1))`.
    /// Ce qu'elle fait : si `self.families().declares(family)`, rend `Err(TakalayaError::DeclaredFamily(family))` ; sinon `Ok(())`.
    fn check_free_family(&self, family: u8) -> Result<(), TakalayaError> {
        todo!()
    }

    /// accumulate_in_family — À quoi ça sert : `source →rôle→ cible`, +count, dans une famille libre.
    /// Exemple : `accumulate_in_family(rapport_2026, 4, cite, army, 2)` puis `(…, 1)` : `weight_in_family(rapport_2026, 4, cite, army)`
    /// vaut 3 ; `z_alpha()` et `global_links_count()` n'ont pas bougé ; `accumulate_in_family(rapport_2026, 1, cite, army, 1)` rend
    /// `Err(DeclaredFamily(1))`.
    /// Ce qu'elle fait : 1. `self.check_free_family(family)?` ; 2. `self.memory.link(source_node_id, family, role_node_id,
    /// target_node_id, count)?` ; 3. rend `Ok(())`. Pas de `check_value` : la règle des rôles fermés est une règle de la famille
    /// comptée, pas d'une famille libre.
    pub fn accumulate_in_family(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        todo!()
    }

    /// replace_in_family — À quoi ça sert : poser un compte exact dans une famille libre (une correction).
    /// Exemple : après la valeur 3 ci-dessus, `replace_in_family(rapport_2026, 4, cite, army, 1)` : `weight_in_family(…)` vaut 1.
    /// Ce qu'elle fait : comme `accumulate_in_family`, avec `self.memory.set` au lieu de `self.memory.link`.
    pub fn replace_in_family(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        todo!()
    }

    /// weight_in_family — À quoi ça sert : le compte d'un lien dans une famille quelconque, libre ou déclarée.
    /// Exemple : `weight_in_family(rapport_2026, 4, cite, army)` rend `Some(1)` ; `weight_in_family(army, 1, agent, build)` rend le même
    /// compte que `weight(army, agent, build)` dans une base dont la famille comptée est 1.
    /// Ce qu'elle fait : rend `self.memory.weight(source_node_id, family, role_node_id, target_node_id)`.
    pub fn weight_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        todo!()
    }

    /// links_in_family — À quoi ça sert : les cibles d'un rôle dans une famille quelconque, les plus fortes d'abord (D19).
    /// Exemple : `links_in_family(rapport_2026, 4, cite)` rend `[(army, 1)]`.
    /// Ce qu'elle fait : rend `sorted_by_count(self.memory.links(source_node_id, family, role_node_id))`.
    pub fn links_in_family(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        todo!()
    }

    /// sources_in_family — À quoi ça sert : le sens inverse : qui pointe vers cette cible par ce rôle, dans cette famille. C'est la
    /// lecture du miroir, gratuite.
    /// Exemple : `sources_in_family(army, 4, cite)` rend `[rapport_2026]` : les documents qui citent army.
    /// Ce qu'elle fait : prend `self.memory.sources(target_node_id, family, role_node_id)`, la trie par id, la rend.
    pub fn sources_in_family(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
        todo!()
    }
}
```

**Ce que le reste de la base en fait.** `save` et `load` gardent les familles libres comme les autres : elles sont des arêtes. La Snapshot de
l'étape 9 exporte toutes les familles sauf la structure, libres comprises, et l'import les rejoue (roadmap 09, pas 3). La nuit ne les lit pas.

**Vert quand :** `cargo test --test families` → 3/3 : `t10_10` (la famille 4 se range, se lit, se remplace ; les quatre familles déclarées sont
refusées ; ni la marge ni `z_alpha` ne bougent ; elle survit à `save`/`load` et à la Snapshot), `t10_11` (deux bases remplies pareil, l'une avec
les familles 0, 1, 2, 3, l'autre avec 7, 5, 3, 1, rendent les mêmes `weight`, `pmi`, `closests`, composés, natures, dérivés et `to_text` ; sur le
disque, army →agent→ build est rangé sous l'octet 1 dans l'une, sous l'octet 5 dans l'autre), `t10_12` (deux fonctions sur un même numéro :
`new` panique).

---

## Pas 3 — `python.rs` : le pont PyO3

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
t = takalaya.Takalaya("fr", structure=0, stats=1, nature=2, derived=3)   # la langue des textes et les familles, une fois
army, build, dam = t.intern("army"), t.intern("build"), t.intern("dam")
agent, patient = t.role("agent"), t.role("patient")           # 1. résoudre
e = t.event(build, [(agent, army), (patient, dam)])           # 2. écrire, par ids
t.weight(army, agent, build), t.render(e)                     # 3. lire, par ids ; afficher
```

Chaque méthode `#[pymethods]` traduit les types Python (un `list[tuple[int, int]]` devient un `Vec<(u32, u32)>` sans aide) et délègue à `self.0` (la
façade) — aucune logique ici :

| méthode Python | délégation |
|---|---|
| `Takalaya(lang_name, *, structure, stats, nature, derived)` (`#[new] #[pyo3(signature = (lang_name, *, structure, stats, nature, derived))]`) | `PyTakalaya(Takalaya::new(lang_name, Families { structure, stats, nature, derived }))` — le `*` rend les quatre familles obligatoires et nommées : `Takalaya("fr", 0, 1, 2, 3)` est refusé, on ne peut pas les intervertir |
| `families()` | un `dict` : `[("structure", families.structure), …].into_iter().collect()` dans une `HashMap<&'static str, u8>` |
| **familles libres** : `accumulate_in_family(s, famille, rôle, c, n)`, `weight_in_family(s, famille, rôle, c)`, `links_in_family(s, famille, rôle)` | délégation directe (pas 2) |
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
`matching` + `weight` + `candidates`), `t10_10` (une base aux familles 7, 5, 3, 1 rend ce `dict` par `families()` ; la famille libre 4 s'écrit
et se lit ; écrire dans la famille 5, déclarée, lève `TakalayaError`).

---

## Pas 4 — `poc/` : la bascule (Cortex)

0. Cortex choisit les familles de sa base, une fois, dans sa configuration : `Takalaya("fr", structure=0, stats=1, nature=2, derived=3)`.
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

- [ ] T10.1–T10.12 verts · `.npz` retiré · **commit + push des deux dépôts.**
- [ ] Ce qui reste `⬜` est côté Cortex : la politique de consolidation (5.7.3), les valeurs
      initiales de la table des motifs (3.5.11.6), la réalisation de surface (3.6.2), les
      seuils de la nuit ajustés par M1–M3 (SPEC 8.1 #27).

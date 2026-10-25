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

> **Codé le 25 octobre 2026.** La branche vivante de `after_stats_write` et `Memory::enable_live_pmi` existaient depuis l'étape 2 ; la
> façade gagne `enable_live_pmi` et `z_alpha`. `cargo test --test pmi` 2/2 ; T10.9 en release : 400 000 liens avec PMI vivant en
> 0,16 s (référence 0,46 s), 1 000 lectures `pmi` en 0,28 ms.

Le cours complet : `../cours/09-pmi.md`. Depuis l'étape 2 (D53, D53.2, D57) : `pmi_value`, `update_pmi`, `global_pmi_update()` et `Edge.pmi`
existent ; la marge de la famille statistique (`layout.families.stats`) est **stockée** dans le nœud (`Node.margin`) et `Memory.z_alpha` est entretenu
par différence par `link` et `set` — qui appellent tous deux `after_stats_write` quand la famille écrite est `layout.families.stats`. Ce pas branche le
**vivant** : un drapeau et quatre lignes dans `after_stats_write`.

**Ce qui existe, et ce qui change.** `live_pmi: bool` est un champ de `Memory` depuis l'étape 2, faux dans `with_nodes`. `z_alpha()` et
`z_alpha_recount()` existent aussi (roadmap 02, §3.1). Ce pas ajoute le drapeau, la branche « vivante » de `after_stats_write`, et deux
fonctions de la façade.

**Le problème, et la solution.** `pmi` lit le cache `Edge.pmi` rempli par `sleep()` : entre deux nuits, une arête neuve a un PMI à 0. Quand
`live_pmi` est vrai, chaque écriture dans la famille comptée recalcule le PMI de cette arête-là, depuis les marges à jour et le `z_alpha`
entretenu (la somme des marges^α, le terme global de la formule) : trois logarithmes, pas de passe globale.

```rust
// dans impl Memory
/// enable_live_pmi — À quoi ça sert : allumer le PMI vivant : désormais chaque écriture pose le PMI de l'arête écrite.
/// Exemple : après `enable_live_pmi()`, `accumulate(chat, ASSOC, souris, 3)` suffit pour que `pmi(chat, ASSOC, souris)` vaille
/// 0,893 (T10.7), sans `sleep`.
/// Ce qu'elle fait : met `self.live_pmi` à vrai. Les arêtes écrites avant gardent leur cache jusqu'au prochain `sleep` : la
/// façade fait donc un `global_pmi_update()` juste avant.
pub fn enable_live_pmi(&mut self) {
    todo!()
}

// dans impl Memory
/// after_stats_write — la retouche de ce pas. À quoi ça sert : après l'entretien de `z_alpha` (étape 2), poser le PMI de l'arête
/// qui vient d'être écrite, si le PMI vivant est allumé.
/// Exemple : `live_pmi` vrai, `link(chat, 1, assoc, souris, 3)` : l'entrée (1, assoc, souris) de la table sortante de chat passe
/// de `Edge { count: 0, pmi: 0.0 }` à `Edge { count: 3, pmi: 0.893 }` dans la base du cours 09.
/// Ce qu'elle fait : 1. comme à l'étape 2 : lit les deux marges nouvelles et ajoute à `z_alpha` la différence des `pow_alpha` ;
/// 2. si `self.live_pmi` : copie `z_alpha` dans une variable locale (on va emprunter `self.nodes` en mutable juste après, et on
///    ne peut plus lire un champ de `self` pendant cet emprunt) ; prend l'arête par `get_mut` sur la table sortante de la source,
///    clé `Key::new(self.layout.families.stats, rôle, cible)` ; pose son `pmi` par `Self::pmi_value(compte, marge source, marge
///    cible, z_alpha)`. Aucune constante de famille : la famille est celle que le `Layout` déclare (D57, D58).
fn after_stats_write(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64) {
    todo!()
}
```

Dans `lib.rs` :

```rust
impl Takalaya {
    /// enable_live_pmi — À quoi ça sert : allumer le PMI vivant depuis Cortex.
    /// Exemple : `t.sleep(); t.enable_live_pmi();` puis chaque `accumulate` tient son PMI à jour.
    /// Ce qu'elle fait : appelle `self.memory.enable_live_pmi()`.
    pub fn enable_live_pmi(&mut self) {
        todo!()
    }

    /// z_alpha — À quoi ça sert : vérifier l'entretien par différence : la valeur entretenue et la valeur recomptée, côte à côte.
    /// Exemple (T10.8) : après 200 liens et deux `replace`, `z_alpha()` rend deux nombres égaux à 1e-6 près.
    /// Ce qu'elle fait : rend `(self.memory.z_alpha(), self.memory.z_alpha_recount())`.
    pub fn z_alpha(&self) -> (f64, f64) {
        todo!()
    }
}
```

`global_pmi_update()` — rappel : elle remet `z_alpha` à la valeur recomptée, ce qui efface toute dérive ; `sleep` l'appelle.

La **dérive** de D38.5 : une arête écrite avant que les marges bougent garde un PMI périmé ;
`sleep()` (= `global_pmi_update`) la remet à zéro chaque nuit (B8.4 #2).

**Vert quand :** `t10_07` (les quatre valeurs du cours 09 : **0,893 / 0 / 0 / 1,545** —
par `sleep`, et par le vivant), `t10_08` (200 liens, deux `replace` dont un à 0, un `is_a` :
`z_alpha` entretenu = recompté à 1e-6 près), `t10_09` en release (400 000 liens avec PMI
vivant : référence **0,46 s** ; 1 000 lectures `pmi` < 1 ms).

---

## Pas 2 — `lib.rs` : les familles libres (D58)

> **Codé le 25 octobre 2026.** `TakalayaError::DeclaredFamily`, `check_free_family`, `accumulate_in_family`, `replace_in_family`,
> `weight_in_family`, `links_in_family`, `sources_in_family` ; exposés au pont Python (T10.10 Python complet). `cargo test --test
> families` 3/3.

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

> **Codé le 25 octobre 2026, après l'étape 5 (D59).** `src/python.rs` expose la façade des étapes 1 à 5 (résoudre, écrire, lire,
> portée, quantités, traces, surface, motifs, dérivés) et les primitives du parcours (`Frontier.start`, `step`, `trace`,
> `trace_roles`, `proximity`, `compare`, `plan`, `fill`, avec les classes `Frontier` et `Tree`). `intern_in` et `candidates`
> (étape 7), `night` et `resolve` (étape 8), `accumulate_in_family`, `weight_in_family`, `links_in_family` (pas 2) s'ajoutent à
> leur pas ; `test_takalaya.py` saute les tests qui les demandent tant qu'elles manquent (T10.3 partiel, T10.10) et contient deux
> tests de plus, T10.4 (étape 4) et T10.5 (étape 5). Vert : `python3 tests/python/test_takalaya.py` 6/6, pyo3 0.29, Python 3.13,
> sans maturin ; `cargo clippy --features python` 0.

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

Chaque méthode traduit les types Python (un `list[tuple[int, int]]` devient un `Vec<(u32, u32)>` sans aide) et délègue à `self.0` (la
façade) : aucune logique ici. L'en-tête du fichier :

```rust
//! Le pont PyO3 (étape 10, B10.1) : une classe Python `Takalaya` qui enveloppe LA FAÇADE — jamais `Memory`.
use crate::{Families, Takalaya, TakalayaError};
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;

create_exception!(takalaya, TakalayaException, PyException); // PAS « MemoryError » : ce nom existe déjà en Python

impl From<TakalayaError> for PyErr {
    /// from — À quoi ça sert : faire du `?` sur une erreur de la façade une exception Python. Exemple : `intern("")` lève
    /// `TakalayaError` avec le message « nom vide ». Ce qu'elle fait : rend `TakalayaException::new_err(error.to_string())`.
    fn from(error: TakalayaError) -> PyErr {
        todo!()
    }
}

/// La classe Python : la façade, dans une struct-tuple.
#[pyclass(name = "Takalaya")]
pub struct PyTakalaya(Takalaya);
```

Les méthodes. Pour chacune, « À quoi ça sert » est celui de la fonction de la façade du même nom ; l'exemple est donné côté Python.

```rust
#[pymethods]
impl PyTakalaya {
    /// new — À quoi ça sert : créer une base depuis Python, avec sa langue et ses familles, nommées (D55, D58).
    /// Exemple : `Takalaya("fr", structure=0, stats=1, nature=2, derived=3)` ; `Takalaya("fr", 0, 1, 2, 3)` est refusé : le `*`
    /// de la signature rend les quatre familles nommées et obligatoires, on ne peut pas les intervertir.
    /// Ce qu'elle fait : rend `PyTakalaya(Takalaya::new(lang_name, Families { structure, stats, nature, derived }))`.
    #[new]
    #[pyo3(signature = (lang_name, *, structure, stats, nature, derived))]
    fn new(lang_name: &str, structure: u8, stats: u8, nature: u8, derived: u8) -> Self {
        todo!()
    }
    /// families — À quoi ça sert : relire les familles de la base. Exemple : rend `{"structure": 0, "stats": 1, "nature": 2,
    /// "derived": 3}`. Ce qu'elle fait : `let families = self.0.families();` puis les quatre paires (nom, numéro) collectées dans une
    /// `HashMap`.
    fn families(&self) -> std::collections::HashMap<&'static str, u8> {
        todo!()
    }
    // ── 1. résoudre : le seul endroit où une chaîne entre ──
    /// intern — Exemple : `m.intern("math")` rend un entier. Ce qu'elle fait : `Ok(self.0.intern(text)?)` : le `?` convertit
    /// l'erreur en exception. À quoi ça sert : la façade.
    fn intern(&mut self, text: &str) -> PyResult<u32> {
        todo!()
    }
    /// id — Exemple : `m.id("inconnu")` rend `None`. Ce qu'elle fait : `self.0.id(text)`. À quoi ça sert : la façade.
    fn id(&self, text: &str) -> Option<u32> {
        todo!()
    }
    /// role — Exemple : `m.role("agent")`. Ce qu'elle fait : `Ok(self.0.role(name)?)`. À quoi ça sert : la façade.
    fn role(&mut self, name: &str) -> PyResult<u32> {
        todo!()
    }
    /// vocabulary_id — Exemple : `m.vocabulary_id("assoc")` rend 2. Ce qu'elle fait : `self.0.vocabulary_id(name)`. À quoi ça sert : la façade.
    fn vocabulary_id(&self, name: &str) -> Option<u32> {
        todo!()
    }
    /// intern_in — Exemple : `m.intern_in("en", "cat")`. Ce qu'elle fait : `Ok(self.0.intern_in(lang_name, text)?)`. À quoi ça sert : la façade.
    fn intern_in(&mut self, lang_name: &str, text: &str) -> PyResult<u32> {
        todo!()
    }
    /// candidates — Exemple : `m.candidates("fr", "army")` rend `[(army, 1)]`. Ce qu'elle fait : `self.0.candidates(…).to_vec()` :
    /// Python veut une liste, pas une tranche empruntée. À quoi ça sert : la façade.
    fn candidates(&self, lang_name: &str, text: &str) -> Vec<(u32, u32)> {
        todo!()
    }
    /// name — Exemple : `m.name(science)` rend « science ». Ce qu'elle fait : `self.0.name(node_id).map(str::to_string)` : Python veut
    /// une `String`. À quoi ça sert : la façade.
    fn name(&self, node_id: u32) -> Option<String> {
        todo!()
    }
    /// render — Exemple : `m.render(e)` rend « build{agent: army, patient: dam} ». Ce qu'elle fait : `self.0.render(node_id)`.
    /// À quoi ça sert : la façade.
    fn render(&self, node_id: u32) -> String {
        todo!()
    }
    // ── 2. écrire, par ids ──
    /// accumulate — Exemple : `m.accumulate(math, assoc, science, 2)`. Ce qu'elle fait : `Ok(self.0.accumulate(source, role, target,
    /// count)?)`. À quoi ça sert : la façade.
    fn accumulate(&mut self, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        todo!()
    }
    /// replace — Exemple : `m.replace(math, assoc, science, 10)`. Ce qu'elle fait : `Ok(self.0.replace(…)?)`. À quoi ça sert : la façade.
    fn replace(&mut self, source: u32, role: u32, target: u32, count: u32) -> PyResult<()> {
        todo!()
    }
    /// event — Exemple : `m.event(build, [(agent, army), (patient, dam)])`. Ce qu'elle fait : `Ok(self.0.event(verb, &parts)?)`.
    /// À quoi ça sert : la façade.
    fn event(&mut self, verb: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        todo!()
    }
    /// group — Exemple : `m.group(mouse, [(attribut, blue)])`. Ce qu'elle fait : `Ok(self.0.group(noun, &parts)?)`. À quoi ça sert : la façade.
    fn group(&mut self, noun: u32, parts: Vec<(u32, u32)>) -> PyResult<u32> {
        todo!()
    }
    /// accumulate_in_family — Exemple : `m.accumulate_in_family(rapport, 4, cite, army, 2)`. Ce qu'elle fait :
    /// `Ok(self.0.accumulate_in_family(…)?)`. À quoi ça sert : la façade, pas 2.
    fn accumulate_in_family(&mut self, source: u32, family: u8, role: u32, target: u32, count: u32) -> PyResult<()> {
        todo!()
    }
    /// night — Exemple : `m.night()` rend « NightReport { aliases: 0, … } ». Ce qu'elle fait : `format!("{:?}", self.0.night())`.
    /// À quoi ça sert : la façade.
    fn night(&mut self) -> String {
        todo!()
    }
    // ── 3. lire, par ids ──
    /// weight — Exemple : `m.weight(math, assoc, science)` rend 5. Ce qu'elle fait : `self.0.weight(source, role, target)`. À quoi ça sert : la façade.
    fn weight(&self, source: u32, role: u32, target: u32) -> Option<u32> {
        todo!()
    }
    /// weight_all — Exemple : `m.weight_all(math, calcul)` rend 3. Ce qu'elle fait : `self.0.weight_all(source, target)`. À quoi ça sert : la façade.
    fn weight_all(&self, source: u32, target: u32) -> Option<u32> {
        todo!()
    }
    /// pmi — Exemple : `m.pmi(math, assoc, science)` après `night()`. Ce qu'elle fait : `self.0.pmi(source, role, target)`. À quoi ça sert : la façade.
    fn pmi(&self, source: u32, role: u32, target: u32) -> Option<f32> {
        todo!()
    }
    /// links — Exemple : `m.links(army, agent)` rend `[(build, 1)]`. Ce qu'elle fait : `self.0.links(source, role)`. À quoi ça sert : la façade.
    fn links(&self, source: u32, role: u32) -> Vec<(u32, u32)> {
        todo!()
    }
    /// links_all — Exemple : `m.links_all(math)` rend `[(science, 5)]`. Ce qu'elle fait : `self.0.links_all(source)`. À quoi ça sert : la façade.
    fn links_all(&self, source: u32) -> Vec<(u32, u32)> {
        todo!()
    }
    /// weight_in_family — Exemple : `m.weight_in_family(rapport, 4, cite, army)` rend 2. Ce qu'elle fait :
    /// `self.0.weight_in_family(…)`. À quoi ça sert : la façade, pas 2.
    fn weight_in_family(&self, source: u32, family: u8, role: u32, target: u32) -> Option<u32> {
        todo!()
    }
    /// links_in_family — Exemple : `m.links_in_family(rapport, 4, cite)` rend `[(army, 2)]`. Ce qu'elle fait :
    /// `self.0.links_in_family(…)`. À quoi ça sert : la façade, pas 2.
    fn links_in_family(&self, source: u32, family: u8, role: u32) -> Vec<(u32, u32)> {
        todo!()
    }
    /// closests — Exemple : `m.closests(math)[0]` vaut `(physique, 4/3 + 0.75)`. Ce qu'elle fait : `self.0.closests(source)`.
    /// À quoi ça sert : la façade.
    fn closests(&self, source: u32) -> Vec<(u32, f32)> {
        todo!()
    }
    /// matching — Exemple : `m.matching(build, [(patient, dam)], [], [])` rend `[e]`. Ce qu'elle fait :
    /// `self.0.matching(head, &parts, &forbidden, &natures)`. À quoi ça sert : la façade.
    fn matching(&self, head: Option<u32>, parts: Vec<(u32, u32)>, forbidden: Vec<(u32, u32)>, natures: Vec<u32>) -> Vec<u32> {
        todo!()
    }
    /// is — PIÈGE : `is` est un mot-clé Python : la méthode est exposée sous `has_nature`. Exemple : `m.has_nature(build, verbe)` est
    /// vrai après un `event`. Ce qu'elle fait : `self.0.is(node_id, nature)`. À quoi ça sert : la façade.
    #[pyo3(name = "has_nature")]
    fn is(&self, node_id: u32, nature: u32) -> bool {
        todo!()
    }
    /// resolve — Exemple : `m.resolve(voiture)` rend auto le jour d'un alias. Ce qu'elle fait : `self.0.resolve(node_id)`. À quoi ça sert : la façade.
    fn resolve(&self, node_id: u32) -> u32 {
        todo!()
    }
    /// notion_count — Exemple : 4 après les quatre mots de T10.3. Ce qu'elle fait : `self.0.notion_count()`. À quoi ça sert : la façade.
    fn notion_count(&self) -> usize {
        todo!()
    }
    /// global_links_count — Exemple : 4 dans T10.3. Ce qu'elle fait : `self.0.global_links_count()`. À quoi ça sert : la façade.
    fn global_links_count(&self) -> usize {
        todo!()
    }
    /// to_text — Exemple : contient « math\n ». Ce qu'elle fait : `self.0.to_text()`. À quoi ça sert : la façade.
    fn to_text(&self) -> String {
        todo!()
    }
    /// save — Exemple : `m.save("/tmp/base.rkyv")`. Ce qu'elle fait : `Ok(self.0.save(std::path::Path::new(path))?)`. À quoi ça sert : la façade.
    fn save(&self, path: &str) -> PyResult<()> {
        todo!()
    }
    /// load — Exemple : `Takalaya.load("/tmp/base.rkyv")` : une méthode de la classe, pas d'un objet (`#[staticmethod]`). Ce qu'elle
    /// fait : `Ok(PyTakalaya(Takalaya::load(std::path::Path::new(path))?))`. À quoi ça sert : la façade.
    #[staticmethod]
    fn load(path: &str) -> PyResult<Self> {
        todo!()
    }
}

/// takalaya — À quoi ça sert : le point d'entrée du module Python. PIÈGE : le nom de cette fonction DOIT être le nom du module
/// importé (= le nom de la crate). Exemple : `import takalaya` puis `takalaya.Takalaya(…)` et `takalaya.TakalayaError`.
/// Ce qu'elle fait : enregistre la classe (`module.add_class::<PyTakalaya>()?`), puis ajoute, sous le nom `TakalayaError`, le type
/// Python de l'exception (`module.py().get_type::<TakalayaException>()`) ; rend `Ok(())`.
#[pymodule]
fn takalaya(module: &Bound<'_, PyModule>) -> PyResult<()> {
    todo!()
}
```

**Vert quand :** `t10_01` (depuis Python : `accumulate(math, assoc, science, …)` ×2 → `weight == 5`,
`links_all`, `name`), `t10_02` (`intern("")` et le réflexif lèvent `TakalayaError`), `t10_03`
(`closests`, les comptes, `save`/`load`, `to_text`, `event` par ids + `render` + `has_nature` +
`matching` + `weight` + `candidates`), `t10_10` (une base aux familles 7, 5, 3, 1 rend ce `dict` par `families()` ; la famille libre 4 s'écrit
et se lit ; écrire dans la famille 5, déclarée, lève `TakalayaError`).

---

## Pas 4 — `poc/` : la bascule (Cortex)

> **Fait le 25 octobre 2026, côté Cortex** : `poc/cortex/graph_takalaya.py` offre l'interface du `Graphe` du POC (lire, liens, modifier,
> vocab) au-dessus d'une base takalaya (`links_lmi` pour les poids, `replace` pour modifier), et `poc/penser.py` la choisit quand on lui
> donne un `.rkyv` ; les quatre démonstrations tournent sur `simple.rkyv` (test `poc/tests/test_graph_takalaya.py`). L'ingestion écrit
> directement dans takalaya (`poc/ingestion/vers_takalaya.py`) : `comptage.py` et le `.npz` ne sont plus utilisés par cette chaîne,
> mais restent dans `poc/` pour l'ancien POC. T10.4 (mêmes sorties qu'avec le `.npz` sur la base V0) n'a pas pu être joué : la base V0
> n'existe plus sur la machine ; les sorties sur takalaya sont vérifiées par le test ci-dessus. T10.5 (on modifie, la sortie change) et
> T10.6 (les rôles dans la démonstration 3) passent par `penser.py --demo` et le rendu des événements.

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

- [x] T10.1–T10.3, T10.7–T10.12 verts (Rust : `cargo test` complet 130/130 + 9 perfs ; Python 6/6) · **commit + push des deux
      dépôts** — le 25 octobre 2026
- [x] **Pas 4, côté Cortex : fait le 25 octobre 2026** (voir la note sous « Pas 4 ») ; le `.npz` reste pour l'ancien POC, la chaîne
      Cortex ne l'écrit plus. (Ancienne note :) Le 25 octobre 2026, le portable
      n'a ni `poc/data/` (la base V0, `graphe.npz`, 289 441 notions) ni spaCy : T10.4 (la non-régression des quatre démonstrations
      contre le `.npz`) ne peut pas être joué. C'est la phase 0 du plan Cortex (`../docs/PLAN-INTELLECT.md` §7 : environnement,
      serveur) qui le rend possible ; `poc/cortex/graph.py` et `comptage.py` sont les deux fichiers à faire pointer sur le module
      `takalaya` (le pont Python, pas 3).
- [ ] Ce qui reste `⬜` est côté Cortex : la politique de consolidation (5.7.3), les valeurs
      initiales de la table des motifs (3.5.11.6), la réalisation de surface (3.6.2), les
      seuils de la nuit ajustés par M1–M3 (SPEC 8.1 #27).

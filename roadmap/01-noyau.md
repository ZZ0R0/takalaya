# ÉTAPE 1 — Le noyau lisible et éditable

> **⚠️ Étape terminée, API remplacée à l'étape 2.** Ce document décrit l'étape 1 telle qu'elle a été codée. Depuis, les tests
> `code/tests/takalaya.rs` construisent la base par `Takalaya::new("fr", FAMILIES)` (D55 : la langue des textes est dite une fois, à la
> construction ; D58 : les numéros de famille aussi), `Symbols` n'a plus de fonction `id` (on écrit `symbols.id_in(self.lang, text)`), et les ids partent de 1
> (`IdSpace`). La version à jour : roadmap 02, pas 1 et §3.4. Ne recode rien ici.

> **Note du 5 septembre 2026 — l'étape 1 est finie (24/24) et ne change pas.** Ce que
> l'étape 2 fera à ses structures (D51, `REALISATION-FINALE.md` §1.2) : `Edge` devient
> `{ count, pmi }` ; `outbound`/`inbound` deviennent **deux tables d'arêtes uniformes**
> `out`/`in` à clé `(famille ‖ rôle, cible)` — le profil de l'étape 1 est la tranche
> `stats ‖ assoc` (la famille comptée, D58) ; les marges ne sont plus stockées ; `Symbols` est refondu (`IdSpace`,
> étiquettes par langue). Les 24 tests restent le contrat, inchangés.


**Objectif :** des notions et des liens pondérés, qu'on écrit, qu'on corrige, qu'on lit
en clair, qu'on compare (proximité), qu'on écrit sur le disque et qu'on relit. La thèse
en miniature : *on modifie un poids, la sortie change.*

**Le contrat, c'est les tests** : `code/tests/takalaya.rs`, 24 tests (T1.1–T1.21), tous
écrits. Ils ne compilent pas tant que `Takalaya` n'existe pas — c'est normal, c'est le
point de départ. Chaque pas ci-dessous se termine par **« Vert quand »** : la commande à
lancer et ce qu'elle doit afficher.

| Commande | Quoi |
|---|---|
| `cargo test --lib` | les tests unitaires dans `src/` (symbols, et les tiens dans memory) |
| `cargo test --test takalaya` | les 20 tests fonctionnels du contrat |
| `cargo test --test takalaya t1_08` | un seul test (préfixe du nom) |
| `cargo test --release --test takalaya -- --ignored` | les 4 tests de performance |

---

## L'architecture — trois couches, chacune garde sa porte

```
        Cortex, les tests, l'humain
                 │  des CHAÎNES : accumulate("math", "science", 2)
                 ▼
┌─ Takalaya (lib.rs) ─ la fusion, MINCE ─────────────────────────┐
│  TRADUIT (symbols) → DÉLÈGUE (memory) → PRÉSENTE (tri, texte,  │
│  disque). Aucun if de validation : les ? remontent les erreurs │
└──────────────┬──────────────────────────┬──────────────────────┘
               │ des ENTIERS              │ chaîne ↔ id
               ▼                          ▼
┌─ Memory (memory.rs) ─────────┐   ┌─ Symbols (symbols.rs) ──────┐
│  le graphe.                  │   │  "math" ↔ 0.                │
│  SON refus : réflexif        │   │  SON refus : nom vide       │
│  (MemoryError)               │   │  (SymbolError)              │
└──────────────────────────────┘   └─────────────────────────────┘

TakalayaError = SymbolError ⊕ MemoryError (par #[from]) + Io/Corrupt (le disque,
                seul travail en propre de la façade)
```

Deux conséquences à garder en tête pendant toute l'étape :

- **D37 — un appel refusé ne crée jamais de lien, mais peut laisser un nom.** La façade
  traduit avant que `Memory` ne valide : `accumulate("math", "math", 1)` →
  `Err(Reflexive)`, et la notion `math` reste internée — un nom sans lien, bénin,
  réutilisé au prochain appel valide. Les tests vérifient `link_count() == 0`, pas
  `notion_count() == 0`.
- **La règle est dans le compilateur, pas dans une consigne.** Les champs de `Memory`
  sont privés : un `self.memory.nodes` dans `lib.rs` ne compile pas. Aucune écriture ne
  peut contourner la validation : c'est `set`, l'unique point d'écriture, qui l'appelle.
- **Le poids stocké est un compte, `u32` (D38).** Le nombre de fois où le lien a été vu.
  Un poids négatif ou NaN **ne compile pas** — pas de check, le type le garantit. Les
  scores restent du *calculé* (`closest`, harmonique D21) ; `Edge.pmi` est un **cache**
  (D38.5) : 0.0 et ignoré à l'étape 1, rempli et rafraîchi par sommeil dès l'étape 10,
  jamais écrit dans le fichier canonique.

## L'objet en mémoire, avec des valeurs

Après `accumulate("math","science",2)`, `("math","calcul",3)`,
`("physique","science",4)` :

```
symbols       :  "math" ↔ 0    "science" ↔ 1    "calcul" ↔ 2    "physique" ↔ 3

memory.nodes  :  0 → Node { outbound: { 1: Edge{node 1, depth 1, count 2},
                                        2: Edge{node 2, depth 1, count 3} },
                            inbound:  {} }
                 1 → Node { outbound: {},  inbound: {0, 3} }    ← qui pointe vers science
                 2 → Node { outbound: {},  inbound: {0} }
                 3 → Node { outbound: { 1: Edge{node 1, depth 1, count 4} },  inbound: {} }
```

- **`count`, pas `score`** (D22 amendée le 01/09) : le champ stocké est le **compte**
  (`u32`). Le mot « score » est réservé au calculé (`f32` — `closest`, chemins
  partiels) : un score n'est la propriété d'aucune arête, il appartient à un chemin
  pendant une recherche. L'étape 5 a sa propre struct `Partial` — `Edge` ne sert que
  le stockage. `depth` reste un champ réservé (toujours 1) : écris-le, ne le lis pas.
- **`inbound` ne porte pas de poids** : celui de `physique → science` se relit dans
  `nodes[3].outbound[1].score` — une seule vérité.
- **Chaque lien est écrit deux fois** (D11) : `outbound` de la source, `inbound` de la
  cible. C'est ce qui rendra la proximité locale (pas 5).

Sur le disque après `save` (D18) : quatre tableaux plats — `names`, `sources`,
`targets`, `weights`. Ni `inbound` (reconstruit au `load`), ni `depth` (vaut 1), ni
`pmi` (un cache, recalculé — le canonique reste des comptes purs, déterministe).

---

## Pas 1 — `symbols.rs` : la couche garde sa porte

1. En tête de fichier, son enum :
   ```rust
   use thiserror::Error;

   #[derive(Debug, Error, PartialEq)]
   pub enum SymbolError {
       #[error("nom de notion vide")]
       EmptyName,
   }
   ```
2. `intern` rend `Result<u32, SymbolError>` : si `name.is_empty()` → `Err(EmptyName)` ;
   sinon la logique actuelle, enveloppée dans `Ok(...)`.
3. Ajouter la lecture inverse, qui **ne crée rien** :
   `pub fn id(&self, name: &str) -> Option<u32>` — *idiome :* `self.to_id.get(name).copied()`.
4. `len` devient `pub` ; `to_id` redevient privé.
5. Les 6 tests existants : chaque `intern(...)` gagne un `.unwrap()`. Ajouter le 7ᵉ :
   `intern("")` → `Err(SymbolError::EmptyName)` et `len()` reste 0.

**Vert quand :** `cargo test --lib` → 7 passés.

---

## Pas 2 — `memory.rs` : l'enum, les structs

```rust
use std::collections::{HashMap, HashSet};
use thiserror::Error;

pub type NodeId = u32;
pub type Depth = u32;
pub type Count = u32;          // le COMPTE stocké (D38) — négatif et NaN impossibles par le type
                               // (« score » = le f32 CALCULÉ ; il n'existe pas dans le stockage)

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]   Reflexive,
}

pub struct Edge {
    pub node: NodeId,
    pub depth: Depth,   // réservé, toujours 1
    pub count: Count,   // LE poids : le compte stocké (D38)
    pub pmi: f32,       // cache du PMI (D38.5) — 0.0 à l'étape 1, rempli dès l'étape 10,
                        // recalculé par sommeil, JAMAIS sérialisé dans le canonique
}

#[derive(Default)]
struct Node { outbound: HashMap<NodeId, Edge>, inbound: HashSet<NodeId> } // privée : interne à Memory

#[derive(Default)]
pub struct Memory { nodes: HashMap<NodeId, Node> }                        // pub, champ privé
```

C'est tes types, avec la visibilité qui applique la règle des couches, et
`#[derive(Default)]` pour que `new()` soit `Memory::default()`.

**Vert quand :** `cargo build` compile (warnings « never used » : normaux).

---

## Pas 3 — `memory.rs` : `validate` et `set`, les deux verrous

**`validate` — l'invariant du graphe, en un seul endroit :**

```rust
fn validate(source: NodeId, target: NodeId) -> Result<(), MemoryError> {
    if source == target { return Err(MemoryError::Reflexive); }
    Ok(())
}
```

(Le réflexif se vérifie en ids : deux chaînes égales donnent le même id par
construction de `Symbols`, donc `s == t` ⇔ même notion. Le poids, lui, n'a **rien à
valider** : c'est un `u32` — le négatif et NaN n'existent pas dans le type, D38.)

**`set` — l'unique point d'écriture, et il valide :**

```rust
pub fn set(&mut self, source: NodeId, target: NodeId, count: Count) -> Result<(), MemoryError> {
    Self::validate(source, target)?;
    self.nodes.entry(source).or_default().outbound.insert(target, Edge { node: target, depth: 1, count, pmi: 0.0 });
    self.nodes.entry(target).or_default().inbound.insert(source);
    Ok(())
}
```

Deux emprunts **successifs**, jamais simultanés (garder un `get_mut` vivant pendant le
second serait refusé par le compilateur). `entry(...).or_default()` crée la case
manquante — toute cible a son `Node`, même sans lien sortant. Tout passera par `set` :
accumulate, replace, load.

**Vert quand :** `cargo build`, puis ce mini-test collé en bas de `memory.rs` :

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_writes_both_directions_and_validates() {
        let mut m = Memory::new();
        assert_eq!(m.set(0, 0, 1), Err(MemoryError::Reflexive));
        m.set(0, 1, 2).unwrap();
        m.set(0, 1, 5).unwrap();               // écrase
        assert_eq!(m.weight(0, 1), Some(5));   // ← passera au pas 4
    }
}
```

(Il ne compile qu'avec `weight` — écris le pas 4 dans la foulée.)

---

## Pas 4 — `memory.rs` : accumuler, lire, compter

- **`accumulate(source, target, count) -> Result<(), MemoryError>`** :
  lire le compte actuel et finir par `self.set(source, target, current + count)` —
  c'est `set` qui valide.
  *Idiome pour lire sans garder d'emprunt :*
  `self.nodes.get(&source).and_then(|n| n.outbound.get(&target)).map(|e| e.count).unwrap_or(0)`
  — on copie le `u32`, on lâche la référence, on appelle `set`.
- **`weight(source, target) -> Option<Count>`** :
  `self.nodes.get(&source)?.outbound.get(&target).map(|e| e.count)` — le `?` sur
  l'`Option` rend `None` tout de suite.
- **`links(source) -> Vec<(NodeId, Count)>`** : les `(e.node, e.count)` de `outbound`,
  **tels quels, sans trier** — l'ordre lisible (poids puis *nom*, D19) exige les noms,
  que `Memory` n'a pas. Notion inconnue → `Vec::new()`.
- **`link_count() -> usize`** : `self.nodes.values().map(|n| n.outbound.len()).sum()`.

**Vert quand :** le test du pas 3 passe, plus celui-ci :

```rust
    #[test]
    fn accumulate_adds_up() {
        let mut m = Memory::new();
        m.accumulate(0, 1, 2).unwrap();
        m.accumulate(0, 1, 3).unwrap();
        assert_eq!(m.weight(0, 1), Some(5));
        assert_eq!(m.weight(1, 0), None);        // dirigé (D11)
        assert_eq!(m.link_count(), 1);
    }
```

`cargo test --lib` → 9 passés.

---

## Pas 5 — `memory.rs` : `closests`, le score harmonique (D21)

Deux notions sont proches si elles pointent vers les **mêmes voisins**. Chaque voisin
commun `v` est un chemin `a → v ← u` de deux liens, combiné **en série** par
l'harmonique ; les voisins communs s'**additionnent** (SPEC 5.6.9.2). Les comptes sont
des `u32` ; **le score, lui, est un `f32`** — c'est ici que l'entier devient flottant
(`count as f32`), et c'est ici que le mot « score » commence : il désigne toujours du
calculé, jamais du stocké. Sur les valeurs du test T1.8 (`math`/`physique` :
`science` 2·4, `calcul` 3·1) :

```
via science : 1/(1/2 + 1/4) = 1,333
via calcul  : 1/(1/3 + 1/1) = 0,75
score       = 2,083
```

**`closests(a) -> Vec<(NodeId, f32)>`** — non trié, sans `k` : la lecture rend tout,
l'appelant tronque (D20 amendée le 04/09) ; le tri lisible vit dans la façade :

1. `let Some(node_a) = self.nodes.get(&a) else { return Vec::new() };`
2. `scores: HashMap<NodeId, f32>` vide.
3. Pour chaque `e_av` de `node_a.outbound.values()` :
   - `e_av.count == 0` → sauter (un lien à 0 ne contribue rien, `1/0` n'a pas de sens) ;
   - pour chaque `u` de `nodes[e_av.node].inbound`, si `u != a` :
     - `w_uv = nodes[&u].outbound[&e_av.node].count` ; si `== 0` → sauter ;
     - `*scores.entry(u).or_insert(0.0_f32) += 1.0 / (1.0 / e_av.count as f32 + 1.0 / w_uv as f32);`
4. Rendre les paires accumulées (`scores.into_iter().collect()`).

**Pourquoi c'est rapide :** ~20 voisins × ~20 sources = ~400 opérations, quelle que
soit la taille de la base. Sans `inbound` (D11), il faudrait parcourir toutes les notions.

**Vert quand :**

```rust
    #[test]
    fn closest_is_harmonic() {
        let mut m = Memory::new();                 // 0=math 1=science 2=calcul 3=physique
        m.accumulate(0, 1, 2).unwrap();
        m.accumulate(0, 2, 3).unwrap();
        m.accumulate(3, 1, 4).unwrap();
        m.accumulate(3, 2, 1).unwrap();
        let close = m.closests(0);
        assert_eq!(close.len(), 1);
        assert_eq!(close[0].0, 3);
        assert!((close[0].1 - (4.0 / 3.0 + 0.75)).abs() < 1e-5);
    }
```

`cargo test --lib` → 10 passés. **`memory.rs` est fini.**

---

## Pas 6 — `lib.rs` : la fusion des erreurs et les écritures

**`TakalayaError` — la fusion, c'est `#[from]`** (cours `libraries/04-thiserror` §5) :

```rust
use memory::{Memory, MemoryError};
use symbols::{SymbolError, Symbols};
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum TakalayaError {
    #[error(transparent)]  Symbol(#[from] SymbolError),
    #[error(transparent)]  Memory(#[from] MemoryError),
    #[error("entrée/sortie : {0}")]      Io(String),
    #[error("fichier illisible : {0}")]  Corrupt(String),
}
```

`#[from]` génère les `From<…>` : dans la façade, un `?` convertit tout seul.
`#[error(transparent)]` fait suivre le message d'en bas. `Io`/`Corrupt` portent une
`String` et pas `std::io::Error` (qui n'a pas `PartialEq`, et les tests comparent avec
`assert_eq!`).

**La struct et les écritures — trois lignes par fonction, zéro `if` :**

```rust
pub struct Takalaya { symbols: Symbols, memory: Memory }

pub fn accumulate(&mut self, source: &str, target: &str, count: u32) -> Result<(), TakalayaError> {
    let s = self.symbols.intern(source)?;      // Err(EmptyName) remonte via #[from]
    let t = self.symbols.intern(target)?;
    self.memory.accumulate(s, t, count)?;      // Err(Reflexive) idem
    Ok(())
}
```

`new()` : les deux couches vides. `replace` : pareil avec `self.memory.set(s, t, count)?`
— écrase, et **crée si absent** (D14) ; `replace(math, science, 0)` laisse le lien
présent à 0 (T1.16).

**Pour que le binaire de tests compile dès maintenant** — il référence toute l'API,
pas seulement ce qui existe déjà — pose les fonctions restantes en squelettes :

```rust
pub fn weight(&self, _source: &str, _target: &str) -> Option<u32> { todo!() }
// idem : links, closests, notion_count, global_links_count, to_text, save, load
```

`todo!()` compile et panique à l'exécution : les tests concernés échoueront proprement
jusqu'à ce que tu remplaces chaque squelette (pas 7 à 9).

**Vert quand :** `cargo test --test takalaya --no-run` compile.

---

## Pas 7 — `lib.rs` : les lectures traduites et triées

**Les deux traductions triées, une fois pour toutes** (le tri vit ici : le départage
par nom exige les noms — D19, poids décroissant puis nom croissant) :

```rust
fn translate_counts(&self, pairs: Vec<(NodeId, Count)>) -> Vec<(&str, u32)> {
    let mut v: Vec<(&str, u32)> = pairs.into_iter().map(|(id, c)| (self.symbols.name(id).unwrap(), c)).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    v
}

fn translate_scores(&self, pairs: Vec<(NodeId, f32)>) -> Vec<(&str, f32)> {
    let mut v: Vec<(&str, f32)> = pairs.into_iter().map(|(id, s)| (self.symbols.name(id).unwrap(), s)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    v
}
```
— deux fois la même forme parce que deux sortes de « poids » : les **comptes** (`u32`,
`cmp`) et les **scores calculés** (`f32`, qui n'a pas d'`Ord` à cause de NaN →
`total_cmp`). Le `unwrap` sur `name` est légitime : un id sorti de `Memory` vient
toujours de `intern`. (Le `&str` rendu emprunte à `self.symbols` ; l'élision de durée
de vie s'occupe du reste.)

**Les fonctions :**

- `weight(source, target) -> Option<u32>` :
  `self.memory.weight(self.symbols.id(source)?, self.symbols.id(target)?)` — `id`, pas
  `intern` : une lecture ne crée rien.
- `links(source) -> Vec<(&str, u32)>` : `id` sinon `Vec::new()` ; `translate_counts(...)`.
- `closests(notion) -> Vec<(&str, f32)>` : `id` sinon vide ; `translate_scores(...)` —
  **tous** les candidats, triés ; pas de `k` (amendement du 04/09) : la troncature
  appartient à l'appelant — c'est le curseur `largeur` de l'étape 5 qui limitera.
- `notion_count()` = `self.symbols.len()` ; `global_links_count()` = délégué (04/09 :
  le nom dit « global », par opposition aux liens d'une notion).

**Vert quand :** `cargo test --test takalaya` → **17 passés** ; il ne reste que
`t1_12` (texte, pas 8) et `t1_11`/`t1_11b` (persistance, pas 9), qui paniquent sur
leurs `todo!()`.

---

## Pas 8 — `lib.rs` : `to_text` (la thèse, côté humain)

Une ligne par notion, **toutes**, triées par nom ; dessous, ses liens indentés de deux
espaces, `cible poids`, dans l'ordre de `links()` :

```
math
  calcul 3
  science 2
```

1. Les noms : `(0..self.symbols.len() as u32).map(|i| self.symbols.name(i).unwrap())`,
   puis `sort()`.
2. Pour chaque nom : la ligne, puis `out.push_str(&format!("  {t} {w}\n"))` pour chaque
   lien — des comptes entiers : `calcul 3` se lit « vu 3 fois ».

C'est une **sortie**, pas un format de rechargement (ça, c'est le pas 9).

**Vert quand :** `cargo test --test takalaya` → 18 passés (restent `t1_11`/`t1_11b`).

---

## Pas 9 — `lib.rs` : `save` / `load` (rkyv, D18)

**La struct du disque**, privée, quatre tableaux plats :

```rust
use rkyv::{Archive, Deserialize, Serialize};

#[derive(Archive, Serialize, Deserialize)]
struct Snapshot { names: Vec<String>, sources: Vec<u32>, targets: Vec<u32>, weights: Vec<u32> }
```

**`save`** :
1. `names` dans l'ordre des ids (`names[id]` = le nom de `id` — **sans** trier).
2. Pour chaque id source : ses liens **triés par cible croissante**
   (`edges.sort_by_key(|(t, _)| *t)`) — déterminisme : deux `save` = le même fichier.
3. `rkyv::to_bytes::<rkyv::rancor::Error>(&snap)` — `map_err` → `Corrupt`.
4. `std::fs::write(path, &bytes)` — `map_err` → `Io`.

**`load`** :
1. `std::fs::read(path)` — `map_err` → `Io` (fichier absent inclus).
2. **Aligner** — rkyv exige des octets alignés sur 16, un `Vec<u8>` lu du disque ne
   l'est pas forcément :
   ```rust
   let mut aligned = rkyv::util::AlignedVec::<16>::new();
   aligned.extend_from_slice(&raw);
   ```
3. `rkyv::from_bytes::<Snapshot, rkyv::rancor::Error>(&aligned)` — `map_err` →
   `Corrupt` (rkyv **valide** : un fichier quelconque donne une erreur, pas un plantage).
4. `Takalaya::new()` ; `t.symbols.intern(n)?` pour chaque nom **dans l'ordre** (les ids
   retombent sur 0, 1, 2…) ; puis `t.memory.set(...)?` pour chaque lien — `inbound` se
   reconstruit gratuitement, et les `?` suffisent : un fichier trafiqué (nom vide, lien
   réflexif) est refusé par **les couches elles-mêmes**.

**Piège :** passer par `intern` et `set`, jamais par des écritures directes (de toute
façon, les champs sont privés). `t1_11` vérifie `closest` après rechargement — c'est
`inbound` qu'il teste.

**Vert quand :** `cargo test --test takalaya` → **20 passés**.

---

## Pas 10 — La performance

`cargo test --release --test takalaya -- --ignored --nocapture` — le `--release`
compte : en debug, Rust est 10 à 50× plus lent et les seuils ne veulent rien dire.

Mesures de l'implémentation de référence, sur cette machine, avec exactement cette
architecture (100 000 notions × 20 liens = 2 M liens) :

| Test | Référence | Seuil |
|---|---|---|
| T1.18 ingestion | 1,4 s | < 30 s |
| T1.19 `links` | 1,4 µs / lecture | < 1 000 µs |
| T1.20 `closest` | 0,06 ms | < 100 ms |
| T1.21 `save` / `load` | 0,14 s / 0,63 s | < 30 s |

Si T1.20 dépasse 10 ms : `closest` parcourt tout le graphe au lieu de lire `inbound`.

**Vert quand :** 4 passés. **L'étape 1 est finie.**

---

## Fin d'étape

- [ ] `cargo test --lib` 10/10 · `cargo test --test takalaya` 20/20 · perf 4/4
- [ ] `cargo clippy` : zéro avertissement, ou chacun compris
- [ ] **`git add -A && git commit && git push` — dans les deux dépôts.**

Les deux tests qui portent la thèse, à ne plus jamais laisser rouges : `t1_02` (on
modifie, la valeur change) et `t1_12` (le fichier est lisible par un humain).

---

## Ce que la découpe prépare

| Étape | Dans `Memory` (entiers, + `MemoryError`) | Dans `Takalaya` (chaînes) |
|---|---|---|
| **2 — rôles, composés** | `outbound` devient `Adj<Edge>` à clé `(rôle, cible)` ; `head`/`parts`/`occurrences` ; l'index des empreintes (D42, D51) | `accumulate_role(&str…)`, `compound()`/`event()`/`group()`, `matching` |
| **3 — réification** | `Cycle` (invariant du graphe) | enveloppes |
| **4 — colonnes** | quantité, surface, portée — en ids | enveloppes chaînes |
| **5 — parcours** | `walk.rs` lit `Memory` en entiers — zéro traduction dans la boucle de recherche | `trace` traduite à la sortie |
| **8 — calques** | un calque = **deux `Memory`** (`adds` + `sets`) ; la vue les plie ; gelé = `Arc` (le `&mut` disparaît par le type) | `open_layer` / `freeze` / vues |
| **10 — PMI** | les cumulés (`totals: u64` par nœud, `z: u64`) maintenus par `set`, et la lecture `pmi(a, b) -> f32` (D38) — **rien de tout ça à l'étape 1 : on stocke des comptes, point** | `pmi` traduite |

**Le vocabulaire, une fois pour toutes** : `count` (`u32`) = le poids stocké — le
nombre de fois où le lien a été vu. `score` (`f32`) = toujours du **calculé** —
l'harmonique de `closest`, le score d'un chemin partiel (étape 5). `Edge.pmi` (`f32`)
= le **cache** du PMI (D38.5), recalculé par sommeil, à 0.0 tant que les marges
n'existent pas (étape 10) — et **jamais** dans le fichier canonique.

La règle générale : **une table en ids et son invariant → `Memory` ; un nom → `Symbols` ;
la traduction et le disque → `Takalaya`, qui ne valide jamais rien elle-même.**

# ÉTAPE 5 — Le parcours : les primitives du raisonneur

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`cours/reference/
> walk.rs.txt`, `code/tests/walk.rs` 15/15 + T5.7). Référence théorique :
> `../REALISATION-FINALE.md` §5, SPEC 3.5.11.

**Objectif :** les **primitives** — le chemin partiel, les opérations, un pas, la trace, la
table des motifs, la comparaison, le plan en arbre, et **combler un trou**. takalaya
fournit les primitives ; la **politique** (quelle opération ensuite, quand s'arrêter, les
six formes) est Cortex. La thèse en miniature : *« que chasse un lynx ? » sans rien de
stocké sur `lynx` → `hunt`, par `Closest` puis `Follow`, avec une trace lisible.*

**Le contrat, c'est les tests** : `code/tests/walk.rs` (T5.1–T5.16). Étapes 1–4 vertes.

> **Codée et verte le 25 octobre 2026** (`cargo test --test walk` 15/15, T5.7 46 µs, `cargo clippy` 0).

| Commande | Quoi |
|---|---|
| `cargo test --test walk` | les 16 tests |
| `cargo test --release --test walk -- --ignored --nocapture` | T5.7 (référence : un `step` en **20 µs**) |

---

## L'architecture — un fichier qui ne fait que lire, à travers un trait

```
        Cortex (la politique)
                 │  step(memory, frontier, operation, cursors) → frontier ; fill(memory, question, cursors) → Answer
                 ▼
┌─ walk.rs ────────────────────────────────────────────────────────────────┐
│  générique sur `R: Read + ?Sized` (layer.rs) : Memory ET View (étape 8)   │
│  Partial, Frontier, Operation, Cursors, step, trace, proximity,          │
│  compare, plan, fill                                                     │
└─────────────────────────────────┬────────────────────────────────────────┘
                                  ▼
                       Memory (étapes 1–4, inchangée)
```

- **`step` ne décide rien** : tout est paramètre. Un `if` sur le *sens* d'un nœud dans
  `walk.rs`, c'est Cortex qui déborde.
- **Le score est un `f32` calculé, ici seulement** ; `Partial.score` part de **`INFINITY`**
  (le premier pas rend le poids : `1/(1/∞ + 1/w) = w`). **PIÈGE** : partir de `0.0` fait
  tout tomber à 0.
- **`walk.rs` est écrit sur le trait `Read`** dès maintenant (le trait vit dans `layer.rs`,
  avec son `impl for Memory` — l'étape 8 ajoute `impl for View` sans toucher à `walk.rs`).
  Les méthodes du trait sont exactement celles que `walk.rs` lit : `layout` (D58), `links_typed`, `links`,
  `out_count`, `closests(source_node_id)`, `motif_confidence`, `head`, `parts`, `part`,
  `compound_count`, `numeric`, `derived`, `occurrences`, `matching`, `is_compound`.

## L'objet en mémoire, avec des valeurs

Les types de `walk.rs`, à écrire en tête du fichier (des données, pas des fonctions) :

```rust
pub type Score = f32;                                                     // un score calculé, jamais stocké
#[derive(Clone, Debug, PartialEq)]
pub struct Partial  { pub node: NodeId, pub depth: Depth, pub score: Score, pub motif: Vec<NodeId> }   // un chemin partiel : où il est, sa profondeur, son score, ses rôles
#[derive(Clone, Debug, Default)]
pub struct Frontier { pub partials: Vec<Partial>, pub parent: FxHashMap<NodeId, NodeId> }              // les partiels du pas, et d'où vient chaque nœud
#[derive(Clone, Debug)]
pub enum Operation  { Follow(Option<NodeId>), Closest(usize), Diffuse, Compare(NodeId) }               // ce que fait un pas
#[derive(Clone, Copy, Debug)]
pub struct Cursors  { pub width: usize, pub max_depth: Depth, pub threshold: Score }                   // les bornes : largeur, profondeur, seuil
```

La base de l'exemple, celle du test `lynx_base` : lynx (forest 3, prey 2, fur 4, claw 2) ; cat (fur 5, claw 3, mouse 4) ; wolf (forest 4,
prey 5, pack 3) ; tous en rôle `assoc`, dans la famille comptée ; puis `hunt{agent: cat, patient: mouse}` lu 6 fois (cat →agent→ hunt 6, par
la projection) et `hunt{agent: wolf, patient: deer}` lu 5 fois. `Closest(2)` depuis lynx :

```
partials : [ {cat,  depth 1, score 3.42, motif [≈]},      ← fur 1/(1/4+1/5) = 2,22 + claw 1/(1/2+1/3) = 1,20
             {wolf, depth 1, score 3.14, motif [≈]} ]     ← forest 1/(1/3+1/4) = 1,71 + prey 1/(1/2+1/5) = 1,43
parent   : { cat → lynx, wolf → lynx }
```

---

## Pas 1 — `layer.rs` : le trait `Read`, puis `walk.rs` : `step`

**Le trait `Read`, et pourquoi.** `walk.rs` ne doit pas savoir s'il lit la base (`Memory`) ou une vue à calques (`View`, étape 8) : il lit
« quelque chose qui répond à ces 15 questions ». `step(&memory, …)` et `step(&view, …)` sont alors le même code. Le trait vit dans un nouveau
`src/layer.rs` (`pub mod layer;` dans `lib.rs`), qui grandira à l'étape 8. Quatre méthodes ont un corps par défaut dans le trait : elles
existent pour que `View` n'ait pas à les écrire. Toutes les lectures portent sur la famille comptée de la base lue, que `layout()` désigne
(D58). L'exemple : la base lynx ci-dessus, `e` = `hunt{agent: cat, patient: mouse}`.

```rust
// dans src/layer.rs
/// Ce que le raisonneur lit — `Memory` et `View` l'implémentent ; `walk.rs` accepte les deux.
pub trait Read {
    /// layout — À quoi ça sert : la disposition de la base lue, pour que le raisonneur trouve ses familles (D58).
    /// Exemple : `layout().families.structure` vaut 0 dans les bases de test. Ce qu'elle fait : à fournir par chaque implémentation.
    fn layout(&self) -> Layout;
    /// links_typed — À quoi ça sert : les liens comptés d'un nœud, avec leur rôle : ce que `Follow` suit.
    /// Exemple : `links_typed(cat)` contient `(assoc, fur, 5)` et `(agent, hunt, 6)`. Ce qu'elle fait : à fournir.
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)>;
    /// links — À quoi ça sert : les cibles d'un seul rôle. Exemple : `links(cat, agent)` rend `[(hunt, 6)]`.
    /// Ce qu'elle fait, par défaut : filtre `links_typed` sur le rôle demandé et garde (cible, compte).
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        todo!()
    }
    /// out_count — À quoi ça sert : la masse sortante d'un nœud, ce par quoi `Diffuse` divise. Exemple : `out_count(lynx)` vaut 11.
    /// Ce qu'elle fait, par défaut : somme les comptes de `links_typed`.
    fn out_count(&self, source_node_id: NodeId) -> Count {
        todo!()
    }
    /// closests — À quoi ça sert : les nœuds qui partagent ses voisins dans le même rôle (D21), avec leur score : ce que `Closest`
    /// lit. Exemple : `closests(lynx)` contient `(cat, 3.42)` et `(wolf, 3.14)`. Ce qu'elle fait : à fournir.
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)>;
    /// motif_confidence — À quoi ça sert : la confiance d'une suite de rôles, appliquée à chaque pas (D24). Exemple : 1,0 pour un
    /// motif inconnu ; 0,8 après `set_motif(&[≈, agent], None, 0.8)`. Ce qu'elle fait : à fournir.
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32;
    /// head — À quoi ça sert : la tête d'un composé. Exemple : `head(e)` rend `Some(hunt)`. Ce qu'elle fait : à fournir.
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId>;
    /// parts — À quoi ça sert : les (rôle, partie) d'un composé, sans la tête. Exemple : `parts(e)` rend `[(agent, cat), (patient,
    /// mouse)]`. Ce qu'elle fait : à fournir.
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)>;
    /// part — À quoi ça sert : la partie d'un rôle. Exemple : `part(e, agent)` rend `Some(cat)`.
    /// Ce qu'elle fait, par défaut : cherche dans `parts` la première paire de ce rôle et rend sa partie.
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
        todo!()
    }
    /// compound_count — À quoi ça sert : combien de fois un composé a été lu. Exemple : `compound_count(e)` rend `Some(6)`.
    /// Ce qu'elle fait : à fournir.
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count>;
    /// numeric — À quoi ça sert : la valeur d'une notion-nombre (étape 4), pour `compare`. Exemple : `numeric(n20)` rend `Some(20.0)`.
    /// Ce qu'elle fait : à fournir.
    fn numeric(&self, node_id: NodeId) -> Option<f64>;
    /// derived — À quoi ça sert : les arêtes écrites par la nuit (≈, exception), avec leur compte en millièmes de confiance.
    /// Exemple : après `link_derived(renard, ≈, chat, 0.82)`, `derived(renard, ≈)` rend `[(chat, 820)]`. Ce qu'elle fait : à fournir.
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;
    /// occurrences — À quoi ça sert : les composés où ce nœud tient ce rôle. Exemple : `occurrences(cat, agent)` rend `[e]`.
    /// Ce qu'elle fait : à fournir.
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;
    /// matching — À quoi ça sert : la subsomption, sur des contraintes (famille, rôle, nœud). Exemple : `matching(&[(0, kind, hunt),
    /// (0, agent, cat)], &[])` rend `[e]`. Ce qu'elle fait : à fournir.
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>;
    /// is_compound — À quoi ça sert : « est-ce un composé ? ». Exemple : `is_compound(e)` est vrai, `is_compound(cat)` faux.
    /// Ce qu'elle fait, par défaut : vrai si `head` rend quelque chose.
    fn is_compound(&self, node_id: NodeId) -> bool {
        todo!()
    }
}
```

**`impl Read for Memory`**, dans le même fichier : chaque méthode appelle la méthode de `Memory` du même nom. On redéfinit aussi les quatre
méthodes par défaut : les versions de `Memory` lisent une tranche au lieu de filtrer une liste, elles sont plus rapides. Quatre méthodes de
`Memory` prennent une famille : on leur passe celle que la base déclare, `self.layout.families.stats` (ou `.derived`), jamais un numéro.

```rust
impl Read for Memory {
    /// layout — Ce qu'elle fait : rend `Memory::layout(self)`. (À quoi ça sert, exemple : ceux du trait, ci-dessus.)
    fn layout(&self) -> Layout { todo!() }
    /// links_typed — Ce qu'elle fait : rend `Memory::links_typed(self, source_node_id, self.layout.families.stats)`.
    /// Exemple : `links_typed(cat)` contient `(assoc, fur, 5)`. À quoi ça sert : le trait.
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> { todo!() }
    /// links — Ce qu'elle fait : rend `Memory::links(self, source_node_id, self.layout.families.stats, role_node_id)`.
    /// Exemple : `links(cat, agent)` rend `[(hunt, 6)]`. À quoi ça sert : le trait.
    fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> { todo!() }
    /// out_count — Ce qu'elle fait : rend `Memory::out_count(self, source_node_id, self.layout.families.stats)`.
    /// Exemple : `out_count(lynx)` vaut 11. À quoi ça sert : le trait.
    fn out_count(&self, source_node_id: NodeId) -> Count { todo!() }
    /// closests — Ce qu'elle fait : rend `Memory::closests(self, source_node_id)`. Exemple : `(cat, 3.42)`. À quoi ça sert : le trait.
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> { todo!() }
    /// motif_confidence — Ce qu'elle fait : rend `Memory::motif_confidence(self, role_node_ids, head_node_id)` (pas 3).
    /// Exemple : 1,0 tant que la table est vide. À quoi ça sert : le trait.
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 { todo!() }
    /// head — Ce qu'elle fait : rend `Memory::head(self, compound_node_id)`. Exemple : `head(e)` rend `Some(hunt)`. À quoi ça sert : le trait.
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> { todo!() }
    /// parts — Ce qu'elle fait : rend `Memory::parts(self, compound_node_id)`. Exemple : `[(agent, cat), (patient, mouse)]`. À quoi ça sert : le trait.
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> { todo!() }
    /// part — Ce qu'elle fait : rend `Memory::part(self, compound_node_id, role_node_id)`. Exemple : `part(e, agent)` rend `Some(cat)`.
    /// À quoi ça sert : le trait.
    fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> { todo!() }
    /// compound_count — Ce qu'elle fait : rend `Memory::compound_count(self, compound_node_id)`. Exemple : `Some(6)`. À quoi ça sert : le trait.
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> { todo!() }
    /// numeric — Ce qu'elle fait : rend `Memory::numeric(self, node_id)`. Exemple : `Some(20.0)`. À quoi ça sert : le trait.
    fn numeric(&self, node_id: NodeId) -> Option<f64> { todo!() }
    /// derived — Ce qu'elle fait : rend `Memory::links(self, source_node_id, self.layout.families.derived, role_node_id)`.
    /// Exemple : `[(chat, 820)]`. À quoi ça sert : le trait.
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> { todo!() }
    /// occurrences — Ce qu'elle fait : rend `Memory::occurrences(self, part_node_id, role_node_id)`. Exemple : `[e]`. À quoi ça sert : le trait.
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> { todo!() }
    /// matching — Ce qu'elle fait : rend `Memory::matching(self, constraints, forbidden)`. Exemple : `[e]`. À quoi ça sert : le trait.
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> { todo!() }
}
```

L'écriture `Memory::links(self, …)` (le nom du type, puis la fonction) est obligatoire ici : `self.links(…)` appellerait la méthode du trait,
qui porte le même nom, et l'appel tournerait en rond.

**Puis `walk.rs`**, un nouveau fichier (`pub mod walk;` dans `lib.rs`), avec les types ci-dessus et ces fonctions libres :

```rust
// dans impl Frontier
/// start — À quoi ça sert : la frontière de départ d'une recherche : un seul partiel, sur le nœud de départ.
/// Exemple : `Frontier::start(lynx)` rend `{ partials: [{lynx, depth 0, score ∞, motif []}], parent: {} }`.
/// Ce qu'elle fait : construit un `Partial` de profondeur 0, de score `Score::INFINITY` et de motif vide ; la table `parent` est
/// vide. PIÈGE : partir de 0.0 fait tout tomber à 0, puisque `series(0, w)` vaut 0 ; avec l'infini, le premier pas rend le poids.
pub fn start(start_node_id: NodeId) -> Frontier {
    todo!()
}

// fonction libre, hors de tout impl
/// series — À quoi ça sert : le score d'un chemin de deux pas, comme deux résistances en série : le chemin vaut moins que son maillon
/// le plus faible.
/// Exemple : `series(∞, 8)` vaut 8 ; `series(8, 2)` vaut 1,6 ; `series(3.42, 7)` vaut 2,30.
/// Ce qu'elle fait : rend `1.0 / (1.0 / accumulated_score + 1.0 / link_weight)`.
pub fn series(accumulated_score: Score, link_weight: Score) -> Score {
    todo!()
}

// fonction libre, hors de tout impl
/// step — À quoi ça sert : UN pas de recherche : à partir des nœuds atteints, avancer d'un lien selon `operation`, agréger, tronquer,
/// et rendre la nouvelle frontière. Elle ne décide rien : quelle opération, combien de pas, c'est Cortex.
/// Exemple (mesuré sur la base lynx) : depuis `Frontier::start(lynx)`, `Closest(2)` rend `[cat 3.42, wolf 3.14]` ; puis
/// `Follow(Some(agent))` depuis cette frontière rend `[hunt 4.11, motif [≈, agent]]` : deux chemins atteignent hunt, cat (6 lectures)
/// et wolf (5), et leurs scores s'additionnent : `series(3.42, 6)` = 2,18 plus `series(3.14, 5)` = 1,93.
/// Ce qu'elle fait :
///   1. une table `reached`, de nœud vers `Partial`, et une fermeture `push(node, depth, score, motif)` : elle multiplie le score par
///      `memory.motif_confidence(&motif, None)` ; si le nœud est déjà dans la table, AJOUTE le score au sien (deux chemins parallèles
///      se renforcent), garde la plus petite profondeur, et prend le motif du nouveau chemin s'il est plus fort ; sinon crée l'entrée ;
///   2. pour chaque partiel de la frontière, sauté si sa profondeur atteint `cursors.max_depth`, selon l'opération :
///      `Follow(rôle)` — pour chaque (rôle, cible, compte) de `links_typed`, sauf les comptes nuls et, si un rôle est demandé, les
///      autres rôles : `push(cible, depth + 1, series(score, compte), motif + rôle)` ;
///      `Diffuse` — pareil sans filtre de rôle, chaque score divisé par `out_count` du nœud (au moins 1) : un hub diffuse peu à chacun ;
///      `Closest(keep)` — `closests` du nœud, trié par score décroissant puis id, coupé aux `keep` premiers (c'est ICI qu'on tronque,
///      D20) ; chaque candidat : `push(candidat, depth + 1, series(score, similarité), motif + SIMILAIRE)` ;
///      `Compare` — rien (voir `compare`, pas 4) ;
///   3. les partiels de `reached` dont le score atteint `cursors.threshold`, triés par score décroissant puis id, coupés à
///      `cursors.width` : la nouvelle liste ;
///   4. la table `parent`, copiée de l'ancienne frontière, puis complétée : pour chaque nouveau partiel dont le nœud n'a PAS encore de
///      parent (ne jamais écraser : le premier chemin qui atteint un nœud est le plus court), le premier partiel de l'ancienne frontière
///      qui l'atteint (`reaches`), à défaut le premier partiel ;
///   5. rend `Frontier { partials, parent }`.
pub fn step<R: Read + ?Sized>(memory: &R, frontier: &Frontier, operation: &Operation, cursors: &Cursors) -> Frontier {
    todo!()
}

// fonction libre, privée
/// reaches — À quoi ça sert : « ce partiel mène-t-il à ce nœud en un pas ? », pour remplir `parent`.
/// Exemple : `reaches(lynx, cat)` est vrai (cat est dans `closests(lynx)`) ; `reaches(cat, hunt)` est vrai (un lien) ; `reaches(lynx,
/// hunt)` est faux.
/// Ce qu'elle fait : vrai si une cible de `links_typed(from)` vaut `to`, ou si un candidat de `closests(from)` vaut `to`.
fn reaches<R: Read + ?Sized>(memory: &R, from_node_id: NodeId, to_node_id: NodeId) -> bool {
    todo!()
}
```

**Vert quand :** `t5_01` (`math → science 8, physique 3`, seuil 5 → `science` seul à 8,0,
motif `[assoc]`), `t5_02` (série : `c` à 1,333, profondeur 2), `t5_03` (parallèle : `d` à
**2,083**), `t5_04` (profondeur 1 → le second pas est vide ; largeur 1 → `c`, le meilleur),
`t5_05` (`Closest(2)` → cat puis wolf, motif `[≈]`), `t5_06` (Closest(2) puis Follow(agent)
→ `hunt`, motif `[≈, agent]`), `t5_07` en release (< 5 ms ; référence 20 µs).

---

## Pas 2 — `walk.rs` : `trace`, `trace_roles`, `proximity`

L'exemple : la frontière obtenue par `Closest(2)` puis `Follow(Some(agent))` depuis lynx ; et, pour `proximity`, la base du test T5.9 :
paris (capital 5, france 6, seine 2), lyon (france 3, rhône 2), guitar (string 4).

```rust
// fonction libre, hors de tout impl
/// trace — À quoi ça sert : « par où est-on passé pour arriver là ? » : la trace lisible que Cortex montre.
/// Exemple : `trace(&frontier, hunt)` rend `[lynx, cat, hunt]`.
/// Ce qu'elle fait : part du nœud demandé ; tant que `frontier.parent` a une entrée pour le nœud courant, ajoute ce parent à la liste
/// et avance dessus (une garde arrête après 10 000 pas) ; retourne la liste (`reverse`), pour la lire du départ vers l'arrivée.
pub fn trace(frontier: &Frontier, node_id: NodeId) -> Vec<NodeId> {
    todo!()
}

// fonction libre, hors de tout impl
/// trace_roles — À quoi ça sert : la même trace, avec le rôle de chaque pas.
/// Exemple : `trace_roles(memory, &frontier, hunt)` rend `[(lynx, ≈, cat), (cat, agent, hunt)]`.
/// Ce qu'elle fait : prend `trace` ; pour chaque paire de nœuds consécutifs (`windows(2)`), cherche dans `links_typed` du premier le
/// lien qui mène au second et prend son rôle ; s'il n'y en a pas, le pas venait de `Closest` : le rôle est `SIMILAIRE` (≈).
pub fn trace_roles<R: Read + ?Sized>(memory: &R, frontier: &Frontier, node_id: NodeId) -> Vec<(NodeId, NodeId, NodeId)> {
    todo!()
}

// fonction libre, hors de tout impl
/// proximity — À quoi ça sert : « ce nœud est-il proche de ce groupe de nœuds ? » : un score pour trier des candidats par contexte.
/// Exemple : `proximity(paris, &[capital, france])` vaut 11 (les liens directs 5 + 6 ; ni capital ni france ne partagent de voisin
/// avec paris) ; `proximity(paris, &[guitar])` vaut 0.
/// Ce qu'elle fait : calcule une fois `closests` du nœud et `links_typed` du nœud ; pour chaque membre de la région, additionne son
/// score dans `closests` (0 s'il n'y est pas) et les comptes des liens directs vers ce membre ; rend la somme sur tous les membres.
pub fn proximity<R: Read + ?Sized>(memory: &R, node_id: NodeId, region: &[NodeId]) -> Score {
    todo!()
}
```

**Vert quand :** `t5_08` (`trace(hunt) == [lynx, cat, hunt]` ; `trace_roles` = `(lynx, ≈,
cat), (cat, agent, hunt)`), `t5_09` (`proximity(paris, [capital, france]) > proximity(paris,
[guitar]) == 0`).

---

## Pas 3 — `memory/columns.rs` + `lib.rs` : la table des motifs (D24, D50)

**Un motif, c'est quoi.** La suite des rôles d'un chemin : `[≈, agent]` pour « lynx ressemble à cat, cat est agent de hunt ». La table des
motifs donne à chaque suite une confiance, qui multiplie le score d'un chemin à chaque pas : un motif fiable passe devant un motif douteux.
Le défaut, 1,0, n'est jamais stocké. La clé contient une tête optionnelle dès maintenant : la nuit (étape 8) remplira la table par tête,
sans retouche.

**Dans `memory/mod.rs`** : le champ `motifs: FxHashMap<(Vec<NodeId>, Option<NodeId>), f32>`, et `motifs: FxHashMap::default(),` dans
`with_nodes`.

```rust
// dans impl Memory
/// set_motif — À quoi ça sert : poser la confiance d'un motif, pour une tête ou pour toutes.
/// Exemple : `set_motif(vec![8, 58], None, 0.8)` ([≈, agent], toute tête) ; `set_motif(vec![8, 58], None, 1.0)` retire l'entrée.
/// Ce qu'elle fait : si la confiance vaut 1,0 à 1e-9 près, retire la clé (rôles, tête) de la table ; sinon l'insère ou la remplace.
pub fn set_motif(&mut self, role_node_ids: Vec<NodeId>, head_node_id: Option<NodeId>, confidence: f32) {
    todo!()
}

// dans impl Memory
/// motif_confidence — À quoi ça sert : la confiance à appliquer à un pas.
/// Exemple : après l'exemple, `motif_confidence(&[8, 58], Some(hunt))` vaut 0,8 (pas d'entrée pour hunt, celle sans tête
/// s'applique) ; `motif_confidence(&[2], None)` vaut 1,0.
/// Ce qu'elle fait : 1. cherche la clé (rôles, tête) ; 2. si elle manque et qu'une tête était donnée, cherche (rôles, aucune tête) ;
/// 3. si rien, rend 1,0.
pub fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 {
    todo!()
}

// dans impl Memory
/// motifs — À quoi ça sert : toute la table, pour l'afficher ou la sauver.
/// Exemple : après l'exemple, `[([8, 58], None, 0.8)]`.
/// Ce qu'elle fait : rend chaque entrée en (rôles copiés, tête, confiance), dans l'ordre de la table de hachage.
pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
    todo!()
}
```

Dans `lib.rs`, par ids (D56) :

```rust
impl Takalaya {
    /// set_motif — À quoi ça sert : la même chose depuis Cortex.
    /// Exemple : `set_motif(&[SIMILAIRE, agent], None, 0.8)` ; avec une tête, `set_motif(&[SIMILAIRE, agent], Some(manger), 0.5)`.
    /// Ce qu'elle fait : appelle `self.memory.set_motif(role_node_ids.to_vec(), head_node_id, confidence)`.
    pub fn set_motif(&mut self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>, confidence: f32) {
        todo!()
    }

    /// motifs — À quoi ça sert : la table, triée, pour Cortex et pour `to_text`.
    /// Exemple : `[([8, 58], None, 0.8), ([3, 1], Some(manger), 0.9)]` est rendu trié par la liste des rôles : `[3, 1]` d'abord.
    /// Ce qu'elle fait : prend `self.memory.motifs()`, la trie par la liste des rôles (`sort_by` sur `.0`), la rend.
    pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)> {
        todo!()
    }
}
```

`to_text` gagne une section finale `motifs:`, si la table n'est pas vide : une ligne par motif, les rôles par `role_name`, la tête entre
crochets par `render`, puis la confiance — `≈ agent 0.8`, `is_a kind [manger] 0.9`. rkyv archive `FxHashMap<(Vec<u32>, Option<u32>), f32>`
tel quel.

**Vert quand :** `t5_10` (la base lynx + `lynx →forest 30 →hunter 30 →agent→ hunt 30` :
en brut le chemin `assoc` (10) bat le chemin `≈` (~4,5) ; avec `[≈, agent]` à 0,8 et
`[assoc, assoc, agent]` à 0,15, c'est l'inverse — **PIÈGE** : la confiance s'applique à
chaque pas sur le motif *courant*, donc `[assoc]` et `[assoc, assoc]` valent 1,0), `t5_11`
(inconnu = 1,0 ; `set_motif(…, 1.0)` retire), `t5_12` (persistance ; `to_text` contient
`motifs:`).

---

## Pas 4 — `walk.rs` : `compare` et `plan`

Deux types de plus, en tête de `walk.rs` :

```rust
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Ordering3 { Greater, Less, Equal, Unknown }           // un ordre qui peut ne pas savoir
#[derive(Debug, Clone, PartialEq)]
pub struct Tree { pub node: NodeId, pub children: Vec<Tree> }  // un plan : un nœud et ses sous-étapes
```

L'exemple de `compare` : `lynx →weight→ kg{valeur: 20}` et `cat →weight→ kg{valeur: 5}` ; puis, sans nombre, `claw is_a blade`, `blade ≈
knife` (dérivé, `link_derived`) et le composé `compare{supérieur: gun, inférieur: knife, axe: lethality}`. Celui de `plan` : le test T5.15,
`mean_col →requires→ read_rows 5, sum 4, divide 3` ; `read_rows →sequence→ open 3, read_line 2, parse_field 1` ; `open →requires→ mean_col 1`
(un cycle).

```rust
// fonction libre, privée
/// quantities — À quoi ça sert : les quantités atteintes par un rôle d'axe, pour `compare` : (valeur, unité, compte).
/// Exemple : `quantities(lynx, weight)` rend `[(20.0, kg, 1)]`.
/// Ce qu'elle fait : pour chaque (cible, compte) de `memory.links(node_id, axis_role_node_id)` : l'unité est `head(cible)`, la valeur
/// est `numeric(part(cible, VALEUR))` ; une cible sans l'un ou l'autre est sautée (`filter_map`, `?`) ; rend (valeur, unité, compte).
fn quantities<R: Read + ?Sized>(memory: &R, node_id: NodeId, axis_role_node_id: NodeId) -> Vec<(f64, NodeId, Count)> {
    todo!()
}

// fonction libre, hors de tout impl
/// compare — À quoi ça sert : « lequel des deux est le plus … ? » sur un axe (weight, speed, lethality) : d'abord par les nombres,
/// sinon par une comparaison lue (« les chiens sont plus rapides que les chats »), héritée par `is_a` et `≈`.
/// Exemple : `compare(lynx, cat, weight, 3)` rend `Greater` (20 > 5) ; `compare(gun, claw, lethality, 3)` rend `Greater` (claw is_a
/// blade ≈ knife, et gun est supérieur à knife) ; sans le composé `compare{…}`, `Unknown`.
/// Ce qu'elle fait :
///   1. les quantités des deux côtés ; s'il y en a des deux côtés : unités différentes → `Unknown` (la conversion est à Cortex) ;
///      sinon la comparaison des deux premières valeurs → `Greater`, `Less` ou `Equal` ;
///   2. sinon, une fermeture `ancestors(nœud)` : le nœud, puis, `max_depth` fois, les parents `is_a` (`links(·, IS_A)`) et les ≈
///      dérivés (`derived(·, SIMILAIRE)`) de la frontière, sans doublon ; les ancêtres de chaque côté ;
///   3. pour chaque ancêtre de gauche : chaque composé où il est `SUPERIEUR` (`occurrences`) dont l'`AXE` est le bon et dont
///      l'`INFERIEUR` est un ancêtre de droite → `Greater` ; chaque composé où il est `INFERIEUR`, même axe, dont le `SUPERIEUR` est un
///      ancêtre de droite → `Less` ;
///   4. sinon `Unknown`.
pub fn compare<R: Read + ?Sized>(memory: &R, left_node_id: NodeId, right_node_id: NodeId, axis_role_node_id: NodeId, max_depth: Depth) -> Ordering3 {
    todo!()
}

// fonction libre, hors de tout impl
/// plan — À quoi ça sert : la forme « procédure » : « pour faire X, il faut Y et Z ; pour Y, il faut… » : un arbre suivi le long des
/// rôles donnés (`requires`, `sequence`), les enfants par compte décroissant.
/// Exemple : `plan(mean_col, &[requires, sequence], 4)` rend mean_col avec trois enfants, read_rows d'abord (5), puis sum, puis
/// divide ; read_rows a trois enfants, open d'abord ; open n'a pas d'enfant : le lien open →requires→ mean_col est coupé (cycle).
/// Ce qu'elle fait : une fonction interne récursive `go(memory, node, roles, depth, max_depth, visited)`, `visited` étant un
/// `FxHashSet` des nœuds déjà développés :
///   1. si `depth < max_depth` et que `visited.insert(node)` rend vrai (le nœud n'avait pas été visité) : prend les liens de
///      `links_typed(node)` dont le rôle est dans la liste, les trie par compte décroissant puis par cible ; pour chaque cible pas
///      encore visitée, ajoute comme enfant `go(cible, depth + 1)` ;
///   2. rend `Tree { node, children }`.
/// `plan` crée l'ensemble vide et rend `go(goal, 0)`. Le profil peut avoir des cycles : `visited` les coupe.
pub fn plan<R: Read + ?Sized>(memory: &R, goal_node_id: NodeId, role_node_ids: &[NodeId], max_depth: Depth) -> Tree {
    todo!()
}
```

**Vert quand :** `t5_13` (`kg{20}` < `kg{50}` → `Less`, et l'inverse), `t5_14` (`gun`/`claw`
sans quantité, `claw is_a blade`, `blade ≈ knife` **dérivé** (`link_derived`), puis le
composé `compare{supérieur: gun, inférieur: knife, axe: lethality}` → `Greater` ; sans
lui → `Unknown`), `t5_15` (le plan « moyenne CSV » : 3 enfants par compte décroissant,
`read_rows` → `open` en premier ; le cycle `open →requires→ mean_col` est coupé).

---

## Pas 5 — `walk.rs` : `fill`, combler un trou (REALISATION §5)

**Combler un trou, c'est quoi.** Répondre oui ou non à une question qui n'a **pas** été lue telle quelle, par ce qu'on sait d'autre : « le
renard mange-t-il des souris ? » alors qu'on a lu « le chat mange des souris » ×340, « le renard mange des lapins » ×80, « les carnivores
mangent des rongeurs » ×25, et les `is_a`. La question est un squelette, construit par l'appelant avec des ids résolus (D56) :
`Skeleton::canonical(&t.memory().layout(), manger, &[(agent, renard), (patient, souris)])`. Un mot inconnu n'a pas d'id : la question
n'existe pas.

Les types de la réponse, en tête de `walk.rs` :

```rust
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Verdict { Yes, No, Unknown }
#[derive(Debug)]
pub struct Path { pub edges: Vec<(NodeId, NodeId, NodeId)>, pub score: Score, pub polarity: bool }   // un chemin : ses arêtes, son score, oui ou non
#[derive(Debug)]
pub struct Answer { pub verdict: Verdict, pub paths: Vec<Path>, pub yes: Score, pub no: Score }
/// Un maillon de la chaîne d'ancêtres d'une partie : (nœud, score série, arêtes parcourues).
type ChainLink = (NodeId, Score, Vec<(NodeId, NodeId, NodeId)>);
```

```rust
// fonction libre, privée
/// constraints_of — À quoi ça sert : les contraintes de `matching` d'un squelette.
/// Exemple : le squelette de `manger{agent: renard, patient: souris}` rend `[(0, kind, manger), (0, agent, renard), (0, patient,
/// souris)]` (0 : la famille des structures de la base).
/// Ce qu'elle fait : pour chaque clé, `(key.family(), key.role(), key.node)` : la clé porte déjà sa famille (D58).
fn constraints_of(skeleton: &Skeleton) -> Vec<(u8, NodeId, NodeId)> {
    todo!()
}

// fonction libre, privée
/// parents — À quoi ça sert : les parents `is_a` d'une notion, pour la montée : les trois plus comptés.
/// Exemple : `parents(renard)` rend `[(carnivore, 40)]`.
/// Ce qu'elle fait : prend `memory.links(node_id, IS_A)`, trie par compte décroissant, coupe à 3, rend la liste.
fn parents<R: Read + ?Sized>(memory: &R, node_id: NodeId) -> Vec<(NodeId, Count)> {
    todo!()
}

// fonction libre, hors de tout impl
/// fill — À quoi ça sert : combler un trou : la question, ses chemins de preuve, et un verdict.
/// Exemple : sur la base de T5.16, la question renard/souris rend `Yes` avec au moins deux chemins : le latéral (renard ≈ chat, puis
/// `manger{chat, souris}`) et la montée (renard is_a carnivore, souris is_a rongeur, puis `manger{carnivore, rongeur}`) ; après 800
/// lectures de `manger{renard, souris, polarité: non}`, `No` ; une question sans rien, `Unknown`.
/// Ce qu'elle fait :
///   1. `let layout = memory.layout();` ; la tête de la question, `question.head(&layout)` ; l'interdit `[(POLARITE, NON)]` ; une
///      fermeture `hit_score(hits)` = la somme des `compound_count` des composés trouvés ;
///   2. LECTURE : `matching(constraints_of(question), interdit)` ; s'il y a des résultats, un chemin « oui » de score `hit_score`. Le
///      NÉGATIF DIRECT : la même question plus la clé `Key::new(layout.families.structure, POLARITE, NON)` (triée), sans interdit ;
///      s'il y a des résultats, un chemin « non » ;
///   3. LATÉRAL, pour chaque partie (rôle, partie) hors `kind` : les ≈ dérivés de la partie (`derived(partie, SIMILAIRE)`, compte / 1000),
///      ou à défaut `closests(partie)` divisés par le meilleur score ; les `cursors.width` premiers ; pour chacun, la question où la
///      partie est remplacée (`Skeleton::canonical(&layout, tête, …)`), puis `matching` avec l'interdit ; s'il y a des résultats, un
///      chemin `[(partie, ≈, similaire), (premier résultat, kind, tête)]` de score `series(similarité × 1000, hit_score) ×
///      motif_confidence(&[SIMILAIRE, rôle], Some(tête))` ;
///   4. MONTÉE : pour chaque partie, sa chaîne d'ancêtres (`Vec<ChainLink>`) : elle-même au niveau 0, puis jusqu'à 3 niveaux de
///      `parents`, chaque maillon avec son score série et ses arêtes `is_a` ; les combinaisons = le produit des chaînes (un indice de
///      niveau par partie), borné à 256, sauf « tout au niveau 0 » (déjà lu) ; pour chacune : le squelette généralisé, `matching` avec
///      l'interdit ; une exception dérivée d'une partie (`derived(partie, EXCEPTION)`) qui contient un des résultats coupe ; sinon un
///      chemin des arêtes `is_a` plus `(premier résultat, kind, tête)`, de score `series(score des niveaux, hit_score) ×
///      motif_confidence(&[IS_A, KIND], Some(tête))` ;
///   5. AGRÉGER : `yes` = la somme des scores des chemins « oui », `no` = celle des « non » ; les chemins triés par score décroissant ;
///      le verdict : `Unknown` si les deux sont nuls, `Yes` si `yes ≥ 1,5 × no`, `No` si `no ≥ 1,5 × yes`, sinon `Unknown` (1,5 est
///      une première valeur : l'étape 8 la calibre) ; rend `Answer`.
pub fn fill<R: Read + ?Sized>(memory: &R, question: &Skeleton, cursors: &Cursors) -> Answer {
    todo!()
}
```

**Dans `memory/mod.rs` et `columns.rs`** : la colonne `confidence: FxHashMap<NodeId, f32>` (la confiance d'un schéma, que l'étape 8
remplit), `confidence: FxHashMap::default(),` dans `with_nodes`, et :

```rust
// dans impl Memory
/// set_confidence — À quoi ça sert : poser la confiance d'un nœud dérivé (la couverture d'un schéma, étape 8).
/// Exemple : `set_confidence(schéma, 0.92)` ; puis `confidence(schéma)` rend `Some(0.92)`.
/// Ce qu'elle fait : `self.confidence.insert(node_id, confidence);`.
pub fn set_confidence(&mut self, node_id: NodeId, confidence: f32) {
    todo!()
}

// dans impl Memory
/// confidence — À quoi ça sert : relire cette confiance.
/// Exemple : `confidence(schéma)` rend `Some(0.92)` ; sur une notion lue, rien.
/// Ce qu'elle fait : rend `self.confidence.get(&node_id).copied()`.
pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
    todo!()
}
```

Dans `lib.rs`, les trois fonctions de la façade autour de `fill` :

```rust
impl Takalaya {
    /// link_derived — À quoi ça sert : écrire à la main une arête de la famille dérivée (ce que la nuit fera à l'étape 8) : « chat ≈
    /// renard à 0,82 », ou « ce composé nié est une exception à ce schéma » (des composés : des ids comme les autres).
    /// Exemple : `link_derived(renard, SIMILAIRE, chat, 0.82)` ; `derived(renard, SIMILAIRE)` rend ensuite `[(chat, 0.82)]`.
    /// Ce qu'elle fait : 1. `let derived_family = self.families().derived;` ; 2. `self.memory.link(source_node_id, derived_family,
    /// role_node_id, target_node_id, (confidence * 1000.0) as Count)?` — le compte stocké est la confiance fois 1000, tronquée ;
    /// 3. rend `Ok(())`.
    pub fn link_derived(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, confidence: f32) -> Result<(), TakalayaError> {
        todo!()
    }

    /// derived — À quoi ça sert : les arêtes dérivées d'un rôle, avec leur confiance en flottant.
    /// Exemple : `derived(renard, SIMILAIRE)` rend `[(chat, 0.82)]`.
    /// Ce qu'elle fait : prend `self.memory.links(source_node_id, self.families().derived, role_node_id)` ; divise chaque compte par
    /// 1000 ; trie par confiance décroissante (`total_cmp`), puis par id ; rend la liste.
    pub fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, f32)> {
        todo!()
    }

    /// confidence — À quoi ça sert : la confiance d'un schéma, pour Cortex.
    /// Exemple : `confidence(schéma)` rend `Some(0.92)` après la nuit.
    /// Ce qu'elle fait : rend `self.memory.confidence(node_id)`.
    pub fn confidence(&self, node_id: NodeId) -> Option<f32> {
        todo!()
    }
}
```

**Vert quand :** `t5_16` (la base de REALISATION §2.8.5 — `manger{chat, souris}` ×340,
`manger{renard, lapin}` ×80, « les carnivores mangent des rongeurs » ×25, les `is_a`, et un
profil partagé chat/renard — → `Yes` avec **≥ 2 chemins** (latéral et montée) ; + 800
`manger{renard, souris, polarité: non}` → `No` ; une question sans rien → `Unknown`).
**L'étape 5 est finie.**

---

## Fin d'étape

- [x] `walk` 15/15 + T5.7 (46 µs en release, référence 20 µs, borne 5 ms) · étapes 1–4 vertes · `walk.rs` ne touche aucun champ
      privé (il lit par le trait `Read`) · `cargo clippy` 0 — le 25 octobre 2026
- [x] `SPECS-A-CADRER.md` : D24 « codée » ; les seuils de `fill` (1,5 ; largeur ; 3 niveaux ; 3 parents ; 256 combinaisons) notés
      comme premières valeurs, sous D24
- [x] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Ce qu'elle apporte à `walk.rs` |
|---|---|
| **8** | `impl Read for View` (le pli) ; `similaires`, `schémas`, `exceptions`, `motifs` remplis par la nuit ; la calibration de `fill` |
| **9** | `trace_to_json` |
| **10** | `marche.py` appelle `step`/`fill`/`compare`/`plan` |

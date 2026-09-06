# ÉTAPE 5 — Le parcours : les primitives du raisonneur

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`cours/reference/
> walk.rs.txt`, `code/tests/walk.rs` 15/15 + T5.7). Référence théorique :
> `../REALISATION-FINALE.md` §5, SPEC 3.5.11.

**Objectif :** les **primitives** — le chemin partiel, les opérations, un pas, la trace, la
table des motifs, la comparaison, le plan en arbre, et **combler un trou**. takalaya
fournit les primitives ; la **politique** (quelle opération ensuite, quand s'arrêter, les
six formes) est Cortex. La thèse en miniature : *« que chasse un lynx ? » sans rien de
stocké sur `lynx` → `hunt`, par `Closest` puis `Follow`, avec une trace lisible.*

**Le contrat, c'est les tests** : `code/tests/walk.rs` (T5.1–T5.16). Étapes 1–4 vertes.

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
  Les méthodes du trait sont exactement celles que `walk.rs` lit : `links_typed`, `links`,
  `out_count`, `closests(source_node_id, families)`, `motif_confidence`, `head`, `parts`, `part`,
  `compound_count`, `numeric`, `derived`, `occurrences`, `matching`, `is_compound`.

## L'objet en mémoire, avec des valeurs

```rust
pub type Score = f32;
pub struct Partial  { pub node: NodeId, pub depth: Depth, pub score: Score, pub motif: Vec<NodeId> }
pub struct Frontier { pub partials: Vec<Partial>, pub parent: FxHashMap<NodeId, NodeId> }   // Frontier::start(start_node_id)
pub enum Operation  { Follow(Option<NodeId>), Closest(usize), Diffuse, Compare(NodeId) }
pub struct Cursors  { pub width: usize, pub max_depth: Depth, pub threshold: Score }
```

Sur `lynx` (fur 4, claw 2 · cat : fur 5, claw 3 · wolf : forest 4, prey 5), `Closest(2)` :

```
partials : [ {cat,  depth 1, score 3.42, motif [≈]},      ← fur 1/(1/4+1/5)=2,22 + claw 1/(1/2+1/3)=1,2
             {wolf, depth 1, score 3.14, motif [≈]} ]
parent   : { cat → lynx, wolf → lynx }
```

---

## Pas 1 — `layer.rs` : le trait `Read`, puis `walk.rs` : `step`

1. Dans un nouveau `src/layer.rs` (qui grandira à l'étape 8) : `pub trait Read { … }` avec
   les méthodes ci-dessus, et `impl Read for Memory` par délégation (mécanique).
2. `step<R: Read + ?Sized>(memory: &R, frontier: &Frontier, operation: &Operation, cursors: &Cursors) -> Frontier` :
   - un accumulateur `reached: FxHashMap<NodeId, Partial>` et une fermeture `push(node_id, depth,
     score, motif)` qui **multiplie par `memory.motif_confidence(&motif, None)`**, puis *somme* si
     le nœud est déjà là (parallèle) en gardant le motif du meilleur ;
   - pour chaque `partial` de `frontier.partials` (sauté si `partial.depth >= cursors.max_depth`) :
   - `Follow(wanted_role_node_id)` : `links_typed(partial.node)` — `(role_node_id, target_node_id, count)`,
     `count > 0`, filtré par le rôle si donné → `series(partial.score, count as Score)`, motif `+ [role_node_id]` ;
   - `Closest(keep)` : `closests(partial.node, &[PROFIL])` **trié** (`total_cmp` puis id), les `keep`
     premiers — **c'est ici qu'on tronque** (D20) → motif `+ [SIMILAIRE]` (le rôle 8, `≈`) ;
   - `Diffuse` : comme `Follow(None)`, divisé par `out_count(partial.node)` ;
   - `Compare(_)` : rien (voir `compare`, pas 4) ;
   - seuil (`cursors.threshold`), tri décroissant (`total_cmp` puis id), `truncate(cursors.width)` ;
     `parent` : **ne jamais écraser** une entrée existante ; le parent d'un nouveau nœud est le premier
     partiel qui l'atteint (`reaches(memory, from_node_id, to_node_id)` : `links_typed` ou `closests`).
3. `series(accumulated_score: Score, link_weight: Score) -> Score = 1/(1/accumulated_score + 1/link_weight)`.

**Vert quand :** `t5_01` (`math → science 8, physique 3`, seuil 5 → `science` seul à 8,0,
motif `[assoc]`), `t5_02` (série : `c` à 1,333, profondeur 2), `t5_03` (parallèle : `d` à
**2,083**), `t5_04` (profondeur 1 → le second pas est vide ; largeur 1 → `c`, le meilleur),
`t5_05` (`Closest(2)` → cat puis wolf, motif `[≈]`), `t5_06` (Closest(2) puis Follow(agent)
→ `hunt`, motif `[≈, agent]`), `t5_07` en release (< 5 ms ; référence 20 µs).

---

## Pas 2 — `walk.rs` : `trace`, `trace_roles`, `proximity`

- `trace(frontier: &Frontier, node_id: NodeId) -> Vec<NodeId>` : suivre `parent` jusqu'au départ, inverser (garde anti-boucle).
- `trace_roles<R: Read + ?Sized>(memory: &R, frontier: &Frontier, node_id: NodeId) -> Vec<(NodeId, NodeId, NodeId)>` : pour
  chaque pas `(from_node_id, to_node_id)` (`path.windows(2)`), le rôle relu dans `links_typed(from_node_id)`,
  sinon `SIMILAIRE` (le pas venait de `Closest`).
- `proximity<R: Read + ?Sized>(memory: &R, node_id: NodeId, region: &[NodeId]) -> Score` = Σ sur la région des scores
  `closests` + des comptes directs.

**Vert quand :** `t5_08` (`trace(hunt) == [lynx, cat, hunt]` ; `trace_roles` = `(lynx, ≈,
cat), (cat, agent, hunt)`), `t5_09` (`proximity(paris, [capital, france]) > proximity(paris,
[guitar]) == 0`).

---

## Pas 3 — `memory/columns.rs` + `lib.rs` : la table des motifs (D24, D50)

```rust
// Memory — clé (forme, tête?) dès maintenant : la nuit remplit par tête (étape 8), sans retouche
motifs: FxHashMap<(Vec<NodeId>, Option<NodeId>), f32>
pub fn set_motif(&mut self, role_node_ids: Vec<NodeId>, head_node_id: Option<NodeId>, confidence: f32)   // 1,0 = remove
pub fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32            // tête, sinon None, sinon 1,0
pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)>
// Takalaya
pub fn set_motif(&mut self, role_symbols: &[&str], confidence: f32) -> Result<(), TakalayaError>                       // role() sur chaque nom
pub fn set_motif_for(&mut self, role_symbols: &[&str], head_symbol: &str, confidence: f32) -> Result<(), TakalayaError>
pub fn motifs(&self) -> Vec<(Vec<&str>, Option<&str>, f32)>                                                            // trié par rôles
```

`to_text` gagne une section finale `motifs:` — une ligne par motif : `≈ agent 0.8`,
`is_a kind [manger] 0.9`. rkyv archive `FxHashMap<(Vec<u32>, Option<u32>), f32>` tel quel.

**Vert quand :** `t5_10` (la base lynx + `lynx →forest 30 →hunter 30 →agent→ hunt 30` :
en brut le chemin `assoc` (10) bat le chemin `≈` (~4,5) ; avec `[≈, agent]` à 0,8 et
`[assoc, assoc, agent]` à 0,15, c'est l'inverse — **PIÈGE** : la confiance s'applique à
chaque pas sur le motif *courant*, donc `[assoc]` et `[assoc, assoc]` valent 1,0), `t5_11`
(inconnu = 1,0 ; `set_motif(…, 1.0)` retire), `t5_12` (persistance ; `to_text` contient
`motifs:`).

---

## Pas 4 — `walk.rs` : `compare` et `plan`

- `compare<R: Read + ?Sized>(memory: &R, left_node_id: NodeId, right_node_id: NodeId, axis_role_node_id: NodeId, max_depth: Depth) -> Ordering3` :
  (1) `quantities(memory, node_id, axis_role_node_id) -> Vec<(f64, NodeId, Count)>` de chaque côté
  (`links(node_id, axis_role_node_id)` → composés à tête `unit_node_id` + partie `VALEUR` numérique) — même unité, sinon
  `Unknown` ; (2) sinon `left_ancestors`/`right_ancestors` (`is_a` **et** `≈` dérivé, ≤ max_depth)
  et un composé `compare{supérieur: …, inférieur: …, axe: axis}` (rôles 53–55) reliant les
  deux ensembles (`occurrences(left_ancestor_node_id, SUPERIEUR)`, `part(compare_node_id, AXE) == Some(axis_role_node_id)`) ; (3) sinon `Unknown`.
- `plan<R: Read + ?Sized>(memory: &R, goal_node_id: NodeId, role_node_ids: &[NodeId], max_depth: Depth) -> Tree { node: NodeId,
  children: Vec<Tree> }` : DFS sur `links_typed`
  filtré par les rôles, enfants par compte décroissant, visités dans un `FxHashSet` (le
  profil peut avoir des cycles).

**Vert quand :** `t5_13` (`kg{20}` < `kg{50}` → `Less`, et l'inverse), `t5_14` (`gun`/`claw`
sans quantité, `claw is_a blade`, `blade ≈ knife` **dérivé** (`link_derived`), puis le
composé `compare{supérieur: gun, inférieur: knife, axe: lethality}` → `Greater` ; sans
lui → `Unknown`), `t5_15` (le plan « moyenne CSV » : 3 enfants par compte décroissant,
`read_rows` → `open` en premier ; le cycle `open →requires→ mean_col` est coupé).

---

## Pas 5 — `walk.rs` : `fill`, combler un trou (REALISATION §5)

`fill<R: Read + ?Sized>(memory: &R, question: &Skeleton, cursors: &Cursors) -> Answer { verdict: Verdict, paths: Vec<Path>, yes: Score, no: Score }`
(`Verdict = Yes | No | Unknown` ; `Path { edges: Vec<(NodeId, NodeId, NodeId)>, score: Score, polarity: bool }`) :

1. **lecture** : `matching(question, forbidden = [(POLARITE, NON)])` → un chemin « oui » de
   score Σ comptes ; et le **négatif direct** : la même question **avec** `(polarité, non)`
   → un chemin « non » ;
2. **latéral** : pour chaque `(role_node_id, part_node_id)` : les `≈` **dérivés** (`derived(part_node_id, SIMILAIRE)`,
   la nuit) — sinon `closests(part_node_id, &[PROFIL])` normalisés par `best_score` — tronqués à
   `cursors.width` ; `substitute(similar_node_id)`, `matching` → chemin `[(part_node_id, ≈, similar_node_id), (hits[0], kind, head_node_id)]`
   de score `series(similarity·1000, hit_score(&hits)) × motif_confidence([≈, role_node_id], Some(head_node_id))` ;
3. **montée** : pour chaque partie, sa chaîne d'ancêtres `Vec<ChainLink>` (`ChainLink = (NodeId, Score, Vec<(NodeId, NodeId, NodeId)>)` :
   elle-même, puis `parents(memory, node_id)` = `is_a` ≤ 3 niveaux, les 3 plus comptés) ; les candidats = le
   **produit** des chaînes (`combos`, borné à 256), sauf « tout au niveau 0 » ; `matching` sur le
   squelette généralisé (un schéma **lu** — « les carnivores mangent des rongeurs » — est le même
   nœud qu'un schéma **dérivé**) ; une **exception** dérivée (`derived(part_node_id, EXCEPTION)` contient
   `hits[0]`) coupe ;
4. **agréger** : série dans un chemin, somme entre chemins ; verdict par rapport à **1,5**
   (première valeur : l'étape 8 calibre).

Le squelette d'une question : `Takalaya::question(&self, head_symbol: &str, parts: &[(&str, &str)]) -> Option<Skeleton>`
(sans créer). `Takalaya::link_derived(&mut self, source_symbol: &str, role_symbol: &str, target_symbol: &str, confidence: f32)
-> Result<(), TakalayaError>` écrit un `≈` dérivé à la main (ce que la nuit fera) — compte = ⌊1000·confidence⌋.

**Vert quand :** `t5_16` (la base de REALISATION §2.8.5 — `manger{chat, souris}` ×340,
`manger{renard, lapin}` ×80, « les carnivores mangent des rongeurs » ×25, les `is_a`, et un
profil partagé chat/renard — → `Yes` avec **≥ 2 chemins** (latéral et montée) ; + 800
`manger{renard, souris, polarité: non}` → `No` ; une question sans rien → `Unknown`).
**L'étape 5 est finie.**

---

## Fin d'étape

- [ ] `walk` 15/15 + T5.7 · étapes 1–4 vertes · `walk.rs` ne touche aucun champ privé
- [ ] `SPECS-A-CADRER.md` : D24 « codée » ; les seuils de `fill` (1,5 ; largeur) notés comme premières valeurs
- [ ] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Ce qu'elle apporte à `walk.rs` |
|---|---|
| **8** | `impl Read for View` (le pli) ; `similaires`, `schémas`, `exceptions`, `motifs` remplis par la nuit ; la calibration de `fill` |
| **9** | `trace_to_json` |
| **10** | `marche.py` appelle `step`/`fill`/`compare`/`plan` |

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
   les méthodes ci-dessus, et `impl Read for Memory` par délégation (mécanique). Le trait, complet :

   ```rust
   pub trait Read {
       fn layout(&self) -> Layout;                                                               // la disposition de la base lue : ses familles (D58)
       fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)>;
       fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;   // défaut : links_typed filtré sur le rôle
       fn out_count(&self, source_node_id: NodeId) -> Count;                                     // défaut : Σ des comptes de links_typed
       fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)>;                       // la famille statistique du Layout (D57)
       fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32;
       fn head(&self, compound_node_id: NodeId) -> Option<NodeId>;
       fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)>;
       fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId>;         // défaut : parts(…).find(rôle)
       fn compound_count(&self, compound_node_id: NodeId) -> Option<Count>;
       fn numeric(&self, node_id: NodeId) -> Option<f64>;
       fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;
       fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;
       fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>;
       fn is_compound(&self, node_id: NodeId) -> bool;                                          // défaut : head(node_id).is_some()
   }
   ```

   *À quoi sert le trait* : `walk.rs` ne doit pas savoir s'il lit la base (`Memory`) ou une vue à calques (`View`, étape 8) — il lit « quelque chose
   qui répond à ces 15 questions ». *Exemple* : `step(&memory, …)` et `step(&view, …)` sont le même code. La quinzième, `layout`, dit au
   raisonneur où sont les familles de la base qu'il lit : `fill` en tire `families.structure` pour ses squelettes (D58).
   Les quatre méthodes « défaut » ont un corps dans le trait : `links` filtre `links_typed` sur le rôle demandé et garde (cible, compte) ; `out_count` somme les comptes
   de `links_typed` ; `part` cherche dans `parts` la première paire de ce rôle ; `is_compound` demande si `head` rend quelque chose. Elles existent pour que `View`
   (étape 8) n'ait pas à les écrire. L'`impl Read for Memory` les redéfinit toutes, chacune par un appel à la méthode de `Memory` du même nom : les versions directes de
   `Memory` lisent une tranche au lieu de filtrer une liste, elles sont plus rapides. Quatre d'entre elles prennent une famille côté `Memory`
   (`links_typed`, `links`, `out_count`, `derived`) : `Read for Memory` leur passe `self.layout.families.stats`, ou `.derived` pour `derived`,
   la famille lue dans la base (D58) ; `layout` rend `Memory::layout(self)`.
2. `step<R: Read + ?Sized>(memory: &R, frontier: &Frontier, operation: &Operation, cursors: &Cursors) -> Frontier` — *sert à* : UN pas de recherche :
   à partir des nœuds atteints (`frontier.partials`), avancer d'un lien selon `operation`, agréger, tronquer — et rendre la nouvelle frontière.
   Ne décide rien : quelle opération, combien de pas, c'est Cortex. *Exemple* : depuis `lynx` (score ∞), `Closest(2)` rend `[cat 3.42, wolf 3.14]` (le cas chiffré ci-dessus) ;
   puis `Follow(Some(agent))` depuis `cat` (cat →agent→ hunt 7) rend `[hunt, series(3.42, 7) = 2.30, motif [≈, agent]]`. Les étapes :
   - Une table `reached`, de nœud atteint vers `Partial`, et une fermeture `push(node_id, depth, score, motif)` qui y dépose un résultat : elle multiplie d'abord le score
     par la confiance du motif (`motif_confidence`, sans tête) ; puis, si le nœud est déjà dans la table, **additionne** le score au sien (deux chemins parallèles vers le
     même nœud se renforcent), garde la plus petite profondeur et le motif du meilleur des deux ; sinon crée l'entrée.
   - Pour chaque partiel de la frontière, sauté si sa profondeur a déjà atteint `cursors.max_depth` :
   - `Follow` avec un rôle optionnel : pour chaque (rôle, cible, compte) de `links_typed` sur le nœud du partiel, en sautant les comptes nuls et, si un rôle est demandé,
     les autres rôles : `push` la cible, à la profondeur plus un, avec `series` du score du partiel et du compte, et le motif du partiel prolongé de ce rôle.
   - `Closest` avec un nombre `keep` : prend `closests` du nœud (sur la famille comptée de la base, que `Memory` lit dans son `Layout`), le trie par score décroissant puis par id, et n'en garde que les `keep` premiers.
     **C'est ici, et seulement ici, qu'on tronque** (D20). Chaque candidat gardé est poussé avec `series` du score et de sa similarité, le motif prolongé de `≈` (le rôle 8).
   - `Diffuse` : comme `Follow` sans rôle, mais chaque score est divisé par la masse sortante du nœud (`out_count`, au moins 1) : un hub diffuse peu à chacun.
   - `Compare` : ne fait rien ici (voir `compare`, pas 4).
   - Puis la nouvelle frontière : les partiels de la table dont le score atteint `cursors.threshold`, triés par score décroissant puis par id, coupés à `cursors.width`.
     La table `parent` est copiée de l'ancienne frontière, puis complétée : pour chaque nouveau partiel dont le nœud n'a **pas encore** de parent (ne jamais écraser :
     le premier chemin qui atteint un nœud est le plus court), son parent est le premier partiel de l'ancienne frontière qui l'atteint, par un lien de profil ou par
     `closests` (une petite fonction privée `reaches(memory, from_node_id, to_node_id)`), et à défaut le premier partiel.
3. `series(accumulated_score: Score, link_weight: Score) -> Score = 1/(1/accumulated_score + 1/link_weight)` — *sert à* : le score d'un chemin de deux pas :
   comme deux résistances en série, le chemin vaut moins que son maillon le plus faible. *Exemple* : `series(∞, 8) == 8` ; `series(8, 2) == 1.6` ; `series(3.42, 7) == 2.30`.

**Vert quand :** `t5_01` (`math → science 8, physique 3`, seuil 5 → `science` seul à 8,0,
motif `[assoc]`), `t5_02` (série : `c` à 1,333, profondeur 2), `t5_03` (parallèle : `d` à
**2,083**), `t5_04` (profondeur 1 → le second pas est vide ; largeur 1 → `c`, le meilleur),
`t5_05` (`Closest(2)` → cat puis wolf, motif `[≈]`), `t5_06` (Closest(2) puis Follow(agent)
→ `hunt`, motif `[≈, agent]`), `t5_07` en release (< 5 ms ; référence 20 µs).

---

## Pas 2 — `walk.rs` : `trace`, `trace_roles`, `proximity`

- `trace(frontier: &Frontier, node_id: NodeId) -> Vec<NodeId>` — *sert à* : « par où est-on passé pour arriver là ? » — la trace lisible que Cortex montre.
  *Exemple* : après `Closest(2)` puis `Follow(agent)` depuis `lynx` : `trace(frontier, hunt) == [lynx, cat, hunt]`.
  *Ce qu'elle fait* : part du nœud demandé ; tant que la table `parent` a une entrée pour le nœud courant, ajoute le parent à la liste et avance dessus (une garde arrête
  après 10 000 pas, au cas où) ; à la fin, retourne la liste pour la lire du départ vers l'arrivée.
- `trace_roles<R: Read + ?Sized>(memory: &R, frontier: &Frontier, node_id: NodeId) -> Vec<(NodeId, NodeId, NodeId)>` — *sert à* : la même trace avec le rôle
  de chaque pas. *Exemple* : (lynx, ≈, cat), (cat, agent, hunt). *Ce qu'elle fait* : prend `trace` ; pour chaque paire de nœuds consécutifs, cherche dans les liens de
  profil du premier celui qui mène au second et prend son rôle ; s'il n'y en a pas, le pas venait de `Closest`, le rôle est `≈`.
- `proximity<R: Read + ?Sized>(memory: &R, node_id: NodeId, region: &[NodeId]) -> Score` — *sert à* : « ce nœud est-il proche de ce groupe de nœuds ? » —
  un score, pour trier des candidats par contexte (étape 5 côté Cortex : `paris` est plus proche de `{capital, france}` que de `{guitar}`).
  *Ce qu'elle fait* : calcule une fois `closests` du nœud (la famille comptée) et ses liens de profil ; pour chaque membre de la région, additionne le score `closests` vers ce
  membre (0 s'il n'y est pas) et les comptes des liens directs vers ce membre ; rend la somme sur tous les membres.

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
// Takalaya — par ids (D56)
pub fn set_motif(&mut self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>, confidence: f32)
pub fn motifs(&self) -> Vec<(Vec<NodeId>, Option<NodeId>, f32)>                                                        // trié par rôles
```

**Ce que chaque fonction réalise :**

- `Memory::set_motif` — *À quoi ça sert* : poser la confiance d'un motif (une suite de rôles, pour une tête ou pour toutes). Le défaut, 1,0, n'est jamais stocké.
  *Ce qu'elle fait* : si la confiance vaut 1,0 (à une tolérance près), retire l'entrée (rôles, tête) de la table ; sinon l'insère ou la remplace.
- `Memory::motif_confidence` — *À quoi ça sert* : la confiance à appliquer à un pas. *Ce qu'elle fait* : cherche la clé (rôles, tête) ; si elle manque et qu'une tête était donnée,
  cherche (rôles, aucune tête) ; si rien, 1,0.
- `Memory::motifs` — *Ce qu'elle fait* : rend toute la table en liste de (rôles, tête, confiance).
- `Takalaya::set_motif` — *À quoi ça sert* : la même chose depuis Cortex. *Exemple* : `set_motif(&[SIMILAIRE, agent], None, 0.8)` ; avec une tête,
  `set_motif(&[SIMILAIRE, agent], Some(manger), 0.5)`. *Ce qu'elle fait* : `set_motif` de `Memory` avec une copie de la liste (`to_vec`).
- `Takalaya::motifs` — *Ce qu'elle fait* : `motifs` de `Memory`, trié par la liste des rôles. `to_text` affiche les noms (`role_name`, `render`).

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

- `compare<R: Read + ?Sized>(memory: &R, left_node_id: NodeId, right_node_id: NodeId, axis_role_node_id: NodeId, max_depth: Depth) -> Ordering3` — *sert à* :
  « lequel des deux est le plus … ? » sur un axe (`weight`, `speed`, `lethality`) — d'abord par des nombres, sinon par une comparaison lue (« les chiens sont plus rapides que les chats »)
  et héritée par `is_a`/`≈`. *Exemple* : `compare(lynx, cat, weight, 3)` avec `lynx →weight→ kg{20}` et `cat →weight→ kg{5}` → `Greater` ; `compare(gun, claw, lethality, 3)`
  sans nombre, mais `claw is_a blade`, `blade ≈ knife`, et le composé `compare{supérieur: gun, inférieur: knife, axe: lethality}` → `Greater` ; rien de tout ça → `Unknown`. Les étapes :
  (1) `quantities(memory, node_id, axis_role_node_id) -> Vec<(f64, NodeId, Count)>` de chaque côté
  (`links(node_id, axis_role_node_id)` → composés à tête `unit_node_id` + partie `VALEUR` numérique) — même unité, sinon
  `Unknown` ; (2) sinon `left_ancestors`/`right_ancestors` (`is_a` **et** `≈` dérivé, ≤ max_depth)
  et un composé `compare{supérieur: …, inférieur: …, axe: axis}` (rôles 53–55) reliant les
  deux ensembles (`occurrences(left_ancestor_node_id, SUPERIEUR)`, `part(compare_node_id, AXE) == Some(axis_role_node_id)`) ; (3) sinon `Unknown`.
- `plan<R: Read + ?Sized>(memory: &R, goal_node_id: NodeId, role_node_ids: &[NodeId], max_depth: Depth) -> Tree { node: NodeId,
  children: Vec<Tree> }` — *sert à* : la forme « procédure » : « pour faire X, il faut faire Y et Z ; pour Y, il faut… » — un arbre suivi le long de rôles donnés
  (`requires`, `then`). *Exemple* : `plan(mean_col, &[requires], 3)` sur `mean_col →requires→ read_rows 5, sum 3, divide 2` et `read_rows →requires→ open 4` →
  `Tree { mean_col, [Tree { read_rows, [Tree { open, [] }] }, Tree { sum, [] }, Tree { divide, [] }] }` — enfants par compte décroissant.
  *Ce qu'elle fait* : une fonction interne récursive `go(memory, node_id, role_node_ids, depth, max_depth, visited)`, où `visited` est un ensemble de nœuds déjà
  développés. Si la profondeur est sous le maximum et que le nœud n'a pas encore été visité (l'insertion dans l'ensemble le dit) : prend ses liens de profil dont le rôle est
  dans la liste, les trie par compte décroissant puis par cible, et pour chaque cible non encore visitée ajoute comme enfant l'arbre obtenu par l'appel récursif à la
  profondeur plus un. Rend un `Tree` de ce nœud et de ces enfants. Le profil peut avoir des cycles : `visited` les coupe.

**Vert quand :** `t5_13` (`kg{20}` < `kg{50}` → `Less`, et l'inverse), `t5_14` (`gun`/`claw`
sans quantité, `claw is_a blade`, `blade ≈ knife` **dérivé** (`link_derived`), puis le
composé `compare{supérieur: gun, inférieur: knife, axe: lethality}` → `Greater` ; sans
lui → `Unknown`), `t5_15` (le plan « moyenne CSV » : 3 enfants par compte décroissant,
`read_rows` → `open` en premier ; le cycle `open →requires→ mean_col` est coupé).

---

## Pas 5 — `walk.rs` : `fill`, combler un trou (REALISATION §5)

`fill<R: Read + ?Sized>(memory: &R, question: &Skeleton, cursors: &Cursors) -> Answer { verdict: Verdict, paths: Vec<Path>, yes: Score, no: Score }`
(`Verdict = Yes | No | Unknown` ; `Path { edges: Vec<(NodeId, NodeId, NodeId)>, score: Score, polarity: bool }`) — *sert à* : répondre oui/non à une question
qui n'a **pas** été lue telle quelle, en la comblant par ce qu'on sait : « le renard mange-t-il des souris ? » alors qu'on a lu « le chat mange des souris » ×340,
« le renard mange des lapins » ×80, « les carnivores mangent des rongeurs » ×25, et les `is_a`. *Exemple* : `fill(&memory, &question_s("manger", [("agent","renard"), ("patient","souris")]), &cursors)`
→ `Answer { verdict: Yes, paths: [le chemin latéral renard ≈ chat → manger{chat, souris}, le chemin de montée renard is_a carnivore, souris is_a rongeur → manger{carnivore, rongeur}], yes: …, no: 0.0 }` ;
si on a lu 800 fois `manger{renard, souris, polarité: non}` → `No`. Les étapes :

1. **lecture** : `matching(question, forbidden = [(POLARITE, NON)])` → un chemin « oui » de
   score Σ comptes ; et le **négatif direct** : la même question **avec** `(polarité, non)`
   → un chemin « non » ;
2. **latéral** : pour chaque `(role_node_id, part_node_id)` : les `≈` **dérivés** (`derived(part_node_id, SIMILAIRE)`,
   la nuit) — sinon `closests(part_node_id)` normalisés par `best_score` — tronqués à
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

Les fonctions de la façade autour de `fill` :

- **La question** n'est pas une fonction de la façade (D56) : c'est un squelette, `Skeleton::canonical(&t.memory().layout(), manger, &[(agent, renard), (patient, souris)])` (la disposition de la base, D58),
  construit par l'appelant avec des ids résolus. Un mot inconnu n'a pas d'id : la question n'existe pas.
- `link_derived(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, confidence: f32) -> Result<(), TakalayaError>` — *À quoi ça sert* :
  écrire à la main une arête de la famille DÉRIVÉ (ce que la nuit fera à l'étape 8) : « chat ≈ renard à 0,82 », ou « ce composé nié est une exception
  à ce schéma » (des composés : ce sont des ids comme les autres). Le compte stocké est la confiance multipliée par 1000, tronquée.
  *Ce qu'elle fait* : `let derived_family = self.families().derived;` puis `link` de `Memory` avec cette famille et ce compte.
- `derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, f32)>` — *Ce qu'elle fait* : `links` de `Memory` sur la famille dérivée de la base, `self.families().derived` ;
  chaque compte divisé par 1000 ; trié par confiance décroissante, puis par id.
- `confidence(&self, node_id: NodeId) -> Option<f32>` — *À quoi ça sert* : la confiance d'un schéma (sa couverture, étape 8). *Ce qu'elle fait* : lit la colonne `confidence`
  de `Memory` (`set_confidence(&mut self, node_id: NodeId, confidence: f32)` insère ; `confidence(&self, node_id: NodeId) -> Option<f32>` lit ; toutes deux dans `columns.rs`).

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

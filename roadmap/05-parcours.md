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
   les méthodes ci-dessus, et `impl Read for Memory` par délégation (mécanique). Le trait, complet :

   ```rust
   pub trait Read {
       fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)>;
       fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;   // défaut : links_typed filtré sur le rôle
       fn out_count(&self, source_node_id: NodeId) -> Count;                                     // défaut : Σ des comptes de links_typed
       fn closests(&self, source_node_id: NodeId, families: &[u8]) -> Vec<(NodeId, f32)>;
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
   qui répond à ces 14 questions ». *Exemple* : `step(&memory, …)` et `step(&view, …)` sont le même code.
   Les quatre méthodes « défaut » ont un corps dans le trait (`links` =
   `self.links_typed(source_node_id).into_iter().filter(|&(link_role_node_id, _, _)| link_role_node_id == role_node_id).map(|(_, target_node_id, count)| (target_node_id, count)).collect()` ;
   `out_count` = `self.links_typed(source_node_id).iter().map(|&(_, _, count)| count).sum()` ; `part` = `self.parts(compound_node_id).into_iter().find(|&(part_role_node_id, _)| part_role_node_id == role_node_id).map(|(_, part_node_id)| part_node_id)`) ;
   `impl Read for Memory` les redéfinit toutes par `Memory::links_typed(self, source_node_id)` etc. — les versions directes de `Memory` sont plus rapides
   (une tranche au lieu d'un filtre).
2. `step<R: Read + ?Sized>(memory: &R, frontier: &Frontier, operation: &Operation, cursors: &Cursors) -> Frontier` — *sert à* : UN pas de recherche :
   à partir des nœuds atteints (`frontier.partials`), avancer d'un lien selon `operation`, agréger, tronquer — et rendre la nouvelle frontière.
   Ne décide rien : quelle opération, combien de pas, c'est Cortex. *Exemple* : depuis `lynx` (score ∞), `Closest(2)` rend `[cat 3.42, wolf 3.14]` (le cas chiffré ci-dessus) ;
   puis `Follow(Some(agent))` depuis `cat` (cat →agent→ hunt 7) rend `[hunt, series(3.42, 7) = 2.30, motif [≈, agent]]`. Les étapes :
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
  *Étapes* : `path = vec![node_id]`, `current_node_id = node_id` ;
  `while let Some(&parent_node_id) = frontier.parent.get(&current_node_id)` : `path.push(parent_node_id)`, avancer, `guard += 1` (arrêt à 10 000) ;
  `path.reverse()`.
- `trace_roles<R: Read + ?Sized>(memory: &R, frontier: &Frontier, node_id: NodeId) -> Vec<(NodeId, NodeId, NodeId)>` — *sert à* : la même trace avec le rôle
  de chaque pas. *Exemple* : `[(lynx, ≈, cat), (cat, agent, hunt)]`. *Étapes* : pour
  chaque pas `(from_node_id, to_node_id)` (`path.windows(2)`), le rôle relu dans `links_typed(from_node_id)`,
  sinon `SIMILAIRE` (le pas venait de `Closest`).
- `proximity<R: Read + ?Sized>(memory: &R, node_id: NodeId, region: &[NodeId]) -> Score` — *sert à* : « ce nœud est-il proche de ce groupe de nœuds ? » —
  un score, pour trier des candidats par contexte (étape 5 côté Cortex : `paris` est plus proche de `{capital, france}` que de `{guitar}`).
  *Étapes* : `candidates = memory.closests(node_id, &[PROFIL])`,
  `links = memory.links_typed(node_id)` ; pour chaque `member_node_id` de `region` : le score `closests` vers lui (0 s'il n'y est pas)
  + la somme des `count` des liens directs `(_, target_node_id, count)` avec `target_node_id == member_node_id` ; la somme sur la région.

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

**Ce que chaque fonction réalise :**

- `Memory::set_motif` → `if (confidence - 1.0).abs() < 1e-9 { self.motifs.remove(&(role_node_ids, head_node_id)) } else { self.motifs.insert((role_node_ids, head_node_id), confidence) }`
  — le défaut 1,0 n'est jamais stocké.
- `Memory::motif_confidence` → `self.motifs.get(&(role_node_ids.to_vec(), head_node_id))` ; sinon, si `head_node_id.is_some()`, la même clé avec `None` ; sinon `1.0`.
- `Memory::motifs` → `self.motifs.iter().map(|((role_node_ids, head_node_id), &confidence)| (role_node_ids.clone(), *head_node_id, confidence)).collect()`.
- `Takalaya::set_motif` → `role_node_ids` = `self.role(role_symbol)?` pour chaque nom ; `self.memory.set_motif(role_node_ids, None, confidence)`.
- `Takalaya::set_motif_for` → pareil avec `head_node_id = self.notion(head_symbol)?` et `Some(head_node_id)`.
- `Takalaya::motifs` → chaque `(role_node_ids, head_node_id, confidence)` traduit en `(role_name…, head_node_id.and_then(symbols.name), confidence)`,
  `results.sort_by(|left, right| left.0.cmp(&right.0))`.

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
  *Étapes* : une fonction interne récursive
  `go(memory, node_id, role_node_ids, depth, max_depth, visited: &mut FxHashSet<NodeId>) -> Tree` : si `depth < max_depth && visited.insert(node_id)` :
  `sub_steps = memory.links_typed(node_id)` filtré sur `role_node_ids.contains(role_node_id)`, trié par `count` décroissant puis cible ;
  pour chaque `(_, target_node_id, _)` non visité : `children.push(go(memory, target_node_id, …, depth + 1, …))` ; rendre `Tree { node: node_id, children }`
  (le profil peut avoir des cycles : `visited` les coupe).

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
« le renard mange des lapins » ×80, « les carnivores mangent des rongeurs » ×25, et les `is_a`. *Exemple* : `fill(&memory, &question("manger", [("agent","renard"), ("patient","souris")]), &cursors)`
→ `Answer { verdict: Yes, paths: [le chemin latéral renard ≈ chat → manger{chat, souris}, le chemin de montée renard is_a carnivore, souris is_a rongeur → manger{carnivore, rongeur}], yes: …, no: 0.0 }` ;
si on a lu 800 fois `manger{renard, souris, polarité: non}` → `No`. Les étapes :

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

Les fonctions de la façade autour de `fill` :

- `question(&self, head_symbol: &str, parts: &[(&str, &str)]) -> Option<Skeleton>` : `head_node_id = self.symbols.id(head_symbol)?`, chaque partie par
  `symbols.id` ; `Some(Skeleton::canonical(head_node_id, &part_node_ids))` — sans rien créer (un nom inconnu → `None`).
- `link_derived(&mut self, source_symbol: &str, role_symbol: &str, target_symbol: &str, confidence: f32) -> Result<(), TakalayaError>` : les trois
  internés (`notion`, `role`, `notion`) ; `self.memory.link(source_node_id, DERIVE, role_node_id, target_node_id, (confidence * 1000.0) as Count)?` —
  une arête DÉRIVÉE écrite à la main (ce que la nuit fera) ; compte = ⌊1000·confidence⌋.
- `link_derived_ids(&mut self, source_node_id: NodeId, role_symbol: &str, target_node_id: NodeId, confidence: f32) -> Result<(), TakalayaError>` : pareil, ids donnés
  (pour lier des composés : `x →exception→ schéma`).
- `derived(&self, source_symbol: &str, role_symbol: &str) -> Vec<(String, f32)>` : `self.memory.derived(source_node_id, role_node_id)` → `(self.render(target_node_id), count as f32 / 1000.0)`,
  trié par confiance décroissante (`total_cmp`).
- `derived_ids(&self, source_node_id: NodeId, role_symbol: &str) -> Vec<(NodeId, f32)>` : la même chose, sans rendu.
- `confidence(&self, node_id: NodeId) -> Option<f32>` : `self.memory.confidence(node_id)` — la colonne `confidence` de `Memory`
  (`set_confidence(&mut self, node_id: NodeId, confidence: f32)` / `confidence(&self, node_id: NodeId) -> Option<f32>`, dans `columns.rs`) que la nuit remplira (étape 8).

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

# ÉTAPE 8 — Les calques, la nuit, l'échelle

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`cours/reference/
> layer.rs.txt`, `night.rs.txt`, `archive.rs.txt` ; `code/tests/layers.rs`
> 11/11 + T8.7, `night.rs` 4/4 + T8.19, `archived.rs` 2/2). D39/D40, D49, D50, D52.

**Objectif :** la mémoire courte comme **piles de deltas** sur une base gelée (les calques) ;
la **nuit** — consolidation, alias, PMI, similaires, schémas, exceptions, motifs — comme des
calques dérivés jetables ; l'**échelle** par la forme archivée (mmap). La thèse en
miniature : *on ouvre un calque, on l'édite, on le jette : la base n'a jamais bougé ; la
nuit, les schémas apparaissent, avec leurs preuves.*

**Le contrat, c'est les tests** : `layers.rs` (T8.1–T8.11, T8.14), `night.rs` (T8.15–T8.19),
`archived.rs` (T8.12–T8.13). **Le code de `Memory` ne bouge pas** : on l'enveloppe, on le
lit, on le gèle.

| Commande | Quoi |
|---|---|
| `cargo test --test layers` · `--test night` · `--test archived` | les 17 tests |
| `cargo test --release --test layers -- --ignored --nocapture` | T8.7 (référence : pli à 3 étages = **2,6×** la lecture simple) |
| `cargo test --release --test night -- --ignored --nocapture` | T8.19 (référence : **2,2 s** pour 100 000 événements, 16 cœurs) |

Dépendances : `rayon` (la nuit, par tête / par notion), `memmap2` (l'archive).

---

## L'architecture — une base gelée, des deltas, une vue qui plie, une nuit qui dérive

```
   jour                                                       nuit
   View { base: Arc<Memory>, frozen: Vec<Arc<Layer>>,          consolidate_into_base(base, calques) → (base neuve, alias)
          open: Option<Layer> }                                   HASH-CONSING : deux composés égaux nés dans deux calques → un id
        │ lecture = PLI (fold_out) : sommer les adds en          alias → pmi → similaires → schémas → exceptions → motifs
        │ descendant, s'arrêter au premier sets                   chacun : lit la base, écrit un Layer, apply_layer
        ▼                                                     bascule : Arc échangé
   Layer { adds: Memory::sparse(), sets: Memory::sparse() }   ArchivedView : mmap + access — lecture en place, ~0,3 ms
```

- **Inscriptible = une position** : le seul `&mut` est `open` ; `freeze(layer) -> Arc<Layer>`
  consomme. **Le miroir `in` se lit côté source** dans une vue (`merged_in` plie `out` de
  chaque source) : une seule vérité.
- **Les calques sont des `Memory::sparse()`** (D52.1) ; `link` exige que les nœuds existent
  **dans le calque** → `View::accumulate` fait `touch_edge(&mut open_layer.adds, source_node_id, role_node_id, target_node_id)` dans l'ouvert.
- **La nuit écrit des calques comme le jour** ; un flottant dérivé va dans `confidence`.
- **L'échelle sans CSR** (D17) : `save` archive `Takalaya` entière ; `ArchivedView::open` =
  mmap + `access` (validé jusqu'à 64 Mio, `access_unchecked` au-delà, `check()` à la demande).

## L'objet en mémoire, avec des valeurs (SPEC 5.11.3)

```
base            :  guitare →assoc→ corde 12 400
v1 (gelé)       :  adds { guitare → corde +3, guitare → luthier +2 }
v2 (gelé)       :  sets { guitare → luthier = 0 }
v3 (ouvert)     :  adds { guitare → micro +1 }
vue             :  corde 12 403 · luthier 0 · micro 1
```

---

## Pas 1 — `layer.rs` : `Layer`, `View`, `freeze`, le pli, `impl Read for View`

```rust
pub struct Layer { pub adds: Memory, pub sets: Memory }              // Layer::new() = deux Memory::sparse()
pub fn freeze(layer: Layer) -> Arc<Layer>
pub struct View { pub base: Arc<Memory>, pub frozen: Vec<Arc<Layer>>, pub open: Option<Layer> }
```

- `fold_out(&self, source_node_id: NodeId, key: Key) -> Option<Count>` : l'ouvert, puis les gelés **du haut vers le bas**
  (`layers_top_down()`) : `added += edge.count` des `adds` ; au premier `sets` → `Some(edge.count + added)` ; sinon
  `base + added` (ou `Some(added)` si `found` : le calque a créé l'arête).
- `merged_out(&self, source_node_id: NodeId) -> Vec<(Key, Count)>` : l'union des clés (calques + base, `keys_of`), chacune pliée ;
  `merged_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)>` : les clés entrantes, **pliées côté source**.
- `weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count>`, `weight_all` ; écritures :
  `accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count)` → `open.adds`,
  `replace(…)` → `open.sets`, `link_derived(…)` ; `find(&self, skeleton: &Skeleton) -> Option<NodeId>` : l'ouvert, les gelés, la
  base ; **`compound(&mut self, ids: &IdSpace, skeleton: Skeleton, count: Count) -> Result<(NodeId, bool), MemoryError>`** :
  rappel → `+count` sur `kind` dans l'ouvert + la projection (les chaînes de têtes lues
  dans **toute la vue, avant** d'emprunter l'ouvert — `head_chains(&self, parts: &[(NodeId, NodeId)]) -> Vec<(NodeId, NodeId)>` ;
  E0502 sinon) ; neuf → `insert_compound_raw` dans l'ouvert (structure seule) + projection.
- `commit()` = geler l'ouvert, rouvrir ; `rewind()` = jeter l'ouvert.
- **`impl Read for View`** : `links_typed`, `closests` (sur `merged_out`/`merged_in`), `head`,
  `parts`, `compound_count`, `numeric`, `derived`, `occurrences`, `matching` — le pli partout.

**Ce que chaque fonction réalise.** L'exemple est celui de SPEC 5.11.3 ci-dessus : base `guitare →assoc→ corde 12 400` ; `v1` gelé `adds { corde +3, luthier +2 }` ; `v2` gelé
`sets { luthier = 0 }` ; `v3` ouvert `adds { micro +1 }`.

- **`Layer::new`** — *sert à* : un calque vide : deux mémoires **creuses** (D52.1 : un `Vec<Node>` dense de 100 M cases pour 3 nœuds touchés coûterait 6 Go).
  *Étapes* : `Layer { adds: Memory::sparse(), sets: Memory::sparse() }` ; **`is_empty`** → `adds.edge_count() == 0 && sets.edge_count() == 0`.
- **`freeze(layer)`** — *sert à* : geler : après, personne ne peut écrire — c'est le **type** qui l'interdit (`Arc<Layer>` ne donne jamais de `&mut`). *Étapes* : `Arc::new(layer)`.
- **`View::new(base)`** — *sert à* : la vue d'un contexte : la base partagée, aucun gelé, un ouvert vide. *Étapes* : `View { base, frozen: Vec::new(), open: Some(Layer::new()) }`.
- **`layers_top_down(&self) -> Vec<&Layer>`** (privée) — *sert à* : l'ordre de lecture : le plus récent d'abord. *Exemple* : `[v3, v2, v1]`. *Étapes* : l'ouvert s'il existe, puis `self.frozen.iter().rev()`.
- **`fold_out`** — *sert à* : LE PLI : la valeur d'une arête vue à travers toute la pile. *Exemple* : `fold_out(guitare, Key::new(PROFIL, assoc, corde))` → v3 : rien ; v2 : rien ; v1 : `added = 3` ;
  base 12 400 → `Some(12 403)`. `fold_out(guitare, …luthier)` → v3 rien ; v2 `sets = 0` → **stop**, `Some(0 + 0)` — le `+2` de v1 en dessous n'est jamais lu. `…micro` → v3 `added = 1`, `found` ;
  rien en dessous → `Some(1)`. *Étapes* : le pli ci-dessus, avec `added: Count`, `found: bool`.
- **`keys_of(&self, node_id: NodeId, table: &dyn Fn(&Memory, NodeId) -> Option<&Adj>) -> Vec<Key>`** (privée) — *sert à* : « quelles arêtes existent pour ce nœud, quelque part dans la pile ? »
  — l'union des clés, avant de les plier une à une. *Exemple* : `keys_out(guitare) == [corde, luthier, micro]` (trié).
  *Étapes* : un `FxHashSet<Key>` rempli depuis `adds` et `sets` de chaque calque, puis la base ; trié. `keys_out` = `keys_of(node_id, &|memory, node_id| memory.out(node_id))` ; `keys_in` avec `r#in`.
- **`merged_out`** — *sert à* : la table sortante **telle que ce contexte la voit**. *Exemple* : `merged_out(guitare) == [(corde, 12 403), (micro, 1)]` — `luthier` à 0 est écarté.
  *Étapes* : `keys_out(source_node_id)` ; chaque clé pliée par `fold_out(source_node_id, key)` ; gardée si `count > 0 || key.family() == STRUCTURE` (une structure à 0 reste une structure ; un profil à 0 disparaît).
- **`merged_in`** — *sert à* : l'entrante vue par le contexte — mais **calculée côté source** : le miroir `in` d'un calque n'est jamais lu, `out` est la seule vérité.
  *Étapes* : `keys_in(target_node_id)` ; chaque clé pliée par `fold_out(key.node, Key { famrole: key.famrole, node: target_node_id })`.
- **`weight`** / **`weight_all`** — *sert à* : les lectures de l'étape 1 sur une vue (T8.1). *Étapes* : `fold_out(source_node_id, Key::new(PROFIL, role_node_id, target_node_id))` ;
  `merged_out` filtré sur `PROFIL` et la cible, sommé (`None` si rien).
- **`open_mut(&mut self) -> &mut Layer`** (privée) — *sert à* : l'ouvert, recréé s'il a été jeté. *Étapes* : `self.open.get_or_insert_with(Layer::new)`.
- **`touch_edge(delta_memory: &mut Memory, source_node_id, role_node_id, target_node_id)`** (privée) — *sert à* : dans un calque creux, `link` refuse un nœud absent (`NENode`) — on crée les trois avant.
  *Étapes* : trois `touch`.
- **`accumulate`** — *sert à* : écrire `+count` **dans l'ouvert seulement** — la base et les gelés ne bougent jamais. *Exemple* : `view.accumulate(guitare, assoc, micro, 1)` → `v3.adds` ; `view.weight(guitare, assoc, micro) == Some(1)` ; `base.weight(…) == None`.
  *Étapes* : `open_layer = self.open_mut()` ; `touch_edge(&mut open_layer.adds, …)` ; `open_layer.adds.link(source_node_id, PROFIL, role_node_id, target_node_id, count)`.
  **`replace`** → pareil sur `open_layer.sets` avec `set` (masque le dessous). **`link_derived`** → sur `adds` avec la famille `DERIVE`.
- **`find`** — *sert à* : le hash-consing à travers la pile : un composé né dans un calque est retrouvé. *Étapes* : chaque calque du haut vers le bas : `layer.adds.find(skeleton)` ; sinon `self.base.find(skeleton)`.
- **`head_chains(&self, parts: &[(NodeId, NodeId)]) -> Vec<(NodeId, NodeId)>`** (privée) — *sert à* : la projection (D44) a besoin des têtes de chaque partie ; dans une vue, une tête
  peut vivre dans la base et la partie dans un calque : on lit les chaînes dans **toute la vue** avant d'emprunter l'ouvert (E0502 sinon).
  *Exemple* : parts `[(agent, mouse{attribut: blue})]` → `[(agent, 70), (agent, mouse)]`.
  *Étapes* : pour chaque `(role_node_id, part_node_id)` : la partie, puis chaque tête de `self.head(current_node_id)` jusqu'à `None`, sous la forme `(role_node_id, current_node_id)`.
- **`compound`** — *sert à* : `event`/`group` dans une vue : rappel ou création, **dans l'ouvert**. *Exemple* : deux vues créent `eat{cat, mouse}` chacune dans leur calque → deux ids ;
  la consolidation (pas 2) les réunit. *Étapes* — rappel : `chains = self.head_chains(&self.parts(compound_node_id))` **avant** `open_mut()` ; puis `link(compound_node_id, STRUCTURE, KIND, head_node_id, count)`
  et, pour chaque `(role_node_id, chain_node_id)` de `chains` avec `chain_node_id != head_node_id` : `link(chain_node_id, PROFIL, role_node_id, head_node_id, count)` ;
  neuf : `compound_node_id = ids.next()` ; `chains` depuis les parties du squelette ; `touch` du composé, de chaque `key.node` et `key.role()` dans `adds` ;
  `insert_compound_raw(compound_node_id, &skeleton, count)` ; la même projection.
- **`commit`** — *sert à* : « nouvelle version » : l'ouvert devient un gelé, un ouvert neuf commence. *Étapes* : `if let Some(open_layer) = self.open.take() { if !open_layer.is_empty() { self.frozen.push(freeze(open_layer)) } }` ; `self.open = Some(Layer::new())`.
  **`rewind`** — *sert à* : « oublie ce que je viens de faire » : jeter l'ouvert (T8.2 : la base n'a pas bougé). *Étapes* : `self.open = Some(Layer::new())`.
- **`Read for View`** — *sert à* : `walk.rs` lit une vue comme une base (le trait de l'étape 5), tout passe par le pli : `links_typed` → `merged_out` filtré `PROFIL` → `(key.role(), key.node, count)` ; `closests` → pour chaque `(key_sv, w_sv)` de `merged_out(source)`
  dans les familles demandées, pour chaque `(key_cv, w_cv)` de `merged_in(key_sv.node)` de même `famrole`, `candidate = key_cv.node ≠ source` :
  `scores[candidate] += 1/(1/w_sv + 1/w_cv)` ; `motif_confidence` → la base ; `head` → la clé `(STRUCTURE ‖ KIND)` de `merged_out` ; `parts` → `merged_out` famille
  `STRUCTURE` hors `KIND` ; `compound_count` → `fold_out(compound_node_id, Key::new(STRUCTURE, KIND, self.head(compound_node_id)?))` ; `numeric` → la base, sinon le
  premier calque qui l'a ; `derived` → `merged_out` sur `(DERIVE ‖ rôle)` ; `occurrences` → `merged_in` sur `(STRUCTURE ‖ rôle)` ; `matching` → l'algorithme de
  l'étape 2 réécrit sur `merged_in` (et `self.parts` pour `forbidden`).

**PIÈGE :** `Memory::sparse()` pour un calque ; un `Vec<Node>` de 100 M pour 1 000 nœuds
touchés coûterait 6 Go (D52.1).

**Vert quand :** `t8_01` (le cas chiffré), `t8_02` (rembobiner ; la base n'a pas bougé),
`t8_03` (un `adds` au-dessus du `sets` → 5), `t8_04` (deux vues ne se voient pas), `t8_05`
(`closests` sur la vue : un voisin apporté par un calque compte), `t8_06` (`freeze` consomme),
`t8_07` en release.

---

## Pas 2 — `layer.rs` : la consolidation, hash-consing compris

- `consolidate(layers: &[Arc<Layer>]) -> Result<Layer, MemoryError>` : rejouer du plus ancien au plus récent ; un `sets`
  **efface** dans le résultat les `adds` du dessous (`Adj::remove`).
- `consolidate_into_base(base: &Memory, layers: &[Arc<Layer>]) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError>`
  (la base neuve, et l'alias des composés fusionnés) : `base.clone_all()`, puis par
  calque : **les composés d'abord**, par id croissant — un composé **déjà dans la base** n'est
  qu'un rappel (le calque ne porte que son delta `kind`) → `bump_raw` ; un composé neuf dont
  le squelette traduit par l'alias existe déjà → `alias[compound_node_id] = existing_node_id`, `bump_raw` ; sinon
  `insert_compound_raw` ; puis les autres arêtes (ids traduits, `link_raw`/`set_raw`).
- `set_conflicts(layers: &[Arc<Layer>]) -> Vec<(NodeId, Key)>` : les arêtes écrasées par plus d'un calque.
- Écritures « brutes » à ajouter dans `Memory` : `link_raw`, `set_raw`, `insert_compound_raw`
  (sans projection : les têtes peuvent vivre ailleurs), `bump_raw`, `clone_all`, `copy_columns_from`.

**Ce que chaque fonction réalise.** *Pourquoi des écritures « brutes »* : les fonctions normales (`insert_compound`, `bump`) projettent sur les têtes — mais dans un calque, la tête
d'une partie peut vivre dans la base : la projection y échouerait (`NENode`). Les versions `_raw` écrivent la structure **seule** ; la vue projette elle-même (`head_chains`).

- **`Memory::link_raw(&mut self, source_node_id: NodeId, key: Key, delta: Count)`** — *sert à* : rejouer une arête telle quelle, famille comprise dans la clé.
  *Étapes* : `self.link(source_node_id, key.family(), key.role(), key.node, delta)` ; **`set_raw(&mut self, source_node_id: NodeId, key: Key, count: Count)`** → `set_count(…)`. `pub(crate)` toutes les deux.
- **`Memory::insert_compound_raw(&mut self, compound_node_id: NodeId, skeleton: &Skeleton, count: Count)`** — *sert à* : poser un composé **sans projection**.
  *Étapes* : `head_node_id = skeleton.head().ok_or(NENode)?` ; `!exists(compound_node_id)` → `NENode` ; `is_compound` → `AlreadyCompound` ; `link(compound_node_id, STRUCTURE, KIND, head_node_id, count)`
  puis chaque partie à 1 ; l'empreinte (`skeletons` / `collisions`).
- **`Memory::bump_raw(&mut self, compound_node_id: NodeId, count: Count)`** — *sert à* : `+count` sans projection. *Étapes* : `link(compound_node_id, STRUCTURE, KIND, head_node_id, count)` seul.
- **`Memory::clone_all(&self) -> Memory`** — *sert à* : la base neuve de la nuit part d'une **copie** : les lecteurs continuent sur l'ancienne (T8.10).
  *Étapes* : une mémoire de même forme (`Dense`/`Sparse`) ; pour chaque `node_id` : `touch`, puis chaque `(key, edge)` de `out` et de `in` recopié par
  `*copy.nodes.get_mut(node_id).unwrap().out.entry(*key) = *edge` (après `copy.touch(key.node)`) ; puis toutes les colonnes clonées.
- **`Memory::copy_columns_from(&mut self, source: &Memory, translate: &dyn Fn(NodeId) -> NodeId)`** — *sert à* : après une fusion d'alias, les colonnes (nombres, dates, provenance…)
  doivent suivre les ids survivants. *Exemple* : `seen[57] = (1000, 1000)` et `seen[56] = (2000, 2000)`, alias 57 → 56 → `seen[56] = (1000, 2000)`.
  *Étapes* : chaque colonne recopiée avec `translate(node_id)` : `numbers` (insert), `seen` (min du premier jour, max du dernier), `provenance` (union bornée à 8), `surface` (la première gagne),
  `traits` (histogrammes sommés), `confidence` (insert), `motifs` (cloné tel quel).
- **`consolidate`** — *sert à* : plusieurs calques → **un** calque équivalent (T8.8 : consolider ≡ la vue). *Exemple* : `[v1, v2]` → `adds { corde +3 }`, `sets { luthier = 0 }` — le `luthier +2` a disparu.
  *Étapes* : `merged_layer = Layer::new()` ; pour chaque calque : `replay_into(&layer.sets, &mut merged_layer.sets, true)`, `replay_into(&layer.adds, &mut merged_layer.adds, false)` ;
  puis pour chaque arête de `layer.sets` : `merged_layer.adds.out_mut(source_node_id)?.remove(*key)` et le miroir `in_mut(key.node)?.remove(Key { famrole, node: source_node_id })`.
- **`replay_into(source_memory: &Memory, target_memory: &mut Memory, as_set: bool)`** (privée) — *sert à* : recopier toutes les arêtes d'une mémoire dans une autre, en `set` ou en `add`.
  *Étapes* : pour chaque `source_node_id`, chaque `(key, edge)` de `out` : `touch` des trois nœuds, puis `set_raw` si `as_set`, sinon `link_raw`.
- **`consolidate_into_base`** — *sert à* : LA nuit côté données : les calques du jour versés dans une base neuve, avec le **hash-consing** — un composé né dans deux calques
  (`eat{cat, mouse}` deux fois) devient **un** id, compte 2, occurrences réunies (T8.14). Rend aussi la table des ids fusionnés.
  *Étapes* : `merged_memory = base.clone_all()`, `alias: FxHashMap<NodeId, NodeId>`, `translate(&alias, node_id)` = l'alias ou l'id ; par calque :
  (1) `compound_node_ids` de `layer.adds` triés ; pour chacun : `count = layer.adds.compound_count(…)` ; déjà composé dans `merged_memory` → `bump_raw` ; sinon
  `translated_skeleton` (chaque `key.node` traduit, retrié) ; `merged_memory.find` → `Some(existing_node_id)` : `alias.insert(compound_node_id, existing_node_id)` si différent,
  `bump_raw(existing_node_id, count)` ; `None` : `touch` de tout, `insert_compound_raw` ; (2) les arêtes non-`STRUCTURE` de `adds` : `(source_node_id, target_node_id)` traduits,
  sautées si égaux, `touch` des trois, `link_raw` ; (3) celles de `sets` : pareil avec `set_raw`.
- **`set_conflicts`** — *sert à* : signaler les arêtes que deux contextes ont **remplacées** chacun de leur côté (D40.8 : le dernier gagne, mais on le dit).
  *Exemple* : `v_a.sets { guitare → corde = 5 }` et `v_b.sets { guitare → corde = 9 }` → `[(guitare, Key{PROFIL‖assoc, corde})]`.
  *Étapes* : `writers: FxHashMap<(NodeId, Key), usize>` incrémenté pour chaque arête de chaque `sets` ; garder celles à `> 1`, triées.

**PIÈGE vérifié :** sans le test « déjà composé dans la base → bump », `insert_compound_raw`
rend `AlreadyCompound` (T8.9).

**Vert quand :** `t8_08` (consolider ≡ la vue), `t8_09` (un rappel en calque, versé : compte
2, la base intacte), `t8_10` (un lecteur ne s'arrête jamais ; bascule par `RwLock<Arc<_>>`),
`t8_11` (conflit signalé ; le dernier gagne), **`t8_14`** (deux calques créent `eat{cat,
mouse}` → un id, compte 2, occurrences réunies, projection sommée).

---

## Pas 3 — `night.rs` : `similarity`, `alias`, `merge_aliases`, `similaires`

- `similarity(memory: &Memory, source_node_id: NodeId, use_pmi: bool) -> Vec<(NodeId, f32)>` : l'harmonique D21 sur le profil
  (`w_sv`, `w_cv` = PMI quand ils existent, sinon les comptes), **par (famille, rôle)**, divisée par
  `self_score` (Σ w_sv/2) → [0, 1].
- `alias(memory: &Memory, threshold: f32, use_pmi: bool, allowed: &dyn Fn(NodeId, NodeId) -> bool) -> FxHashMap<NodeId, NodeId>`
  (`other_node_id → survivor_node_id`, le plus petit id survit) : `forward_score` et `backward_score` ≥ `threshold`
  **dans les deux sens**, `allowed(survivor_node_id, other_node_id)`
  (la façade exige la même langue d'étiquettes), et **⚠️ la garde D49** :
  `ALIAS_MIN_PROFILE = 10` voisins de profil des deux côtés — sans elle, deux notions à
  trois voisins identiques fusionnent (T8.16 l'a montré : les quatre oiseaux devenaient un).
- `merge_aliases(memory: &Memory, alias: &FxHashMap<NodeId, NodeId>) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError>`
  : une base neuve, ids traduits,
  profils sommés, **composés réempreints** (deux composés devenus égaux fusionnent) ;
  `Symbols::redirect(alias)` côté façade.
- `similaires(memory: &Memory, top: usize, use_pmi: bool) -> Layer` : 50 par notion, `a →≈→ b` (⌊1000·s⌋) dans
  **DERIVE** ; `rayon::par_iter` sur les notions.
- Façade : `compute_aliases(&mut self, threshold: f32) -> usize` (gardés pour le jour), `resolve(&self, node_id: NodeId) -> NodeId`,
  et **`night(&mut self) -> NightReport`**.

**Ce que chaque fonction réalise :**

- **`similarity`** — *sert à* : « à quel point `b` ressemble-t-il à `a` ? », entre 0 et 1 — le `closests` de l'étape 1, mais **normalisé** (divisé par le score de `a` avec lui-même)
  et sur les PMI quand ils existent (le bruit des mots fréquents s'efface). *Exemple* : `auto` et `voiture` avec 12 voisins identiques de mêmes comptes → `similarity(auto)` contient `(voiture, 1.0)`.
  *Étapes* : `s_out = memory.out(source_node_id)` ; une fermeture `weight_of(edge: &Edge) -> f32` = `edge.pmi` si `use_pmi && edge.pmi > 0.0`, sinon `edge.count` ;
  pour chaque `(key_sv, edge_sv)` de `s_out.family(PROFIL)` : `w_sv = weight_of(edge_sv)` (sauté si ≤ 0), `self_score += w_sv / 2.0` ; pour chaque `(key_cv, edge_cv)` de
  `memory.r#in(key_sv.node).slice(key_sv.famrole)`, `candidate = key_cv.node ≠ source` : `w_cv` = sur les PMI, relire `memory.out(candidate).get(Key { famrole: key_sv.famrole, node: key_sv.node })`
  (le PMI vit côté source) ; sur les comptes, `edge_cv.count` ; `scores[candidate] += 1/(1/w_sv + 1/w_cv)` ; à la fin chaque score `/ self_score`, plafonné à 1, trié décroissant puis id.
- **`alias`** — *sert à* : décider quelles notions sont **la même chose** (deux étiquettes, une notion : `auto`/`voiture`, une faute de frappe) — sans les toucher encore : une table `b → a`.
  *Exemple* : `alias(&memory, 0.9, true, &allowed)` → `{voiture → auto}` (le plus petit id survit) ; deux notions à 3 voisins identiques → rien (la garde des 10).
  *Étapes* : `is_rich(node_id)` = `out.family(PROFIL).count() >= ALIAS_MIN_PROFILE` ; `notion_node_ids` = les non-composés riches ; `similar_by_node` = `similarity` de chacun
  (`par_iter`) ; pour chaque `survivor_node_id`, chaque `(other_node_id, forward_score)` : sauter si `other_node_id <= survivor_node_id`, score `< threshold`, `!allowed`, ou pas riche ;
  `backward_score` = le score de `survivor` dans `similar_by_node[&other_node_id]` (0 s'il n'y est pas) ; `≥ threshold` → `alias.entry(other_node_id).or_insert(survivor_node_id)`.
- **`merge_aliases`** — *sert à* : appliquer la table : une base neuve où `voiture` n'existe plus, ses arêtes sommées sur `auto`, et les composés qui en parlaient réempreints
  (`conduire{voiture}` et `conduire{auto}` deviennent un seul, compte 2). *Exemple* : après, `weight("auto", "roue") == 20` (10 + 10). Rend aussi la table étendue aux composés fusionnés,
  pour `Symbols::redirect`. *Étapes* : `resolve(node_id)` suit la chaîne d'alias (garde 64) ; `merged_memory = Memory::new()`, `compound_alias = alias.clone()`, `node_ids` triés ;
  (1) les non-composés : `source_node_id = resolve(node_id)`, `touch` ; chaque arête non-`STRUCTURE` : `target_node_id = resolve(key.node)`, sautée si égale à la source, `touch`, `link_raw` ;
  (2) les composés par id croissant : `translated_skeleton` (chaque partie passée par `compound_alias` puis `resolve`, retriée) ; `merged_memory.find` → `Some(existing_node_id)` :
  `compound_alias.insert(compound_node_id, existing_node_id)`, `bump_raw` ; `None` : `touch` de tout, `insert_compound_raw` ; puis ses arêtes non-`STRUCTURE`, source = son alias ou lui ;
  (3) `copy_columns_from(memory, &|node_id| resolve(compound_alias.get(&node_id).copied().unwrap_or(node_id)))` ; rendre `(merged_memory, compound_alias)`.
- **`similaires`** — *sert à* : matérialiser `≈` : pour chaque notion, ses 50 plus proches écrits comme arêtes DÉRIVÉES dans un calque — `fill` (étape 5) les lit au lieu de recalculer `closests`.
  *Exemple* : `chat →≈→ renard 820` (⌊1000 × 0,82⌋). *Étapes* : `notion_node_ids` = les non-composés ; `rows` = `(source_node_id, similarity(…).take(top))` en `par_iter` ; pour chaque `(similar_node_id, score)` :
  `count = (score * 1000.0) as Count` (sauté si 0), `touch` des trois, `layer.adds.link(source_node_id, DERIVE, SIMILAIRE, similar_node_id, count)`.
- **`Symbols::redirect(&mut self, alias: &FxHashMap<NodeId, NodeId>)`** — *sert à* : après la fusion, les étiquettes doivent pointer sur le survivant : `"voiture"` dénote maintenant `auto` —
  les deux noms restent, une seule notion. *Exemple* : `labels["voiture"].denotes == [(voiture, 5)]` → `[(auto, 5)]` ; `of_notion[auto]` contient les deux étiquettes.
  *Étapes* : pour chaque `Language`, chaque `label` : ses `denotes` regroupés par
  `resolve(node_id)` (comptes sommés), retriés ; puis `of_notion` reconstruit : chaque entrée sous `resolve(node_id)`, paires `(lang_id, label_id)` dédoublonnées.
- **`Takalaya::resolve`** — *sert à* : le jour, avant la fusion physique, une lecture demande « quel est le vrai id de celui-ci ? ». *Exemple* : `resolve(voiture) == auto` après `compute_aliases`.
  *Étapes* : suit `self.alias` (la table du jour) jusqu'au survivant (garde 64).
- **`Takalaya::compute_aliases`** — *sert à* : calculer la table et la garder pour la journée (la fusion attend la nuit) ; seule la façade voit les étiquettes, donc c'est elle qui exige la même langue.
  *Étapes* : `allowed(first, second)` = `symbols.lang_of(first).is_some() && lang_of(first) == lang_of(second)` ; `aliases = night::alias(&self.memory, threshold, true, &allowed)` ;
  `self.alias.extend(aliases)` ; rend le nombre.
- **`Takalaya::apply_layer(&mut self, layer: Layer)`** (privée) — *sert à* : verser un calque dérivé dans la base — la nuit écrit des calques comme le jour, puis les consolide.
  *Étapes* : `(merged_memory, _) = layer::consolidate_into_base(&self.memory, &[layer::freeze(layer)])` ; `self.memory = merged_memory`.

**Vert quand :** `t8_18` (`auto`/`voiture` à **12 voisins identiques** → un alias ;
`resolve(voiture) == auto` le jour ; après `night()` : une notion, `weight("auto","roue") ==
20`, les deux `conduire{…}` réempreints en un seul, compte 2).

---

## Pas 4 — `night.rs` : `schemas`, `exceptions`, `motifs`, et `Takalaya::night()`

- `parents(memory: &Memory, node_id: NodeId, pmi_min: f32) -> Vec<NodeId>` : les `is_a` de PMI ≥ seuil, 3 au plus — **et le plus fort reste
  toujours** si le seuil vide la liste (petites bases) ; sans PMI : par compte.
- `chain(memory: &Memory, part_node_id: NodeId, pmi_min: f32) -> Vec<(NodeId, usize)>` : `(part, 0)` ; la tête si groupe
  `(head, 1)` ; puis les parents, **niveau 1, 2, 3**
  (PIÈGE corrigé : le premier parent est au niveau 1).
- `schemas(memory: &Memory, ids: &IdSpace, support_min: usize, pmi_min: f32) -> (Layer, Vec<SchemaStats>)`
  (`SchemaStats { id: NodeId, support: usize, num: Count, coverage: f32, level: usize }`) : par tête (`rayon`), les
  instances (`occurrences(head_node_id, KIND)`), ≤ 4 rôles, le produit des chaînes (`combinations(&chain_lengths)`, ≤ 256), `num`,
  `support`, `denominators[(rôle, classe)]` ; garder `support ≥ support_min` ; `coverage = num / min_denominator` ;
  le schéma = un composé (**dans la base s'il y est déjà** — une phrase générique lue —,
  sinon neuf dans le calque, par `ids`), `confidence`, `S →instance→ c` (8 max, DERIVE).
- `exceptions(memory: &Memory, schemas: &Layer, stats: &[SchemaStats], coverage_min: f32, pmi_min: f32) -> Layer` : les composés **niés** de
  même tête dont une partie descend de la classe → `x →exception→ S` (DERIVE).
- `motifs(memory: &Memory, sample: usize) -> Vec<((Vec<NodeId>, NodeId), f32, usize)>` ((motif, tête), confiance,
  tentatives) : la prédiction masquée — **⚠️ à la classe près** (D50 amendée) :
  deux composés qui partagent toutes leurs autres parties ET la partie masquée seraient le
  même composé, donc la prédiction *exacte* est impossible par construction ; réussite =
  le nœud, ou un nœud de la même classe (un parent `is_a` commun). Motifs mesurés :
  `[kind, rôle]` (lecture) et `[≈, rôle]` (substituer une autre partie par son `≈`).
- `Takalaya::night() -> NightReport` : `compute_aliases(0.9)` → `merge_aliases` +
  `Symbols::redirect` → `global_pmi_update` → `similaires` (apply) → `schemas` → `exceptions`
  (apply) → `motifs` → `set_motif(…, Some(tête), conf)`. `apply_layer` =
  `consolidate_into_base(&memory, &[freeze(layer)])`. **PIÈGE :** `edge_count()` compte les
  arêtes sortantes — pas de `/ 2`.

**Ce que chaque fonction réalise** (`parents`, `chain` : ci-dessus) :

- **`combinations(chain_lengths: &[usize]) -> Vec<Vec<usize>>`** (privée) — *sert à* : le produit des chaînes : pour un composé à deux parties dont les chaînes font 3 et 2, les 6 façons
  de choisir un niveau par partie. *Exemple* : `combinations(&[3, 2]) == [[0,0],[0,1],[1,0],[1,1],[2,0],[2,1]]`. *Étapes* : part de `vec![Vec::new()]` ; pour chaque longueur, chaque combinaison existante est prolongée
  par chaque `level_index` ; tronqué à 256 après chaque chaîne.
- **`schemas`** — *sert à* : l'abstraction : de 12 phrases `manger{chat, souris}`, `manger{renard, mulot}`… déduire **le schéma** `manger{carnivore, rongeur}` (un composé comme un autre,
  avec une confiance = sa couverture) et le relier à ses instances en preuve (T8.15 : support 12, couverture 1,0, niveau 2, 8 instances ; **aucun** schéma sur le bruit).
  *Étapes* : `head_node_ids` = les non-composés qui ont des occurrences `KIND` ; par tête (`par_iter`) : `candidates: FxHashMap<Vec<Key>, SchemaCandidate>` et
  `denominators: FxHashMap<(NodeId, NodeId), Count>` ; pour chaque instance `compound_node_id` (1 à 4 parties) : `count`, `chains` (une `chain` par partie) ; chaque ancêtre
  de chaque chaîne crédite `denominators[(rôle, ancêtre)] += count` ; pour chaque combinaison sauf « tout au niveau 0 » : `generalized_parts`, `level` = Σ des niveaux,
  `schema_skeleton = Skeleton::canonical(head_node_id, &generalized_parts)` ; `candidate.1 += count`, `.2 += 1`, `.4.push((compound_node_id, count))`. Puis, par candidat
  avec `support >= support_min` : `min_denominator` = le plus petit `denominators[(rôle, classe)]` des parties (≥ 1), `coverage = num / min_denominator` ;
  `schema_node_id` = `memory.find(&schema_skeleton)` sinon `ids.next()` + `touch` + `insert_compound_raw(…, num)` dans le calque ; `layer.adds.set_confidence(schema_node_id, coverage)` ;
  les 8 instances les plus comptées : `link(schema_node_id, DERIVE, INSTANCE, instance_node_id, 1)` ; `stats.push(SchemaStats { … })`.
- **`exceptions`** — *sert à* : « les oiseaux volent » (schéma, couverture ≥ 0,5) + « le pingouin ne vole pas » (un nié) → `pingouin →exception→ S` : `fill` coupera la montée pour le pingouin.
  *Étapes* : `negated_node_ids` = les composés avec `has_part(POLARITE, NON)` ; pour chaque schéma de `coverage >= coverage_min` : son squelette (dans le calque, sinon la base),
  `schema_parts` ; pour chaque nié de même tête : `all_parts_reached` = chaque `(role_node_id, class_node_id)` du schéma est atteinte par une partie du nié de même rôle —
  égale, ou dont `chain(…)` contient la classe à un niveau > 0 (on retient ce `specific_node_id`) ; si oui :
  `link(specific_node_id, DERIVE, EXCEPTION, schema_stats.id, compound_count(negated_node_id))` dans le calque.
- **`best_vote(memory, hits: &[NodeId], masked_role_node_id) -> Option<NodeId>`** (privée) — *sert à* : parmi les composés trouvés, la partie au rôle masqué qui revient le plus, pondérée par les comptes.
  *Étapes* : `votes[part(hit, rôle masqué)] += compound_count(hit)` ; le plus voté.
- **`motifs`** — *sert à* : mesurer la fiabilité de chaque façon de raisonner (les motifs de `fill`) par **prédiction masquée** : cacher une partie d'une phrase connue, la re-deviner,
  compter les réussites. La confiance obtenue pondère ensuite les chemins de `fill`. *Exemple* : T8.17 : le motif lecture/patient pour `manger` → ≥ 12 tentatives, précision ≥ 0,6.
  *Étapes* : `top_level_node_ids` = composés de premier plan à compte ≥ 2, `take(sample)` ; `attempts: FxHashMap<(Vec<NodeId>, NodeId), (réussites, tentatives)>` ;
  `same_class(left, right)` = égaux, ou un parent `is_a` commun (`parents(…, 1.0)`) ; pour chaque composé, chaque `(masked_role_node_id, truth_node_id)` :
  `other_constraints` = les autres parties en `(STRUCTURE, rôle, partie)` ; motif **lecture** : `matching([(STRUCTURE, KIND, head)] + other_constraints)` hors lui-même →
  `best_vote` → `attempts[([KIND, rôle], head)]` ; motif **≈** : une autre partie remplacée par son premier `derived(…, SIMILAIRE)` → `matching` → `best_vote` →
  `attempts[([SIMILAIRE, rôle], head)]` ; rend `(clé, réussites / tentatives (1,0 si 0), tentatives)`.
- **`Takalaya::night`** — *sert à* : la nuit entière, dans l'ordre, et son rapport (`NightReport { aliases, similar_edges, schemas, exceptions, motifs }`).
  *Étapes* : `report = NightReport::default()` ; alias vides → `compute_aliases(0.9)` ; s'il y en a : `(merged_memory, compound_alias) = night::merge_aliases(&self.memory, &self.alias)`,
  `self.memory = merged_memory`, `self.symbols.redirect(&compound_alias)`, `report.aliases`, `self.alias.clear()` ; `global_pmi_update()` ;
  `similar_layer = night::similaires(&self.memory, 50, true)`, `report.similar_edges = similar_layer.adds.edge_count()`, `apply_layer` ;
  `(schema_layer, schema_stats) = night::schemas(&self.memory, &self.ids, 3, 1.0)`, `report.schemas = schema_stats.len()` ;
  `exception_layer = night::exceptions(&self.memory, &schema_layer, &schema_stats, 0.5, 1.0)`, `report.exceptions` ; `apply_layer` des deux ;
  pour chaque `((role_node_ids, head_node_id), confidence, attempts)` de `night::motifs(&self.memory, 1000)` avec `attempts > 0` :
  `self.memory.set_motif(role_node_ids, Some(head_node_id), confidence)`, `report.motifs += 1`.

**Vert quand :** `t8_15` (M1 : 4 carnivores × 3 rongeurs ×2 parmi 1 000 de bruit → le schéma
`manger{carnivore, rongeur}` : support 12, num 24, couverture 1,0, niveau 2, 8 instances ;
**aucun** schéma sur le bruit), `t8_16` (« les oiseaux volent » ≥ 0,5 + « le pingouin ne
vole pas » → `pingouin →exception→ S` ; puis `night()` entière : `schemas ≥ 1`, `exceptions
≥ 1`), `t8_17` (M3 : lecture/patient pour `manger` ≥ 12 tentatives, précision ≥ 0,6),
`t8_19` en release.

---

## Pas 5 — `archive.rs` : la forme archivée, mmap, lue en place

- `ArchivedView::open(path: &Path) -> Result<ArchivedView, TakalayaError>` : `memmap2::Mmap` ; **PIÈGE** : `access_unchecked` **panique**
  si le tampon est plus court que la racine — garde `len ≥ size_of::<ArchivedTakalaya>()` ;
  validé (`access`) jusqu'à 64 Mio, non validé au-delà ; **PIÈGE de syntaxe** : `unsafe {…} as
  T` ne se parse pas — lier d'abord la référence. `check(path: &Path) -> Result<(), TakalayaError>` valide tout.
- Les lectures dans l'archive : `weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count>`
  (recherche binaire dans `ArchivedAdj::Small`
  — **rkyv archive un tuple en `ArchivedTuple2` : `.0`/`.1`, pas de motif `(a, b)`** ;
  `u32_le::to_native()`), `weight_all`, `links_all`, `compound_count`, `name(&self, node_id: NodeId) -> Option<&str>`
  (`of_notion` archivée : ses valeurs `(lang_id, label_id)` sont des `ArchivedTuple2` → `.0`/`.1` ; puis
  `symbols.langs[0].labels[label_id].text`), **`id(&self, text: &str) -> Option<NodeId>`** par
  `symbols.langs.first()?.by_string.get_with(text, |query, archived_key| &**archived_key == query)` puis
  `labels[label_id].denotes.first()` (la porte de la langue 0, sans reconstruction).
- `Takalaya::open_or_rebuild(path: &Path) -> Result<ArchivedView, TakalayaError>` : le cache, sinon `load` + `save`.

**Ce que chaque fonction réalise :**

- **`ArchivedView { _mapping: memmap2::Mmap, root_ptr: *const ArchivedTakalaya }`** — *sert à* : lire une base **sans la charger** : le fichier est mappé en mémoire, rkyv lit
  les octets en place (D17). *Exemple* : 100 000 événements : `load` = 40 ms et 60 Mo de RAM ; `ArchivedView::open` < 1 ms, la RAM est le cache du système.
  Le pointeur vit tant que la map vit (même struct).
- **`open`** — *sert à* : ouvrir. *Étapes* : `File::open`, `unsafe { Mmap::map(&file) }` ; garde : `mapping.len() < size_of::<ArchivedTakalaya>()` ou adresse non multiple de 16 → `Corrupt` ;
  `root: &ArchivedTakalaya` = `rkyv::access::<ArchivedTakalaya, rkyv::rancor::Error>(&mapping[..])` si `len <= 64 << 20`, sinon `unsafe { access_unchecked }` ;
  `root_ptr = root as *const _`.
- **`check(path)`** — *sert à* : la validation complète, à la demande (0,3 ms/Mo : une fois après un `save`, pas à chaque ouverture). *Étapes* : lit tout dans un `AlignedVec<16>`, `rkyv::access` (bytecheck complet), `Ok(())`.
- `root(&self) -> &ArchivedTakalaya` (privée) → `unsafe { &*self.root_ptr }` ; `memory()` → `&self.root().memory`.
- `node_out(&self, node_id) -> Option<&ArchivedAdj>` (privée) → `0` → `None` ; `ArchivedNodeStore::Dense(nodes) => nodes.get(node_id as usize)`,
  `Sparse(map) => map.get(&u32_le::from_native(node_id))` ; `.map(|node| &node.out)`.
- `get(&self, node_id, key: Key) -> Option<Count>` (privée) → `ArchivedAdj::Small(entries)` : `binary_search_by(|entry| (entry.0.famrole.to_native(), entry.0.node.to_native()).cmp(&(key.famrole, key.node)))` →
  `entries[index].1.count.to_native()` ; `Large(map)` : `map.iter().find(…)`.
- `iter(&self, adjacency: &ArchivedAdj) -> Box<dyn Iterator<Item = (Key, Count)>>` (privée) → chaque entrée archivée reconvertie en `(Key { famrole, node }, count)`.
- `weight` → `get(source_node_id, Key::new(PROFIL, role_node_id, target_node_id))` ; `weight_all` → `iter(out)` filtré `PROFIL` + cible, sommé (`None` si rien) ;
  `links_all` → sommes par cible ; `compound_count` → l'entrée de `famrole == Key::famrole(STRUCTURE, KIND)`.
- **`name`** / **`id`** — *sert à* : les lectures **par nom** dans l'archive, sans reconstruire `Symbols` (T8.12 : identiques à la base vivante). *Étapes* :
  `name` → `symbols.of_notion.get(&u32_le::from_native(node_id))?` ; la première paire dont `.0.to_native() == 0` → `&symbols.langs[0].labels[label_id as usize].text`.
- `id` → `language = symbols.langs.first()?` ; `label_id = language.by_string.get_with(text, |query, archived_key| &**archived_key == query)?` ;
  `language.labels[label_id.to_native() as usize].denotes.first().map(|entry| entry.0.to_native())`.
- `weight_by_name(&self, source_symbol, target_symbol)` → `weight_all(id(source)?, id(target)?)`.
- `open_or_rebuild` → `ArchivedView::open(path)` ; `Err` → `Takalaya::load(path)?`, `save(path)?`, `ArchivedView::open(path)`.

**Vert quand :** `t8_12` (ouverture < 10 ms — référence < 1 ms ; lectures par id **et par
nom** identiques à la base vivante ; `compound_count` ; `id("inconnu") == None`), `t8_13`
(absent → erreur ; 23 octets de texte → `Corrupt` propre, pas une panique ; puis un
canonique valide → lisible). **L'étape 8 est finie.**

---

## Fin d'étape

- [ ] `layers` 11/11 + T8.7 · `night` 4/4 + T8.19 · `archived` 2/2 · étapes 1–7 vertes
- [ ] `SPECS-A-CADRER.md` : D40.8 tranchés (conflits : le dernier gagne, signalé) ; D49 (garde
      des 10 voisins) ; D50 (masquage à la classe près, parents : le plus fort reste)
- [ ] **commit + push, deux dépôts.**

---

## La concurrence, résumée (D39/D40)

| Magasin | Qui écrit | Qui lit | Mécanisme |
|---|---|---|---|
| base | personne | N fils | `Arc<Memory>` ou `ArchivedView` |
| calque ouvert | son contexte | son raisonneur | possession `&mut` |
| calques gelés | personne | toutes les vues | `Arc<Layer>` |
| `Symbols` + `IdSpace` | tout contexte, sur mot neuf / id neuf | tous | `RwLock` append-only ; `AtomicU32` |
| la nuit | `consolidate_into_base`, hors ligne | les lecteurs, sur l'ancienne base | construire à côté, `RwLock<Arc<Memory>>` échangé (T8.10) |

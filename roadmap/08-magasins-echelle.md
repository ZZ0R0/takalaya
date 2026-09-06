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

# ÉTAPE 8 — Les calques, la nuit, l'échelle

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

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
   Layer { adds: Memory::sparse(layout), sets: Memory::sparse(layout) }   ArchivedView : mmap + access — lecture en place, ~0,3 ms
```

- **Inscriptible = une position** : le seul `&mut` est `open` ; `freeze(layer) -> Arc<Layer>`
  consomme. **Le miroir `in` se lit côté source** dans une vue (`merged_in` plie `out` de
  chaque source) : une seule vérité.
- **Les calques sont des `Memory::sparse(layout)`** (D52.1), de la disposition de la base (D54) ; `link` exige que les nœuds existent
  **dans le calque** : avant chaque écriture, `View::accumulate` fait exister les trois nœuds dans l'ouvert (`touch_edge`).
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
pub struct Layer { pub adds: Memory, pub sets: Memory }              // Layer::new(layout: Layout) = deux Memory::sparse(layout) ; layout()()
pub fn freeze(layer: Layer) -> Arc<Layer>
pub struct View { pub base: Arc<Memory>, pub frozen: Vec<Arc<Layer>>, pub open: Option<Layer> }
```

Les signatures de `View` :

```rust
impl View {
    fn families(&self) -> Families;                                                              // les familles de la base sous la vue (D58)
    pub fn new(base: Arc<Memory>) -> View;
    fn layers_top_down(&self) -> Vec<&Layer>;
    fn fold_out(&self, source_node_id: NodeId, key: Key) -> Option<Count>;                       // LE PLI
    fn keys_of<V: Copy + Default>(&self, node_id: NodeId, table: &dyn Fn(&Memory, NodeId) -> Option<&crate::memory::Adj<V>>) -> Vec<Key>;   // V = Edge (sortante) ou Count (entrante), D57
    fn keys_out(&self, node_id: NodeId) -> Vec<Key>;   fn keys_in(&self, node_id: NodeId) -> Vec<Key>;
    pub fn merged_out(&self, source_node_id: NodeId) -> Vec<(Key, Count)>;
    pub fn merged_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)>;
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count>;
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count>;
    fn open_mut(&mut self) -> &mut Layer;
    fn touch_edge(delta_memory: &mut Memory, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId);
    pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
    pub fn replace(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
    pub fn link_derived(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId>;
    fn head_chains(&self, parts: &[(NodeId, NodeId)]) -> Vec<(NodeId, NodeId)>;
    pub fn compound(&mut self, ids: &IdSpace, skeleton: Skeleton, count: Count) -> Result<(NodeId, bool), MemoryError>;
    pub fn commit(&mut self);   pub fn rewind(&mut self);
}
impl Read for View { /* les méthodes du trait de l'étape 5, par le pli — plus `layout` (D58) */ }
```

Chaque fonction est expliquée une par une dans la liste qui suit.

**Ce que chaque fonction réalise.** L'exemple est celui de SPEC 5.11.3 ci-dessus : base `guitare →assoc→ corde 12 400` ; `v1` gelé `adds { corde +3, luthier +2 }` ; `v2` gelé
`sets { luthier = 0 }` ; `v3` ouvert `adds { micro +1 }`.

```rust
// dans impl Layer
/// À quoi ça sert : un calque vide : deux mémoires creuses (D52.1 : un tableau dense de 100 millions de cases pour 3
/// nœuds touchés coûterait 6 Go).
///
/// Ce qu'elle fait : deux `Memory::sparse(layout)`, l'une pour les ajouts, l'autre pour les remplacements — la
/// disposition de la base recouverte (`View::new` la prend sur `base.layout()`). `is_empty` : vrai si les deux n'ont
/// aucune arête.
pub fn new(layout: Layout) -> Layer {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : geler. Après, personne ne peut écrire : c'est le type qui l'interdit, un `Arc<Layer>` ne donne
/// jamais de référence mutable.
///
/// Ce qu'elle fait : met le calque dans un `Arc`.
pub fn freeze(layer: Layer) -> Arc<Layer> {
    todo!()
}

// dans impl View
/// families — À quoi ça sert : les numéros de famille de la base sous la vue (D58). Un calque a la disposition de la base
/// qu'il recouvre : toutes les lectures et écritures de la vue y prennent leur famille.
///
/// Exemple : une vue sur une base créée avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }` rend ces quatre
/// numéros ; `weight` lit alors la famille 1.
///
/// Ce qu'elle fait : rend `self.base.layout().families`.
fn families(&self) -> Families {
    todo!()
}

// dans impl View
/// À quoi ça sert : la vue d'un contexte : la base partagée, aucun calque gelé, un calque ouvert vide.
///
/// Ce qu'elle fait : construit la struct ainsi.
pub fn new(base: Arc<Memory>) -> View {
    todo!()
}

// dans impl View
/// À quoi ça sert : l'ordre de lecture, du plus récent au plus ancien.
///
/// Exemple : v3, v2, v1.
///
/// Ce qu'elle fait : l'ouvert s'il existe, puis les gelés parcourus à l'envers.
fn layers_top_down(&self) -> Vec<&Layer> {
    todo!()
}

// dans impl View
/// À quoi ça sert : le pli : la valeur d'une arête telle que ce contexte la voit, à travers toute la pile.
///
/// Exemple : pour (guitare, assoc, corde) : v3 n'a rien ; v2 n'a rien ; v1 ajoute 3 ; la base a 12 400 : résultat 12
/// 403. Pour luthier : v3 rien ; v2 remplace par 0 : on s'arrête là, résultat 0 ; le +2 de v1, en dessous, n'est jamais
/// lu. Pour micro : v3 ajoute 1 ; plus rien en dessous, ni dans la base ; résultat 1, parce qu'un calque a créé
/// l'arête.
///
/// Ce qu'elle fait : un cumul `added` à 0 et un drapeau `found` à faux. Pour chaque calque du haut vers le bas : si son
/// `adds` a l'arête, ajouter son compte au cumul et lever le drapeau ; si son `sets` a l'arête, rendre son compte plus
/// le cumul, tout de suite. Après les calques, la base : si elle a l'arête, rendre son compte plus le cumul ; sinon
/// rendre le cumul si le drapeau est levé, et rien sinon.
fn fold_out(&self, source_node_id: NodeId, key: Key) -> Option<Count> {
    todo!()
}

// dans impl View
/// À quoi ça sert : « quelles arêtes existent pour ce nœud, quelque part dans la pile ? » : l'union des clés, avant de
/// les plier une à une.
///
/// Exemple : pour guitare, côté sortant : corde, luthier, micro (trié).
///
/// Ce qu'elle fait : un ensemble de clés, rempli avec la table (sortante ou entrante, selon la fonction `table` passée)
/// du nœud dans `adds` et `sets` de chaque calque, puis dans la base ; rendu trié. `keys_out` appelle `keys_of` avec la
/// table sortante (`V` = `Edge`) ; `keys_in` avec l'entrante (`V` = `Count`) : la fonction est générique sur la valeur,
/// elle ne lit que les clés (D57).
fn keys_of<V: Copy + Default>(&self, node_id: NodeId, table: &dyn Fn(&Memory, NodeId) -> Option<&crate::memory::Adj<V>>) -> Vec<Key> {
    todo!()
}

// dans impl View
/// À quoi ça sert : la table sortante telle que ce contexte la voit.
///
/// Exemple : guitare donne (corde, 12 403) et (micro, 1) ; luthier, à 0, est écarté.
///
/// Ce qu'elle fait : pour chaque clé de `keys_out`, le pli par `fold_out` ; garde la paire (clé, compte) si le compte
/// est positif, ou si la famille est celle des structures de la base (`self.families().structure`, lue une fois avant
/// la boucle) : une structure à 0 reste une structure ; un profil à 0 disparaît.
pub fn merged_out(&self, source_node_id: NodeId) -> Vec<(Key, Count)> {
    todo!()
}

// dans impl View
/// À quoi ça sert : la table entrante vue par le contexte, mais calculée côté source : le miroir `in` d'un calque n'est
/// jamais lu, la table sortante est la seule vérité.
///
/// Ce qu'elle fait : pour chaque clé de `keys_in` (dont le nœud est une source), le pli de l'arête inverse : `fold_out`
/// sur cette source, avec la même famille et le même rôle, et le nœud demandé comme cible ; même règle de conservation
/// que `merged_out`.
pub fn merged_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)> {
    todo!()
}

// dans impl View
/// À quoi ça sert : les lectures de l'étape 1 sur une vue (T8.1).
///
/// Ce qu'elle fait : `fold_out` de la clé (`self.families().stats`, rôle, cible) ; `merged_out` filtré sur la famille
/// comptée (lue une fois, hors de la fermeture du filtre) et la cible, sommé, rien s'il n'y a aucune arête.
pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}
pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl View
/// À quoi ça sert : l'ouvert, recréé s'il a été jeté.
///
/// Ce qu'elle fait : rend l'ouvert, en le créant s'il est absent.
fn open_mut(&mut self) -> &mut Layer {
    todo!()
}

// dans impl View
/// À quoi ça sert : dans un calque creux, `link` refuse un nœud absent ; on fait exister les trois nœuds avant
/// d'écrire.
///
/// Ce qu'elle fait : trois `touch`.
fn touch_edge(delta_memory: &mut Memory, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) {
    todo!()
}

// dans impl View
/// À quoi ça sert : écrire `+count` dans l'ouvert seulement ; la base et les gelés ne bougent jamais.
///
/// Exemple : après `accumulate` de (guitare, assoc, micro, 1) sur la vue, la vue lit 1 pour micro, et la base ne
/// connaît pas micro.
///
/// Ce qu'elle fait : lit d'abord `let stats_family = self.families().stats;` (après `open_mut`, la vue est empruntée en
/// mutable : on ne peut plus la relire) ; prend l'ouvert ; `touch_edge` dans ses `adds` ; `link` dans ses `adds` avec
/// `stats_family`. `replace` fait pareil dans les `sets` avec `set` (ce qui masque tout ce qui est en dessous).
/// `link_derived` fait pareil dans les `adds` avec `self.families().derived`.
pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl View
/// À quoi ça sert : le hash-consing à travers la pile : un composé né dans un calque est retrouvé.
///
/// Ce qu'elle fait : `find` dans les `adds` de chaque calque, du haut vers le bas ; sinon dans la base.
pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
    todo!()
}

// dans impl View
/// À quoi ça sert : la projection (D44) a besoin des têtes de chaque partie ; dans une vue, la tête peut vivre dans la
/// base et la partie dans un calque. On lit donc les chaînes dans toute la vue avant d'emprunter l'ouvert en mutable ;
/// sinon E0502.
///
/// Exemple : la partie (agent, `mouse{attribut: blue}`, id 70) donne (agent, 70) puis (agent, mouse).
///
/// Ce qu'elle fait : pour chaque (rôle, partie) : la partie elle-même, puis sa tête, puis la tête de sa tête, jusqu'à
/// un nœud sans tête ; chaque nœud avec le rôle.
fn head_chains(&self, parts: &[(NodeId, NodeId)]) -> Vec<(NodeId, NodeId)> {
    todo!()
}

// dans impl View
/// À quoi ça sert : `event` et `group` dans une vue : le rappel ou la création, dans l'ouvert.
///
/// Exemple : deux vues créent `eat{cat, mouse}` chacune dans son calque : deux ids ; la consolidation (pas 2) les
/// réunit. Ce qu'elle fait, si `find` trouve le composé : calcule les chaînes de têtes de ses parties (toute la vue) ;
/// prend l'ouvert ; y fait exister le composé, `kind` et la tête ; y écrit `+count` sur l'arête (`families.structure`,
/// kind, tête) ; puis, pour chaque (rôle, nœud) des chaînes, sauf la tête elle-même, y fait exister les trois nœuds et
/// écrit `+count` sur (`families.stats`, rôle, tête) depuis ce nœud : la projection. Les deux familles sont lues en tête
/// de la fonction, dans `let layout = self.base.layout();`. Rend (id, faux). S'il ne le trouve pas : demande
/// un id à l'`IdSpace` ; calcule les chaînes depuis les parties du squelette ; prend l'ouvert ; y fait exister le
/// composé, chaque partie et chaque rôle ; `insert_compound_raw` (la structure seule, sans projection) ; puis la même
/// projection qu'au rappel. Rend (id, vrai).
pub fn compound(&mut self, ids: &IdSpace, skeleton: Skeleton, count: Count) -> Result<(NodeId, bool), MemoryError> {
    todo!()
}

// dans impl View
/// À quoi ça sert : « nouvelle version » : l'ouvert devient un gelé, un ouvert neuf commence.
///
/// Ce qu'elle fait : sort l'ouvert de la vue (`take`) ; s'il n'est pas vide, le gèle et le pousse dans les gelés ; met
/// un calque neuf comme ouvert. `rewind`
///
/// À quoi ça sert : « oublie ce que je viens de faire » : jeter l'ouvert (T8.2 : la base n'a pas bougé).
///
/// Ce qu'elle fait : remplace l'ouvert par un calque neuf.
pub fn commit(&mut self) {
    todo!()
}
```
- **`Read for View`** — *À quoi ça sert* : `walk.rs` lit une vue comme une base (le trait de l'étape 5). Tout passe par le pli. *Ce que chaque méthode fait* : `layout`,
  celui de la base (D58 : le raisonneur y lit les familles) ; `links_typed`, `merged_out` filtré sur la famille comptée, rendu en (rôle, cible, compte) ; `closests`, le même algorithme que `Memory` mais avec `merged_out` pour les arêtes de la source et `merged_in` pour les
  candidats qui pointent vers la même cible avec le même rôle ; `motif_confidence`, celle de la base ; `head`, la clé (`families.structure`, kind) dans `merged_out` ; `parts`, `merged_out`
  dans `families.structure`, sans kind ; `compound_count`, le pli de (`families.structure`, kind, tête) ; `numeric`, la base, sinon le premier calque qui a la valeur ;
  `derived`, `merged_out` sur (`families.derived`, rôle) ; `occurrences`, `merged_in` sur (`families.structure`, rôle) ; chaque famille lue une fois par `self.families()`,
  avant la fermeture qui filtre ; `matching`, l'algorithme de l'étape 2 réécrit sur `merged_in`, avec `parts` pour les interdits.

**PIÈGE :** `Memory::sparse(layout)` pour un calque ; un `Vec<Node>` de 100 M pour 1 000 nœuds
touchés coûterait 6 Go (D52.1).

**Vert quand :** `t8_01` (le cas chiffré), `t8_02` (rembobiner ; la base n'a pas bougé),
`t8_03` (un `adds` au-dessus du `sets` → 5), `t8_04` (deux vues ne se voient pas), `t8_05`
(`closests` sur la vue : un voisin apporté par un calque compte), `t8_06` (`freeze` consomme),
`t8_07` en release.

---

## Pas 2 — `layer.rs` : la consolidation, hash-consing compris

- `consolidate(layout: Layout, layers: &[Arc<Layer>]) -> Result<Layer, MemoryError>` : rejouer du plus ancien au plus récent ; un `sets`
  **efface** dans le résultat les `adds` du dessous (`Adj::remove`). La disposition est donnée (celle de la base recouverte) : une liste vide
  n'en aurait pas, et il n'y a plus de `Layout` par défaut (D58).
- `consolidate_into_base(base: &Memory, layers: &[Arc<Layer>]) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError>`
  rend la base neuve et la table des composés fusionnés. Elle part d'une copie de la base, puis verse chaque calque : les composés d'abord, par id croissant, avec le
  hash-consing ; puis les autres arêtes, ids traduits. Le détail est dans la liste plus bas.
- `set_conflicts(layers: &[Arc<Layer>]) -> Vec<(NodeId, Key)>` : les arêtes écrasées par plus d'un calque.
- **La marge (D53, D57)** : `link_raw` / `set_raw` passent par `link` / `set`, qui entretiennent `margin` et `z_alpha` quand la famille écrite est `layout.families.stats` : rien à recalculer.
  `clone_all` recopie la marge et `z_alpha`. Dans un calque, `View::accumulate` fait `adds.link(…, families.stats, …)` : la marge du calque est un delta, jamais lue.
- Écritures « brutes » à ajouter dans `Memory` : `link_raw`, `set_raw`, `insert_compound_raw`
  (sans projection : les têtes peuvent vivre ailleurs), `bump_raw`, `clone_all`, `copy_columns_from`.

**Ce que chaque fonction réalise.** *Pourquoi des écritures « brutes »* : les fonctions normales (`insert_compound`, `bump`) projettent sur les têtes — mais dans un calque, la tête
d'une partie peut vivre dans la base : la projection y échouerait (`NENode`). Les versions `_raw` écrivent la structure **seule** ; la vue projette elle-même (`head_chains`).

```rust
// dans impl Memory
/// À quoi ça sert : rejouer une arête telle quelle, la famille étant dans la clé.
///
/// Ce qu'elle fait : `link` avec la famille, le rôle et le nœud extraits de la clé. `set_raw(&mut self, source_node_id:
/// NodeId, key: Key, count: Count)` fait pareil avec `set_count`. Toutes deux `pub(crate)`.
pub(crate) fn link_raw(&mut self, source_node_id: NodeId, key: Key, delta: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : poser un composé sans projection.
///
/// Ce qu'elle fait : la tête du squelette (refus `NENode` s'il n'en a pas) ; refus `NENode` si le composé n'existe pas,
/// `AlreadyCompound` s'il a déjà une tête ; `link` de l'arête (`self.layout.families.structure`, kind, tête) avec le compte, puis de chaque
/// partie avec 1 ; l'empreinte dans `skeletons`, ou dans `collisions` si elle est déjà prise.
pub(crate) fn insert_compound_raw(&mut self, compound_node_id: NodeId, skeleton: &Skeleton, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : `+count` sans projection.
///
/// Ce qu'elle fait : `link` de (`self.layout.families.structure`, kind, tête) seul.
pub(crate) fn bump_raw(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la base neuve de la nuit part d'une copie ; les lecteurs continuent sur l'ancienne (T8.10).
///
/// Ce qu'elle fait : une mémoire neuve de même forme (dense ou creuse) ; pour chaque nœud, le fait exister, puis
/// recopie chaque arête de sa table sortante et de sa table entrante (en faisant exister la cible avant, et en écrivant
/// l'arête telle quelle par `entry`, sans passer par `link` qui écrirait les miroirs deux fois) ; puis clone toutes les
/// colonnes.
pub fn clone_all(&self) -> Memory {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : après une fusion d'alias, les colonnes (nombres, dates, provenance…) doivent suivre les ids
/// survivants.
///
/// Exemple : 57 vu du jour 1000 au jour 1000, 56 du jour 2000 au jour 2000, 57 fusionné dans 56 : 56 vu du jour 1000 au
/// jour 2000.
///
/// Ce qu'elle fait : recopie chaque colonne en traduisant l'id : les nombres, insérés ; les dates, premier jour au
/// minimum et dernier au maximum ; la provenance, l'union bornée à huit ; la surface, la première gagne ; les traits,
/// histogrammes additionnés ; la confiance, insérée ; la table des motifs, clonée telle quelle.
pub(crate) fn copy_columns_from(&mut self, source: &Memory, translate: &dyn Fn(NodeId) -> NodeId) {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : plusieurs calques deviennent un seul calque équivalent (T8.8 : consolider donne la même lecture que
/// la vue).
///
/// Exemple : v1 puis v2 donnent un calque avec corde +3 en ajout et luthier = 0 en remplacement ; le luthier +2 a
/// disparu.
///
/// Ce qu'elle fait : un calque neuf, `Layer::new(layout)` ; pour chaque calque, du plus ancien au plus récent : rejoue ses `sets` dans les
/// `sets` du résultat, ses `adds` dans les `adds` du résultat ; puis, pour chaque arête de ses `sets`, retire du `adds`
/// du résultat cette arête et son miroir (un remplacement efface les ajouts du dessous).
pub fn consolidate(layout: Layout, layers: &[Arc<Layer>]) -> Result<Layer, MemoryError> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : recopier toutes les arêtes d'une mémoire dans une autre, en remplacement ou en ajout.
///
/// Ce qu'elle fait : pour chaque nœud source et chaque arête de sa table sortante : fait exister les trois nœuds dans
/// la cible, puis `set_raw` ou `link_raw`.
fn replay_into(source_memory: &Memory, target_memory: &mut Memory, as_set: bool) -> Result<(), MemoryError> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : la nuit côté données : les calques du jour versés dans une base neuve, avec le hash-consing : un
/// composé né dans deux calques (`eat{cat, mouse}` deux fois) devient un seul id, compte 2, occurrences réunies
/// (T8.14). Rend aussi la table des ids fusionnés.
///
/// Ce qu'elle fait : une copie de la base par `clone_all` ; une table `alias` d'id fusionné vers id survivant ; une
/// fonction `translate` qui rend l'alias d'un id, ou l'id. Puis, par calque, dans l'ordre :
///   1. Ses composés, par id croissant (les parties avant les contenants). Pour chacun, son compte dans le calque.
///      S'il est déjà un composé dans la base copiée, c'est un rappel : le calque ne porte qu'un delta sur `kind` ;
///      `bump_raw`. Sinon, son squelette traduit (chaque partie passée par `translate`, puis retrié) ; si `find` le
///      trouve dans la base copiée : l'inscrire dans `alias` vers l'existant (s'ils diffèrent) et `bump_raw` sur
///      l'existant ; sinon faire exister le composé, ses parties et ses rôles, et `insert_compound_raw`.
///   2. Ses autres arêtes d'ajout (tout sauf la famille des structures, `base.layout().families.structure`, lue une
///      fois avant la boucle) : source et cible traduites, sautée si elles deviennent
///      égales, les trois nœuds existants, `link_raw`.
///   3. Ses arêtes de remplacement : pareil avec `set_raw`.
pub fn consolidate_into_base(base: &Memory, layers: &[Arc<Layer>]) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : signaler les arêtes que deux contextes ont remplacées chacun de leur côté (D40.8 : le dernier
/// gagne, mais on le dit).
///
/// Exemple : `v_a.sets { guitare → corde = 5 }` et `v_b.sets { guitare → corde = 9 }` → `[(guitare, Key{1‖assoc,
/// corde})]` (1 : la famille comptée de la base).
///
/// Ce qu'elle fait : une table de (source, clé) vers un nombre d'écrivains, incrémenté pour chaque arête de chaque
/// `sets` ; rend les entrées à plus d'un, triées.
pub fn set_conflicts(layers: &[Arc<Layer>]) -> Vec<(NodeId, Key)> {
    todo!()
}
```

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
  `Symbols::redirect(alias)` côté façade. La base neuve est `Memory::new(memory.layout())`.
- `similaires(memory: &Memory, top: usize, use_pmi: bool) -> Layer` : 50 par notion, `a →≈→ b` (⌊1000·s⌋) dans
  la famille dérivée de la base (`families.derived`) ; `rayon::par_iter` sur les notions.
- **Les familles, dans la nuit (D58).** Chaque travail de la nuit commence par `let families = memory.layout().families;`
  et écrit `families.stats`, `families.structure`, `families.derived` : aucun numéro de famille dans `night.rs`.
- Façade : `compute_aliases(&mut self, threshold: f32) -> usize` (gardés pour le jour), `resolve(&self, node_id: NodeId) -> NodeId`,
  et **`night(&mut self) -> NightReport`**.
- Façade, pour les tests des vues : `into_memory(self) -> Memory` (consomme la façade, rend la base : `View::new(Arc::new(t.into_memory()))`) et
  `ids_clone(&self) -> IdSpace` (`IdSpace::starting_at(self.ids.allocated())` : un compteur qui continue au même point, pour `View::compound` et `night::schemas`).
  `Takalaya` gagne le champ `alias: FxHashMap<NodeId, NodeId>` (les alias du jour) et la struct `NightReport { aliases, similar_edges, schemas, exceptions, motifs }`.

**Ce que chaque fonction réalise :**

```rust
// fonction libre, hors de tout impl
/// À quoi ça sert : « à quel point `b` ressemble-t-il à `a` ? », entre 0 et 1 — le `closests` de l'étape 1, mais
/// normalisé (divisé par le score de `a` avec lui-même) et sur les PMI quand ils existent (le bruit des mots fréquents
/// s'efface).
///
/// Exemple : `auto` et `voiture` avec 12 voisins identiques de mêmes comptes → `similarity(auto)` contient `(voiture,
/// 1.0)`.
///
/// Ce qu'elle fait : prend la table sortante de la source (liste vide sinon). Une fonction locale `weight_of` donne le
/// poids d'une arête : son PMI si on travaille sur les PMI et qu'il est positif, sinon son compte. Un `self_score` à 0
/// et une table `scores` par candidat. Pour chaque arête `edge_sv` de la famille comptée (`families.stats`) de la source (sa cible est `v`)
/// : son poids `w_sv` (sautée s'il n'est pas positif) ; `self_score` gagne la moitié de `w_sv` (c'est ce que vaudrait
/// un candidat identique à la source sur cette arête) ; dans la table entrante de `v`, la tranche de même famille et
/// même rôle donne les candidats qui pointent aussi vers `v` ; pour chacun, sauf la source elle-même : son poids `w_cv`
/// est, sur les comptes, le compte de l'arête miroir ; sur les PMI, il faut relire l'arête côté candidat (le PMI est
/// écrit dans la table sortante, pas dans le miroir) ; sauté s'il n'est pas positif ; le score du candidat gagne
/// l'harmonique de `w_sv` et `w_cv`. À la fin, chaque score est divisé par `self_score` et plafonné à 1 ; la liste est
/// triée par score décroissant puis par id.
pub fn similarity(memory: &Memory, source_node_id: NodeId, use_pmi: bool) -> Vec<(NodeId, f32)> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : décider quelles notions sont la même chose (deux étiquettes, une notion : `auto`/`voiture`, une
/// faute de frappe) — sans les toucher encore : une table `b → a`.
///
/// Exemple : `alias(&memory, 0.9, true, &allowed)` → `{voiture → auto}` (le plus petit id survit) ; deux notions à 3
/// voisins identiques → rien (la garde des 10).
///
/// Ce qu'elle fait : une fonction locale `is_rich` dit si un nœud a au moins `ALIAS_MIN_PROFILE` arêtes de profil (la
/// garde D49). Les candidats sont les notions (pas les composés) riches. Pour chacune, sa liste `similarity`, calculée
/// en parallèle (`rayon`). Puis, pour chaque candidat `survivor` et chaque `(other, score aller)` de sa liste : on
/// saute si `other` a un id plus petit ou égal (chaque paire n'est regardée qu'une fois, dans le sens qui garde le plus
/// petit id), si le score aller est sous le seuil, si `allowed(survivor, other)` est faux, ou si `other` n'est pas
/// riche ; le score retour est celui de `survivor` dans la liste de `other` (0 s'il n'y est pas) ; s'il atteint le
/// seuil aussi, on inscrit `other` vers `survivor` dans la table, sans écraser une inscription précédente.
pub fn alias(memory: &Memory, threshold: f32, use_pmi: bool, allowed: &dyn Fn(NodeId, NodeId) -> bool) -> FxHashMap<NodeId, NodeId> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : appliquer la table : une base neuve où `voiture` n'existe plus, ses arêtes sommées sur `auto`, et
/// les composés qui en parlaient réempreints (`conduire{voiture}` et `conduire{auto}` deviennent un seul, compte 2).
///
/// Exemple : après, `weight_all_s("auto", "roue") == 20` (10 + 10). Rend aussi la table étendue aux composés fusionnés,
/// pour `Symbols::redirect`.
///
/// Ce qu'elle fait : une fonction locale `resolve` suit la chaîne d'alias jusqu'au survivant (avec une garde à 64 pas).
/// Une base neuve, vide ; une table `compound_alias` qui part d'une copie de la table d'alias ; tous les ids triés.
/// Puis :
///   1. Les notions (pas les composés) : la source résolue, qu'on fait exister ; chaque arête hors `families.structure` de sa
///      table sortante : la cible résolue, sautée si elle devient égale à la source (deux notions fusionnées qui se
///      pointaient), les nœuds existants, `link_raw` : les comptes des deux anciennes notions s'additionnent
///      naturellement.
///   2. Les composés, par id croissant : le squelette traduit (chaque partie passée par `compound_alias` puis
///      `resolve`, retrié) ; si `find` le trouve dans la base neuve, deux composés sont devenus égaux : inscrire l'alias
///      et `bump_raw` sur l'existant ; sinon faire exister le composé, ses parties et ses rôles, et `insert_compound_raw`
///      ; puis ses arêtes hors `families.structure`, avec pour source son alias s'il en a un, sinon lui.
///   3. Les colonnes, recopiées avec la traduction qui applique `compound_alias` puis `resolve`. Rend la base neuve et
///      `compound_alias`.
pub fn merge_aliases(memory: &Memory, alias: &FxHashMap<NodeId, NodeId>) -> Result<(Memory, FxHashMap<NodeId, NodeId>), MemoryError> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : matérialiser `≈` : pour chaque notion, ses 50 plus proches écrits comme arêtes DÉRIVÉES dans un
/// calque — `fill` (étape 5) les lit au lieu de recalculer `closests`.
///
/// Exemple : chat ≈ renard avec un compte de 820, c'est-à-dire 0,82 fois 1000.
///
/// Ce qu'elle fait : pour chaque notion (pas les composés), en parallèle, sa liste `similarity` coupée aux `top`
/// premiers ; puis, dans un calque neuf, pour chaque (similaire, score) : le compte est le score fois 1000, tronqué ;
/// sauté s'il est nul ; les trois nœuds existants dans les `adds` ; `link` avec la famille `families.derived` et le rôle `≈`.
pub fn similaires(memory: &Memory, top: usize, use_pmi: bool) -> Layer {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : après la fusion, les étiquettes doivent pointer sur le survivant : `"voiture"` dénote maintenant
/// `auto` — les deux noms restent, une seule notion.
///
/// Exemple : `labels["voiture"].denotes == [(voiture, 5)]` → `[(auto, 5)]` ; `of_notion[auto]` contient les deux
/// étiquettes.
///
/// Ce qu'elle fait : une fonction locale `resolve` comme dans `merge_aliases`. Pour chaque langue et chaque étiquette :
/// sa liste `denotes` est reconstruite, chaque notion remplacée par son survivant, les comptes de deux notions devenues
/// la même additionnés, puis retriée. Puis `of_notion` est reconstruit : chaque liste passe sous le survivant de sa
/// notion ; quand deux notions fusionnent, leurs listes d'étiquettes sont réunies sans doublon.
pub fn redirect(&mut self, alias: &FxHashMap<NodeId, NodeId>) {
    todo!()
}

/// À quoi ça sert : le jour, avant la fusion physique, une lecture demande « quel est le vrai id de celui-ci ? ».
///
/// Exemple : `resolve(voiture) == auto` après `compute_aliases`.
///
/// Ce qu'elle fait : suit la table `alias` de la façade (celle du jour) jusqu'au survivant, avec une garde à 64 pas.
pub fn resolve(&self, node_id: NodeId) -> NodeId {
    todo!()
}

/// À quoi ça sert : calculer la table et la garder pour la journée (la fusion attend la nuit) ; seule la façade voit
/// les étiquettes, donc c'est elle qui exige la même langue.
///
/// Ce qu'elle fait : une fermeture `allowed` qui accepte deux notions si la première a une langue (`lang_of`) et que la
/// seconde a la même ; appelle `night::alias` sur la base avec le seuil, sur les PMI, et cette fermeture ; verse le
/// résultat dans la table `alias` de la façade ; rend le nombre d'alias trouvés.
pub fn compute_aliases(&mut self, threshold: f32) -> usize {
    todo!()
}

/// À quoi ça sert : verser un calque dérivé dans la base — la nuit écrit des calques comme le jour, puis les consolide.
///
/// Ce qu'elle fait : gèle le calque, le consolide dans la base par `consolidate_into_base`, et remplace la base par le
/// résultat.
fn apply_layer(&mut self, layer: layer::Layer) {
    todo!()
}
```

**Vert quand :** `t8_18` (`auto`/`voiture` à **12 voisins identiques** → un alias ;
`resolve(voiture) == auto` le jour ; après `night()` : une notion, `weight_all_s("auto","roue") ==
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
  sinon neuf dans le calque, par `ids`), `confidence`, `S →instance→ c` (8 max, `families.derived`).
- `exceptions(memory: &Memory, schemas: &Layer, stats: &[SchemaStats], coverage_min: f32, pmi_min: f32) -> Layer` : les composés **niés** de
  même tête dont une partie descend de la classe → `x →exception→ S` (`families.derived`).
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

```rust
// fonction libre, hors de tout impl
/// À quoi ça sert : le produit des chaînes : pour un composé à deux parties dont les chaînes font 3 et 2, les 6 façons
/// de choisir un niveau par partie.
///
/// Exemple : les longueurs 3 et 2 donnent [0,0], [0,1], [1,0], [1,1], [2,0], [2,1].
///
/// Ce qu'elle fait : part d'une seule combinaison vide ; pour chaque longueur de chaîne, chaque combinaison existante
/// est prolongée d'un indice pour chaque niveau possible ; après chaque chaîne, la liste est tronquée à 256 (quatre
/// parties à quatre niveaux feraient déjà 256).
fn combinations(chain_lengths: &[usize]) -> Vec<Vec<usize>> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : l'abstraction : de 12 phrases `manger{chat, souris}`, `manger{renard, mulot}`… déduire le schéma
/// `manger{carnivore, rongeur}` (un composé comme un autre, avec une confiance = sa couverture) et le relier à ses
/// instances en preuve (T8.15 : support 12, couverture 1,0, niveau 2, 8 instances ; aucun schéma sur le bruit).
///
/// Ce qu'elle fait : les têtes candidates sont les notions qui ont au moins une occurrence au rôle `kind` (des verbes
/// ou des noms qui ont des composés). Pour chaque tête, en parallèle : une table `candidates` de squelette généralisé
/// vers un candidat (squelette, numérateur, support, niveau, instances), et une table `denominators` de (rôle, classe)
/// vers un total de comptes. Pour chaque instance de la tête (chaque composé dont elle est la tête), si elle a de 1 à 4
/// parties : son compte ; la chaîne d'ancêtres de chaque partie (`chain`) ; chaque ancêtre de chaque chaîne ajoute le
/// compte de l'instance au dénominateur de (son rôle, lui) : c'est « combien de fois a-t-on vu un carnivore comme agent
/// de manger, quoi qu'il mange » ; puis chaque combinaison de niveaux, sauf celle qui garde toutes les parties au
/// niveau 0 (ce serait l'instance elle-même) : les parties généralisées, le niveau total, le squelette canonique ; le
/// candidat de ce squelette (créé s'il manque) gagne le compte au numérateur, 1 au support, et l'instance dans sa
/// liste. Puis, hors parallèle, pour chaque candidat dont le support atteint `support_min` : le plus petit dénominateur
/// parmi ses parties (au moins 1) ; la couverture est le numérateur divisé par ce dénominateur (« de toutes les fois où
/// un carnivore a été agent de manger, quelle part mangeait un rongeur ? ») ; le schéma est un composé : celui de la
/// base s'il y existe déjà (une phrase générique lue), sinon un id neuf de l'`IdSpace`, existant dans le calque avec
/// ses parties et ses rôles, posé par `insert_compound_raw` avec le numérateur comme compte ; sa confiance dans le
/// calque est la couverture ; ses huit instances les plus comptées reçoivent une arête DÉRIVÉ `instance` depuis le
/// schéma ; et une `SchemaStats` est ajoutée au rapport.
pub fn schemas(memory: &Memory, ids: &IdSpace, support_min: usize, pmi_min: f32) -> (Layer, Vec<SchemaStats>) {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : « les oiseaux volent » (schéma, couverture ≥ 0,5) + « le pingouin ne vole pas » (un nié) →
/// `pingouin →exception→ S` : `fill` coupera la montée pour le pingouin.
///
/// Ce qu'elle fait : les composés niés sont ceux qui ont la partie (polarité, non). Pour chaque schéma dont la
/// couverture atteint le seuil : son squelette (dans le calque des schémas, sinon dans la base), sa tête, ses parties.
/// Pour chaque nié qui a la même tête : le schéma s'applique si chacune de ses parties (rôle, classe) est atteinte par
/// une partie du nié de même rôle, soit égale à la classe, soit dont la chaîne d'ancêtres contient la classe à un
/// niveau strictement positif ; dans ce second cas, on retient cette partie du nié comme « le cas particulier » (le
/// pingouin). Si toutes les parties passent et qu'on a un cas particulier : une arête DÉRIVÉ `exception` du cas
/// particulier vers le schéma, avec le compte du nié, dans le calque.
pub fn exceptions(memory: &Memory, schemas: &Layer, stats: &[SchemaStats], coverage_min: f32, pmi_min: f32) -> Layer {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : parmi les composés trouvés, la partie au rôle masqué qui revient le plus, pondérée par les comptes.
///
/// Ce qu'elle fait : pour chaque composé trouvé, sa partie au rôle masqué reçoit le compte du composé dans une table de
/// votes ; rend la partie la plus votée, ou rien.
fn best_vote(memory: &Memory, hits: &[NodeId], masked_role_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : mesurer la fiabilité de chaque façon de raisonner (les motifs de `fill`) par prédiction masquée :
/// cacher une partie d'une phrase connue, la re-deviner, compter les réussites. La confiance obtenue pondère ensuite
/// les chemins de `fill`.
///
/// Exemple : T8.17 : le motif lecture/patient pour `manger` → ≥ 12 tentatives, précision ≥ 0,6.
///
/// Ce qu'elle fait : les composés testés sont les premiers `sample` composés de premier plan lus au moins deux fois.
/// Une table `attempts` de (motif, tête) vers (réussites, tentatives). Une fonction locale `same_class` dit si deux
/// nœuds sont égaux ou ont un parent `is_a` commun. Pour chaque composé et chaque partie à masquer (son rôle, sa vraie
/// valeur) : les autres parties deviennent des contraintes de la famille `families.structure`. Motif lecture : `matching` avec la tête et ces
/// contraintes, en excluant le composé lui-même ; `best_vote` sur les résultats pour le rôle masqué ; une tentative de
/// plus pour (kind, rôle masqué, tête), une réussite si le vote est de la même classe que la vraie valeur. Motif ≈ : on
/// prend une autre partie et son premier `≈` dérivé (s'il n'y en a pas, on passe) ; on remplace cette partie par le
/// similaire dans les contraintes ; `matching`, `best_vote`, et une tentative pour (≈, rôle masqué, tête). Rend, pour
/// chaque clé, la confiance (réussites divisées par tentatives, 1,0 si aucune tentative) et le nombre de tentatives.
pub fn motifs(memory: &Memory, sample: usize) -> Vec<((Vec<NodeId>, NodeId), f32, usize)> {
    todo!()
}

/// À quoi ça sert : la nuit entière, dans l'ordre, et son rapport (`NightReport { aliases, similar_edges, schemas,
/// exceptions, motifs }`). Ce qu'elle fait, dans l'ordre : un rapport vide. Si la table d'alias du jour est vide, la
/// calcule au seuil 0,9. S'il y a des alias : `merge_aliases` sur la base, la base remplacée par le résultat,
/// `Symbols::redirect` avec la table étendue aux composés, le nombre d'alias dans le rapport, la table du jour vidée.
/// Puis `global_pmi_update`. Puis le calque des similaires (50 par notion, sur les PMI) ; le nombre d'arêtes de ses
/// `adds` dans le rapport (`edge_count` compte les sortantes : pas de division par deux) ; versé dans la base. Puis les
/// schémas (support minimal 3, seuil de PMI 1,0) : leur nombre dans le rapport. Puis les exceptions (couverture
/// minimale 0,5), calculées avant de verser les schémas (elles lisent le calque des schémas) ; leur nombre dans le
/// rapport ; puis les deux calques versés. Enfin les motifs sur 1 000 composés : chaque (motif, tête) qui a eu au moins
/// une tentative est posé dans la table des motifs avec sa confiance, et compté dans le rapport.
pub fn night(&mut self) -> NightReport {
    todo!()
}
```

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
  (une recherche binaire dans le tableau archivé ; chaque entier archivé se relit par `to_native` ; un tuple archivé est un `ArchivedTuple2` dont on lit les champs `.0` et `.1`,
  sans motif), `weight_all`, `links_all`, `compound_count`, `name(&self, node_id: NodeId) -> Option<&str>` (par la table `of_notion` archivée : l'étiquette dans la langue des textes, sinon la première — la règle de la façade, D55),
  **`id(&self, text: &str) -> Option<NodeId>`** (par le `by_string` archivé de la langue des textes, dont le numéro est le champ `lang` archivé, consulté avec `get_with`, puis la première notion de `denotes`) : les lectures par nom
  sans reconstruire `Symbols`. Le détail de chacune est dans la liste plus bas.
- `Takalaya::open_or_rebuild(path: &Path) -> Result<ArchivedView, TakalayaError>` : le cache, sinon `load` + `save`.

**Ce que chaque fonction réalise :**

- **`ArchivedView { _mapping: memmap2::Mmap, root_ptr: *const ArchivedTakalaya }`** — *sert à* : lire une base **sans la charger** : le fichier est mappé en mémoire, rkyv lit
  les octets en place (D17). *Exemple* : 100 000 événements : `load` = 40 ms et 60 Mo de RAM ; `ArchivedView::open` < 1 ms, la RAM est le cache du système.
  Le pointeur vit tant que la map vit : ils sont dans la même struct.
```rust
// dans impl ArchivedView
/// À quoi ça sert : ouvrir.
///
/// Ce qu'elle fait : ouvre le fichier ; le mappe en mémoire (`Mmap::map`, un bloc `unsafe` : le fichier ne doit pas
/// être modifié pendant qu'on le lit). Deux gardes, sinon `Corrupt` : la map doit être au moins aussi longue que la
/// racine archivée (sinon `access_unchecked` panique au lieu d'échouer), et son adresse doit être un multiple de 16.
/// Puis la racine : par `rkyv::access`, qui valide tout, si le fichier fait au plus 64 Mio ; par `access_unchecked`,
/// sans validation, au-delà (la validation coûte 0,3 ms par Mo). Piège de syntaxe : on lie d'abord la référence dans
/// une variable typée, puis on la convertit en pointeur brut ; écrire la conversion directement sur le bloc `unsafe` ne
/// se parse pas.
pub fn open(path: &Path) -> Result<ArchivedView, TakalayaError> {
    todo!()
}

// dans impl ArchivedView
/// À quoi ça sert : la validation complète, à la demande : une fois après un `save`, pas à chaque ouverture.
///
/// Ce qu'elle fait : lit tout le fichier dans un tampon aligné, appelle `rkyv::access` (la vérification complète des
/// octets), rend rien de plus.
pub fn check(path: &Path) -> Result<(), TakalayaError> {
    todo!()
}
```
- `root(&self) -> &ArchivedTakalaya` (privée) — déréférence le pointeur brut (`unsafe`) ; `memory()` rend le champ `memory` de la racine.
- `families(&self) -> Families` (privée, D58) — *À quoi ça sert* : les familles de la base archivée, lues dans le fichier. *Exemple* : une base sauvée avec
  `stats: 1` rend `stats: 1`. *Ce qu'elle fait* : lit `self.memory().layout.families` et recopie ses quatre champs dans un `Families` : un `u8` archivé est
  un `u8`, il n'y a rien à convertir.
- `node_out(&self, node_id) -> Option<&ArchivedAdj<Edge>>` (privée) — *Ce qu'elle fait* : rien pour l'id 0 ; dans un magasin archivé dense, la case à cet index ; dans un creux, l'entrée de
  la table archivée (la clé doit être convertie en `u32_le`, l'entier archivé) ; rend la table sortante du nœud.
- `get(&self, node_id, key: Key) -> Option<Count>` (privée) — *Ce qu'elle fait* : dans un `Small` archivé, une recherche binaire qui compare, pour chaque entrée, la paire
  (`famrole`, `node`) reconvertie en natif avec la clé cherchée ; le compte de l'entrée trouvée, reconverti ; dans un `Large` archivé, un parcours (l'arbre archivé n'a pas de
  recherche). rkyv archive un tuple en `ArchivedTuple2` : ses champs sont `.0` et `.1`, on ne peut pas le déstructurer par un motif.
- `iter(&self, adjacency: &ArchivedAdj<Edge>) -> Box<dyn Iterator<Item = (Key, Count)>>` (privée) — *Ce qu'elle fait* : chaque entrée archivée reconvertie en une `Key` native et un compte natif.
- `weight` — `get` avec la clé (`self.families().stats`, rôle, cible). `weight_all` — parcourt la table sortante, somme les arêtes de la famille comptée vers
  cette cible, rien s'il n'y en a aucune. `links_all` — les sommes par cible, dans la famille comptée. `compound_count` — le compte de l'entrée
  (`families.structure`, kind). Chaque fois, la famille est lue une fois, avant le parcours.
```rust
// dans impl ArchivedView
/// À quoi ça sert : les lectures par nom dans l'archive, sans reconstruire `Symbols` (T8.12 : identiques à la base
/// vivante).
///
/// Ce qu'elle fait : `name` lit le numéro de la langue des textes dans le champ `lang` de la racine archivée
/// (reconverti par `to_native`) ; prend la liste `of_notion` archivée de la notion (rien si elle manque) ; y cherche la
/// première paire dont la langue (`.0`, reconvertie) est ce numéro, sinon prend la première paire (un rôle n'a qu'une
/// étiquette, dans le vocabulaire) ; rend le texte de l'étiquette `.1` dans la langue `.0` archivée. `id` prend la
/// langue archivée à l'index `lang` (rien si elle manque), cherche la chaîne dans son `by_string` archivé par
/// `get_with` (une table archivée ne se consulte pas avec `get` : il faut lui donner la clé et une fonction de
/// comparaison entre la clé cherchée et une clé archivée), puis rend la première notion de la liste `denotes` de cette
/// étiquette.
pub fn name(&self, node_id: NodeId) -> Option<&str> {
    todo!()
}
pub fn id(&self, text: &str) -> Option<NodeId> {
    todo!()
}
```
- Il n'y a pas de `weight_by_name` (D56) : on résout par `id`, puis on lit par ids, `weight_all(view.id("a")?, view.id("b")?)`.
- `open_or_rebuild` — *Ce qu'elle fait* : essaie `ArchivedView::open` ; si ça échoue, charge le canonique par `load`, le réécrit par `save`, et rouvre.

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

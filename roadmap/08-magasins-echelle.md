# ÉTAPE 8 — Les calques, la nuit, l'échelle

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`cours/reference/
> layer.rs.txt`, `night.rs.txt`, `archive.rs.txt` ; `code/tests/layers.rs`
> 11/11 + T8.7, `night.rs` 4/4 + T8.19, `archived.rs` 5/5 + T8.23). D39/D40, D49, D50, D52, D60.

**Objectif :** la mémoire courte comme **piles de deltas** sur une base gelée (les calques) ;
la **nuit** — consolidation, alias, PMI, similaires, schémas, exceptions, motifs — comme des
calques dérivés jetables ; l'**échelle** par la forme archivée (mmap). La thèse en
miniature : *on ouvre un calque, on l'édite, on le jette : la base n'a jamais bougé ; la
nuit, les schémas apparaissent, avec leurs preuves.*

> **Étape 11 (V3, 27 octobre 2026).** Le mot « calque » de ce fichier désigne désormais une **version** (ce qui change) ; un
> **calque** est ce qui contient (un nœud de la base, `roadmap/11-calques-imbriques.md`). Le `Layer` de ce fichier est inchangé ; la
> lecture de `View` est le `Fold` de l'étape 11 (le même pli, sur une base empruntée), et la façade pose des versions sur un calque.

**Le contrat, c'est les tests** : `layers.rs` (T8.1–T8.11, T8.14), `night.rs` (T8.15–T8.19),
`archived.rs` (T8.12–T8.13).

> **Codée et verte le 25 octobre 2026** (`layers` 11/11 + T8.7, `night` 4/4 + T8.19, `archived` 2/2, `cargo clippy` 0). Le pont
> Python expose `night`, `compute_aliases` et `resolve`. **Le code de `Memory` ne bouge pas** : on l'enveloppe, on le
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
pub struct Layer { pub adds: Memory, pub sets: Memory }              // les ajouts, et les remplacements qui masquent le dessous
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
    fn keys_out(&self, node_id: NodeId) -> Vec<Key>;
    fn keys_in(&self, node_id: NodeId) -> Vec<Key>;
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
    pub fn commit(&mut self);
    pub fn rewind(&mut self);
}
impl Read for View { /* les méthodes du trait de l'étape 5, par le pli — plus `layout` (D58) */ }
```

Chaque fonction est expliquée une par une dans la liste qui suit.

**Ce que chaque fonction réalise.** L'exemple est celui de SPEC 5.11.3 ci-dessus : base `guitare →assoc→ corde 12 400` ; `v1` gelé `adds { corde +3, luthier +2 }` ; `v2` gelé
`sets { luthier = 0 }` ; `v3` ouvert `adds { micro +1 }`.

```rust
// dans impl Layer
/// new — À quoi ça sert : un calque vide : deux mémoires creuses (D52.1 : un tableau dense de 100 millions de cases pour 3
/// nœuds touchés coûterait 6 Go).
///
/// Exemple : `Layer::new(base.layout())` : `adds` et `sets` vides, de la disposition de la base (mêmes familles, D58).
///
/// Ce qu'elle fait : rend `Layer { adds: Memory::sparse(layout), sets: Memory::sparse(layout) }` : l'une pour les ajouts,
/// l'autre pour les remplacements.
pub fn new(layout: Layout) -> Layer {
    todo!()
}

// dans impl Layer
/// layout — À quoi ça sert : la disposition du calque, celle de la base qu'il recouvre.
///
/// Exemple : `Layer::new(l).layout()` rend `l`.
///
/// Ce qu'elle fait : rend `self.adds.layout()`.
pub fn layout(&self) -> Layout {
    todo!()
}

// dans impl Layer
/// is_empty — À quoi ça sert : « ce calque a-t-il reçu une écriture ? » : `commit` ne gèle pas un calque vide.
///
/// Exemple : un calque neuf rend vrai ; après un `accumulate` sur la vue, faux.
///
/// Ce qu'elle fait : vrai si `self.adds.edge_count()` et `self.sets.edge_count()` valent 0.
pub fn is_empty(&self) -> bool {
    todo!()
}

// fonction libre, hors de tout impl
/// freeze — À quoi ça sert : geler. Après, personne ne peut écrire : c'est le type qui l'interdit, un `Arc<Layer>` ne
/// donne jamais de référence mutable.
///
/// Exemple : `let gelé = freeze(calque);` ; `calque` n'est plus utilisable (il a été déplacé), `gelé.adds.link(…)` ne compile
/// pas (T8.6, un doc-test `compile_fail`).
///
/// Ce qu'elle fait : rend `Arc::new(layer)`.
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
/// new — À quoi ça sert : la vue d'un contexte : la base partagée, aucun calque gelé, un calque ouvert vide.
///
/// Exemple : `View::new(Arc::new(t.into_memory()))` : `frozen` vide, `open` = un calque vide de la disposition de la base.
///
/// Ce qu'elle fait : `let open = Some(Layer::new(base.layout()));` puis rend `View { base, frozen: Vec::new(), open }`.
pub fn new(base: Arc<Memory>) -> View {
    todo!()
}

// dans impl View
/// layers_top_down — À quoi ça sert : l'ordre de lecture, du plus récent au plus ancien.
///
/// Exemple : sur l'exemple, `[v3, v2, v1]`.
///
/// Ce qu'elle fait : l'ouvert s'il existe, puis les gelés parcourus à l'envers.
fn layers_top_down(&self) -> Vec<&Layer> {
    todo!()
}

// dans impl View
/// fold_out — À quoi ça sert : le pli : la valeur d'une arête telle que ce contexte la voit, à travers toute la pile.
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
/// keys_of — À quoi ça sert : « quelles arêtes existent pour ce nœud, quelque part dans la pile ? » : l'union des clés,
/// avant de les plier une à une.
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
/// keys_out — À quoi ça sert : les clés sortantes d'un nœud, dans toute la pile.
///
/// Exemple : `keys_out(guitare)` rend les clés vers corde, luthier et micro.
///
/// Ce qu'elle fait : rend `self.keys_of(node_id, &|memory, node_id| memory.out(node_id))`.
fn keys_out(&self, node_id: NodeId) -> Vec<Key> {
    todo!()
}

// dans impl View
/// keys_in — À quoi ça sert : les clés entrantes d'un nœud, dans toute la pile.
///
/// Exemple : `keys_in(corde)` rend la clé (1, assoc, guitare).
///
/// Ce qu'elle fait : rend `self.keys_of(node_id, &|memory, node_id| memory.r#in(node_id))`.
fn keys_in(&self, node_id: NodeId) -> Vec<Key> {
    todo!()
}

// dans impl View
/// merged_out — À quoi ça sert : la table sortante telle que ce contexte la voit.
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
/// merged_in — À quoi ça sert : la table entrante vue par le contexte, mais calculée côté source : le miroir `in` d'un
/// calque n'est jamais lu, la table sortante est la seule vérité.
///
/// Exemple : `merged_in(corde)` rend ((1, assoc, guitare), 12 403) : le compte vient du pli de l'arête guitare →assoc→ corde.
///
/// Ce qu'elle fait : pour chaque clé de `keys_in` (dont le nœud est une source), le pli de l'arête inverse : `fold_out`
/// sur cette source, avec la même famille et le même rôle, et le nœud demandé comme cible ; même règle de conservation
/// que `merged_out`.
pub fn merged_in(&self, target_node_id: NodeId) -> Vec<(Key, Count)> {
    todo!()
}

// dans impl View
/// weight — À quoi ça sert : le compte d'un lien, tel que ce contexte le voit (T8.1).
///
/// Exemple : `weight(guitare, assoc, corde)` rend `Some(12 403)` ; `weight(guitare, assoc, luthier)` rend `Some(0)`.
///
/// Ce qu'elle fait : rend `self.fold_out(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))`.
pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl View
/// weight_all — À quoi ça sert : le compte d'un lien, tous rôles additionnés, tel que ce contexte le voit.
///
/// Exemple : `weight_all(guitare, corde)` rend `Some(12 403)` ; `weight_all(guitare, piano)` rend rien.
///
/// Ce qu'elle fait : `let stats_family = self.families().stats;` (lue une fois, hors de la fermeture du filtre) ; prend
/// `merged_out(source)`, garde les clés de cette famille dont la cible est demandée ; rien s'il n'y en a aucune, sinon la
/// somme des comptes.
pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl View
/// open_mut — À quoi ça sert : l'ouvert, recréé s'il a été jeté.
///
/// Exemple : après `self.open = None`, `open_mut()` rend un calque neuf et le garde comme ouvert.
///
/// Ce qu'elle fait : `let layout = self.base.layout();` puis rend `self.open.get_or_insert_with(|| Layer::new(layout))`.
fn open_mut(&mut self) -> &mut Layer {
    todo!()
}

// dans impl View
/// touch_edge — À quoi ça sert : dans un calque creux, `link` refuse un nœud absent ; on fait exister les trois nœuds
/// avant d'écrire.
///
/// Exemple : `touch_edge(&mut ouvert.adds, guitare, assoc, micro)` : les trois existent dans `adds`, même si `adds` était vide.
///
/// Ce qu'elle fait : `touch` de la source, du rôle et de la cible.
fn touch_edge(delta_memory: &mut Memory, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) {
    todo!()
}

// dans impl View
/// accumulate — À quoi ça sert : écrire `+count` dans l'ouvert seulement ; la base et les gelés ne bougent jamais.
///
/// Exemple : après `accumulate(guitare, assoc, micro, 1)` sur la vue, la vue lit 1 pour micro, et la base ne connaît pas
/// micro.
///
/// Ce qu'elle fait : 1. `let stats_family = self.families().stats;` (après `open_mut`, la vue est empruntée en mutable : on
/// ne peut plus la relire) ; 2. `let open_layer = self.open_mut();` ; 3. `touch_edge` dans `open_layer.adds` ; 4. rend
/// `open_layer.adds.link(source_node_id, stats_family, role_node_id, target_node_id, count)`.
pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl View
/// replace — À quoi ça sert : poser un compte exact dans l'ouvert ; il masque tout ce qui est en dessous.
///
/// Exemple : après `replace(guitare, assoc, luthier, 0)`, la vue lit 0, même si v1 ajoutait 2 et la base 0.
///
/// Ce qu'elle fait : comme `accumulate`, dans `open_layer.sets`, avec `set` au lieu de `link`.
pub fn replace(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl View
/// link_derived — À quoi ça sert : une arête dérivée dans l'ouvert (un ≈ calculé dans ce contexte).
///
/// Exemple : `link_derived(chat, SIMILAIRE, renard, 820)` : `derived(chat, SIMILAIRE)` lu sur la vue contient `(renard, 820)`.
///
/// Ce qu'elle fait : comme `accumulate`, dans `open_layer.adds`, avec la famille `self.families().derived` (lue avant).
pub fn link_derived(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl View
/// find — À quoi ça sert : le hash-consing à travers la pile : un composé né dans un calque est retrouvé.
///
/// Exemple : `eat{cat, mouse}` créé dans l'ouvert (id 90) : `find(&son squelette)` rend `Some(90)` ; un squelette inconnu,
/// rien.
///
/// Ce qu'elle fait : `find` dans les `adds` de chaque calque, du haut vers le bas ; le premier trouvé gagne ; sinon
/// `self.base.find(skeleton)`.
pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
    todo!()
}

// dans impl View
/// head_chains — À quoi ça sert : la projection (D44) a besoin des têtes de chaque partie ; dans une vue, la tête peut vivre dans la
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
/// compound — À quoi ça sert : `event` et `group` dans une vue : le rappel ou la création, dans l'ouvert.
///
/// Exemple : deux vues créent `eat{cat, mouse}` chacune dans son calque : deux ids ; la consolidation (pas 2) les
/// réunit.
///
/// Ce qu'elle fait, si `find` trouve le composé : calcule les chaînes de têtes de ses parties (toute la vue) ;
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
/// commit — À quoi ça sert : « nouvelle version » : l'ouvert devient un gelé, un ouvert neuf commence.
///
/// Exemple : après `accumulate(…)` puis `commit()`, `frozen` a un calque de plus et l'ouvert est vide ; `commit()` sur un ouvert
/// vide ne gèle rien.
///
/// Ce qu'elle fait : sort l'ouvert de la vue (`take`) ; s'il n'est pas vide, le gèle et le pousse dans `frozen` ; met un calque
/// neuf, `Layer::new(self.base.layout())`, comme ouvert.
pub fn commit(&mut self) {
    todo!()
}

// dans impl View
/// rewind — À quoi ça sert : « oublie ce que je viens de faire » : jeter l'ouvert (T8.2 : la base n'a pas bougé).
///
/// Exemple : `accumulate(guitare, assoc, micro, 1)` puis `rewind()` : la vue ne connaît plus micro.
///
/// Ce qu'elle fait : remplace l'ouvert par `Some(Layer::new(self.base.layout()))`.
pub fn rewind(&mut self) {
    todo!()
}
```
**`impl Read for View`** — `walk.rs` lit une vue comme une base (le trait de l'étape 5). Tout passe par le pli. À quoi sert chaque méthode
et son exemple sur une base : le trait, roadmap 05 pas 1 ; ici, ce que chacune fait sur une vue. Chaque famille est lue une fois par
`self.families()`, avant la fermeture qui filtre.

```rust
impl Read for View {
    /// layout — Ce qu'elle fait : rend `self.base.layout()` (D58 : le raisonneur y lit les familles). Exemple : celle de la base.
    /// À quoi ça sert : le trait.
    fn layout(&self) -> Layout { todo!() }
    /// links_typed — Ce qu'elle fait : `merged_out(source)` filtré sur la famille comptée, rendu en (rôle, cible, compte).
    /// Exemple : sur l'exemple, `(assoc, corde, 12 403)` et `(assoc, micro, 1)`. À quoi ça sert : le trait.
    fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)> { todo!() }
    /// closests — Ce qu'elle fait : le même algorithme que `Memory::closests` (roadmap 02 §3.3), avec `merged_out` pour les arêtes
    /// de la source et `merged_in` pour les candidats qui pointent vers la même cible avec le même rôle.
    /// Exemple : T8.5 : un voisin apporté par un calque compte. À quoi ça sert : le trait.
    fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> { todo!() }
    /// motif_confidence — Ce qu'elle fait : celle de la base, `self.base.motif_confidence(…)`. Exemple : 1,0 par défaut. À quoi ça sert : le trait.
    fn motif_confidence(&self, role_node_ids: &[NodeId], head_node_id: Option<NodeId>) -> f32 { todo!() }
    /// head — Ce qu'elle fait : la cible de la clé (`families.structure`, kind) dans `merged_out`. Exemple : `head(90)` rend eat.
    /// À quoi ça sert : le trait.
    fn head(&self, compound_node_id: NodeId) -> Option<NodeId> { todo!() }
    /// parts — Ce qu'elle fait : les clés de `merged_out` dans `families.structure`, sauf `kind`, en (rôle, partie).
    /// Exemple : `parts(90)` rend `[(agent, cat), (patient, mouse)]`. À quoi ça sert : le trait.
    fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> { todo!() }
    /// compound_count — Ce qu'elle fait : le pli de (`families.structure`, kind, tête). Exemple : 1 après une création. À quoi ça sert : le trait.
    fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> { todo!() }
    /// numeric — Ce qu'elle fait : la valeur dans la base, sinon dans les `adds` du premier calque (du haut) qui l'a.
    /// Exemple : `Some(20.0)`. À quoi ça sert : le trait.
    fn numeric(&self, node_id: NodeId) -> Option<f64> { todo!() }
    /// derived — Ce qu'elle fait : `merged_out` sur la tranche (`families.derived`, rôle), en (cible, compte).
    /// Exemple : `[(renard, 820)]`. À quoi ça sert : le trait.
    fn derived(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> { todo!() }
    /// occurrences — Ce qu'elle fait : `merged_in` de la partie, sur la tranche (`families.structure`, rôle), en ids.
    /// Exemple : `occurrences(cat, agent)` rend `[90]`. À quoi ça sert : le trait.
    fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> { todo!() }
    /// matching — Ce qu'elle fait : l'algorithme de l'étape 2 (roadmap 02 §8.2) réécrit sur `merged_in` ; les interdits par
    /// `parts`. Exemple : `matching(&[(0, kind, eat)], &[])` rend `[90]`. À quoi ça sert : le trait.
    fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> { todo!() }
}
```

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
/// link_raw — À quoi ça sert : rejouer une arête telle quelle, la famille étant dans la clé (le rejeu d'un calque ne sait
/// pas à quelle fonction appartient chaque famille, et n'a pas à le savoir).
///
/// Exemple : `link_raw(guitare, Key::new(1, assoc, corde), 3)` fait la même chose que `link(guitare, 1, assoc, corde, 3)`.
///
/// Ce qu'elle fait : rend `self.link(source_node_id, key.family(), key.role(), key.node, delta)`.
pub(crate) fn link_raw(&mut self, source_node_id: NodeId, key: Key, delta: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// set_raw — À quoi ça sert : la même chose pour un remplacement.
///
/// Exemple : `set_raw(guitare, Key::new(1, assoc, luthier), 0)` pose le compte 0.
///
/// Ce qu'elle fait : rend `self.set(source_node_id, key.family(), key.role(), key.node, count)`.
pub(crate) fn set_raw(&mut self, source_node_id: NodeId, key: Key, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// insert_compound_raw — À quoi ça sert : poser un composé sans projection.
///
/// Exemple : dans un calque, `insert_compound_raw(90, &squelette de eat{cat, mouse}, 1)` écrit la tête et les deux parties de
/// 90, mais pas `cat →agent→ eat` : la vue écrit elle-même la projection (`head_chains`), parce que la tête d'une partie peut
/// vivre dans la base.
///
/// Ce qu'elle fait : la tête du squelette (refus `NENode` s'il n'en a pas) ; refus `NENode` si le composé n'existe pas,
/// `AlreadyCompound` s'il a déjà une tête ; `link` de l'arête (`self.layout.families.structure`, kind, tête) avec le compte, puis de chaque
/// partie avec 1 ; l'empreinte dans `skeletons`, ou dans `collisions` si elle est déjà prise.
pub(crate) fn insert_compound_raw(&mut self, compound_node_id: NodeId, skeleton: &Skeleton, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// bump_raw — À quoi ça sert : `+count` sur un composé, sans projection.
///
/// Exemple : `bump_raw(90, 1)` : `compound_count(90)` passe de 1 à 2 ; les profils de cat et mouse ne bougent pas.
///
/// Ce qu'elle fait : prend la tête (`head`, refus `NENode` si ce n'est pas un composé) ; `link` de
/// (`self.layout.families.structure`, `self.layout.kind`, tête) avec `count`, seul.
pub(crate) fn bump_raw(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// clone_all — À quoi ça sert : la base neuve de la nuit part d'une copie ; les lecteurs continuent sur l'ancienne (T8.10).
///
/// Exemple : `let neuve = base.clone_all();` puis un `link` sur `neuve` : `base` n'a pas bougé ; avant ce `link`, les deux
/// rendent les mêmes `weight`, la même marge et le même `z_alpha`.
///
/// Ce qu'elle fait : une mémoire neuve de même forme (dense ou creuse) ; pour chaque nœud, le fait exister, puis
/// recopie chaque arête de sa table sortante et de sa table entrante (en faisant exister la cible avant, et en écrivant
/// l'arête telle quelle par `entry`, sans passer par `link` qui écrirait les miroirs deux fois) ; puis clone toutes les
/// colonnes.
pub fn clone_all(&self) -> Memory {
    todo!()
}

// dans impl Memory
/// copy_columns_from — À quoi ça sert : après une fusion d'alias, les colonnes (nombres, dates, provenance…) doivent
/// suivre les ids survivants.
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
/// consolidate — À quoi ça sert : plusieurs calques deviennent un seul calque équivalent (T8.8 : consolider donne la même lecture que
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
/// replay_into — À quoi ça sert : recopier toutes les arêtes d'une mémoire dans une autre, en remplacement ou en ajout.
///
/// Exemple : `replay_into(&v1.adds, &mut résultat.adds, false)` ajoute corde +3 et luthier +2 aux ajouts du résultat.
///
/// Ce qu'elle fait : pour chaque nœud source et chaque arête de sa table sortante : fait exister les trois nœuds dans
/// la cible, puis `set_raw` ou `link_raw`.
fn replay_into(source_memory: &Memory, target_memory: &mut Memory, as_set: bool) -> Result<(), MemoryError> {
    todo!()
}

// fonction libre, hors de tout impl
/// consolidate_into_base — À quoi ça sert : la nuit côté données : les calques du jour versés dans une base neuve, avec
/// le hash-consing. Rend aussi la table des ids fusionnés.
///
/// Exemple (T8.14) : deux calques créent chacun `eat{cat, mouse}`, ids 90 et 91 : la base neuve n'a que 90, compte 2, les
/// occurrences réunies, `cat →agent→ eat` à 2 ; la table rendue contient `91 → 90`.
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
/// set_conflicts — À quoi ça sert : signaler les arêtes que deux contextes ont remplacées chacun de leur côté (D40.8 : le dernier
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
/// similarity — À quoi ça sert : « à quel point `b` ressemble-t-il à `a` ? », entre 0 et 1 — le `closests` de l'étape 1, mais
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
/// alias — À quoi ça sert : décider quelles notions sont la même chose (deux étiquettes, une notion : `auto`/`voiture`, une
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
/// merge_aliases — À quoi ça sert : appliquer la table : une base neuve où `voiture` n'existe plus, ses arêtes sommées sur `auto`, et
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
/// similaires — À quoi ça sert : matérialiser `≈` : pour chaque notion, ses 50 plus proches écrits comme arêtes DÉRIVÉES dans un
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
/// redirect — À quoi ça sert : après la fusion, les étiquettes doivent pointer sur le survivant : `"voiture"` dénote maintenant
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

```

Dans `lib.rs` : `Takalaya` gagne le champ `alias: FxHashMap<NodeId, NodeId>` (les alias du jour, `FxHashMap::default()` dans `new`), et
la struct du rapport de la nuit :

```rust
/// Ce que la nuit rapporte.
#[derive(Debug, Default)]
pub struct NightReport { pub aliases: usize, pub similar_edges: usize, pub schemas: usize, pub exceptions: usize, pub motifs: usize }
```

```rust
impl Takalaya {
    /// into_memory — À quoi ça sert : rendre la base pour une vue, dans les tests : `View::new(Arc::new(t.into_memory()))`. Consomme
    /// la façade (`self`, pas `&self`) : la base ne peut plus être écrite par elle.
    /// Exemple : `let base = Arc::new(t.into_memory());` puis `View::new(base.clone())`.
    /// Ce qu'elle fait : rend `self.memory`.
    pub fn into_memory(self) -> Memory {
        todo!()
    }

    /// ids_clone — À quoi ça sert : un compteur d'ids qui continue au même point, pour `View::compound` et `night::schemas` (ils
    /// créent des composés hors de la façade).
    /// Exemple : si `allocated()` vaut 90, `ids_clone().next()` rend 90.
    /// Ce qu'elle fait : rend `IdSpace::starting_at(self.ids.allocated())`.
    pub fn ids_clone(&self) -> IdSpace {
        todo!()
    }

    /// resolve — À quoi ça sert : le jour, avant la fusion physique, une lecture demande « quel est le vrai id de celui-ci ? ».
    /// Exemple : `resolve(voiture)` rend auto après `compute_aliases` ; `resolve(chat)` rend chat.
    /// Ce qu'elle fait : suit la table `alias` de la façade (celle du jour) jusqu'au survivant, avec une garde à 64 pas.
    pub fn resolve(&self, node_id: NodeId) -> NodeId {
        todo!()
    }

    /// compute_aliases — À quoi ça sert : calculer la table et la garder pour la journée (la fusion attend la nuit) ; seule la
    /// façade voit les étiquettes, donc c'est elle qui exige la même langue.
    /// Exemple : `auto` et `voiture` à 12 voisins identiques : `compute_aliases(0.9)` rend 1, et `resolve(voiture)` rend auto.
    /// Ce qu'elle fait : 1. une fermeture `allowed(a, b)` vraie si `self.symbols.lang_of(a)` existe et vaut `lang_of(b)` ;
    /// 2. `night::alias(&self.memory, threshold, true, &allowed)` ; 3. verse le résultat dans `self.alias` (`extend`) ; 4. rend le
    /// nombre d'alias trouvés.
    pub fn compute_aliases(&mut self, threshold: f32) -> usize {
        todo!()
    }

    /// apply_layer — À quoi ça sert : verser un calque dérivé dans la base — la nuit écrit des calques comme le jour, puis les
    /// consolide.
    /// Exemple : le calque des similaires (50 ≈ par notion) est versé : `derived(chat, SIMILAIRE)` lu sur la base les contient.
    /// Ce qu'elle fait : `layer::consolidate_into_base(&self.memory, &[layer::freeze(layer)])`, puis remplace `self.memory` par la
    /// base rendue (la table d'alias rendue est ignorée : un calque dérivé ne crée pas de composé en double).
    fn apply_layer(&mut self, layer: layer::Layer) {
        todo!()
    }
}
```

**Vert quand :** `t8_18` (`auto`/`voiture` à **12 voisins identiques** → un alias ;
`resolve(voiture) == auto` le jour ; après `night()` : une notion, `weight_all_s("auto","roue") ==
20`, les deux `conduire{…}` réempreints en un seul, compte 2).

---

## Pas 4 — `night.rs` : `schemas`, `exceptions`, `motifs`, et `Takalaya::night()`

- `parents` et `chain` : les ancêtres d'une partie, en blocs ci-dessous.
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

**Ce que chaque fonction réalise.** Le type du rapport des schémas, en tête de `night.rs` :

```rust
/// Un schéma retenu : son id, son support (nombre d'instances), son numérateur (comptes), sa couverture, son niveau.
pub struct SchemaStats { pub id: NodeId, pub support: usize, pub num: Count, pub coverage: f32, pub level: usize }
```

```rust
// fonction libre, hors de tout impl
/// parents — À quoi ça sert : les parents `is_a` d'une notion, pour l'abstraction : les plus sûrs d'abord.
/// Exemple : chat is_a félin (PMI 2,1), carnivore (1,4), problème (0,2) : `parents(chat, 1.0)` rend `[félin, carnivore]` ; si
/// aucun n'atteignait le seuil, le plus fort resterait (petites bases) ; sans PMI posé, l'ordre est celui des comptes.
/// Ce qu'elle fait : 1. `let families = memory.layout().families;` ; les arêtes de la tranche `(families.stats, IS_A)` de la
/// table sortante, en (parent, pmi, compte) ; 2. si l'une a un PMI positif : tri par PMI décroissant, puis on garde celles qui
/// atteignent `pmi_min` ; si aucune, on garde la première seule ; 3. sinon (aucun PMI), tri par compte décroissant ; 4. rend
/// les trois premiers parents.
pub fn parents(memory: &Memory, node_id: NodeId, pmi_min: f32) -> Vec<NodeId> {
    todo!()
}

// fonction libre, privée
/// chain — À quoi ça sert : la chaîne d'ancêtres d'une partie, avec le niveau de chacun : ce que `schemas` généralise.
/// Exemple : pour `chat{attribut: noir}` : `[(le groupe, 0), (chat, 1), (félin, 2), (carnivore, 2), (animal, 3)]` ; pour chat
/// seul : `[(chat, 0), (félin, 1), (carnivore, 1), (animal, 2)]`.
/// Ce qu'elle fait : 1. la liste commence par `(partie, 0)` ; 2. si la partie a une tête (c'est un groupe), `(tête, 1)` est
/// ajoutée et la recherche part de la tête ; 3. puis trois fois au plus : le niveau monte de 1 ; chaque `parents` de la frontière
/// qui n'est pas déjà dans la liste y entre à ce niveau et forme la frontière suivante ; on s'arrête si elle est vide.
/// PIÈGE corrigé : le premier parent d'une notion seule est au niveau 1, pas 2.
fn chain(memory: &Memory, part_node_id: NodeId, pmi_min: f32) -> Vec<(NodeId, usize)> {
    todo!()
}


// fonction libre, hors de tout impl
/// combinations — À quoi ça sert : le produit des chaînes : pour un composé à deux parties dont les chaînes font 3 et 2, les 6 façons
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
/// schemas — À quoi ça sert : l'abstraction : de phrases `manger{chat, souris}`, `manger{renard, mulot}`… déduire le schéma
/// `manger{carnivore, rongeur}` (un composé comme un autre, avec une confiance = sa couverture) et le relier à ses
/// instances en preuve.
///
/// Exemple (T8.15) : 4 carnivores × 3 rongeurs, chaque phrase lue 2 fois, parmi 1 000 phrases de bruit : un schéma
/// `manger{carnivore, rongeur}` de support 12, numérateur 24, couverture 1,0, niveau 2, relié à 8 instances ; aucun schéma de
/// support ≥ 3 sur le bruit.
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
/// exceptions — À quoi ça sert : repérer les cas particuliers qui contredisent un schéma, pour que `fill` coupe la montée.
///
/// Exemple (T8.16) : le schéma S = `voler{agent: oiseau}` (couverture ≥ 0,5) et le nié `voler{agent: pingouin, polarité: non}`
/// lu 5 fois : le calque rendu contient `pingouin →exception→ S`, compte 5.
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
/// best_vote — À quoi ça sert : parmi les composés trouvés, la partie au rôle masqué qui revient le plus, pondérée par les
/// comptes.
///
/// Exemple : `manger{chat, souris}` ×3 et `manger{chat, mulot}` ×1 trouvés, rôle masqué patient : souris (3 voix contre 1).
///
/// Ce qu'elle fait : pour chaque composé trouvé, sa partie au rôle masqué reçoit le compte du composé dans une table de
/// votes ; rend la partie la plus votée, ou rien.
fn best_vote(memory: &Memory, hits: &[NodeId], masked_role_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

// fonction libre, hors de tout impl
/// motifs — À quoi ça sert : mesurer la fiabilité de chaque façon de raisonner (les motifs de `fill`) par prédiction masquée :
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

/// night — À quoi ça sert : la nuit entière, dans l'ordre, et son rapport (`NightReport`). C'est une fonction de la façade :
/// elle se place dans ton `impl Takalaya` de `lib.rs`.
///
/// Exemple (T8.16) : sur la base des oiseaux et du pingouin, `night()` rend un rapport où `schemas ≥ 1` et `exceptions ≥ 1`.
///
/// Ce qu'elle fait, dans l'ordre : un rapport vide. Si la table d'alias du jour est vide, la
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
/// open — À quoi ça sert : ouvrir une base sauvée sans la charger.
///
/// Exemple (T8.12) : un fichier de 100 000 événements s'ouvre en moins de 1 ms ; un fichier absent rend `Err(Io(…))` ; un
/// fichier de 23 octets de texte rend `Err(Corrupt(…))`, pas une panique (T8.13).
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
/// check — À quoi ça sert : la validation complète, à la demande : une fois après un `save`, pas à chaque ouverture.
///
/// Exemple : `ArchivedView::check(&chemin)` rend `Ok(())` sur un fichier écrit par `save` ; sur un fichier tronqué, `Err(Corrupt)`.
///
/// Ce qu'elle fait : lit tout le fichier dans un tampon aligné, appelle `rkyv::access` (la vérification complète des
/// octets), rend rien de plus.
pub fn check(path: &Path) -> Result<(), TakalayaError> {
    todo!()
}
```
Les lectures, toutes dans `impl ArchivedView`. Elles lisent les octets du fichier en place : chaque entier archivé se relit par
`to_native`, et un tuple archivé est un `ArchivedTuple2`, dont on lit les champs `.0` et `.1` (on ne peut pas le déstructurer par un
motif). L'exemple : une base sauvée où guitare →assoc→ corde vaut 12 400 et eat{cat, mouse} (90) a été lu 2 fois.

```rust
// dans impl ArchivedView
/// root — À quoi ça sert : la racine archivée, d'où partent toutes les lectures.
/// Exemple : `self.root().lang` est le numéro archivé de la langue des textes.
/// Ce qu'elle fait : rend `unsafe { &*self.root_ptr }` : le pointeur vit tant que la map vit, et ils sont dans la même struct.
fn root(&self) -> &ArchivedTakalaya {
    todo!()
}

// dans impl ArchivedView
/// memory — À quoi ça sert : la mémoire archivée. Exemple : `self.memory().nodes`. Ce qu'elle fait : rend `&self.root().memory`.
fn memory(&self) -> &ArchivedMemory {
    todo!()
}

// dans impl ArchivedView
/// families — À quoi ça sert : les familles de la base archivée, lues dans le fichier (D58).
/// Exemple : une base sauvée avec `stats: 1` rend `stats: 1`.
/// Ce qu'elle fait : lit `self.memory().layout.families` et recopie ses quatre champs dans un `Families` : un `u8` archivé est
/// un `u8`, il n'y a rien à convertir.
fn families(&self) -> Families {
    todo!()
}

// dans impl ArchivedView
/// node_out — À quoi ça sert : la table sortante archivée d'un nœud.
/// Exemple : `node_out(guitare)` rend sa table ; `node_out(0)` rend rien.
/// Ce qu'elle fait : rien pour l'id 0 ; dans un magasin archivé dense, la case à cet index ; dans un creux, l'entrée de la table
/// archivée (la clé convertie en `u32_le`, l'entier archivé, par `u32_le::from_native`).
fn node_out(&self, node_id: NodeId) -> Option<&ArchivedAdj<Edge>> {
    todo!()
}

// dans impl ArchivedView
/// get — À quoi ça sert : une lecture ponctuelle : le compte d'une clé dans la table d'un nœud.
/// Exemple : `get(guitare, Key::new(1, assoc, corde))` rend `Some(12 400)`.
/// Ce qu'elle fait : dans un `Small` archivé, une recherche binaire qui compare la paire (`famrole`, `node`) de chaque entrée,
/// reconvertie en natif, à celle de la clé ; le compte de l'entrée trouvée, reconverti ; dans un `Large` archivé, un parcours
/// (l'arbre archivé n'a pas de recherche par clé native).
fn get(&self, node_id: NodeId, key: Key) -> Option<Count> {
    todo!()
}

// dans impl ArchivedView
/// iter — À quoi ça sert : parcourir une table archivée en valeurs natives.
/// Exemple : sur la table de guitare, `(Key { famrole: 1‖assoc, node: corde }, 12 400)`.
/// Ce qu'elle fait : chaque entrée archivée reconvertie en une `Key` native et un compte natif, dans une boîte d'itérateur
/// (les deux variantes donnent deux types d'itérateurs).
fn iter<'a>(&'a self, adjacency: &'a ArchivedAdj<Edge>) -> Box<dyn Iterator<Item = (Key, Count)> + 'a> {
    todo!()
}

// dans impl ArchivedView
/// weight — À quoi ça sert : le compte d'un lien, lu dans l'archive.
/// Exemple : `weight(guitare, assoc, corde)` rend `Some(12 400)`, comme la base vivante (T8.12).
/// Ce qu'elle fait : rend `self.get(source_node_id, Key::new(self.families().stats, role_node_id, target_node_id))`.
pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl ArchivedView
/// weight_all — À quoi ça sert : le compte d'un lien, tous rôles additionnés, lu dans l'archive.
/// Exemple : `weight_all(guitare, corde)` rend `Some(12 400)` ; vers une cible sans lien, rien.
/// Ce qu'elle fait : `let stats_family = self.families().stats;` ; parcourt `iter` de la table sortante ; somme les comptes des
/// clés de cette famille dont la cible est demandée ; rien s'il n'y en a aucune.
pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl ArchivedView
/// links_all — À quoi ça sert : les cibles d'un nœud, tous rôles additionnés, lues dans l'archive.
/// Exemple : `links_all(guitare)` contient `(corde, 12 400)`.
/// Ce qu'elle fait : `let stats_family = self.families().stats;` ; une table de cible vers somme, remplie par les clés de cette
/// famille ; rendue en liste (non triée : l'appelant trie).
pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
    todo!()
}

// dans impl ArchivedView
/// compound_count — À quoi ça sert : combien de fois un composé a été lu, dans l'archive.
/// Exemple : `compound_count(90)` rend `Some(2)`.
/// Ce qu'elle fait : `let kind_famrole = Key::famrole(self.families().structure, KIND);` ; le compte de la première entrée de
/// `iter` dont le `famrole` vaut celui-ci.
pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
    todo!()
}
```

```rust
// dans impl ArchivedView
/// name — À quoi ça sert : le nom d'une notion, lu dans l'archive, sans reconstruire `Symbols` (T8.12 : identique à la base
/// vivante, D55).
/// Exemple : `name(corde)` rend « corde » ; `name(agent)` rend « agent » (sa seule étiquette, dans le vocabulaire).
/// Ce qu'elle fait : lit le numéro de la langue des textes dans le champ `lang` de la racine archivée (reconverti par
/// `to_native`) ; prend la liste `of_notion` archivée de la notion (rien si elle manque) ; y cherche la première paire dont la
/// langue (`.0`, reconvertie) est ce numéro, sinon prend la première paire ; rend le texte de l'étiquette `.1` dans la langue `.0`
/// archivée.
pub fn name(&self, node_id: NodeId) -> Option<&str> {
    todo!()
}

// dans impl ArchivedView
/// id — À quoi ça sert : l'id d'un mot de la langue des textes, lu dans l'archive.
/// Exemple : `id("corde")` rend l'id de corde ; `id("inconnu")` rend rien.
/// Ce qu'elle fait : prend la langue archivée à l'index `lang` (rien si elle manque) ; cherche la chaîne dans son `by_string`
/// archivé par `get_with` (une table archivée ne se consulte pas avec `get` : il faut lui donner la clé et une fonction de
/// comparaison entre la clé cherchée et une clé archivée) ; rend la première notion de la liste `denotes` de cette étiquette.
pub fn id(&self, text: &str) -> Option<NodeId> {
    todo!()
}
```
- Il n'y a pas de `weight_by_name` (D56) : on résout par `id`, puis on lit par ids, `weight_all(view.id("a")?, view.id("b")?)`.
Une fonction de la façade, dans `archive.rs`, dans un `impl Takalaya` à part (le fichier ajoute une fonction à la struct) :

```rust
impl Takalaya {
    /// open_or_rebuild — À quoi ça sert : ouvrir le cache archivé, ou, s'il est absent ou illisible, le refaire depuis le canonique.
    /// Exemple : un fichier écrit par une version précédente que `open` refuse : il est rechargé par `load`, réécrit par `save`, et
    /// rouvert.
    /// Ce qu'elle fait : si `ArchivedView::open(path)` réussit, le rend ; sinon `Takalaya::load(path)?`, puis `save(path)?`, puis rend
    /// `ArchivedView::open(path)`.
    pub fn open_or_rebuild(path: &Path) -> Result<ArchivedView, TakalayaError> {
        todo!()
    }
}
```

**Vert quand :** `t8_12` (ouverture < 10 ms — référence < 1 ms ; lectures par id **et par
nom** identiques à la base vivante ; `compound_count` ; `id("inconnu") == None`), `t8_13`
(absent → erreur ; 23 octets de texte → `Corrupt` propre, pas une panique ; puis un
canonique valide → lisible). **L'étape 8 est finie.**

---

## Pas 5 bis — `archive.rs` et `memory/archived.rs` : l'archive porte TOUTE la lecture ; plusieurs archives, une base (D60, 26 octobre 2026)

**Le besoin.** Wikipédia anglais (6,4 M d'articles) est ingéré en ~16 bases `.rkyv` de 2 à 7 Go. Une base chargée par `Takalaya::load` prend
~2× la taille du fichier en mémoire : seize bases chargées ne tiennent pas. Le marcheur de Cortex (`poc/intellect/marcheur.py`, classe `Graphe`,
et `plongements.py`) ne lit que ; il doit lire les seize bases SANS les charger. Le pas 5 n'offrait que six lectures (`weight`, `weight_all`,
`links_all`, `compound_count`, `name`, `id`) et l'archive n'était pas exposée au pont Python.

**Ce qui est ajouté.**

- **`memory/archived.rs`** — `impl ArchivedMemory` : les lectures de `reads.rs`, `compound.rs`, `pmi.rs` et `columns.rs`, réécrites sur les
  octets du fichier mappé : `weight`, `weight_all`, `pmi`, `has`, `links`, `links_all`, `links_typed`, `edges_with_pmi`, `sources`,
  `sources_all`, `out_count`, `head`, `is_compound`, `compound_count`, `parts`, `part`, `has_part`, `occurrences`, `skeleton_of`, `find`,
  `is_top_level`, `depth`, `matching`, `closests`, `numeric`, `seen`, `provenance`, `surface`, `confidence`, `motif_confidence`, `motifs`,
  `layout`, `exists`, `ids`, `margin`. Les trois accès de base : `famrole_range` (une tranche ou une famille : deux `partition_point` dans un
  `Small` archivé ; dans un `Large`, le parcours trié de l'`ArchivedBTreeMap`, qui n'a pas de recherche par plage, sauté jusqu'à la borne basse et
  arrêté après la borne haute), `get` (recherche binaire dans un `Small` ; `get_key_value_with` dans un `Large`), et les tables archivées
  consultées par `get_with` (la clé native et une comparaison avec la clé archivée : `numbers`, `seen`, `provenance`, `surface`, `motifs`,
  `skeletons`, `collisions`, `confidence`). Un trait `ArchivedValue` (`count()`, `pmi()`) unifie `ArchivedEdge` (table sortante) et `u32_le`
  (table entrante, le miroir sans PMI).
- **`archive.rs`** — `ArchivedView` porte toutes les lectures de la façade, aux mêmes noms, mêmes tris (D19 : compte décroissant puis id,
  par `sorted_by_count` partagé avec `lib.rs`), mêmes refus (rien n'est créé : `role(name)` rend l'id d'un rôle EXISTANT, ou rien) :
  `families`, `layout`, `text_lang`, `name`, `name_in`, `id`, `vocabulary_id`, `role`, `candidates`, `notion_count`, `allocated`, `render`,
  `is`, `members`, `roles`, `role_count`, `weight`, `weight_all`, `weight_in_family`, `pmi`, `links`, `links_in_family`, `links_all`,
  `links_typed`, `sources_all`, `sources_in_family`, `links_pmi`, `links_lmi`, `closests`, `derived`, `compound_count`, `is_compound`,
  `head`, `parts`, `part`, `occurrences`, `occurrences_all`, `find`, `matching`, `top_level`, `depth`, `is_negated`, `modality`, `tense`,
  `aspect`, `quantifier`, `numeric`, `quantities`, `provenance`, `seen`, `surface`, `confidence`, `motifs`, `file_len`.
- **`impl Read for ArchivedView`** (le trait de `layer.rs`) : tout `walk.rs` lit une archive comme la base — `step(&view, …)`, `fill`,
  `compare`, `plan`, `proximity`, `trace_roles` sont le même code (T8.21). C'est la factorisation : le raisonneur n'est écrit qu'une fois ;
  les lectures de bas niveau, elles, sont écrites deux fois (natif / archivé), parce que les types archivés (`u32_le`, `ArchivedTuple2`,
  `ArchivedBTreeMap` sans plage) n'ont pas les méthodes d'`Adj` ; un trait commun demanderait de réécrire les lectures natives sur des
  itérateurs boîtés et de remesurer T5.7 et T8.7 — à faire plus tard si le besoin vient.
- **`Archives`** : plusieurs archives lues comme une seule base. Un id est un `GlobalId = u64` : `base << 40 | id` (`compose`, `decompose`,
  `BASE_SHIFT = 40`) ; un id de la base 0 est le même nombre dans `Archives` et dans son `ArchivedView`. Chaque lecture s'adresse à la base de
  l'id. Le **vocabulaire est accordé par le nom** : « agent » a l'id 70 dans la base 0 et 65 dans la base 3 (les rôles se créent à l'ingestion
  dans l'ordre rencontré) ; dans `Archives` il a UN id, celui de la première base qui le connaît, et `links_typed` d'un nœud de la base 3 rend
  70 — sinon le marcheur, qui apprend un trait par rôle, verrait seize rôles « agent ». Un rôle que seule la base 3 connaît garde l'id composé
  `3 << 40 | id`. Les notions des textes ne sont pas réunies : « paris » de la base 0 et de la base 3 sont deux ids ; `id(text)` rend le
  premier, `ids(text)` tous, `twins(id)` les mêmes noms dans les autres bases (le pont d'une base à l'autre pour le marcheur). Lectures :
  `open`, `base_count`, `view`, `allocated_in`, `id`, `ids`, `twins`, `vocabulary_id`, `role`, `roles`, `members`, `name`, `name_in`,
  `render`, `text_lang`, `families`, `notion_count`, `is`, `is_compound`, `head`, `parts`, `part`, `compound_count`, `numeric`, `provenance`,
  `occurrences`, `occurrences_all`, `links_typed`, `links`, `links_all`, `sources_all`, `links_pmi`, `links_lmi`, `closests`, `weight`,
  `weight_all`, `pmi`, `matching`, `find`. Un lien entre deux bases n'existe pas : `weight(s, r, c)` avec `s` et `c` de bases différentes
  rend rien.
- **Le pont Python** (`python.rs`, feature `python`) : la classe `Archive` (`Archive.open(chemin)`, `Archive.check(chemin)`, toutes les
  lectures ci-dessus aux noms de `Takalaya`, plus `step`, `trace`, `trace_roles`, `proximity`, `compare`, `plan`, `fill` sur l'archive) et la
  classe `Archives` (`Archives.open([chemins])`, `Archives.compose`, `Archives.decompose`, les lectures par ids 64 bits). Aucune écriture :
  `Takalaya.save` reste la seule. `ids.rs` : `ArchivedIdSpace::allocated`.

**Mesures (T8.23, release, 26 octobre 2026, fichier écrit en pointeurs 64 bits).** 1 000 000 d'événements, fichier 103,5 Mo : ouverture 22 µs,
mémoire résidente +0,0 Mo à l'ouverture (au-delà de 64 Mio, `open` ne valide ni ne lit rien) ; 2 000 nœuds lus au hasard (`links_typed`,
`parts`, `name`, `provenance`) en 4,7 ms, +70 Mo résidents ; le `load` de la même base : 358 ms. 7 000 000 d'événements, fichier 687 Mo :
ouverture 23 µs, +0,0 Mo ; 2 000 nœuds en 13 ms, +257 Mo résidents ; `load` : 2,83 s. Ce qui devient résident à la lecture est du CACHE DE
PAGES, pas du tas : chaque nœud touche ~6 endroits du fichier (sa case, ses deux tables, `of_notion`, l'étiquette, la provenance) et le noyau
mappe 64 Kio autour de chaque défaut de page, soit ~128 Ko par nœud visité ; ces pages sont réclamables et partagées entre processus. Seize
bases de 687 Mo ouvertes coûtent 0 ; leurs pages lues tiennent dans les 62 Go du serveur.

**Vert quand :** `t8_20` (une base de 297 ids avec composés, groupes, événements enchâssés, quantités, négations, provenance, surface,
jours, motifs, dérivés, deux langues, PMI : CHAQUE lecture de l'archive égale la lecture de la base chargée, sur tous les ids), `t8_21`
(`step`, `fill`, `compare`, `proximity` par le trait `Read` : mêmes partiels, même verdict), `t8_22` (deux bases aux rôles créés dans un ordre
différent : ids composés, vocabulaire par le nom, `twins`, chaque lecture dans la base de l'id, un lien inter-bases rend rien), `t8_23`
(ignoré, perf : ouverture < 50 ms, +0 résident à l'ouverture, fichier > 64 Mio), `test_archive` (Python : `Archive` et `Archives`, lecture seule :
pas d'`accumulate`, de `save` ni d'`intern`). `archived.rs` 5/5 + T8.23 ; `python` 7/7.

---

## Fin d'étape

- [x] `layers` 11/11 + T8.7 (3,5 ms contre 1,3 ms) · `night` 4/4 + T8.19 (1,8 s) · `archived` 2/2 (ouverture 0,3 ms) · étapes 1–7
      vertes · `cargo clippy` 0 · `cargo test --doc` 1/1 (le `compile_fail` de `freeze`) — le 25 octobre 2026
- [x] Pas 5 bis (D60) : `archived` 5/5 + T8.23 (ouverture 22 µs, +0 résident ; 687 Mo) · `test_takalaya.py` 7/7 · `cargo clippy` 0 avec et
      sans `--features python` — le 26 octobre 2026
- [x] `SPECS-A-CADRER.md` : D40.8 tranchés (conflits : le dernier gagne, signalé) ; D49 (garde des 10 voisins) ; D50 (masquage à la
      classe près, parents : le plus fort reste) — amendements datés du 25 octobre 2026
- [x] **commit + push, deux dépôts.**

---

## La concurrence, résumée (D39/D40)

| Magasin | Qui écrit | Qui lit | Mécanisme |
|---|---|---|---|
| base | personne | N fils | `Arc<Memory>` ou `ArchivedView` (`Send + Sync` : le pointeur vise dans la map possédée) ; seize bases : `Archives` |
| calque ouvert | son contexte | son raisonneur | possession `&mut` |
| calques gelés | personne | toutes les vues | `Arc<Layer>` |
| `Symbols` + `IdSpace` | tout contexte, sur mot neuf / id neuf | tous | `RwLock` append-only ; `AtomicU32` |
| la nuit | `consolidate_into_base`, hors ligne | les lecteurs, sur l'ancienne base | construire à côté, `RwLock<Arc<Memory>>` échangé (T8.10) |

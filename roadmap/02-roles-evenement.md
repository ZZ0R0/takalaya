# ÉTAPE 2 — Une arête, deux tables, des tranches : le profil par rôle, le composé, la nature

> **Réécrite le 5 septembre 2026** contre D51 (`../REALISATION-FINALE.md` §1.2, résumé
> validé : `../resume-in-out-bounds.md`). C'est **la** refonte de la roadmap — la seule :
> elle pose la forme finale du nœud ; les étapes 3 à 10 n'y reviennent pas.
> **⚠️ Deux inversions par rapport aux anciens documents** : le composé contient ses
> parties (plus de `chat →agent→ e`) ; les étiquettes vivent dans `Symbols`, pas dans le graphe.

**Objectif :** tout ce qu'on sait d'un nœud devient **une arête** `(famille, rôle, cible)
→ {count, pmi}` ; un nœud, c'est deux tables — `out` et `in` — dont les **familles** sont
des tranches. Avec ça : le profil par rôle (`army →agent→ build 1`), le **composé**
(événement, groupe) qui n'existe qu'une fois par structure, la **nature** (« est un
verbe », « est un événement ») lue et non flaguée, et la subsomption (`matching`). La
thèse en miniature : *deux phrases de même structure, un seul nœud, compte 2 — et
« army » retrouve « build » sans connaître le reste de la phrase.*

**Le contrat, c'est les tests** : `code/tests/roles.rs` (T2.1–T2.7) et
`code/tests/compounds.rs` (T2.8–T2.19), **écrits par l'assistant au démarrage de
l'étape**, avant ton premier pas. En attendant, chaque pas porte son mini-test. **Les
24 tests de l'étape 1 ne sont jamais modifiés** et doivent rester verts après chaque pas.

| Commande | Quoi |
|---|---|
| `cargo test --lib` | les tests unitaires dans `src/` |
| `cargo test --test takalaya` | l'étape 1 — **20/20 à chaque pas** |
| `cargo test --test roles` · `--test compounds` | les tests de l'étape |
| `cargo test --release --test compounds -- --ignored` | T2.19, la performance |

---

## L'architecture — une seule forme, quatre régimes d'écriture

```
        Cortex, les tests, l'humain
                 │  des CHAÎNES : accumulate_role("army", "agent", "build", 1)
                 │                compound("build", &[("agent","army"), ("patient","dam")], 1)
                 ▼
┌─ Takalaya (lib.rs) ─ MINCE ─────────────────────────────────────────────────┐
│  TRADUIT (symbols) → ALLOUE (ids) → DÉLÈGUE (memory) → PRÉSENTE               │
└───────┬──────────────────────────┬──────────────────────────┬───────────────┘
        │ des ENTIERS              │ chaîne ↔ notion          │ next()
        ▼                          ▼                          ▼
┌─ Memory ──────────────────┐  ┌─ Symbols ────────────────┐  ┌─ IdSpace ──┐
│ nodes : id → { out, in }  │  │ (langue, "chat") ↔ 4711  │  │ AtomicU32  │
│   UNE forme d'arête,      │  │ une étiquette DÉNOTE     │  │ l'unique   │
│   4 familles = 4 tranches │  │ une ou plusieurs notions │  │ allocateur │
│ skeletons : empreinte→id  │  │ SON refus : nom vide     │  └────────────┘
│ SON refus : réflexif,     │  └──────────────────────────┘
│   nœud inconnu            │
└───────────────────────────┘
```

Les règles qui tiennent toute l'étape :

- **Une arête = `(famille ‖ rôle, cible) → Edge { count, pmi }`**, quelle que soit la
  famille. La famille (8 bits) dit le *régime* : STRUCTURE (l'identité, immuable), PROFIL
  (compté, PMI — c'est l'étape 1), NATURE (déclaré, monotone), DERIVE (la nuit, jetable).
  Un rôle est un nœud quelconque (24 bits).
- **Une famille est une plage** du tableau trié ; un (famille, rôle) une sous-plage ; les
  cibles y sont triées. Lire = deux recherches binaires. Intersecter = une fusion.
- **Une seule écriture** : `link(src, famille, rôle, dst, +n)` — `out[src]` et `in[dst]`.
  Tout l'appelle. Les invariants d'une famille sont vérifiés **avant** l'appel, par l'API.
- **Rien n'a de type** : « est-ce un composé ? » = a-t-il une arête `(STRUCTURE, kind, ·)` ;
  « est-ce un verbe ? » = `(NATURE, est, verbe)` ; « tous les verbes » = `in[verbe]`.
- **`Memory` ne connaît ni chaîne ni allocation** ; une étiquette n'est pas un nœud.

## L'objet en mémoire, avec des valeurs

Après `compound("build", &[("agent","army"), ("patient","dam"), ("lieu","valley")], 1)`
sur une base neuve. Réservés déjà posés par `new()` : rôles `1 kind … 18 tête`, natures
`19 réservé, 20 notion, 21 composé, 22 événement, 23 groupe …`. Internés à la volée :
`agent 31`, `patient 32`, `lieu 33`, `build 34`, `army 35`, `dam 36`, `valley 37` ; le
composé reçoit `38`.

```
nodes[38].out   (le composé — un seul tableau, trié par (famille ‖ rôle, cible))
  0x00_000001  STRUCTURE kind    34 build     1      ← sa tête ; LE COMPTE du composé est ici (D52.4)
  0x00_00001F  STRUCTURE agent   35 army      1      ← ses parties (toujours 1 = présente) : LE SQUELETTE = cette plage
  0x00_000020  STRUCTURE patient 36 dam       1
  0x00_000021  STRUCTURE lieu    37 valley    1
  (pas de NATURE : « événement » se déduit — build est déclaré verbe par event(), D52.3)
nodes[38].in    (vide : contenu par personne — PREMIER PLAN)

nodes[35].out   (army)
  0x01_00001F  PROFIL    agent   34 build     1      ← la PROJECTION : army a été agent de build 1 fois
  0x02_000004  NATURE    est     20 notion    1      ← posé par intern()
nodes[34].out   (build)
  0x02_000004  NATURE    est     20 notion    1
  0x02_000004  NATURE    est     31 verbe     1      ← posé par event() : c'est ÇA qui fait de 38 un événement
nodes[35].in
  0x00_00001F  STRUCTURE agent   38           1      ← « les composés où je suis agent » (miroir)
nodes[34].in    (build)
  0x00_000001  STRUCTURE kind    38           1      ← « les événements build » : build EST cette table
  0x01_00001F  PROFIL    agent   35 army      1      ← miroir du profil
  0x01_000020  PROFIL    patient 36 dam       1
  0x01_000021  PROFIL    lieu    37 valley    1
memory.skeletons : { fp64([(0x1,34),(0x1F,35),(0x20,36),(0x21,37)]) → 38 }      ← 64 bits, VÉRIFIÉ à la lecture (D52.5)
memory.nodes     : Vec<Node> indexé par id — la base est DENSE (D52.1)
```

- `count` : sur l'arête `kind` = les occurrences du composé ; sur une partie = `1`
  (présente) ; sur le profil = les co-occurrences ; sur la nature = les déclarations.
- Le squelette n'a pas de champ : **c'est la plage STRUCTURE de `out`**, déjà triée.
- Sur le disque : rien à faire — `save` sérialise `Takalaya` entière (D18 bis).

---

## Pas 1 — `symbols.rs` : les étiquettes, par langue, et l'allocateur

Ce pas est la refonte de `Symbols`, faite une fois, dans sa forme finale (D48). **Il ne
dépend pas de D51** — si tu l'as commencé, rien ne change.

1. Les types et l'allocateur :
   ```rust
   use std::sync::atomic::{AtomicU32, Ordering};
   pub type LangId  = u16;
   pub type LabelId = u32;

   pub struct IdSpace { next: AtomicU32 }                     // part de 1 : l'id 0 n'existe pas
   impl IdSpace {
       pub fn new() -> Self { IdSpace { next: AtomicU32::new(1) } }
       pub fn next(&self) -> NodeId { self.next.fetch_add(1, Ordering::Relaxed) }
       pub fn allocated(&self) -> u32 { self.next.load(Ordering::Relaxed) }
   }
   pub struct Label { pub lang: LangId, pub text: Box<str>, pub denotes: Vec<(NodeId, Count)> }
   #[derive(Default)]
   pub struct Symbols {
       langs:     Vec<String>,                              // "fr" = 0, posée dans new()
       labels:    Vec<Label>,                               // LabelId = l'index
       by_string: FxHashMap<(LangId, Box<str>), LabelId>,   // la porte
       of_notion: FxHashMap<NodeId, Vec<LabelId>>,          // l'inverse
   }
   ```
2. `intern_in(&mut self, ids: &IdSpace, lang, text) -> Result<NodeId, SymbolError>` : vide →
   `EmptyName` ; connu → `labels[l].denotes[0].0` ; sinon `id = ids.next()`, pousser le
   `Label`, indexer. `intern(ids, text)` = `intern_in(ids, 0, text)` — l'API de l'étape 1.
3. Lectures sans création : `id_in`, `id`, `candidates(lang, text) -> &[(NodeId, Count)]`,
   `name(id)`, `name_in(id, lang)`, `notion_count() = of_notion.len()` (un composé n'y est
   pas), `len()` alias.
4. `denote(label, notion, count)` — pour la nuit, écrite maintenant.
5. `lib.rs` : `Takalaya { ids: IdSpace, symbols: Symbols, memory: Memory }`.

**Vert quand :** `cargo test --lib` (les 7 tests de symbols adaptés) et **`cargo test
--test takalaya` → 20/20**, plus :

```rust
    #[test]
    fn labels_are_not_nodes() {
        let ids = IdSpace::new();
        let mut s = Symbols::new();
        let a = s.intern(&ids, "chat").unwrap();
        assert_eq!(s.intern(&ids, "chat").unwrap(), a);
        assert_eq!(s.candidates(0, "chat"), &[(a, 1)]);
        assert_eq!(s.name(a), Some("chat"));
        let c = ids.next();                                   // un composé : un id sans étiquette
        assert_eq!(s.name(c), None);
        assert_eq!(s.notion_count(), 1);
    }
```

---

## Pas 2 — `memory.rs` : la forme unique — `Key`, `Edge`, `Adj`, `Node`

Remplace les structs de l'étape 1 par celles-ci, **d'un coup** :

```rust
use std::collections::BTreeMap;

pub type NodeId = u32;   pub type Count = u32;   pub type PMI = f32;

pub const STRUCTURE: u8 = 0;  pub const PROFIL: u8 = 1;  pub const NATURE: u8 = 2;  pub const DERIVE: u8 = 3;
pub const KIND: NodeId = 1;   pub const ASSOC: NodeId = 2;   pub const IS_A: NodeId = 3;   pub const EST: NodeId = 4;
// … les 18 rôles réservés, puis les natures 19.. — voir « L'objet en mémoire »

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError { #[error("lien réflexif")] Reflexive, #[error("noeud inexistant")] NENode }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Archive, Serialize, Deserialize)]
pub struct Key { pub famrole: u32, pub node: NodeId }
impl Key {
    pub fn new(family: u8, role: NodeId, node: NodeId) -> Key { Key { famrole: (family as u32) << 24 | role, node } }
    pub fn famrole(family: u8, role: NodeId) -> u32 { (family as u32) << 24 | role }
    pub fn family(&self) -> u8 { (self.famrole >> 24) as u8 }
    pub fn role(&self) -> NodeId { self.famrole & 0x00FF_FFFF }
}

#[derive(Clone, Copy, Default, Debug, Archive, Serialize, Deserialize)]
pub struct Edge { pub count: Count, pub pmi: PMI }

pub const PROMOTE_AT: usize = 8;
#[derive(Archive, Serialize, Deserialize)]
pub enum Adj { Small(Vec<(Key, Edge)>), Large(BTreeMap<Key, Edge>) }     // Vec, pas Box<[…]> : pas de réallocation à chaque insertion (D52.2)
impl Adj {
    pub fn get(&self, key: Key) -> Option<&Edge>                 // Small : binary_search_by_key ; Large : get
    pub fn get_mut(&mut self, key: Key) -> Option<&mut Edge>
    pub fn entry(&mut self, key: Key) -> &mut Edge                // insère Edge::default() à sa place ; > PROMOTE_AT → Large
    pub fn slice(&self, famrole: u32) -> impl Iterator<Item = (&Key, &Edge)> + '_   // Small : partition_point ×2 ; Large : range(lo..=hi)
    pub fn family(&self, f: u8) -> impl Iterator<Item = (&Key, &Edge)> + '_          // f<<24 ..< (f+1)<<24
    pub fn iter(&self) -> impl Iterator<Item = (&Key, &Edge)> + '_
    pub fn len(&self) -> usize
    pub fn freeze(&mut self)                                      // Large → Small (déjà ordonné : collect) + shrink_to_fit
}
impl Default for Adj { fn default() -> Self { Adj::Small(Vec::new()) } }

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node { out: Adj, r#in: Adj }

/// La base est DENSE (ids 1, 2, 3… → un Vec indexé par id : pas de hachage, sauvegarde
/// déterministe) ; un calque (étape 8) est CREUX. Les deux variantes dès maintenant (D52.1).
#[derive(Archive, Serialize, Deserialize)]
pub enum NodeStore { Dense(Vec<Node>), Sparse(FxHashMap<NodeId, Node>) }
impl NodeStore {
    pub fn get(&self, id: NodeId) -> Option<&Node>          // Dense : vec.get(id as usize) ; Sparse : map.get
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node>
    pub fn touch(&mut self, id: NodeId)                     // Dense : resize_with jusqu'à id ; Sparse : entry
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Memory {
    nodes:      NodeStore,                          // Dense par défaut
    skeletons:  FxHashMap<u64, NodeId>,             // empreinte 64 bits → id, VÉRIFIÉE (D52.5)
    collisions: FxHashMap<u64, Vec<NodeId>>,        // les rares empreintes partagées
    total_count: Count, update_count: Count,
}
```

*Idiome de la plage dans `Small`* :
`let lo = v.partition_point(|(k, _)| k.famrole < fr); let hi = v.partition_point(|(k, _)| k.famrole <= fr); &v[lo..hi]`.
*Dans `Large`* : `map.range(Key { famrole: fr, node: 0 }..=Key { famrole: fr, node: u32::MAX })`.

**Pourquoi `BTreeMap` et pas `FxHashMap` pour `Large`** : une table de hachage ne rend pas
de plage ; un hub (`in[build]`, un million d'événements) est lu **par tranche**
(`matching`), et `BTreeMap::range` la donne en O(log n + k).

`touch(id)` sur un `Dense` : `vec.resize_with(id as usize + 1, Node::default)` — les ids
arrivent dans l'ordre, le `Vec` grandit d'une case à la fois (amorti).

**Vert quand :** `cargo build` compile (les fonctions de l'étape 1 ne compilent plus —
pas 3), et :

```rust
    #[test]
    fn adj_slices_and_promotes() {
        let mut a = Adj::default();
        for i in 0..20u32 { a.entry(Key::new(PROFIL, 5, 100 - i)).count = i; }   // rôle 5, cibles décroissantes
        assert!(matches!(a, Adj::Large(_)));                                      // promu après 8
        assert_eq!(a.get(Key::new(PROFIL, 5, 95)).map(|e| e.count), Some(5));
        assert_eq!(a.slice(Key::famrole(PROFIL, 5)).count(), 20);
        assert_eq!(a.slice(Key::famrole(PROFIL, 6)).count(), 0);
        a.entry(Key::new(NATURE, EST, 22));
        assert_eq!(a.family(NATURE).count(), 1);
        a.freeze();
        assert!(matches!(a, Adj::Small(_)));
        let nodes: Vec<u32> = a.slice(Key::famrole(PROFIL, 5)).map(|(k, _)| k.node).collect();
        assert!(nodes.windows(2).all(|w| w[0] < w[1]));                          // triés par cible
    }
```

---

## Pas 3 — `memory.rs` : `link`, et l'étape 1 rejouée sur la famille PROFIL

**L'unique écriture bas niveau :**

```rust
fn link(&mut self, src: NodeId, family: u8, role: NodeId, dst: NodeId, delta: Count) -> Result<(), MemoryError> {
    if src == dst { return Err(MemoryError::Reflexive); }
    if !self.nodes.contains_key(&src) || !self.nodes.contains_key(&dst) || !self.nodes.contains_key(&role) { return Err(MemoryError::NENode); }
    self.nodes.get_mut(&src).unwrap().out.entry(Key::new(family, role, dst)).count += delta;   // emprunt 1
    self.nodes.get_mut(&dst).unwrap().r#in.entry(Key::new(family, role, src)).count += delta;  // emprunt 2, après
    Ok(())
}
```

(`touch(id)` crée le `Node` vide — c'est la façade qui l'appelle après `ids.next()`. Un
`replace` = lire l'ancien compte, écrire le nouveau des deux côtés : `set_count`.)

Puis l'API de l'étape 1, sur `PROFIL` :
- `set(s, r, t, n)` / `accumulate(s, r, t, n)` → `link(s, PROFIL, r, t, …)` ;
- `weight(s, r, t)` = `out[s].get(Key::new(PROFIL, r, t))` ; `weight_all(s, t)` = la somme
  sur `out[s].family(PROFIL)` filtrée par `node == t` ; `links(s, r)` = `slice` ;
  `links_all(s)` fusionne par cible ; `global_links_count()` = Σ `out.family(PROFIL).count()` ;
- **marges** : `m(x)` = Σ des comptes de `out[x].family(PROFIL)` + `in[x].family(PROFIL)` —
  **calculée**, plus stockée ; `update_pmi` / `global_pmi_update` : par famille (PROFIL
  seule à l'étape 2) ;
- **`closests(a, families)`** : pour chaque `(k, e)` de `out[a]` dans les familles choisies,
  les candidats sont `in[k.node].slice(k.famrole)` — voisins communs **dans le même
  (famille, rôle)** ; l'harmonique et l'accumulateur sont ceux du pas 5 de l'étape 1.
  `closests(a)` de l'étape 1 = `closests(a, &[PROFIL])`.
- `lib.rs` : `accumulate(s, t, w)` = `accumulate_role(s, "assoc", t, w)` ; `weight(s, t)` →
  `weight_all` ; `links(s)` → `links_all` (tri D19) ; `accumulate_role`, `replace_role`,
  `weight_role`, `links_role` : interner source, cible **et rôle** (une notion comme les
  autres) ; en lecture `symbols.id(role)` ne crée rien.

**Vert quand :** **`cargo test --test takalaya` → 20/20**, `cargo test --lib` (tes trois
tests de memory adaptés à `ASSOC`), et :

```rust
    #[test]
    fn roles_are_slices() {
        let mut m = Memory::new();   // réservés 1..=30 posés par new_with_reserved() dans le test ; 31=agent 32=patient 35=army 34=build
        for i in [31, 32, 34, 35] { m.touch(i); }
        m.accumulate(35, 31, 34, 1).unwrap();
        m.accumulate(35, 32, 34, 2).unwrap();
        assert_eq!(m.weight(35, 31, 34), Some(1));
        assert_eq!(m.weight_all(35, 34), Some(3));
        assert_eq!(m.links(35, 31), vec![(34, 1)]);
        assert_eq!(m.global_links_count(), 2);
    }
```

---

## Pas 4 — `memory.rs` + `lib.rs` : la nature — `declare`, et les réservés par construction

- `declare(&mut self, x, nature) -> Result<(), MemoryError>` = `link(x, NATURE, EST, nature, 1)`.
  **Jamais de retrait** : aucune fonction ne retire une arête de nature.
- `is(&self, x, nature) -> bool` = `out[x].get(Key::new(NATURE, EST, nature)).is_some()` ;
  `members(&self, nature) -> impl Iterator<NodeId>` = `in[nature].slice(Key::famrole(NATURE, EST))`.
- `Takalaya::new()` : interner **en premier, dans cet ordre**, les 18 rôles puis les
  natures (`réservé, notion, composé, événement, groupe, quantité, nombre, rôle, individu,
  schéma, motif, langue, verbe, nom, unité`) → ids `1..=33` **par construction** ;
  `declare(chacun, réservé)` ; `intern` d'une notion ordinaire déclare `notion` ; la
  première utilisation d'un nœud en position de rôle déclare `rôle` (une fois).
- **La nature d'un composé n'est jamais déclarée : elle se déduit de sa tête** (D52.3).
  `event(verbe, …)` déclare `verbe` sur la **tête** ; `group(nom, …)` déclare `nom` ;
  `quantity(unité, …)` déclare `unité`. `Memory::is(x, nature)` : l'arête `(NATURE, est,
  nature)` de `x` **ou**, si `x` est un composé et que `nature ∈ {événement, groupe,
  quantité}`, la nature correspondante de sa tête (`verbe`, `nom`, `unité`). « Tous les
  événements » n'est pas une table : on les lit **par tête** (`in[verbe].slice(NATURE ‖
  est)`, puis `in[v].slice(STRUCTURE ‖ kind)` pour chaque verbe `v`) — c'est ainsi que la
  nuit travaille.
- `Takalaya::is(x: &str, nature: &str)`, `members(nature: &str) -> Vec<&str>` (tri D19).

**Vert quand :** `cargo test --test roles t2_01` (`id("kind") == Some(1)` … `id("langue") ==
Some(30)` ; `is("kind", "réservé")`), `t2_05` (`closests` par rôle : `chat →agent→ courir`,
`renard →agent→ courir`, `souris →patient→ courir` → `closests("chat")` contient `renard`,
pas `souris`), `t2_06` (persistance), `t2_07` (l'étape 1 rejouée). Et :

```rust
    #[test]
    fn nature_is_read_not_flagged() {
        let mut t = Takalaya::new();
        t.accumulate_role("army", "agent", "build", 1).unwrap();
        assert!(t.is("army", "notion"));
        assert!(t.is("agent", "rôle"));                 // déclaré à l'usage
        assert!(!t.is("army", "rôle"));
        assert_eq!(t.members("rôle").len(), 18 + 1);   // les réservés + agent
        let e = t.event("build", &[("agent", "army")]).unwrap();
        assert!(t.is("build", "verbe"));                // déclaré par event() sur la TÊTE
        assert!(t.is_id(e, "événement"));               // DÉDUIT : aucune arête de nature sur e
        assert_eq!(t.memory_natures_of(e), 0);           // (aide de test : out[e].family(NATURE).count())
    }
```

---

## Pas 5 — `memory.rs` : le squelette est une tranche ; l'empreinte

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton(pub Vec<Key>);      // la tranche STRUCTURE sortante, triée — (kind, tête) comprise

impl Skeleton {
    pub fn canonical(head: NodeId, parts: &[(NodeId, NodeId)]) -> Skeleton {
        let mut v: Vec<Key> = parts.iter().map(|&(r, p)| Key::new(STRUCTURE, r, p)).collect();
        v.push(Key::new(STRUCTURE, KIND, head));
        v.sort_unstable();                          // les doublons RESTENT (« chat et chien » = deux (agent, ·))
        Skeleton(v)
    }
    pub fn fingerprint(&self) -> u64 { /* un FxHasher sur les clés triées — 64 bits suffisent : on VÉRIFIE (D52.5) */ }
}
```

- `find(&self, sk) -> Option<NodeId>` : le candidat `skeletons.get(&fp)`, puis ceux de
  `collisions.get(&fp)` ; pour chacun **comparer** `out[id].family(STRUCTURE)` (déjà triée)
  à `sk.0` clé à clé. Insertion : si `skeletons[fp]` est pris par un autre squelette →
  `collisions[fp].push(id)`.
- `skeleton_of(id) -> Option<Skeleton>` (= la plage, copiée) ; `head(id)` = l'unique
  `(STRUCTURE, kind, ·)` ; `parts(id)` = la plage sans `kind` ; `compound_count(id)` = le
  compte de l'arête `kind` ; `is_compound(id)` = `head(id).is_some()`.

**Piège :** trier **avant** d'empreindre ; comparer **après** avoir trouvé l'empreinte —
sans le tri T2.8 échoue, sans la comparaison une collision fusionne deux événements en
silence.

**Vert quand :**

```rust
    #[test]
    fn skeleton_is_order_independent() {
        let a = Skeleton::canonical(34, &[(32, 36), (31, 35)]);
        let b = Skeleton::canonical(34, &[(31, 35), (32, 36)]);
        assert_eq!(a, b);
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_ne!(a.fingerprint(), Skeleton::canonical(34, &[(31, 36), (32, 35)]).fingerprint());
        assert_eq!(a.0[0], Key::new(STRUCTURE, KIND, 34));   // kind est le plus petit rôle : premier
    }
```

---

## Pas 6 — `memory.rs` : `insert_compound`, `bump`, la projection (D44)

`insert_compound(&mut self, id, sk: Skeleton, count) -> Result<(), MemoryError>` :

1. **Vérifier avant d'écrire** : chaque `k.node` du squelette existe (`NENode`) ; `id` existe
   (la façade a fait `touch`) et n'a **aucune** arête de structure (sinon ce n'est pas neuf).
2. Structure : `link(id, STRUCTURE, KIND, tête, count)` — **le compte vit ici** (D52.4) —
   puis, pour chaque partie : `link(id, STRUCTURE, k.role(), k.node, 1)` (présente). Les
   miroirs sont les occurrences.
3. Nature : **rien** (D52.3) — la façade a déclaré `verbe`/`nom`/`unité` sur la tête.
4. `skeletons.insert(fp, id)` (ou `collisions` si l'empreinte est prise).
5. **Projection** : pour chaque `k` **hors `kind`**, remonter la chaîne des têtes :
   ```
   let head = self.head(id).unwrap();
   let mut x = k.node;
   loop {
       self.link(x, PROFIL, k.role(), head, count)?;     // le profil : x →rôle→ tête du composé
       match self.head(x) { Some(h) => x = h, None => break }   // un groupe → son nom ; un événement → son verbe
   }
   ```

`bump(&mut self, id, count)` : `+count` sur l'arête `kind` de `id` et son miroir (**deux
écritures**, D52.4), puis la projection.

**Piège :** la projection cible la **tête du composé**, pas le composé : `army →agent→
build`, jamais `army →agent→ 38`.

**Vert quand :**

```rust
    #[test]
    fn compound_projects_on_head_chain() {
        let mut m = Memory::new_with_reserved();   // 31=agent 32=patient 33=attribut 34=build 35=army 36=dam 37=united_states
        for i in 31..=37 { m.touch(i); }
        m.declare(34, 31 /*verbe*/).unwrap(); m.declare(35, 32 /*nom*/).unwrap();   // ce que event()/group() font sur les TÊTES
        m.touch(40); m.insert_compound(40, Skeleton::canonical(35, &[(33, 37)]), 1).unwrap();
        m.touch(41); m.insert_compound(41, Skeleton::canonical(34, &[(31, 40), (32, 36)]), 1).unwrap();
        assert_eq!(m.weight(40, 31, 34), Some(1));                // le groupe est agent de build
        assert_eq!(m.weight(35, 31, 34), Some(1));                // ET army, sa tête
        assert_eq!(m.weight(37, 31, 34), None);                   // pas le modificateur
        assert!(m.in_slice(36, STRUCTURE, 32).any(|c| c == 41));  // dam apparaît en patient dans 41
        assert!(m.is(41, 22 /*événement*/));                      // DÉDUIT de la tête 34, déclarée verbe
        assert_eq!(m.compound_count(41), Some(1));                // sur l'arête kind
        assert_eq!(m.find(&Skeleton::canonical(34, &[(32, 36), (31, 40)])), Some(41));
    }
```

`cargo test --lib` vert, `cargo test --test takalaya` 20/20.

---

## Pas 7 — `lib.rs` : `compound`, `event`, `group`, et les lectures rendues

```rust
pub fn compound(&mut self, head: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
    let h = self.symbols.intern(&self.ids, head)?;
    let mut ps = Vec::with_capacity(parts.len());
    for (role, part) in parts { ps.push((self.role(role)?, self.symbols.intern(&self.ids, part)?)); }   // role() interne + déclare `rôle`
    self.compound_ids(h, ps, count)
}
pub fn compound_ids(&mut self, head: NodeId, parts: Vec<(NodeId, NodeId)>, count: Count) -> Result<(NodeId, bool), TakalayaError> {
    let sk = Skeleton::canonical(head, &parts);
    if let Some(id) = self.memory.find(&sk) { self.memory.bump(id, count)?; return Ok((id, false)); }
    let id = self.ids.next(); self.memory.touch(id);
    self.memory.insert_compound(id, sk, count)?;
    Ok((id, true))
}
pub fn event(&mut self, verb: &str, participants: &[(&str, &str)]) -> Result<NodeId, TakalayaError> {
    let v = self.symbols.intern(&self.ids, verb)?; self.memory.declare(v, VERBE)?;      // la nature va sur la TÊTE (D52.3)
    self.compound(verb, participants, 1).map(|(id, _)| id)
}
pub fn group(&mut self, noun: &str, modifiers: &[(&str, &str)]) -> Result<NodeId, TakalayaError> { … declare(nom, NOM) … }
```

Lectures : `participants(id) -> Vec<(&str, String)>` (nom du rôle, rendu de la partie) ;
`render(id) -> String` (notion → nom ; composé → `tête{rôle: rendu, …}` récursif) ;
`occurrences_of(notion, role) -> Vec<NodeId>` ; `to_text` : les notions triées par nom
(les lignes de profil avec leur rôle ; `assoc` s'écrit comme à l'étape 1 pour **T1.12**),
puis les composés par id, rendus.

**Piège (D37 étendu) :** un refus laisse les notions déjà internées et, si
`insert_compound` échoue après `next()`, un id consommé — bénin. Vérifie les parties
**dans `insert_compound` avant d'écrire**, jamais après.

**Vert quand :** `t2_08` (même id, `créé` vrai puis faux, compte 2 — participants dans
l'ordre inverse), `t2_09` (`cat eat mouse` ≠ `mouse eat cat` ; `chat{bleu}` ≠ `chat` ;
`pleuvoir{}` ≠ `pleuvoir`), `t2_10` (`skeleton_of(find(sk)) == sk` ; partie inexistante →
`Err`, rien créé), `t2_11` (rendu ; `name(id) == None` ; `notion_count` inchangé), `t2_16`.

---

## Pas 8 — `memory.rs` + `lib.rs` : `matching`, la subsomption (D47)

`Memory::matching(&self, constraints: &[(u8, NodeId, NodeId)] /* (famille, rôle, nœud) */, forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>` :

1. Pour chaque contrainte `(f, r, p)` : la tranche `in[p].slice(Key::famrole(f, r))`, **∪**
   la même tranche de chaque composé `g` de `in[p].slice(STRUCTURE ‖ kind)` (les groupes
   dont `p` est la tête — un niveau à l'étape 2). Une contrainte de **nature** (`(NATURE,
   EST, individu)`) est une contrainte comme une autre.
2. Trier par taille ; partir de la plus petite ; garder les ids présents dans toutes les
   autres (fusion sur `k.node` — toutes sont triées).
3. Filtrer par `forbidden` : aucune `(rôle, nœud)` interdite dans `out[id].family(STRUCTURE)`.
4. Rendre les ids ; la façade trie par `compound_count` décroissant.

`Takalaya::matching(head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)], natures: &[&str]) -> Vec<NodeId>`
— traduit **sans créer** ; `head` devient la contrainte `(STRUCTURE, kind, tête)`.

**Vert quand :** `t2_17` (2 contraintes trouvent l'événement à 3 parties ; une fausse →
vide), `t2_18` (« army » trouve l'événement dont l'agent est le groupe `army{…}`), en
release `t2_19` (`matching` à 2 contraintes < 1 ms sur 100 000 événements).

---

## Pas 9 — La persistance et la performance

`save`/`load` ne changent pas (D18 bis) ; ajoute les derives à `Key`, `Edge`, `Adj` (rkyv
archive `BTreeMap`), `IdSpace` (archiver `next` en `u32`). `find` doit marcher après
`load` (`skeletons` est sérialisé).

**Vert quand :** `roles` 7/7, `compounds` 11/11 + T2.19, `takalaya` 20/20 + perfs.
**L'étape 2 est finie.**

---

## Fin d'étape

- [ ] `takalaya` 20/20 + 4 perfs · `roles` 7/7 · `compounds` 11/11 + T2.19 · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : D42, D44, D47, D48, D51 marqués « codés » ; l'ordre des réservés confirmé
- [ ] **`git add -A && git commit && git push` — deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Dans `Memory` (entiers) | Dans `Takalaya` (chaînes) |
|---|---|---|
| **3 — réification** | rien : une partie est un id ; `is_top_level` = `in[x].family(STRUCTURE)` vide | `top_level(verbe)` |
| **4 — portée, nombres** | des natures réservées de plus ; `numbers` et les colonnes de valeurs | `number`, `quantity` |
| **5 — parcours** | `walk.rs` lit `matching`, les tranches, `closests(x, familles)` — le Levenshtein des squelettes = `closests(x, &[STRUCTURE])` | la trace |
| **7 — langues** | rien | `langs` s'allonge |
| **8 — calques, nuit** | `Adj::freeze` au gel ; la nuit écrit `DERIVE` ; `Layer { adds, sets }` | `resolve` |

**Le vocabulaire de l'étape** : *arête* = `(famille ‖ rôle, cible) → {count, pmi}` ;
*famille* = un régime d'écriture, une plage ; *tranche* = une plage `(famille, rôle)`
d'un tableau trié ; *profil* = la famille PROFIL (l'héritage de l'étape 1) ; *structure*
= la famille STRUCTURE (l'identité d'un composé, son squelette) ; *nature* = déclaré ;
*dérivé* = la nuit ; *projection* = l'écriture automatique du profil depuis la structure.

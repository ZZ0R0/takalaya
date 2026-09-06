# ÉTAPE 2 — Une arête, deux tables, des tranches : le profil par rôle, le composé, la nature

> **Réécrite le 5 septembre 2026 contre une implémentation de référence compilée**
> (D51, D52 ; `../REALISATION-FINALE.md` §1.2 ; résumé validé : `../resume-in-out-bounds.md`).
> Chaque pas ci-dessous a été réalisé dans une copie du crate, l'étape 1 restant verte
> après chacun ; les derives, signatures et pièges sont ceux que le compilateur a exigés.
> C'est **la** refonte de la roadmap — la seule : les étapes 3 à 10 n'y reviennent pas.

**Objectif :** tout ce qu'on sait d'un nœud devient **une arête** `(famille, rôle, cible)
→ {count, pmi}` ; un nœud, c'est deux tables — `out` et `in` — dont les **familles** sont
des tranches. Avec ça : le profil par rôle (`army →agent→ build 1`), le **composé**
(événement, groupe) qui n'existe qu'une fois par structure, la **nature** (« est un
verbe ») lue et non flaguée, et la subsomption (`matching`). La thèse en miniature :
*deux phrases de même structure, un seul nœud, compte 2 — et « army » retrouve « build »
sans connaître le reste de la phrase.*

**Le contrat, c'est les tests** : `code/tests/roles.rs` (T2.1–T2.7) et
`code/tests/compounds.rs` (T2.8–T2.19), **écrits et vérifiés** sur la référence. Ils ne
compilent pas tant que l'API n'existe pas — comme à l'étape 1. **Les 24 tests de
l'étape 1 ne sont jamais modifiés** et restent verts après chaque pas.

| Commande | Quoi |
|---|---|
| `cargo test --lib` | les tests unitaires dans `src/` (14 en fin d'étape) |
| `cargo test --test takalaya` | l'étape 1 — **20/20 à chaque pas** |
| `cargo test --test roles` · `--test compounds` | 7 + 11 tests de l'étape |
| `cargo test --release --test compounds -- --ignored --nocapture` | T2.19, la performance |

Mesures de la référence (release) : l'étape 1 inchangée (ingestion 1,5 s, `closests`
27 µs, `save`/`load` 0,19 s) ; **100 000 événements ingérés en 0,21 s, `matching` à deux
contraintes en 350 µs, `occurrences` en 0,4 µs**.

---

## L'architecture — une seule forme, quatre régimes d'écriture

```
        Cortex, les tests, l'humain
                 │  des CHAÎNES : accumulate_role("army", "agent", "build", 1)
                 │                event("build", &[("agent","army"), ("patient","dam")])
                 ▼
┌─ Takalaya (lib.rs) ─ MINCE ─────────────────────────────────────────────────┐
│  TRADUIT (symbols) → ALLOUE (ids) → touch/declare (memory) → PRÉSENTE         │
└───────┬──────────────────────────┬──────────────────────────┬───────────────┘
        │ des ENTIERS              │ chaîne ↔ notion          │ next()
        ▼                          ▼                          ▼
┌─ Memory ──────────────────┐  ┌─ Symbols ────────────────┐  ┌─ IdSpace ──┐
│ nodes : Vec<Node> (dense) │  │ (langue, "chat") ↔ 4711  │  │ AtomicU32  │
│   Node = { out, in }      │  │ une étiquette DÉNOTE     │  │ part de 1  │
│   UNE forme d'arête,      │  │ une ou plusieurs notions │  └────────────┘
│   4 familles = 4 tranches │  │ SON refus : nom vide     │
│ skeletons : u64 → id      │  └──────────────────────────┘
│ SON refus : réflexif,     │
│   inexistant, déjà posé   │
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
  Elle exige que **les trois nœuds existent** (`src`, `dst`, et le rôle) : c'est la façade
  qui `touch` un nœud à sa création. Les invariants d'une famille sont vérifiés avant.
- **Rien n'a de type** : composé = a une arête `(STRUCTURE, kind, ·)` ; « est un verbe » =
  `(NATURE, est, verbe)` ; « tous les verbes » = `in[verbe]`. La nature d'un composé se
  **déduit de sa tête** (D52.3).
- **`Memory` ne connaît ni chaîne ni allocation** ; une étiquette n'est pas un nœud.

## L'objet en mémoire, avec des valeurs

Après `event("build", &[("agent","army"), ("patient","dam"), ("lieu","valley")])` sur une
base neuve. Réservés posés par `new()` : rôles `1 kind … 19 tête`, natures `20 réservé …
34 unité`. Internés à la volée : `build 35`, `agent 36`, `army 37`, `patient 38`,
`dam 39`, `lieu 40`, `valley 41` ; le composé reçoit `42`.

```
nodes[42].out   (le composé — un seul tableau, trié par (famille ‖ rôle, cible))
  0x00_000001  STRUCTURE kind    35 build     1      ← sa tête ; LE COMPTE du composé est ici (D52.4)
  0x00_000024  STRUCTURE agent   37 army      1      ← ses parties (toujours 1 = présente) : LE SQUELETTE = cette plage
  0x00_000026  STRUCTURE patient 39 dam       1
  0x00_000028  STRUCTURE lieu    41 valley    1
  (pas de NATURE : « événement » se déduit — build est déclaré verbe par event(), D52.3)
nodes[42].in    (vide : contenu par personne — PREMIER PLAN)

nodes[37].out   (army)
  0x01_000024  PROFIL    agent   35 build     1      ← la PROJECTION : army a été agent de build 1 fois
  0x02_000004  NATURE    est     21 notion    1      ← posé par la façade à la création
nodes[37].in
  0x00_000024  STRUCTURE agent   42           1      ← « les composés où je suis agent » (miroir)
nodes[35].out   (build)
  0x02_000004  NATURE    est     21 notion    1
  0x02_000004  NATURE    est     32 verbe     1      ← posé par event() : c'est ÇA qui fait de 42 un événement
nodes[35].in
  0x00_000001  STRUCTURE kind    42           1      ← « les événements build » : build EST cette table
  0x01_000024  PROFIL    agent   37 army      1      ← miroirs du profil
  0x01_000026  PROFIL    patient 39 dam       1
  0x01_000028  PROFIL    lieu    41 valley    1
nodes[36].out   (agent)
  0x02_000004  NATURE    est     21 notion    1      ← un rôle est une notion…
  0x02_000004  NATURE    est     27 rôle      1      ← …déclarée rôle à sa première utilisation
memory.skeletons : { fp64([(0x1,35),(0x24,37),(0x26,39),(0x28,41)]) → 42 }   ← vérifiée à la lecture (D52.5)
memory.nodes     : Vec<Node>, index = id — la base est DENSE (D52.1)
```

- `count` : sur `kind` = les occurrences du composé ; sur une partie = `1` ; sur le profil
  = les co-occurrences ; sur la nature = les déclarations.
- **Les rôles sont des notions** : `notion_count()` les compte (`army, build, dam, valley`
  + `agent, patient, lieu` = 7) — les réservés, non.
- Sur le disque : rien à faire — `save` sérialise `Takalaya` entière (D18 bis).

---

## Pas 1 — `ids.rs` + `symbols.rs` : le compteur, les étiquettes par langue, le tampon d'unification

> **Le principe (validé le 6 septembre 2026) : `Symbols` n'attribue jamais de numéro.**
> Elle ne connaît pas le compteur. Un nœud reçoit son id d'un seul endroit — **le tampon
> d'unification** : `IdSpace` (le compteur) manié par la façade (`Takalaya::notion_in`),
> qui *injecte* l'id dans `Memory` (`touch`) et le *relie* à sa chaîne dans `Symbols`
> (`bind`). Un composé passe par le même tampon, sans jamais toucher `Symbols`.

**Pourquoi un compteur à part.** À l'étape 1, l'id d'une notion neuve était
`to_name.len()` — ça marchait parce que chaque chose neuve avait un nom. Un composé n'a pas
de nom : `to_name.len()` ne bouge pas, et « valley » prendrait le numéro du composé.
`IdSpace` est cette variable « prochain numéro libre », sortie du Vec des noms, pour
qu'elle avance même quand la chose neuve n'a pas de nom — et **une seule** pour plusieurs
`Memory` (les calques de l'étape 8 sont des `Memory`) : d'où hors de `Memory` aussi.

```
                        ┌──── le tampon d'unification : Takalaya::notion_in + IdSpace ────┐
« army » ─────────────► │ symbols.id_in(fr, "army") ?  Some(id) → id                      │
                        │                              None → id = ids.next()             │
                        │                                     memory.touch(id)      ← injecté
                        │                                     symbols.bind(fr, "army", id) ← relié
                        │                                     memory.declare(id, notion)  │
un composé (sans nom) ─►│ id = ids.next() ; memory.touch(id) ; memory.insert_compound(…)  │   (Symbols n'est pas appelé)
                        └──────────────────────────────────────────────────────────────────┘
```

**Le découpage en fichiers, en deux temps** : `src/ids.rs` naît **ici** (le compteur n'appartient
à aucune couche) ; `memory.rs` devient le dossier `memory/` **au pas 2**, quand tu remplaces
les types. Après le pas 2, l'arborescence est celle de `00-index.md` §1.

1. **`src/ids.rs`** (nouveau, `pub mod ids;` dans `lib.rs`). **Tout ce qui est dans `Takalaya`
   doit dériver rkyv** — y compris l'atomique, par un `with` :
   ```rust
   use rkyv::with::{AtomicLoad, Relaxed};
   use rkyv::{Archive, Deserialize, Serialize};
   use std::sync::atomic::{AtomicU32, Ordering};
   use crate::NodeId;

   /// LE COMPTEUR : « le prochain numéro libre ». C'est tout. Il vit dans Takalaya, personne ne le possède.
   #[derive(Archive, Serialize, Deserialize)]
   pub struct IdSpace {
       #[rkyv(with = AtomicLoad<Relaxed>)]        // rkyv archive un AtomicU32 en u32, et le restaure
       next: AtomicU32,                           // atomique = `next()` en &self ; lis-le comme `next += 1`
   }
   impl Default for IdSpace { fn default() -> Self { IdSpace { next: AtomicU32::new(1) } } }   // PART DE 1 : l'id 0 n'existe pas
   impl IdSpace {
       pub fn new() -> Self { IdSpace::default() }
       pub fn next(&self) -> NodeId { self.next.fetch_add(1, Ordering::Relaxed) }
       pub fn allocated(&self) -> u32 { self.next.load(Ordering::Relaxed) }        // = le prochain qui sera rendu
   }
   ```
   `symbols.rs` ne l'importe **pas** : elle ne connaît pas le compteur.

   **`src/symbols.rs`** :
   ```rust
   use rkyv::{Archive, Deserialize, Serialize};
   use rustc_hash::FxHashMap;
   use crate::{Count, NodeId};

   pub type LangId  = u16;
   pub type LabelId = u32;

   /// Une étiquette : une chaîne, dans une langue, et les notions qu'elle désigne (avec un compte).
   #[derive(Archive, Serialize, Deserialize)]
   pub struct Label { pub lang: LangId, pub text: Box<str>, pub denotes: Vec<(NodeId, Count)> }

   #[derive(Archive, Serialize, Deserialize)]          // PAS de Default dérivé : langs doit contenir "fr"
   pub struct Symbols {
       langs:     Vec<String>,                              // "fr" = 0, posée dans new()
       labels:    Vec<Label>,                               // LabelId = l'index
       by_string: FxHashMap<(LangId, Box<str>), LabelId>,   // LA PORTE : (langue, chaîne) → étiquette — l'ancien to_id
       of_notion: FxHashMap<NodeId, Vec<LabelId>>,          // L'INVERSE : notion → ses étiquettes — l'ancien to_name, par recherche
   }
   impl Default for Symbols { fn default() -> Self { Symbols { langs: vec!["fr".into()], … } } }
   ```
2. **`bind(&mut self, lang, text, id) -> Result<LabelId, SymbolError>`** — l'unique écriture :
   vide → `EmptyName` ; la chaîne existe déjà (`by_string`) → `denote(l, id, 1)` (l'id devient
   une dénotation de plus — la nuit s'en servira) ; sinon pousser `Label { lang, text, denotes:
   vec![(id, 1)] }`, indexer `by_string` et `of_notion`. **Aucun `ids.next()` ici.**
3. Lectures sans création : `id_in(lang, text) -> Option<NodeId>` (la notion la plus comptée),
   `id(text)` (langue 0), `candidates(lang, text) -> &[(NodeId, Count)]`, `name_in(id, lang)`,
   `name(id)`, **`notions() -> impl Iterator<Item = (NodeId, &str)>`** (pour `to_text`),
   `notion_count() = of_notion.len()`, `len()`, `is_empty()`. *Idiome de la clé :*
   `self.by_string.get(&(lang, Box::from(text)))` — une allocation par lecture, acceptée.
4. `denote(&mut self, l: LabelId, notion, count)` — ajoute ou renforce, garde `denotes` trié
   par compte décroissant.
5. `lib.rs` : `Takalaya { ids: IdSpace, symbols: Symbols, memory: Memory }` et **le tampon** :
   ```rust
   fn notion_in(&mut self, lang: u16, text: &str) -> Result<NodeId, TakalayaError> {
       if text.is_empty() { return Err(SymbolError::EmptyName.into()); }
       if let Some(id) = self.symbols.id_in(lang, text) { return Ok(id); }     // connue : son id, rien consommé
       let id = self.ids.next();                                                // neuve : un numéro…
       self.memory.touch(id);                                                   // …injecté dans Memory…
       self.symbols.bind(lang, text, id)?;                                      // …relié à sa chaîne…
       self.memory.declare(id, NOTION)?;                                        // …déclaré notion (pas 4)
       Ok(id)
   }
   fn notion(&mut self, text: &str) -> Result<NodeId, TakalayaError> { self.notion_in(0, text) }
   ```
   (`declare` arrive au pas 4 : d'ici là, la ligne est absente.) `accumulate` et `replace`
   de l'étape 1 appellent `notion` pour la source et la cible. **Et `to_text` change dès ce
   pas** : les ids ne sont plus `0..len` — itérer `symbols.notions()`, trier par nom.
6. Les 7 tests unitaires : une aide de test `intern(ids, &mut s, text)` qui rejoue le tampon
   en miniature (connu → `id` ; sinon `ids.next()` + `bind`) ; **les ids partent de 1** ;
   `empty_name_rejected` vérifie `bind(0, "", 7)` → `Err` et `ids.allocated() == 1`. Le 8ᵉ :

```rust
    #[test]
    fn labels_are_not_nodes() {
        let (ids, mut s) = (IdSpace::new(), Symbols::new());
        let a = intern(&ids, &mut s, "chat").unwrap();
        assert_eq!(s.candidates(0, "chat"), &[(a, 1)]);
        let c = ids.next();                                   // un composé : un id sans étiquette — Symbols n'en saura rien
        assert_eq!(s.name(c), None);
        assert_eq!(s.notion_count(), 1);
        let cat = ids.next(); s.bind(1, "cat", cat).unwrap();  // deux langues, deux notions…
        s.denote(0, cat, 5);                                  // …jusqu'à ce que la nuit fasse dénoter "chat" → cat, plus fort
        assert_eq!(s.id("chat"), Some(cat));
    }
```

**Vert quand :** `cargo test --lib` → 11 passés (8 symbols + tes 3 de memory), et
**`cargo test --test takalaya` → 20/20** — l'étape 1 ne voit pas la différence.

---

## Pas 2 — `memory.rs` : la forme unique — `Key`, `Edge`, `Adj`, `Node`, `NodeStore`

Remplace les structs de l'étape 1 par celles-ci, **d'un coup** :

```rust
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

pub const STRUCTURE: u8 = 0;  pub const PROFIL: u8 = 1;  pub const NATURE: u8 = 2;  pub const DERIVE: u8 = 3;
pub const KIND: NodeId = 1;   pub const ASSOC: NodeId = 2;   pub const IS_A: NodeId = 3;   pub const EST: NodeId = 4;
pub const ROLE_COUNT: NodeId = 19;                                   // … 16 valeur · 17 cmp · 18 contexte · 19 tête
pub const RESERVE: NodeId = 20;  pub const NOTION: NodeId = 21;  pub const COMPOSE: NodeId = 22;
pub const EVENEMENT: NodeId = 23;  pub const GROUPE: NodeId = 24;  pub const QUANTITE: NodeId = 25;
pub const NOMBRE: NodeId = 26;  pub const ROLE: NodeId = 27;  pub const INDIVIDU: NodeId = 28;
pub const SCHEMA: NodeId = 29;  pub const MOTIF: NodeId = 30;  pub const LANGUE: NodeId = 31;
pub const VERBE: NodeId = 32;  pub const NOM: NodeId = 33;  pub const UNITE: NodeId = 34;
pub const RESERVED_COUNT: NodeId = 34;

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]        Reflexive,
    #[error("noeud inexistant")]     NENode,
    #[error("composé déjà posé")]    AlreadyCompound,      // insert_compound sur un nœud qui a déjà une structure
}

/// La clé d'une arête : famille (8 bits) ‖ rôle (24 bits), puis la cible.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Archive, Serialize, Deserialize)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord, Hash))]   // EXIGÉ : la clé archivée d'un BTreeMap doit être Ord
pub struct Key { pub famrole: u32, pub node: NodeId }
impl Key {
    pub fn new(family: u8, role: NodeId, node: NodeId) -> Key { Key { famrole: Key::famrole(family, role), node } }
    pub fn famrole(family: u8, role: NodeId) -> u32 { (family as u32) << 24 | role }
    pub fn family(&self) -> u8 { (self.famrole >> 24) as u8 }
    pub fn role(&self) -> NodeId { self.famrole & 0x00FF_FFFF }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Archive, Serialize, Deserialize)]
pub struct Edge { pub count: Count, pub pmi: PMI }

pub const PROMOTE_AT: usize = 8;
#[derive(Archive, Serialize, Deserialize)]
pub enum Adj { Small(Vec<(Key, Edge)>), Large(BTreeMap<Key, Edge>) }   // Vec (D52.2) ; BTreeMap : les plages marchent
impl Default for Adj { fn default() -> Self { Adj::Small(Vec::new()) } }

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node { out: Adj, r#in: Adj }                              // `in` est un mot-clé : r#in

#[derive(Archive, Serialize, Deserialize)]
pub enum NodeStore { Dense(Vec<Node>), Sparse(FxHashMap<NodeId, Node>) }   // base dense / calque creux (D52.1)
impl Default for NodeStore { fn default() -> Self { NodeStore::Dense(Vec::new()) } }

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Memory {
    nodes:      NodeStore,
    skeletons:  FxHashMap<u64, NodeId>,        // empreinte 64 bits → id, VÉRIFIÉE (D52.5)
    collisions: FxHashMap<u64, Vec<NodeId>>,   // les rares empreintes partagées
    total_count: Count, update_count: Count,
}
```

**Les méthodes d'`Adj`** — `get(key)`, `get_mut(key)`, `entry(key) -> &mut Edge`,
`slice(famrole)`, `family(f)`, `iter()`, `len()`, `is_empty()`, `freeze()` :

- `get` : `Small` → `v.binary_search_by_key(&key, |(k, _)| *k).ok().map(|i| &v[i].1)` ;
  `Large` → `m.get(&key)`.
- `slice`/`family`/`iter` rendent **`Box<dyn Iterator<Item = (&Key, &Edge)> + '_>`** : les
  deux variantes produisent deux types d'itérateurs différents, une boîte est le moyen
  simple de les unifier. `Small` : `lo = v.partition_point(|(k, _)| k.famrole < fr)`,
  `hi = v.partition_point(|(k, _)| k.famrole <= fr)`, `v[lo..hi].iter()` ; `Large` :
  `m.range(Key { famrole: fr, node: 0 }..=Key { famrole: fr, node: u32::MAX })`. `family(f)`
  = la même chose entre `f << 24` et `f << 24 | 0x00FF_FFFF`.
- **`entry` — LE piège d'emprunt de l'étape.** On ne peut pas remplacer `*self` pendant
  qu'on tient `v` (E0506). Trois temps : *décider* (un booléen : `matches!(self,
  Adj::Small(v) if v.len() >= PROMOTE_AT && v.binary_search_by_key(&key, …).is_err())`),
  *promouvoir* (`let v = match std::mem::take(self) { Adj::Small(v) => v, _ => unreachable!() };
  *self = Adj::Large(v.into_iter().collect());`), *insérer* (`match self { Small(v) =>
  binary_search → Ok(i) => &mut v[i].1 / Err(i) => v.insert(i, (key, Edge::default())) ;
  Large(m) => m.entry(key).or_default() }`). `mem::take` exige `Default` — d'où le `impl`.
- `freeze` : `Large` → `Small(m.into_iter().collect())` (déjà ordonné), puis `shrink_to_fit`.

**`NodeStore`** : `get(id)`, `get_mut(id)`, `contains(id)`, `touch(id)` (`Dense` :
`if v.len() <= id { v.resize_with(id + 1, Node::default) }` — les ids arrivent dans l'ordre,
amorti), `ids()` (`Dense` : `1..v.len()` — l'id 0 n'existe jamais).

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

## Pas 3 — `memory.rs` + `lib.rs` : `link`, et l'étape 1 rejouée sur la famille PROFIL

**L'unique écriture bas niveau :**

```rust
pub fn link(&mut self, src: NodeId, family: u8, role: NodeId, dst: NodeId, delta: Count) -> Result<(), MemoryError> {
    if src == dst { return Err(MemoryError::Reflexive); }
    if !self.exists(src) || !self.exists(dst) || !self.exists(role) { return Err(MemoryError::NENode); }   // LE RÔLE AUSSI
    self.nodes.get_mut(src).unwrap().out.entry(Key::new(family, role, dst)).count += delta;   // emprunt 1
    self.nodes.get_mut(dst).unwrap().r#in.entry(Key::new(family, role, src)).count += delta;  // emprunt 2, après
    self.total_count += delta; self.update_count += 1;
    Ok(())
}
```

Plus `touch(id)`, `exists(id)`, `out(id) -> Option<&Adj>`, `r#in(id)`, et `set_count(…)`
(un `replace` : poser le compte exact des deux côtés). Puis l'API de l'étape 1 sur `PROFIL` :

- `set(s, r, t, n)` → `set_count(s, PROFIL, r, t, n)` ; `accumulate(s, r, t, n)` → `link` ;
- `weight(s, r, t)` = `out(s)?.get(Key::new(PROFIL, r, t))` ; `weight_all(s, t)` = la somme
  sur `out(s).family(PROFIL)` filtrée par `k.node == t` — `None` si aucune ;
  `links(s, r)` = la tranche, non triée ; `links_all(s)` fusionne par cible (`FxHashMap`
  accumulateur) ; `global_links_count()` = Σ sur `nodes.ids()` de `out.family(PROFIL).count()` ;
- **marges CALCULÉES** : `margin(x, family)` = Σ des comptes de `out.family(f)` + `in.family(f)` ;
  `update_pmi(s, r, t)` et `global_pmi_update()` (deux passes : les marges de tous les
  ids, `z`, puis chaque arête PROFIL — `pmi_value` inchangé) ;
- **`closests(a, families: &[u8])`** : pour chaque `(k, e_av)` de `out[a].family(f)`, les
  candidats sont **`in[k.node].slice(k.famrole)`** — voisins communs dans le même
  (famille, rôle) ; l'harmonique de l'étape 1 ; `closests(a)` de l'étape 1 = `closests(a, &[PROFIL])`.

Côté `lib.rs`, le tampon du pas 1 (`notion`) et une aide de plus :

```rust
/// Un rôle : une notion, déclarée `rôle` à sa première utilisation.
fn role(&mut self, text: &str) -> Result<NodeId, TakalayaError> {
    let id = self.notion(text)?;
    if !self.memory.is(id, ROLE) { self.memory.declare(id, ROLE)?; }
    Ok(id)
}
```

(`declare` et `is` sont au pas 4 — écris-les en même temps, ils tiennent en trois lignes.)
`accumulate(s, t, w)` = `accumulate_role(s, "assoc", t, w)` ; `replace` idem ; `weight(s, t)`
→ `weight_all` ; `pmi(s, t)` → rôle `ASSOC` ; `links(s)` → `links_all` puis tri D19 ;
`closests(s)` → `closests(id, &[PROFIL])`, `filter_map(name)` (un candidat composé n'a pas
de nom), tri `total_cmp` ; `accumulate_role`, `replace_role`, `weight_role`, `links_role`
(lecture : `symbols.id`, ne crée rien) ; **`notion_count()` = `symbols.notion_count() −
RESERVED.len()`** (les réservés sont internés mais ne sont pas des notions de l'utilisateur).

**Vert quand :** **`cargo test --test takalaya` → 20/20** (rien n'a changé pour l'étape 1),
`cargo test --lib` (tes tests de memory adaptés : `base(n)` qui `touch` 1..=n, rôle `ASSOC`,
`NENode` sur un id inconnu, le miroir lu dans `in`), et :

```rust
    #[test]
    fn accumulate_adds_up_and_roles_are_slices() {
        let mut m = base(40);
        m.accumulate(35, 31, 34, 1).unwrap();     // 31 = agent
        m.accumulate(35, 32, 34, 2).unwrap();     // 32 = patient
        assert_eq!(m.weight(35, 31, 34), Some(1));
        assert_eq!(m.weight_all(35, 34), Some(3));
        assert_eq!(m.weight(34, 31, 35), None);   // dirigé
        assert_eq!(m.links(35, 31), vec![(34, 1)]);
        assert_eq!(m.global_links_count(), 2);
    }
```

---

## Pas 4 — la nature : `declare`, `is`, `members`, et les réservés par construction

- `declare(&mut self, x, nature)` = `link(x, NATURE, EST, nature, 1)`. Jamais de retrait.
- `is(&self, x, nature) -> bool` : l'arête `(NATURE, est, nature)` de `x` ; **sinon, pour un
  composé, la déduction par la tête** (D52.3) : `événement ↔ tête verbe`, `groupe ↔ nom`,
  `quantité ↔ unité`, `composé ↔ a une tête` :
  ```rust
  let head_nature = match nature { EVENEMENT => VERBE, GROUPE => NOM, QUANTITE => UNITE, COMPOSE => 0, _ => return false };
  match self.head(x) { Some(h) => nature == COMPOSE || self.is(h, head_nature), None => false }
  ```
- `members(&self, nature) -> Vec<NodeId>` = `in[nature].slice(Key::famrole(NATURE, EST))`.
- `Takalaya::new()` : une constante **`RESERVED: [&str; 55]`** (voir « L'objet en mémoire ») — les 19 rôles `kind, assoc,
  is_a, est, dénote, de, traduit, ≈, instance, exception, polarité, modalité, temps, aspect,
  quant, valeur, cmp, contexte, tête` puis les 15 natures `réservé, notion, composé,
  événement, groupe, quantité, nombre, rôle, individu, schéma, motif, langue, verbe, nom,
  unité` — internés **dans cet ordre, en premier** (`intern` + `touch`), donc ids `1..=34`
  par construction ; puis `declare(id, RESERVE)` pour chacun et `declare(id, ROLE)` pour
  `id <= 19`. **Deux pièges** : le rôle de quantité s'appelle **`valeur`** (pas `nombre` :
  la chaîne "nombre" est la nature, une chaîne = une notion) ; et **`réservé` ne peut pas
  se déclarer lui-même** (`declare(20, 20)` = réflexif) — on le saute, c'est bénin.
- Façade : `is(x: &str, nature: &str)`, `is_id(x: NodeId, nature)`, `members(nature) ->
  Vec<&str>` (tri), `role_count()`, `find_id(text) -> Option<NodeId>` (= `symbols.id`).

**Vert quand :** `cargo test --test roles` → **7/7** : T2.1 (`find_id("kind") == Some(1)` …
`find_id("unité") == Some(34)` ; `is("kind", "rôle")` ; `notion_count() == 0`,
`global_links_count() == 0` — les natures ne sont pas du profil), T2.2–T2.4 (le profil
typé, les deux lectures, un rôle inconnu ne crée rien), T2.5 (`closests` par rôle :
`chat →agent→ courir 3`, `renard →agent→ courir 2`, `souris →patient→ courir 4` → `renard`
à `1/(1/3 + 1/2) = 1,2`, pas `souris`), T2.6 (`is("agent", "rôle")`, `role_count() == 20`),
T2.7 (les erreurs des couches ; `save`/`load` conservent rôles et natures ; `IdSpace`
restauré ; **et D37** : le refus réflexif de `x` a laissé `x` interné — `notion_count`
le compte).

---

## Pas 5 — `memory.rs` : le squelette est une tranche ; l'empreinte

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton(pub Vec<Key>);      // la tranche STRUCTURE sortante, triée — (kind, tête) comprise
impl Skeleton {
    pub fn canonical(head: NodeId, parts: &[(NodeId, NodeId)]) -> Skeleton {
        let mut v: Vec<Key> = parts.iter().map(|&(r, p)| Key::new(STRUCTURE, r, p)).collect();
        v.push(Key::new(STRUCTURE, KIND, head));
        v.sort_unstable();                          // les doublons RESTENT (« chat et chien »)
        Skeleton(v)
    }
    pub fn fingerprint(&self) -> u64 {              // un FxHasher sur les clés triées — VÉRIFIÉ ensuite (D52.5)
        let mut h = rustc_hash::FxHasher::default();
        for k in &self.0 { k.famrole.hash(&mut h); k.node.hash(&mut h); }
        h.finish()
    }
    pub fn head(&self) -> Option<NodeId> { … la clé de famrole == Key::famrole(STRUCTURE, KIND) … }
}
```

- `head(x)` = la première entrée de `out[x].slice(Key::famrole(STRUCTURE, KIND))` ;
  `is_compound(x) = head(x).is_some()` ; `compound_count(x)` = le compte de cette entrée ;
  `parts(x)` = la plage STRUCTURE sans `kind`, en `(rôle, partie)` ; `skeleton_of(x)`.
- `find(&self, sk)` : le candidat `skeletons[fp]`, puis ceux de `collisions[fp]` ; pour
  chacun **comparer** `out[id].family(STRUCTURE)` (déjà triée) à `sk.0` clé à clé
  (`Iterator::eq`).

**Piège :** `kind = 1` est le plus petit rôle : l'arête de tête est toujours **la première**
de la plage — `skeleton_is_order_independent` le vérifie.

**Vert quand :**

```rust
    #[test]
    fn skeleton_is_order_independent() {
        let a = Skeleton::canonical(34, &[(32, 36), (31, 35)]);
        let b = Skeleton::canonical(34, &[(31, 35), (32, 36)]);
        assert_eq!(a, b);
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_ne!(a.fingerprint(), Skeleton::canonical(34, &[(31, 36), (32, 35)]).fingerprint());
        assert_eq!(a.0[0], Key::new(STRUCTURE, KIND, 34));
    }
```

---

## Pas 6 — `memory.rs` : `insert_compound`, `bump`, la projection (D44)

`insert_compound(&mut self, id, sk: Skeleton, count) -> Result<(), MemoryError>` :

1. **Vérifier avant d'écrire** : la tête existe (`sk.head()`, sinon `NENode`) ; `id` existe ;
   chaque `k.node` **et chaque `k.role()`** existent ; `id` n'a **aucune** arête sortante
   (sinon `AlreadyCompound`).
2. Structure : `link(id, STRUCTURE, KIND, tête, count)` — **le compte vit ici** (D52.4) —
   puis, pour chaque partie : `link(id, STRUCTURE, k.role(), k.node, 1)`. Les miroirs sont
   les occurrences.
3. Nature : **rien** (D52.3).
4. `skeletons.insert(fp, id)` si libre, sinon `collisions[fp].push(id)`.
5. `project(id, count)` — pour chaque `(rôle, partie)` de `parts(id)`, remonter la chaîne
   des têtes : `x = partie ; loop { if x != head { link(x, PROFIL, rôle, head, count)? } ;
   match head(x) { Some(h) => x = h, None => break } }`. Le garde `x != head` évite un lien
   réflexif si une partie est la tête elle-même.

`bump(&mut self, id, count)` : `link(id, STRUCTURE, KIND, head, count)` (deux écritures) puis
`project(id, count)`.

Lectures : `occurrences(p, r)` = `in[p].slice(Key::famrole(STRUCTURE, r))` ;
`is_top_level(x)` = composé **et** `in[x].family(STRUCTURE)` vide.

**Vert quand :**

```rust
    #[test]
    fn compound_projects_on_head_chain() {
        let mut m = base(41);   // 31=agent 32=patient 33=attribut 34=build 35=army 36=dam 37=united_states
        m.declare(34, VERBE).unwrap(); m.declare(35, NOM).unwrap();          // ce que event()/group() font sur les TÊTES
        m.insert_compound(40, Skeleton::canonical(35, &[(33, 37)]), 1).unwrap();           // army{attribut: united_states}
        m.insert_compound(41, Skeleton::canonical(34, &[(31, 40), (32, 36)]), 1).unwrap();  // build{agent: g, patient: dam}
        assert_eq!(m.weight(40, 31, 34), Some(1));            // le groupe est agent de build
        assert_eq!(m.weight(35, 31, 34), Some(1));            // ET army, sa tête
        assert_eq!(m.weight(37, 31, 34), None);               // pas le modificateur
        assert!(m.occurrences(36, 32).contains(&41));
        assert!(m.is(41, EVENEMENT) && m.is(40, GROUPE) && m.is(41, COMPOSE));   // déduit de la tête
        assert_eq!(m.compound_count(41), Some(1));
        assert_eq!(m.find(&Skeleton::canonical(34, &[(32, 36), (31, 40)])), Some(41));
        m.bump(41, 2).unwrap();
        assert_eq!(m.compound_count(41), Some(3));
        assert_eq!(m.weight(35, 31, 34), Some(3));            // la projection suit
        assert!(m.is_top_level(41) && !m.is_top_level(40));
    }
```

`cargo test --lib` → 14 passés ; `cargo test --test takalaya` 20/20.

---

## Pas 7 — `lib.rs` : `compound`, `event`, `group`, `event_ids`, et les lectures rendues

```rust
pub fn compound(&mut self, head: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
    let h = self.notion(head)?;
    let mut ps = Vec::with_capacity(parts.len());
    for (role, part) in parts { ps.push((self.role(role)?, self.notion(part)?)); }
    self.compound_ids(h, ps, count)
}
pub fn compound_ids(&mut self, head: NodeId, parts: Vec<(NodeId, NodeId)>, count: Count) -> Result<(NodeId, bool), TakalayaError> {
    let sk = Skeleton::canonical(head, &parts);
    if let Some(id) = self.memory.find(&sk) { self.memory.bump(id, count)?; return Ok((id, false)); }
    for k in &sk.0 {                                        // vérifier AVANT d'allouer : pas d'id consommé pour rien
        if !self.memory.exists(k.node) || !self.memory.exists(k.role()) { return Err(MemoryError::NENode.into()); }
    }
    let id = self.ids.next();
    self.memory.touch(id);
    self.memory.insert_compound(id, sk, count)?;
    Ok((id, true))
}
pub fn event(&mut self, verb: &str, participants: &[(&str, &str)]) -> Result<NodeId, TakalayaError> {
    let v = self.notion(verb)?;
    if !self.memory.is(v, VERBE) { self.memory.declare(v, VERBE)?; }   // la nature va sur la TÊTE (D52.3)
    self.compound(verb, participants, 1).map(|(id, _)| id)
}
pub fn event_ids(&mut self, verb: &str, participants: &[(&str, NodeId)]) -> Result<NodeId, TakalayaError>   // des ids : réification
pub fn group(&mut self, noun: &str, modifiers: &[(&str, &str)]) -> Result<NodeId, TakalayaError>              // declare(nom, NOM)
```

Lectures : `find(head, parts) -> Option<NodeId>` (sans créer) ; `compound_count`,
`is_compound`, `skeleton_of`, `is_top_level` (déléguées) ; **`render(id) -> String`** —
une notion → son nom ; un composé → `tête{rôle: rendu, …}` récursif ; `participants(id)
-> Vec<(&str, String)>` ; `occurrences_of(notion, role) -> Vec<NodeId>`.

`to_text` : les notions nommées **hors réservés**, triées par nom ; sous chacune, ses
arêtes PROFIL — `  cible n` pour `assoc` (le format de l'étape 1, **T1.12 reste vert**),
`  --rôle--> cible n` pour les autres ; puis les composés, par id : `#42 = build{agent:
army, lieu: valley, patient: dam} 1`.

**Vert quand :** `cargo test --test compounds t2_08` … `t2_16` : T2.8 (même id, `créé`
vrai/faux, compte 2, projection à 2), T2.9 (rôles inversés ≠ ; `chat{bleu}` ≠ `chat` ;
`pleuvoir{}` ≠ `pleuvoir`), T2.10 (`find` ; une partie vide → `Err`, rien créé ; le rendu),
T2.11 (`to_text` — et **`notion_count() == 8`** : `eat, cat, mouse, blue, "blue mouse"` +
les rôles `agent, patient, attribut`), T2.12 (persistance des composés, `is_id(e,
"événement")` après `load`), T2.13 (la projection : groupe **et** tête, pas le modificateur ;
premier plan), T2.14, T2.15 (`sleep()` = `global_pmi_update` ; `pmi_role` non `None` des deux
côtés), T2.16 (occurrences, participants).

---

## Pas 8 — `matching`, la subsomption (D47)

`Memory::matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>` :

1. Pour chaque contrainte `(f, r, p)` : la tranche `in[p].slice(Key::famrole(f, r))` en un
   `Vec<NodeId>` ; si `f == STRUCTURE`, **y ajouter** la même tranche de chaque composé `g`
   de `occurrences(p, KIND)` (les groupes dont `p` est la tête) ; trier, dédoublonner.
2. Trier les ensembles par taille ; partir du plus petit ; garder les ids présents dans
   tous les autres (`binary_search`).
3. Filtrer par `forbidden` : aucune `Key::new(STRUCTURE, r, n)` interdite dans `out[id]`.
4. Rendre les ids (la façade trie par `compound_count` décroissant).

`Takalaya::matching(&self, head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)], natures: &[&str]) -> Vec<NodeId>`
— `head` devient la contrainte `(STRUCTURE, KIND, h)` ; chaque nature `(NATURE, EST, n)` ;
un nom inconnu → `Vec::new()` ; rien n'est créé.

**Piège :** une contrainte de nature seule (`natures = ["événement"]`, sans tête) ne rend
**rien** : la nature d'un composé n'est pas une arête (D52.3) — « tous les événements » se
lit par tête. T2.17 le vérifie.

**Vert quand :** `t2_17` (deux contraintes trouvent l'événement à trois parties ; une fausse
→ vide ; une partie interdite l'exclut ; `matching(Some("build"), [], [], [])` = tous les
`build`), `t2_18` (« army » trouve l'événement dont l'agent est le groupe `army{…}` ; pas
`united_states`), et en release `t2_19` (100 000 événements : ingestion, `matching` < 1 ms,
`occurrences` < 1 ms).

---

## Pas 9 — La persistance et la performance

Rien de neuf : `save`/`load` inchangés (D18 bis) — les derives posés aux pas 1 et 2
suffisent ; `IdSpace` est restauré (T2.7), `skeletons` aussi (T2.12). `Takalaya` n'a plus
`#[derive(Default)]` : `Default` = `new()` (les réservés).

**Vert quand :** `cargo test` complet — `--lib` 14, `takalaya` 20, `roles` 7, `compounds`
11 — puis en release les 4 perfs de l'étape 1 et T2.19. **L'étape 2 est finie.**

---

## Fin d'étape

- [ ] `takalaya` 20/20 + 4 perfs · `roles` 7/7 · `compounds` 11/11 + T2.19 · `--lib` 14 · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : D42, D44, D47, D48, D51, D52 marqués « codés »
- [ ] **`git add -A && git commit && git push` — deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Dans `Memory` (entiers) | Dans `Takalaya` (chaînes) |
|---|---|---|
| **3 — réification** | rien : `event_ids` existe déjà ; `is_top_level`, `depth` | `top_level(verbe)` |
| **4 — portée, nombres** | des natures réservées de plus ; `numbers` et les colonnes de valeurs | `number`, `quantity` (déclare `unité` sur la tête) |
| **5 — parcours** | `walk.rs` lit `matching`, les tranches, `closests(x, familles)` | la trace |
| **7 — langues** | rien | `intern_in(lang, …)`, `langs` s'allonge |
| **8 — calques, nuit** | `NodeStore::Sparse` pour un calque ; `Adj::freeze` ; la nuit écrit `DERIVE` | `resolve` |

**Le vocabulaire de l'étape** : *arête* = `(famille ‖ rôle, cible) → {count, pmi}` ;
*famille* = un régime d'écriture, une plage ; *tranche* = une plage `(famille, rôle)` ;
*profil* = PROFIL (l'héritage de l'étape 1) ; *structure* = STRUCTURE (le squelette) ;
*nature* = déclaré, déduit pour un composé ; *dérivé* = la nuit ; *projection* = l'écriture
automatique du profil depuis la structure, sur la chaîne des têtes.

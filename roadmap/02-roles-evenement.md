# ÉTAPE 2 — Le profil par rôle, le composé, les occurrences

> **Réécrite le 4 septembre 2026** contre `../REALISATION-FINALE.md` (D42–D48). C'est
> **la** refonte de la roadmap — la seule : elle pose toutes les structures de la forme
> finale ; les étapes 3 à 10 n'y reviennent pas. **⚠️ Deux inversions** : le composé
> contient ses parties (plus de `chat →agent→ e`, D43) ; les étiquettes vivent dans
> `Symbols`, pas dans `Memory` (D48 amendée le 04/09 au soir).

**Objectif :** un lien de **profil** porte un rôle (`army →agent→ build 1`) ; un
**composé** — événement, groupe nominal, plus tard quantité et schéma — est un nœud qui
contient ses parties et qui n'existe qu'**une fois** par structure ; chaque partie sait
dans quels composés elle apparaît. La thèse en miniature : *deux phrases de même
structure, un seul nœud, compte 2 — et « army » retrouve « build » sans connaître le reste
de la phrase.*

**Le contrat, c'est les tests** : `code/tests/roles.rs` (T2.1–T2.7) et
`code/tests/compounds.rs` (T2.8–T2.19), **écrits par l'assistant au démarrage de
l'étape**, avant ton premier pas — comme pour l'étape 1. En attendant, chaque pas porte
son mini-test à coller. **Les 24 tests de l'étape 1 ne sont jamais modifiés** et doivent
rester verts après chaque pas : c'est le garde-fou de la refonte.

| Commande | Quoi |
|---|---|
| `cargo test --lib` | les tests unitaires dans `src/` |
| `cargo test --test takalaya` | l'étape 1 — **20/20 à chaque pas** |
| `cargo test --test roles` · `--test compounds` | les tests de l'étape |
| `cargo test --release --test compounds -- --ignored` | T2.19, la performance |

---

## L'architecture — ce qui change, ce qui ne change pas

```
        Cortex, les tests, l'humain
                 │  des CHAÎNES : accumulate_role("army", "agent", "build", 1)
                 │                compound("build", &[("agent","army"), ("patient","dam")], 1)
                 ▼
┌─ Takalaya (lib.rs) ─ MINCE ───────────────────────────────────────────────────┐
│  TRADUIT (symbols, roles) → ALLOUE (ids) → DÉLÈGUE (memory) → PRÉSENTE        │
│  Elle seule fabrique un id neuf (IdSpace) — Memory ne sait pas allouer         │
└───────┬──────────────────────────┬──────────────────────────┬─────────────────┘
        │ des ENTIERS              │ chaîne ↔ notion          │ next()
        ▼                          ▼                          ▼
┌─ Memory ─────────────────┐  ┌─ Symbols ────────────────┐  ┌─ IdSpace ──┐
│ nodes : structure /      │  │ (langue, "chat") ↔ 4711  │  │ AtomicU32  │
│   profil / occurrences   │  │ une étiquette DÉNOTE     │  │ l'unique   │
│ skeletons : empreinte→id │  │ une ou plusieurs notions │  │ allocateur │
│ roles : RoleId → notion  │  │ SON refus : nom vide     │  └────────────┘
│ SON refus : réflexif,    │  └──────────────────────────┘
│   partie inconnue        │
└──────────────────────────┘
```

Trois règles qui tiennent toute l'étape :

- **Un nœud, trois tables** (D43) : `parts` répond « que contient-il ? », `outbound`
  « qu'est-il ? » (le profil, ce que l'étape 1 stockait déjà), `occurrences` « où
  apparaît-il ? ». Rien d'autre. Un composé qui participe à un autre a les trois
  remplies ; une notion atomique n'a que les deux dernières.
- **L'identité d'un composé est sa structure** (D42, hash-consing) : même tête, mêmes
  parties → même id, une fois pour toutes. Un composé ne change jamais ; modifier =
  créer un autre. Ses parties existent avant lui → **aucun cycle possible**.
- **`Memory` ne connaît ni chaîne ni allocation** : les ids viennent d'`IdSpace`, les
  noms de `Symbols`. Une étiquette n'est **pas** un nœud — elle *dénote* des nœuds.

## L'objet en mémoire, avec des valeurs

Après `compound("build", &[("agent","army"), ("patient","dam"), ("lieu","valley")], 1)`
sur une base neuve (rôles réservés `0 kind … 17 tête` déjà posés ; `agent = 18`,
`patient = 19`, `lieu = 20` internés à la volée) :

```
ids        :  next = 25
symbols    :  (fr,"build") → dénote [(21, 1)]   (fr,"army") → [(22, 1)]   (fr,"dam") → [(23, 1)]   (fr,"valley") → [(24, 1)]
              of_notion : 21 → ["build"], 22 → ["army"], …          ← 24 n'a PAS d'étiquette : c'est le composé
memory.roles : [kind, assoc, is_a, …, tête, agent, patient, lieu]   ← RoleId 18 = la notion "agent"

memory.nodes :
  24 → Node { head: Some(21), parts: [(18, 22), (19, 23), (20, 24)]… ← TRIÉ par (rôle, id)
              count: 1,
              outbound: {},  inbound: {},  occurrences: {} }               ← le composé lui-même
  22 (army)   → Node { head: None, parts: [], count: 0,
                       outbound: { 18: { 21 → Edge{count 1, pmi 0.0} } },   ← PROFIL : army →agent→ build
                       occurrences: { 18: Open{24} } }                     ← army est agent DANS 24
  21 (build)  → Node { …, inbound: { 18: Open{22}, 19: Open{23}, 20: Open{24} },
                       occurrences: { 0: Open{24} } }                      ← build est la TÊTE (kind) de 24
memory.skeletons : { fp(21, [(18,22),(19,23),(20,24)]) → [24] }
```

- **`Edge { count, pmi }`** : la cible est la clé de la table, `node` et `depth` sont
  partis (D42). `pmi` reste le cache de D38.5, à 0.0 jusqu'à l'étape 10.
- **Le profil a été écrit par `compound`, pas par toi** : `army →agent→ build` est la
  **projection** (D44) — chaque partie, et chaque tête de sa chaîne (un groupe → son
  nom), reçoit `x →rôle→ tête`. C'est ce que `weight_role("army","agent","build")` lit.
- **`occurrences` ne porte pas de compte** : le compte du composé est `nodes[24].count`
  — une seule vérité. `Open` à l'écriture ; `Frozen` (trié) est ce que le gel de
  l'étape 8 produira dans **la même enum** — écris les deux variantes maintenant.

Sur le disque : rien de nouveau à faire — `save` sérialise `Takalaya` entière (D18 bis),
les champs nouveaux partent avec les derives.

---

## Pas 1 — `symbols.rs` : les étiquettes, par langue, et l'allocateur

Ce pas est **la refonte de `Symbols`**, faite une fois, dans sa forme finale (D48).

1. Les types et l'allocateur :
   ```rust
   use std::sync::atomic::{AtomicU32, Ordering};

   pub type LangId  = u16;
   pub type LabelId = u32;

   /// L'unique allocateur d'ids — notions, composés, tous les calques.
   #[derive(Default)]
   pub struct IdSpace { next: AtomicU32 }
   impl IdSpace {
       pub fn next(&self) -> NodeId { self.next.fetch_add(1, Ordering::Relaxed) }
       pub fn allocated(&self) -> u32 { self.next.load(Ordering::Relaxed) }
   }

   pub struct Label { pub lang: LangId, pub text: Box<str>, pub denotes: Vec<(NodeId, Count)> }

   #[derive(Default)]
   pub struct Symbols {
       langs:     Vec<String>,                              // "fr" = 0, posée dans new()
       labels:    Vec<Label>,                               // LabelId = l'index
       by_string: FxHashMap<(LangId, Box<str>), LabelId>,   // la porte
       of_notion: FxHashMap<NodeId, Vec<LabelId>>,          // l'inverse : les étiquettes d'une notion
   }
   ```
   (`fetch_add` avec `&self` : c'est ce qui rendra l'allocation partageable entre fils
   à l'étape 8 sans y revenir.)
2. `Symbols::new()` pose `langs = vec!["fr".into()]`.
3. `intern_in(&mut self, ids: &IdSpace, lang: LangId, text: &str) -> Result<NodeId, SymbolError>` :
   vide → `Err(EmptyName)` ; `by_string` connaît `(lang, text)` → rendre
   `labels[l].denotes[0].0` (la notion la plus comptée — à la création il n'y en a
   qu'une) ; sinon `id = ids.next()`, pousser `Label { lang, text, denotes: vec![(id, 1)] }`,
   indexer `by_string` et `of_notion[id]`. *Idiome pour la clé sans double allocation :*
   `self.by_string.get(&(lang, text.into()))` alloue une `Box<str>` par lecture — accepte-le
   à l'étape 2, note-le pour l'étape 8 (clé empruntée via `raw_entry` ou `hashbrown`).
4. `intern(&mut self, ids, text)` = `intern_in(ids, 0, text)` — **l'API de l'étape 1
   ne bouge pas**.
5. Les lectures, qui ne créent rien : `id_in(lang, text) -> Option<NodeId>` ;
   `id(text)` ; `candidates(lang, text) -> &[(NodeId, Count)]` (vide si inconnu) ;
   `name(id) -> Option<&str>` = la première étiquette de `of_notion[id]` en langue 0 ;
   `name_in(id, lang)` ; `notion_count() -> usize` = `of_notion.len()` — **un composé
   n'y est pas** ; `len()` reste un alias de `notion_count()` pour l'étape 1.
6. L'écriture de la nuit, prête mais inutilisée : `denote(&mut self, label: LabelId,
   notion: NodeId, count: Count)` (ajoute ou incrémente ; garde `denotes` trié par compte
   décroissant).
7. `lib.rs` : `Takalaya { ids: IdSpace, symbols: Symbols, memory: Memory }` ; chaque
   `self.symbols.intern(x)` devient `self.symbols.intern(&self.ids, x)`.

**Vert quand :** `cargo test --lib` (les 7 tests de symbols adaptés : `intern` prend
`&IdSpace`) et **`cargo test --test takalaya` → 20/20** — l'étape 1 ne voit pas la
différence. Plus ce mini-test :

```rust
    #[test]
    fn labels_are_not_nodes() {
        let ids = IdSpace::default();
        let mut s = Symbols::new();
        let a = s.intern(&ids, "chat").unwrap();
        assert_eq!(s.intern(&ids, "chat").unwrap(), a);          // dédup par la chaîne
        assert_eq!(s.candidates(0, "chat"), &[(a, 1)]);
        assert_eq!(s.name(a), Some("chat"));
        let c = ids.next();                                       // un composé : un id sans étiquette
        assert_eq!(s.name(c), None);
        assert_eq!(s.notion_count(), 1);
    }
```

---

## Pas 2 — `memory.rs` : les types de la forme finale

Remplace les structs de l'étape 1 par celles-ci — **d'un coup**, pas champ par champ :

```rust
pub type RoleId = u16;

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]        Reflexive,
    #[error("noeud inexistant")]     NENode,
    #[error("trop de rôles")]        TooManyRoles,
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Edge { pub count: Count, pub pmi: PMI }          // la cible est la clé

#[derive(Archive, Serialize, Deserialize)]
pub enum Occurrences { Open(FxHashSet<NodeId>), Frozen(Box<[NodeId]>) }
impl Occurrences {
    pub fn contains(&self, id: NodeId) -> bool { … }        // Open: get ; Frozen: binary_search
    pub fn iter(&self) -> impl Iterator<Item = NodeId> + '_ { … }
    pub fn insert(&mut self, id: NodeId) { … }              // Frozen → panic!("gelé") : ne doit jamais arriver
    pub fn len(&self) -> usize { … }
}
impl Default for Occurrences { fn default() -> Self { Occurrences::Open(FxHashSet::default()) } }

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node {
    pub(crate) head:  Option<NodeId>,                       // Some = composé
    pub(crate) parts: Box<[(RoleId, NodeId)]>,              // trié par (rôle, id) ; vide pour une notion
    pub(crate) count: Count,                                // occurrences du composé
    outbound: FxHashMap<RoleId, FxHashMap<NodeId, Edge>>,   // le PROFIL
    inbound:  FxHashMap<RoleId, Occurrences>,               // qui m'a dans son profil (closests)
    outbound_count: Count, inbound_count: Count,            // marges de profil
    occurrences: FxHashMap<RoleId, Occurrences>,            // les composés dont je suis une partie
}

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Memory {
    nodes:     FxHashMap<NodeId, Node>,
    skeletons: FxHashMap<u128, Vec<NodeId>>,                // empreinte → ids (presque toujours 1)
    roles:     Vec<NodeId>,                                 // RoleId → la notion du rôle
    role_of:   FxHashMap<NodeId, RoleId>,                   // l'inverse
    total_count: Count, update_count: Count,
}

pub const KIND: RoleId = 0;
pub const ASSOC: RoleId = 1;
```

`register_role(&mut self, notion: NodeId) -> Result<RoleId, MemoryError>` : déjà connu →
son id ; `roles.len() == 65_536` → `TooManyRoles` ; sinon pousser. La façade, dans
`Takalaya::new()`, interne les 18 réservés **dans cet ordre** et les enregistre :
`kind, assoc, is_a, dénote, de, traduit, ≈, instance, exception, polarité, modalité,
temps, aspect, quant, nombre, cmp, contexte, tête`.

**Vert quand :** `cargo build` compile (les fonctions de l'étape 1 ne compilent plus —
c'est le pas 3), et le mini-test de `Occurrences` :

```rust
    #[test]
    fn occurrences_open_and_frozen_agree() {
        let mut o = Occurrences::default();
        o.insert(7); o.insert(3);
        let f = Occurrences::Frozen(vec![3, 7].into_boxed_slice());
        assert!(o.contains(3) && f.contains(3) && !f.contains(4));
        assert_eq!(o.len(), f.len());
    }
```

---

## Pas 3 — `memory.rs` : le profil par rôle (l'étape 1 rejouée avec un rôle)

Réécris `set`, `accumulate`, `weight`, `links`, `global_links_count`, `update_pmi`,
`global_pmi_update`, `closests` avec le rôle en **première clé** :

- `set(&mut self, s, r: RoleId, t, count)` : `validate(s, t)?` ; `previous` lu dans
  `outbound[r][t]` ; écrire `outbound.entry(r).or_default().insert(t, Edge{count, pmi: 0.0})` ;
  `inbound.entry(r).or_default().insert(s)` ; marges `+= count ; -= previous` des deux côtés.
  Deux emprunts successifs, comme avant.
- `accumulate(s, r, t, count)` = `set(s, r, t, current + count)`.
- `weight(s, r, t) -> Option<Count>` ; `weight_all(s, t) -> Option<Count>` = la **somme sur
  les rôles** (`None` si aucun) ; `links(s, r) -> Vec<(NodeId, Count)>` ;
  `links_all(s) -> Vec<(NodeId, Count)>` fusionne par cible en sommant ;
  `global_links_count()` = Σ sur tous les rôles de `outbound[r].len()`.
- **Marges** : `m(x)` = `outbound_count + inbound_count`, tous rôles confondus — la
  formule du PMI ne change pas ; `update_pmi(s, r, t)` prend le rôle.
- **`closests(a)` par rôle** (D50 §4.1) : la boucle externe itère `outbound` rôle par
  rôle ; pour chaque `(r, v, c_av)`, les candidats sont `inbound[r]` de `v` — un voisin
  commun **dans le même rôle**. L'harmonique et l'accumulateur sont ceux du pas 5 de
  l'étape 1.
- `lib.rs` : `accumulate(s, t, w)` = `accumulate_role(s, "assoc", t, w)` ; `weight(s, t)`
  → `weight_all` ; `links(s)` → `links_all` (puis tri D19) ; `accumulate_role`,
  `replace_role`, `weight_role`, `links_role` : interner source et cible, **résoudre le
  rôle** — `role_id(&mut self, name) -> Result<RoleId, TakalayaError>` = la notion du rôle
  (`symbols.intern`) puis `memory.register_role` ; en lecture, `role_id_if_known(name)
  -> Option<RoleId>` ne crée rien.

**Vert quand :** **`cargo test --test takalaya` → 20/20** (rien n'a changé pour
l'étape 1 : un seul rôle), `cargo test --lib` (tes trois tests de memory adaptés au
rôle `ASSOC`), et :

```rust
    #[test]
    fn roles_are_the_first_key() {
        let mut m = Memory::new();                 // 0=army 1=build
        m.accumulate(0, 18, 1, 1).unwrap();        // agent
        m.accumulate(0, 19, 1, 2).unwrap();        // patient
        assert_eq!(m.weight(0, 18, 1), Some(1));
        assert_eq!(m.weight_all(0, 1), Some(3));
        assert_eq!(m.links(0, 18), vec![(1, 1)]);
        assert_eq!(m.global_links_count(), 2);
    }
```

---

## Pas 4 — `memory.rs` : le squelette et l'empreinte

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton { pub head: NodeId, pub parts: Vec<(RoleId, NodeId)> }

impl Skeleton {
    pub fn canonical(head: NodeId, mut parts: Vec<(RoleId, NodeId)>) -> Skeleton {
        parts.sort_unstable();                 // par (rôle, id) — les doublons RESTENT (« chat et chien »)
        Skeleton { head, parts }
    }
    pub fn fingerprint(&self) -> u128 {
        // deux FxHasher à graines distinctes, concaténés — suffisant ici ; xxh3_128 à l'étape 8 si mesuré
        let mut lo = FxHasher::default(); let mut hi = FxHasher::with_seed(0x9E37_79B9);
        self.head.hash(&mut lo); self.head.hash(&mut hi);
        for p in &self.parts { p.hash(&mut lo); p.hash(&mut hi); }
        ((hi.finish() as u128) << 64) | lo.finish() as u128
    }
}
```

- `find(&self, sk: &Skeleton) -> Option<NodeId>` : `skeletons.get(&fp)` puis, pour chaque
  candidat, **comparer** `nodes[id].head == Some(sk.head) && nodes[id].parts[..] == sk.parts[..]`.
  La comparaison rend l'index exact même en cas de collision.
- `skeleton_of(&self, id) -> Option<Skeleton>` ; `is_compound(id) -> bool` ;
  `compound_count(id) -> Option<Count>` ; `parts(id) -> &[(RoleId, NodeId)]`.

**Piège :** trier **avant** d'empreindre (sinon `[(agent, cat), (patient, mouse)]` et
l'inverse ont deux empreintes — T2.8 échoue), et comparer **après** avoir trouvé
l'empreinte (sinon une collision fusionne deux événements en silence — invisible en
test, catastrophique en production).

**Vert quand :**

```rust
    #[test]
    fn skeleton_is_order_independent() {
        let a = Skeleton::canonical(5, vec![(19, 2), (18, 1)]);
        let b = Skeleton::canonical(5, vec![(18, 1), (19, 2)]);
        assert_eq!(a, b);
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_ne!(a.fingerprint(), Skeleton::canonical(5, vec![(18, 2), (19, 1)]).fingerprint());
    }
```

---

## Pas 5 — `memory.rs` : `insert_compound`, `bump`, et la projection (D44)

`insert_compound(&mut self, id: NodeId, sk: Skeleton, count: Count) -> Result<(), MemoryError>` :

1. Chaque partie et la tête doivent exister dans `nodes` (`NENode`) — **vérifier avant
   d'écrire quoi que ce soit** (un composé à moitié posé est pire qu'un refus).
2. `nodes.entry(id).or_default()` : `head = Some(sk.head)`, `parts = sk.parts.into()`,
   `count = count`.
3. Pour chaque `(r, p)` : `nodes[p].occurrences.entry(r).or_default().insert(id)` ;
   puis `nodes[sk.head].occurrences.entry(KIND).or_default().insert(id)`.
4. `skeletons.entry(fp).or_default().push(id)`.
5. **La projection** — pour chaque `(r, p)`, remonter la chaîne des têtes :
   ```
   let mut x = p;
   loop {
       self.accumulate(x, r, head, count)?;      // le profil : x →r→ head
       match self.nodes[&x].head { Some(h) => x = h, None => break }
   }
   ```
   (Lire `head` **avant** d'appeler `accumulate` si l'emprunt gêne : copie l'`Option`.)

`bump(&mut self, id, count) -> Result<(), MemoryError>` : `count += count` puis la
projection (étape 5 seulement — les occurrences sont déjà là).

**Piège :** la projection appelle `accumulate` avec le rôle de la partie et la **tête du
composé** pour cible — pas le composé. `army →agent→ build`, jamais `army →agent→ 24`.

**Vert quand :**

```rust
    #[test]
    fn compound_projects_on_head_chain() {
        let mut m = Memory::new();                              // 0=build 1=army 2=dam 3=united_states
        for i in 0..4 { m.touch(i); }                           // touch: crée le Node vide (à écrire : entry().or_default())
        let g = Skeleton::canonical(1, vec![(17, 3)]);          // army{tête… non : attribut} — ici rôle 17 pour l'exemple
        m.insert_compound(10, g, 1).unwrap();                   // le groupe 10, tête army
        let e = Skeleton::canonical(0, vec![(18, 10), (19, 2)]); // build{agent: g, patient: dam}
        m.insert_compound(11, e, 1).unwrap();
        assert_eq!(m.weight(10, 18, 0), Some(1));               // le groupe est agent de build
        assert_eq!(m.weight(1, 18, 0),  Some(1));               // ET army, sa tête
        assert_eq!(m.weight(3, 18, 0),  None);                  // pas le modificateur
        assert!(m.occurrences(2, 19).contains(&11));            // dam apparaît en patient dans 11
        assert_eq!(m.find(&Skeleton::canonical(0, vec![(19, 2), (18, 10)])), Some(11));
    }
```

`cargo test --lib` vert, `cargo test --test takalaya` 20/20.

---

## Pas 6 — `lib.rs` : `compound`, `event`, `group`

La façade seule alloue :

```rust
pub fn compound(&mut self, head: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
    let head_id = self.symbols.intern(&self.ids, head)?;
    let mut ps = Vec::with_capacity(parts.len());
    for (role, part) in parts {
        ps.push((self.role_id(role)?, self.symbols.intern(&self.ids, part)?));
    }
    self.compound_ids(head_id, ps, count)
}
pub fn compound_ids(&mut self, head: NodeId, parts: Vec<(RoleId, NodeId)>, count: Count) -> Result<(NodeId, bool), TakalayaError> {
    let sk = Skeleton::canonical(head, parts);
    if let Some(id) = self.memory.find(&sk) { self.memory.bump(id, count)?; return Ok((id, false)); }
    let id = self.ids.next();
    self.memory.insert_compound(id, sk, count)?;
    Ok((id, true))
}
pub fn event(&mut self, verb: &str, participants: &[(&str, &str)]) -> Result<NodeId, TakalayaError> { … compound(…, 1).map(|(id, _)| id) }
pub fn group(&mut self, noun: &str, modifiers: &[(&str, &str)]) -> Result<NodeId, TakalayaError> { … idem }
```

**Piège (D37 étendu) :** un refus (`NENode` impossible ici — tout est interné ; mais
un nom vide dans une partie) laisse les notions internées avant lui, **et un id
d'`IdSpace` consommé si `insert_compound` échoue après `next()`** — bénin (un trou dans
la numérotation), mais fais l'ordre `find` → `next` → `insert` et vérifie les parties
**dans `insert_compound` avant d'écrire**, jamais après.

**Vert quand :** `cargo test --test compounds t2_08` … `t2_10` (T2.8 même id, `créé`
vrai puis faux, compte 2 ; T2.9 trois distinctions ; T2.10 `skeleton_of(find(sk)) == sk`
et partie inexistante → rien créé).

---

## Pas 7 — `lib.rs` : les lectures traduites — `participants`, `occurrences_of`, `to_text`

- `participants(&self, compound: NodeId) -> Vec<(&str, String)>` : pour chaque `(r, p)`
  de `parts` : le **nom du rôle** (`symbols.name(memory.roles[r])`) et le **rendu** de la
  partie — `name(p)` si c'est une notion, sinon son squelette rendu (récursif).
- `render(&self, id) -> String` : notion → son nom ; composé →
  `tête{rôle: rendu, rôle: rendu}` dans l'ordre de `parts` ; c'est ce que `to_text`
  affiche à la place d'un nom.
- `occurrences_of(&self, notion: &str, role: &str) -> Vec<NodeId>` (ne crée rien).
- `to_text` : les notions triées par nom comme à l'étape 1, chaque ligne de profil avec
  son rôle (`  --agent--> build 1` ; le rôle `assoc` s'écrit comme avant, sans flèche
  nommée, pour que **T1.12 reste vert**) ; puis les composés, triés par id, rendus.

**Vert quand :** `cargo test --test takalaya` 20/20 (T1.12 compris), `cargo test --test
compounds t2_11` (le rendu, `name(id) == None`, `notion_count` inchangé), `t2_16`.

---

## Pas 8 — `memory.rs` + `lib.rs` : `matching`, la subsomption (D47)

`Memory::matching(&self, head: Option<NodeId>, parts: &[(RoleId, NodeId)], forbidden: &[(RoleId, NodeId)]) -> Vec<NodeId>` :

1. Pour chaque `(r, p)` demandé, l'ensemble `S` = `occurrences[r]` de `p`, **plus**
   `occurrences[r]` de chaque composé `g` de `occurrences[KIND]` de `p` (les groupes
   dont `p` est la tête — un niveau à l'étape 2). Représente `S` comme un `Vec<NodeId>`
   trié ou un `FxHashSet` — au choix, mais **mesure T2.19**.
2. Trier les `S` par taille croissante ; partir du plus petit ; garder les ids présents
   dans tous les autres (`contains`).
3. Filtrer : `head` si donné (`nodes[id].head == head`) ; et **aucune** partie de
   `forbidden` dans `nodes[id].parts` (recherche linéaire — ≤ 10 parties).
4. Rendre les ids (ordre quelconque ; la façade trie par `count` décroissant).

`Takalaya::matching(&self, head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)]) -> Vec<NodeId>`
— traduit **sans créer** (`id`, `role_id_if_known`) ; un nom inconnu → `Vec::new()`.

**Piège :** sans `forbidden`, la question « les chiens volent-ils ? » trouverait « aucun
chien ne vole » (T4.1). L'étape 2 fournit le paramètre ; l'étape 5 y met `(polarité, non)`
par défaut.

**Vert quand :** `cargo test --test compounds t2_17` (2 contraintes trouvent l'événement
à 3 parties ; une contrainte fausse → vide), `t2_18` (« army » trouve l'événement dont
l'agent est le **groupe** `army{united_states}`), puis en release `t2_19` :
`matching` à 2 contraintes < 1 ms sur 100 000 événements.

---

## Pas 9 — La persistance et la performance

`save`/`load` **ne changent pas** (D18 bis : `Takalaya` entière, derives) — ajoute les
derives aux types neufs (`Occurrences`, `Skeleton` n'a pas besoin d'être archivé,
`IdSpace` : archiver `next` comme `u32`, reconstruire l'`AtomicU32`). Vérifie que
`find` fonctionne après `load` : `skeletons` est sérialisé avec le reste.

**Vert quand :** `cargo test --test roles` **7/7**, `cargo test --test compounds`
**11/11** + `t2_19` en release, `cargo test --test takalaya` **20/20** + perfs.
**L'étape 2 est finie.**

---

## Fin d'étape

- [ ] `takalaya` 20/20 + 4 perfs · `roles` 7/7 · `compounds` 11/11 + T2.19
- [ ] `cargo clippy` : zéro avertissement, ou chacun compris
- [ ] `SPECS-A-CADRER.md` : D42–D44, D47, D48 marqués « codés » ; l'ordre des 18 rôles
      réservés confirmé
- [ ] **`git add -A && git commit && git push` — dans les deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Dans `Memory` (entiers) | Dans `Takalaya` (chaînes) |
|---|---|---|
| **3 — réification** | rien : une partie est un id ; deux lecteurs (`is_top_level`, `depth`) | `top_level(verbe)` |
| **4 — portée, nombres** | `numeric`, `seen`, `provenance`, `surface`, `traits` : des colonnes **ajoutées** | les notions réservées de portée, `number`, `quantity` |
| **5 — parcours** | `walk.rs` lit `matching`, `occurrences`, `links` | la trace traduite |
| **7 — langues** | rien | `langs` s'allonge ; `intern_in(lang, …)` |
| **8 — calques, nuit** | `Occurrences::Frozen` rempli par le gel ; `Layer { adds, sets }` autour de `Memory` | `open_layer`, `resolve` |

**Le vocabulaire de l'étape** : *profil* = `outbound` (ce qu'une notion est : des
agrégats à comptes, l'héritage de l'étape 1) ; *structure* = `head` + `parts` (ce qu'un
composé contient — son identité) ; *occurrences* = où un nœud apparaît comme partie ;
*projection* = l'écriture automatique du profil depuis la structure, sur la chaîne des
têtes ; *empreinte* = le hachage 128 bits du squelette, vérifié par comparaison.

La règle générale ne change pas : **une table en ids et son invariant → `Memory` ; un
nom → `Symbols` ; l'allocation, la traduction et le disque → `Takalaya`.**

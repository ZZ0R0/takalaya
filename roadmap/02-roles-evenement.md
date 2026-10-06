# ÉTAPE 2 — Une arête, deux tables, des tranches : le profil par rôle, le composé, la nature

> **Réécrite le 6 septembre 2026** : chaque signature est **complète** (types des paramètres
> et du retour), et les noms suivent **ta convention de `memory.rs`** — `source_node_id`,
> `target_node_id`, `role_node_id`, `previous_count`, `label_id`, `lang_id` : un nom dit ce
> qu'est la chose. Tout a été compilé et testé sur l'implémentation de référence
> (`cours/reference/`, 118 tests). D51, D52 ; résumé validé : `../resume-in-out-bounds.md`.
> C'est **la** refonte de la roadmap — la seule. **D54 (23 septembre)** : `memory/` est agnostique — aucune constante de famille ni de rôle
> n'y entre ; la façade décide la disposition (`Layout`) et nomme les familles dans ses appels ; les marges et `z_alpha` existent pour toutes les familles.

**Objectif :** tout ce qu'on sait d'un nœud devient **une arête** `(famille, rôle, cible) →
{count, pmi}` ; un nœud, c'est deux tables — `out` et `in` — dont les **familles** sont des
tranches. Avec ça : le profil par rôle (`army →agent→ build 1`), le **composé** (événement,
groupe) qui n'existe qu'une fois par structure, la **nature** (« est un verbe ») lue et non
flaguée, la subsomption (`matching`). La thèse en miniature : *deux phrases de même structure,
un seul nœud, compte 2 — et « army » retrouve « build » sans connaître le reste de la phrase.*

**Le contrat, c'est les tests** : `code/tests/roles.rs` (T2.1–T2.7) et `code/tests/compounds.rs`
(T2.8–T2.19), **écrits et vérifiés**. **Les 24 tests de l'étape 1 ne sont jamais modifiés** et
restent verts après chaque pas.

| Commande | Quoi |
|---|---|
| `cargo test --lib` | les tests unitaires dans `src/` (14 en fin d'étape) |
| `cargo test --test takalaya` | l'étape 1 — **20/20 à chaque pas** |
| `cargo test --test roles` · `--test compounds` | 7 + 11 tests de l'étape |
| `cargo test --release --test compounds -- --ignored --nocapture` | T2.19 (référence : 100 000 événements en 0,21 s ; `matching` 350 µs) |

**Les types de base** (dans `lib.rs`, inchangés depuis l'étape 1, plus deux) :

```rust
pub type NodeId = u32;      // un nœud : notion, composé — jamais 0
pub type Count  = u32;      // un compte stocké (D38)
pub type PMI    = f32;      // le cache PMI (D38.5)
pub type Depth  = u32;
pub type LangId  = u16;     // (symbols.rs) l'index d'une langue dans Symbols.langs
pub type LabelId = u32;     // (symbols.rs) l'index d'une étiquette DANS SA LANGUE (Language.labels)
pub type RoleId  = NodeId;  // (memory) un rôle EST un nœud (D51)
```

---

## L'architecture — une seule forme, quatre régimes d'écriture

```
        Cortex (les tests jouent son rôle par common::Texte)
                 │  1. RÉSOUDRE : army = intern("army"), agent = role("agent"), passe = vocabulary_id("passé")
                 │  2. ÉCRIRE par ids : event(build, &[(agent, army), (patient, dam)]), accumulate(army, ASSOC, war, 1)
                 │  3. LIRE par ids : weight(army, agent, build), matching(…), render(63)
                 ▼
┌─ Takalaya (lib.rs) ─ MINCE ─────────────────────────────────────────────────┐
│  LE TAMPON D'UNIFICATION (notion_in) : chaîne connue → son id ;              │
│  inconnue → ids.next() → memory.touch → symbols.bind → memory.declare        │
│  puis DÉLÈGUE (en nommant la famille), PRÉSENTE (name, render, to_text)       │
└───────┬──────────────────────────┬──────────────────────────┬───────────────┘
        │ des ENTIERS              │ chaîne ↔ notion          │ next()
        ▼                          ▼                          ▼
┌─ Memory (memory/) ────────┐  ┌─ Symbols (symbols.rs) ───┐  ┌─ IdSpace (ids.rs) ─┐
│ nodes : Vec<Node> (dense) │  │ (langue, "chat") ↔ 4711  │  │ le compteur :      │
│   Node = { out, in }      │  │ bind(lang, texte, id)    │  │ « prochain numéro  │
│   UNE forme d'arête,      │  │ N'ATTRIBUE JAMAIS D'ID   │  │ libre », part de 1 │
│   4 familles = 4 tranches │  │ SON refus : nom vide     │  └────────────────────┘
│ skeletons : u64 → id      │  └──────────────────────────┘
│ SON refus : réflexif,     │
│   inexistant, déjà posé   │
└───────────────────────────┘
```

Les règles qui tiennent toute l'étape :

- **Une arête = `(famille ‖ rôle, cible) → Edge { count, pmi }`**, quelle que soit la famille.
  STRUCTURE (l'identité, immuable), PROFIL (compté, PMI — l'étape 1), NATURE (déclaré,
  monotone), DERIVE (la nuit, jetable). Un rôle est un nœud quelconque.
- **Une famille est une plage** du tableau trié ; un (famille, rôle) une sous-plage ; les
  cibles y sont triées. Lire = deux recherches binaires. Intersecter = une fusion.
- **Une seule écriture**, `link` — `out[source]` et `in[target]`. Elle exige que **les trois
  nœuds existent** (source, cible, et le rôle) : c'est le tampon qui `touch` un nœud neuf.
- **Rien n'a de type** : composé = a une arête `(STRUCTURE, kind, ·)` ; « est un verbe » =
  `(NATURE, est, verbe)`. La nature d'un composé se **déduit de sa tête** (D52.3).
- **`Memory` ne connaît ni chaîne ni allocation ; `Symbols` ne connaît pas le compteur.**

## L'objet en mémoire, avec des valeurs

Après `event("build", &[("agent","army"), ("patient","dam"), ("lieu","valley")])` sur une
base neuve. Réservés posés par `new()` : rôles `1 kind … 20 attribut`, natures `21 réservé …
35 unité`, portée `36..=46`, comparateurs `47..=52`, `53 supérieur, 54 inférieur, 55 axe`.
Internés à la volée : `build 56`, `agent 57`, `army 58`, `patient 59`, `dam 60`, `lieu 61`,
`valley 62` ; le composé reçoit `63`.

```
nodes[63].out   (le composé — un seul tableau, trié par (famille ‖ rôle, cible))
  0x00_000001  STRUCTURE kind    56 build     1      ← sa tête ; LE COMPTE du composé est ici (D52.4)
  0x00_000039  STRUCTURE agent   58 army      1      ← ses parties (toujours 1 = présente) : LE SQUELETTE = cette plage
  0x00_00003B  STRUCTURE patient 60 dam       1
  0x00_00003D  STRUCTURE lieu    62 valley    1
  (pas de NATURE : « événement » se déduit — build est déclaré verbe par event(), D52.3)
nodes[63].in    (vide : contenu par personne — PREMIER PLAN)

nodes[58].out   (army)
  0x01_000039  PROFIL    agent   56 build     1      ← la PROJECTION : army a été agent de build 1 fois
  0x02_000004  NATURE    est     22 notion    1      ← posé par le tampon à la création
nodes[58].in
  0x00_000039  STRUCTURE agent   63           1      ← « les composés où je suis agent » (miroir)
nodes[56].out   (build)
  0x02_000004  NATURE    est     22 notion    1
  0x02_000004  NATURE    est     33 verbe     1      ← posé par event() : c'est ÇA qui fait de 63 un événement
nodes[56].in
  0x00_000001  STRUCTURE kind    63           1      ← « les événements build » : build EST cette table
  0x01_000039  PROFIL    agent   58 army      1      ← miroirs du profil
  0x01_00003B  PROFIL    patient 60 dam       1
  0x01_00003D  PROFIL    lieu    62 valley    1
nodes[57].out   (agent)
  0x02_000004  NATURE    est     22 notion    1      ← un rôle est une notion…
  0x02_000004  NATURE    est     28 rôle      1      ← …déclarée rôle à sa première utilisation
memory.skeletons : { fp64([(0x1,56),(0x39,58),(0x3B,60),(0x3D,62)]) → 63 }   ← vérifiée à la lecture (D52.5)
```

- `count` : sur `kind` = les occurrences du composé ; sur une partie = `1` ; sur le profil =
  les co-occurrences ; sur la nature = les déclarations.
- **Les rôles sont des notions** : `notion_count()` les compte (`army, build, dam, valley` +
  `agent, patient, lieu` = 7) — les réservés, non.
- Sur le disque : rien à faire — `save` sérialise `Takalaya` entière (D18 bis).

---

## Pas 1 — `ids.rs` + `symbols.rs` : le compteur, les étiquettes par langue, le tampon d'unification

**Le principe : `Symbols` n'attribue jamais de numéro.** Un nœud reçoit son id d'un seul
endroit — le **tampon d'unification** : `IdSpace` (le compteur) manié par la façade
(`Takalaya::notion_in`), qui *injecte* l'id dans `Memory` (`touch`) et le *relie* à sa chaîne
dans `Symbols` (`bind`). Un composé passe par le même tampon, sans jamais toucher `Symbols`.

**Pourquoi un compteur à part.** À l'étape 1, l'id d'une notion neuve était `to_name.len()` —
ça marchait parce que chaque chose neuve avait un nom. Un composé n'a pas de nom :
`to_name.len()` ne bouge pas, et « valley » prendrait le numéro du composé. `IdSpace` est
cette variable « prochain numéro libre », sortie du Vec des noms.

```
                        ┌──── le tampon d'unification : Takalaya::notion_in + IdSpace ────┐
« army » ─────────────► │ symbols.id_in(lang, "army") ? Some(node_id) → node_id           │
                        │                              None → node_id = ids.next()        │
                        │                                     memory.touch(node_id)       ← injecté
                        │                                     symbols.bind(lang, "army", node_id) ← relié
                        │                                     memory.declare(node_id, NOTION) │
un composé (sans nom) ─►│ node_id = ids.next() ; memory.touch(node_id) ; memory.insert_compound(…)   (Symbols n'est pas appelé)
                        └──────────────────────────────────────────────────────────────────┘
```

**Le découpage, en deux temps** : `src/ids.rs` naît ici ; `memory.rs` devient le dossier
`memory/` au pas 2.

### 1.1 — `src/ids.rs` (nouveau ; `pub mod ids;` dans `lib.rs`)

```rust
use rkyv::with::{AtomicLoad, Relaxed};
use rkyv::{Archive, Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use crate::NodeId;

/// LE COMPTEUR : « le prochain numéro libre ». Il vit dans Takalaya ; personne ne le possède.
#[derive(Archive, Serialize, Deserialize)]          // tout ce qui est dans Takalaya dérive rkyv
pub struct IdSpace {
    #[rkyv(with = AtomicLoad<Relaxed>)]             // rkyv archive l'AtomicU32 en u32, et le restaure
    next: AtomicU32,                                // atomique = `next()` en &self ; lis-le comme `next += 1`
}

impl Default for IdSpace {
    fn default() -> Self { IdSpace { next: AtomicU32::new(1) } }   // PART DE 1 : l'id 0 n'existe pas (D52.1)
}

impl IdSpace {
    pub fn new() -> Self { IdSpace::default() }
    pub fn next(&self) -> NodeId { self.next.fetch_add(1, Ordering::Relaxed) }
    pub fn allocated(&self) -> u32 { self.next.load(Ordering::Relaxed) }        // = le prochain qui sera rendu
    pub fn starting_at(next: u32) -> Self { IdSpace { next: AtomicU32::new(next) } }   // étape 8 : une copie qui continue au même point (Takalaya::ids_clone)
}
```

### 1.2 — `src/symbols.rs` : les types — une table par langue

**Le mécanisme (ta structure, 6 septembre).** Une langue est une struct `Language` : ses
étiquettes, sa porte `by_string`, et (étape 7) son index par longueur et ses formes. `Symbols`
regroupe les langues dans un `Vec<Language>` (`LangId` = l'index, dans l'ordre de création) et garde **un**
index inverse global, `of_notion` : notion → `[(langue, étiquette)]`. Un `LabelId` est l'index
d'une étiquette **dans sa langue** : `(lang_id, label_id)` désigne une étiquette ; `label_id`
seul ne veut rien dire.

**`Symbols` ne crée aucune langue (D55).** C'est la façade qui crée ses tables : `Takalaya::new("fr")` crée d'abord la table 0,
« vocabulaire » (les 55 réservés et les noms de rôles), puis la table 1, « fr », la langue des textes. Les exemples de ce pas
travaillent sur `Symbols` seul : la langue 0 y est « fr », créée à la main par `lang_id_or_create("fr")`.

**« Dénoter »**, le mot qui porte tout le fichier. Une étiquette est une chaîne dans une langue :
`(fr, "souris")`. Une notion est un numéro : 56. *L'étiquette dénote la notion* = quand on lit cette
chaîne, c'est de cette notion qu'on parle. Une chaîne peut parler de plusieurs notions (`"souris"` :
l'animal 56, le périphérique 57 — la polysémie, SPEC 2.5). Chaque `Label` porte donc la liste
`denotes: Vec<(NodeId, Count)>` : les notions que la chaîne désigne, et combien de fois chacune a été
vue. Après 900 lectures de « la souris mange » et 140 de « la souris USB » :

```
langs[0].labels[3] = Label { text: "souris", denotes: [(56, 900), (57, 140)] }     ← trié par compte : denotes[0] = la lecture par défaut
of_notion[56] = [(0, 3)]     of_notion[57] = [(0, 3)]                               ← l'inverse : la notion 56 a l'étiquette 3 de la langue 0
```

**Pourquoi un `Vec<(NodeId, Count)>` et pas un seul `NodeId`** : une chaîne peut désigner plusieurs
notions ; une seule serait un id, plusieurs c'est une liste. **Ce qui se passe quand on ajoute une
notion déjà présente** : on ne rajoute pas de paire, son compte monte. La notion se retrouve par un
parcours linéaire du vec (`denotes.iter_mut().find(|(denoted_node_id, _)| *denoted_node_id == node_id)`) :
la liste fait 1 à 3 paires en pratique, jamais des milliers — parcourir coûte moins qu'une table de
hachage, et un `Vec` garde l'ordre trié, ce qu'une table ne sait pas. Le déroulé sur `(fr, "souris")`,
étiquette 3 de la langue 0 :

| appel | `denotes` après | ce qui s'est passé |
|---|---|---|
| `bind(0, "souris", 56)` | `[(56, 1)]` | chaîne neuve : étiquette créée ; la notion 56, vue 1 fois |
| `denote(0, 3, 56, 899)` | `[(56, 900)]` | 56 **déjà là** : rien d'ajouté, son compte monte |
| `denote(0, 3, 57, 140)` | `[(56, 900), (57, 140)]` | 57 absent : une paire de plus ; `of_notion[57]` reçoit `(0, 3)` |
| `denote(0, 3, 57, 800)` | `[(57, 940), (56, 900)]` | 57 existe : compte monte, puis **retri** — 57 passe devant |

Deux fonctions manipulent cette liste : **`denotes_of`** la **lit** (c'est ce que `candidates`
rend à Cortex pour qu'il choisisse selon le contexte ; `id_in` en prend la première paire) ;
**`denote`** l'**écrit** (« cette étiquette désigne aussi cette notion, `count` fois de plus »).
Qui écrit : `bind` quand la chaîne existe déjà ; la nuit (étape 8) quand l'alignement découvre que
`(en, "cat")` parle de la même notion que `(fr, "chat")` ; l'import d'une Snapshot (étape 9).

Ce qu'on a en mémoire après `intern("chat")` (id 56), `intern_in("en", "cat")` (id 57), puis
la nuit qui fait dénoter `(en, "cat")` → 56 avec un compte de 10 :

```
langs[0] = Language { name: "fr", labels: [ L0 { "chat", denotes [(56, 1)] } ],           by_string: {"chat" → 0}, by_len: {4 → [0]} }
langs[1] = Language { name: "en", labels: [ L0 { "cat",  denotes [(56, 10), (57, 1)] } ], by_string: {"cat" → 0},  by_len: {3 → [0]} }
of_notion = { 56 → [(0, 0), (1, 0)],  57 → [(1, 0)] }      ← la MÊME notion 56 a deux étiquettes, dans deux langues
```

```rust
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use thiserror::Error;
use crate::{Count, NodeId};

pub type LangId  = u16;     // l'index d'une langue dans Symbols.langs
pub type LabelId = u32;     // l'index d'une étiquette DANS SA LANGUE (Language.labels)

#[derive(Debug, Error, PartialEq)]
pub enum SymbolError {
    #[error("nom de notion vide")]
    EmptyName,
}

/// Une étiquette : une chaîne, et les notions qu'elle désigne — avec un compte. La langue est le conteneur.
#[derive(Archive, Serialize, Deserialize)]
pub struct Label {
    pub text: Box<str>,
    pub denotes: Vec<(NodeId, Count)>,     // trié par compte décroissant : denotes[0] est la lecture par défaut
}

/// Une forme fléchie (étape 7) : son lemme (une étiquette de la même langue) et ses traits (trait, catégorie).
#[derive(Archive, Serialize, Deserialize, Clone)]
pub struct Form { pub lemma_label_id: LabelId, pub traits: Vec<(u8, u8)> }   // déclarée ici, remplie à l'étape 7

/// Une langue : ses étiquettes, sa porte, et (étape 7) son index par longueur et ses formes.
#[derive(Archive, Serialize, Deserialize, Default)]
pub struct Language {
    pub(crate) name: String,                                 // "fr", "en", "ja", "rust", "phon"
    pub(crate) labels: Vec<Label>,                           // LabelId = l'index
    pub(crate) by_string: FxHashMap<Box<str>, LabelId>,      // LA PORTE : chaîne → étiquette — se lit avec un &str, SANS allouer
    pub(crate) by_len: FxHashMap<usize, Vec<LabelId>>,       // l'index par longueur — posé par bind dès maintenant, lu à l'étape 7
    pub(crate) forms: FxHashMap<Box<str>, Vec<Form>>,        // les formes fléchies — vide jusqu'à l'étape 7
}

#[derive(Archive, Serialize, Deserialize, Default)]          // Default dérivé : langs part VIDE — Symbols ne choisit aucune langue (D55)
pub struct Symbols {
    pub(crate) langs: Vec<Language>,                                 // LangId = l'index, dans l'ordre de création
    pub(crate) of_notion: FxHashMap<NodeId, Vec<(LangId, LabelId)>>, // L'INVERSE, global : notion → ses étiquettes, toutes langues
}
```

`pub(crate)` sur les champs : `export.rs` (étape 9) et `archive.rs` (étape 8) les lisent ;
personne d'autre. **Pourquoi `Box<str>` en clé et non `(LangId, Box<str>)`** : avec la table par
langue, la porte se lit avec un `&str` nu (`by_string.get(text)`, par `Borrow<str>`) — zéro
allocation par lecture ; l'ancienne clé composée en imposait une à chaque lecture.

### 1.3 — `src/symbols.rs` : les fonctions (signatures complètes)

```rust
impl Symbols {
    pub fn new() -> Self;

    // ── les langues ──
    pub fn lang_id(&self, lang_name: &str) -> Option<LangId>;                    // la position dans langs
    pub fn lang_id_or_create(&mut self, lang_name: &str) -> LangId;             // pousse une Language neuve si absente
    pub fn lang_name(&self, lang_id: LangId) -> &str;
    pub fn lang_of(&self, node_id: NodeId) -> Option<LangId>;                   // la langue de la première étiquette

    /// L'UNIQUE écriture : relier une chaîne (dans une langue) à un id DÉJÀ créé par le tampon.
    /// Rend l'étiquette. Chaîne connue → l'id devient une dénotation de plus (compte 1).
    pub fn bind(&mut self, lang_id: LangId, text: &str, node_id: NodeId) -> Result<LabelId, SymbolError>;
    /// « L'étiquette (lang_id, label_id) dénote aussi node_id » — ajoute ou renforce ; garde denotes trié. (la nuit, D49)
    pub fn denote(&mut self, lang_id: LangId, label_id: LabelId, node_id: NodeId, count: Count);

    // ── lectures : ne créent rien ──
    pub fn label_of(&self, lang_id: LangId, text: &str) -> Option<LabelId>;      // la porte
    pub fn label_text(&self, lang_id: LangId, label_id: LabelId) -> &str;
    pub fn denotes_of(&self, lang_id: LangId, label_id: LabelId) -> &[(NodeId, Count)];
    pub fn candidates(&self, lang_id: LangId, text: &str) -> &[(NodeId, Count)];  // vide si inconnue
    pub fn id_in(&self, lang_id: LangId, text: &str) -> Option<NodeId>;          // candidates(…)[0] : la plus comptée
    pub fn name_in(&self, node_id: NodeId, lang_id: LangId) -> Option<&str>;      // la première étiquette de cette langue
    pub fn name(&self, node_id: NodeId) -> Option<&str>;                         // la PREMIÈRE étiquette, toutes langues
    pub fn labels_of(&self, node_id: NodeId) -> &[(LangId, LabelId)];            // toutes langues
    pub fn notions(&self) -> impl Iterator<Item = (NodeId, &str)> + '_;          // les notions NOMMÉES — pour to_text
    pub fn notion_count(&self) -> usize;                                         // = of_notion.len() — un composé n'y est pas
    pub fn len(&self) -> usize;                                                  // alias de notion_count (l'étape 1)
    pub fn is_empty(&self) -> bool;
}
```

**Ce que chaque fonction réalise.** Pour chacune : à quoi elle sert et qui l'appelle, un exemple, puis ce qu'elle fait,
en français. La base de l'exemple : la langue 0 est « fr » ; elle contient `"chat"` (étiquette 0, qui désigne la notion 56)
et `"souris"` (étiquette 3, qui désigne 57 vue 940 fois puis 56 vue 900 fois) ; la langue 1 est « en » ; elle contient
`"cat"` (étiquette 0, qui désigne 56 vue 10 fois).

> **Si tu as codé ce pas avant le 5 octobre 2026 (D55)**, ton `symbols.rs` a encore l'ancienne version (une langue « fr » créée par
> `new`, une fonction `id`, `name` en langue 0). Les quatre retouches sont listées au §3.4.3 : tu les fais là, pas ici.

```rust
// dans impl IdSpace
/// À quoi ça sert : construire la table vide, sans aucune langue : c'est la façade qui crée ses tables, dans l'ordre
/// qu'elle choisit (D55).
///
/// Exemple : `Symbols::new().lang_id("fr")` rend rien ; puis `lang_id_or_create("vocabulaire")` rend 0 et
/// `lang_id_or_create("fr")` rend 1.
///
/// Ce qu'elle fait : appelle `Default`, dérivé : la liste des langues et `of_notion` sont vides.
pub fn new() -> Self {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : retrouver le numéro d'une langue depuis son nom, sans rien créer. Les lectures de la façade
/// (`name_in`, `candidates`) passent par là.
///
/// Exemple : « en » donne 1 ; « ja » donne rien.
///
/// Ce qu'elle fait : parcourt la liste des langues et rend la position de celle dont le nom est égal à `lang_name`, ou
/// rien.
pub fn lang_id(&self, lang_name: &str) -> Option<LangId> {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : la même chose pour les écritures (`intern_in`, `denote`, `set_surface`) : une langue inconnue est
/// créée au passage.
///
/// Exemple : « ja » n'existe pas ; l'appel ajoute une `Language` nommée « ja » en fin de liste et rend 2.
///
/// Ce qu'elle fait : appelle `lang_id` ; si elle rend un numéro, c'est fini ; sinon pousse une `Language` neuve portant
/// ce nom et rend le dernier index de la liste.
pub fn lang_id_or_create(&mut self, lang_name: &str) -> LangId {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : l'inverse, pour afficher.
///
/// Exemple : 1 donne « en ».
///
/// Ce qu'elle fait : rend le champ `name` de la langue à cet index.
pub fn lang_name(&self, lang_id: LangId) -> &str {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : savoir dans quelle langue une notion a été nommée en premier. La nuit (étape 8) ne fusionne deux
/// notions que si leurs premières étiquettes sont dans la même langue.
///
/// Exemple : 56 donne 0 (nommée « chat » en fr avant « cat » en en) ; un composé, qui n'a pas d'étiquette, donne rien.
///
/// Ce qu'elle fait : prend la liste des étiquettes de la notion dans `of_notion` ; si elle existe, rend la langue de sa
/// première paire.
pub fn lang_of(&self, node_id: NodeId) -> Option<LangId> {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : savoir si une chaîne existe dans une langue, et sous quel numéro d'étiquette. C'est la porte de
/// lecture ; `candidates`, `id_in`, `denote` côté façade passent toutes par elle.
///
/// Exemple : (0, « souris ») donne 3 ; (1, « souris ») donne rien ; (7, « x ») donne rien, sans paniquer, la langue 7
/// n'existant pas.
///
/// Ce qu'elle fait : prend la langue à cet index avec `get` (pas avec des crochets : un index faux doit rendre rien,
/// pas planter) ; cherche la chaîne dans sa table `by_string` ; rend le numéro trouvé. La table a des clés `Box<str>`
/// mais se consulte avec un `&str` : aucune allocation pour lire.
pub fn label_of(&self, lang_id: LangId, text: &str) -> Option<LabelId> {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : retrouver la chaîne depuis le numéro d'étiquette (`name_in`, `nearest`, `lemma_of`).
///
/// Exemple : (0, 3) donne « souris ».
///
/// Ce qu'elle fait : rend le champ `text` de l'étiquette à cet index dans cette langue. Elle panique sur un numéro faux
/// : on ne l'appelle qu'avec un numéro rendu par `label_of` ou `bind`.
pub fn label_text(&self, lang_id: LangId, label_id: LabelId) -> &str {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : lire la liste des notions qu'une étiquette désigne, avec leurs comptes, la plus comptée en premier
/// (§1.2).
///
/// Exemple : (0, 3) donne la liste `(57, 940), (56, 900)`.
///
/// Ce qu'elle fait : rend une tranche empruntée sur le champ `denotes` de l'étiquette, sans copie.
pub fn denotes_of(&self, lang_id: LangId, label_id: LabelId) -> &[(NodeId, Count)] {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : la question que Cortex pose : « à quoi peut renvoyer cette chaîne ? » Il reçoit les notions et
/// leurs comptes et choisit selon le contexte (étape 5).
///
/// Exemple : (0, « souris ») donne `(57, 940), (56, 900)` ; (0, « licorne ») donne une liste vide, et rien n'a été
/// créé.
///
/// Ce qu'elle fait : appelle `label_of` ; si une étiquette existe, rend `denotes_of` sur elle ; sinon rend la tranche
/// vide.
pub fn candidates(&self, lang_id: LangId, text: &str) -> &[(NodeId, Count)] {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : la lecture par défaut d'une chaîne dans une langue : la notion la plus comptée. C'est ce que le
/// tampon `notion_in` demande avant de décider de créer.
///
/// Exemple : (0, « souris ») donne 57 ; (0, « licorne ») donne rien.
///
/// Ce qu'elle fait : prend la première paire de `candidates` et rend sa notion.
pub fn id_in(&self, lang_id: LangId, text: &str) -> Option<NodeId> {
    todo!()
}

// dans impl ArchivedView
/// À quoi ça sert : un nom pour un nœud, quelle que soit la langue : sa première étiquette, celle de la langue où il a
/// été créé. La façade s'en sert quand le nœud n'a pas de nom dans la langue des textes (un rôle n'a qu'un nom, dans le
/// vocabulaire).
///
/// Exemple : 56 donne « chat » ; un nœud créé en « en » sous « cat » puis nommé « chat » en fr donne « cat » ; un
/// composé donne rien.
///
/// Ce qu'elle fait : prend la liste `of_notion` du nœud (rien si elle manque) ; prend sa première paire (langue,
/// étiquette) (rien si la liste est vide) ; rend `label_text` de cette paire.
pub fn name(&self, node_id: NodeId) -> Option<&str> {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : toutes les étiquettes d'une notion, dans toutes les langues. `sounds_like` (étape 7) y filtre la
/// langue « phon ».
///
/// Exemple : 56 donne `(0, 0), (1, 0)` : l'étiquette 0 de fr et l'étiquette 0 de en ; un composé donne une liste vide.
///
/// Ce qu'elle fait : rend la liste de `of_notion` pour cette notion, en tranche, ou la tranche vide.
pub fn labels_of(&self, node_id: NodeId) -> &[(LangId, LabelId)] {
    todo!()
}

/// À quoi ça sert : combien de notions ont au moins une étiquette. C'est le `notion_count` de l'étape 1 ; la façade en
/// retire les réservés.
///
/// Exemple : 2 sur la base de l'exemple (56 et 57 ; « cat » n'a pas créé de notion à elle).
///
/// Ce qu'elle fait : rend le nombre d'entrées de `of_notion`.
pub fn notion_count(&self) -> usize {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : les noms de l'étape 1, gardés pour ne pas casser ses tests.
///
/// Ce qu'elle fait : `len` rend `notion_count` ; `is_empty` rend vrai si `of_notion` est vide.
pub fn len(&self) -> usize {
    todo!()
}
pub fn is_empty(&self) -> bool {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : c'est la seule façon d'écrire une chaîne dans `Symbols`. Le tampon a déjà créé l'id (`ids.next()`)
/// et l'a injecté dans `Memory` (`touch`) ; `bind` relie la chaîne à cet id. Elle rend le numéro d'étiquette.
///
/// Exemple : (0, « army », 58) sur une base où « army » n'existe pas : une étiquette neuve, qui désigne 58 une fois ;
/// le même appel avec (0, « army », 61) ensuite : pas de seconde étiquette, « army » désigne maintenant aussi 61.
///
/// Ce qu'elle fait :
///   1. Si la chaîne est vide, refuse avec `EmptyName`.
///   2. Cherche la chaîne dans la table `by_string` de la langue. Si elle y est, c'est une étiquette connue : appelle
///      `denote` avec cette étiquette, cet id et un compte de 1, puis rend le numéro de l'étiquette.
///   3. Sinon, c'est une chaîne neuve. Le numéro de la nouvelle étiquette est la longueur actuelle de la liste des
///      étiquettes de la langue (on ajoute en fin). Pousse un `Label` avec la chaîne et une liste `denotes` contenant la
///      seule paire (id, 1). Inscrit la chaîne dans `by_string` avec ce numéro. Inscrit le numéro dans `by_len` sous la
///      longueur de la chaîne en caractères (l'index de l'étape 7, posé dès maintenant). Inscrit (langue, numéro) dans la
///      liste `of_notion` de l'id (créée si absente). Rend le numéro.
pub fn bind(&mut self, lang_id: LangId, text: &str, node_id: NodeId) -> Result<LabelId, SymbolError> {
    todo!()
}
```

L'idiome d'emprunt du point 3 : tu prends `&mut` sur la langue (un élément de `self.langs`) et tu modifies ensuite
`self.of_notion`. Le compilateur l'accepte parce que ce sont deux champs différents de `self`, à condition de ne pas
appeler une méthode de `self` entre les deux (une méthode emprunterait `self` en entier).

```rust
// dans impl Symbols
/// À quoi ça sert : écrire « cette étiquette désigne aussi cette notion, `count` fois de plus ». Elle ne crée jamais de
/// notion ni d'étiquette : c'est `bind` et le tampon qui créent. Elle ne rend rien.
///
/// Exemple : « souris » désigne `(56, 900), (57, 140)`. L'appel (0, 3, 57, 10) donne `(56, 900), (57, 150)` : 57 était
/// là, son compte monte. L'appel (0, 3, 58, 2000) donne `(58, 2000), (56, 900), (57, 150)` : 58 est ajoutée, puis passe
/// en tête au tri, et la liste `of_notion` de 58 reçoit (0, 3).
///
/// Ce qu'elle fait :
///   1. Prend en `&mut` la liste `denotes` de l'étiquette (langue `lang_id`, étiquette `label_id`).
///   2. Cherche dans cette liste une paire dont la notion est `node_id`, par un parcours (une liste de 1 à 5 paires).
///      Si elle existe, ajoute `count` à son compte. Si elle n'existe pas, ajoute la paire (`node_id`, `count`) en fin de
///      liste, et inscrit (`lang_id`, `label_id`) dans la liste `of_notion` de `node_id`, créée si absente. Sans cette
///      inscription, `name_in` ne retrouverait jamais cette étiquette depuis la notion.
///   3. Trie la liste par compte décroissant. C'est l'invariant sur lequel `id_in` et `candidates` s'appuient : la
///      première paire est la lecture par défaut.
pub fn denote(&mut self, lang_id: LangId, label_id: LabelId, node_id: NodeId, count: Count) {
    todo!()
}

// dans impl Symbols
/// Ce qu'elle fait : prend la liste `of_notion` de la notion (rend rien si la notion n'a pas d'étiquette) ; y cherche
/// la première paire dont la langue est `lang_id` ; rend le texte de cette étiquette par `label_text`. Une notion sans
/// étiquette dans cette langue donne rien.
pub fn name_in(&self, node_id: NodeId, lang_id: LangId) -> Option<&str> {
    todo!()
}

// dans impl Symbols
/// Ce qu'elle fait : parcourt les clés de `of_notion` (toutes les notions qui ont au moins une étiquette) et rend, pour
/// chacune, la paire (id, `name`) : chaque nœud étiqueté, sans en sauter aucun.
pub fn notions(&self) -> impl Iterator<Item = (NodeId, &str)> + '_ {
    todo!()
}
```

### 1.4 — `src/lib.rs` : la façade et le tampon

```rust
pub mod ids;
use ids::IdSpace;

#[derive(Archive, Serialize, Deserialize)]           // pas de Default : une base n'a pas de langue par défaut (D55)
pub struct Takalaya {
    ids: IdSpace,
    symbols: Symbols,
    memory: Memory,
    lang: LangId,                                    // la langue des textes : la table où une chaîne nue est cherchée (D55)
}

impl Takalaya {
    /// Une base neuve : la table 0 « vocabulaire » (vide jusqu'au pas 4), puis la table 1, la langue des textes.
    pub fn new(lang_name: &str) -> Takalaya {
        let mut symbols = Symbols::new();
        symbols.lang_id_or_create("vocabulaire");            // 0 — au pas 3.4, la constante VOCABULARY_NAME
        let lang = symbols.lang_id_or_create(lang_name);     // 1
        Takalaya { ids: IdSpace::new(), symbols, memory: Memory::default(), lang }   // Memory::new(LAYOUT) : pas 2.4
    }
    /// LE TAMPON D'UNIFICATION. Chaîne connue → son id, rien consommé. Inconnue → un id neuf,
    /// injecté dans Memory, relié dans Symbols, déclaré notion (la ligne declare : au pas 4).
    fn notion_in(&mut self, lang_id: LangId, text: &str) -> Result<NodeId, TakalayaError> {
        if text.is_empty() { return Err(SymbolError::EmptyName.into()); }
        if let Some(node_id) = self.symbols.id_in(lang_id, text) { return Ok(node_id); }
        let node_id = self.ids.next();
        self.memory.touch(node_id);                       // Memory::touch : au pas 3 — d'ici là, entry().or_default() sur nodes
        self.symbols.bind(lang_id, text, node_id)?;
        Ok(node_id)
    }
    fn notion(&mut self, text: &str) -> Result<NodeId, TakalayaError> { self.notion_in(self.lang, text) }
}
```

Les tests de l'étape 1 construisent la base par `Takalaya::new("fr")` : c'est la seule fois où la langue est dite. Une lecture
(`weight`, `links`) traduit ses chaînes par `self.symbols.id_in(self.lang, text)`, qui ne crée rien. Une base reste **un** graphe pour
toutes les langues : `lang` dit seulement dans quelle table chercher une chaîne nue (§3.4.2).

- `accumulate` et `replace` de l'étape 1 : `let source_node_id = self.notion(source_symbol)?;
  let target_node_id = self.notion(target_symbol)?;` puis la délégation, comme avant. **Provisoire** : au §3.4.5, toutes les fonctions
  par chaînes de l'étape 1 sont remplacées par l'API par ids (D56), et `notion` devient `intern`, public.
- **`to_text` change dès ce pas** : les ids ne sont plus `0..len` —
  `let mut names: Vec<(NodeId, &str)> = self.symbols.notions().collect(); names.sort_by_key(|&(_, name)| name);`
  puis la même boucle.
- `weight`, `pmi`, `links`, `closests` : chaque `self.symbols.id(x)` de l'étape 1 devient `self.symbols.id_in(self.lang, x)`.

### 1.5 — Les tests unitaires de `symbols.rs`

Les 7 tests existants gardent leur sens ; ils passent par une aide qui rejoue le tampon en
miniature (la façade n'est pas visible depuis `symbols.rs`) :

```rust
    /// Symbols::new() ne crée aucune langue : la langue 0 est créée ici, à la main.
    fn fresh() -> (IdSpace, Symbols) {
        let mut symbols = Symbols::new();
        assert_eq!(symbols.lang_id_or_create("fr"), 0);
        (IdSpace::new(), symbols)
    }
    /// Le tampon d'unification, en miniature : connu → son id ; sinon un id neuf, relié.
    fn intern(ids: &IdSpace, symbols: &mut Symbols, text: &str) -> Result<NodeId, SymbolError> {
        if text.is_empty() { return Err(SymbolError::EmptyName); }
        if let Some(node_id) = symbols.id_in(0, text) { return Ok(node_id); }
        let node_id = ids.next();
        symbols.bind(0, text, node_id)?;
        Ok(node_id)
    }
```

**Les ids partent de 1** : `ids_are_contiguous_from_one` (1, 2, 1 ; `ids.allocated() == 3`),
`ten_thousand_distinct_symbols` (`i + 1`) ; `empty_name_rejected` vérifie aussi
`symbols.bind(0, "", 7) == Err(EmptyName)`, `symbols.id_in(0, "") == None` et `ids.allocated() == 1`. Le 8ᵉ :

```rust
    #[test]
    fn labels_are_not_nodes() {
        let (ids, mut symbols) = fresh();
        let chat_node_id = intern(&ids, &mut symbols, "chat").unwrap();
        assert_eq!(symbols.candidates(0, "chat"), &[(chat_node_id, 1)]);
        let compound_node_id = ids.next();                          // un composé : un id sans étiquette — Symbols n'en saura rien
        assert_eq!(symbols.name(compound_node_id), None);
        assert_eq!(symbols.notion_count(), 1);
        let en_lang_id = symbols.lang_id_or_create("en");
        let cat_node_id = ids.next();
        symbols.bind(en_lang_id, "cat", cat_node_id).unwrap();      // deux langues, deux notions…
        assert_ne!(cat_node_id, chat_node_id);
        symbols.denote(0, 0, cat_node_id, 5);                       // …jusqu'à ce que la nuit fasse dénoter (fr, "chat") → cat, plus fort
        assert_eq!(symbols.id_in(0, "chat"), Some(cat_node_id));
        assert_eq!(symbols.name_in(cat_node_id, en_lang_id), Some("cat"));
    }
```

Et les deux tests de D55 :

```rust
    #[test]
    fn new_creates_no_language() {
        let mut symbols = Symbols::new();
        assert_eq!(symbols.lang_id("fr"), None);
        assert_eq!(symbols.lang_id_or_create("vocabulaire"), 0); // l'ordre de création fait les numéros
        assert_eq!(symbols.lang_id_or_create("fr"), 1);
        assert_eq!(symbols.lang_id_or_create("vocabulaire"), 0);
    }

    #[test]
    fn name_is_the_first_label_any_language() {
        let (ids, mut symbols) = fresh();
        let en_lang_id = symbols.lang_id_or_create("en");
        let node_id = ids.next();
        symbols.bind(en_lang_id, "cat", node_id).unwrap();
        assert_eq!(symbols.name(node_id), Some("cat"));          // aucune étiquette en langue 0 : la première, en « en »
        symbols.bind(0, "chat", node_id).unwrap();
        assert_eq!(symbols.name(node_id), Some("cat"));          // la première reste la première
        assert_eq!(symbols.name_in(node_id, 0), Some("chat"));
    }
```

**Vert quand :** `cargo test --lib` → 13 passés (10 symbols + tes 3 de memory), et
**`cargo test --test takalaya` → 20/20** — l'étape 1 ne voit pas la différence.

---

## Pas 2 — `memory/` : la forme unique — `Key`, `Edge`, `Adj`, `Node`, `NodeStore`

C'est ici que `memory.rs` devient un dossier : `mod.rs` (la struct, `link`), `adj.rs`,
`nodes.rs`, puis les lectures (`reads.rs`), le PMI (`pmi.rs`,
`compound.rs`, `columns.rs`) et `tests.rs`. Les sous-modules voient les champs privés de
`Memory` (définie dans `mod.rs`) ; `mod.rs` ré-exporte (`pub use adj::Key;` …) pour que
`takalaya::memory::Key` reste le chemin public.

### 2.1 — `src/reserved.rs` : le vocabulaire de la façade — les familles, la disposition, les réservés (D54)

**Où il vit, et pourquoi.** À la racine du crate (`src/reserved.rs`, déclaré `pub mod reserved;` dans `lib.rs`), **pas dans
`memory/`**. C'est la règle D54 : `memory/` est **agnostique** — il ne connaît le sens d'aucune famille ni d'aucun rôle, il reçoit
des numéros. Ce fichier est l'endroit où la façade décide, au « run », que la famille 1 est le profil, que le rôle 1 est `kind`,
que le nœud 33 est `verbe`. Un autre projet qui n'a ni composés ni natures réutiliserait `memory/` tel quel avec son propre fichier.

```rust
//! Le VOCABULAIRE de la façade : les quatre familles, la disposition, les 55 réservés — ids par construction.
use crate::NodeId;

// ── les familles (8 bits hauts de la clé) — des numéros CHOISIS ICI, pas dans memory/ (D54)
pub const STRUCTURE: u8 = 0;   pub const PROFIL: u8 = 1;   pub const NATURE: u8 = 2;   pub const DERIVE: u8 = 3;
/// La disposition que cette façade donne à `Memory` : quelle famille porte l'identité d'un composé,
/// quel rôle en est la tête, dans quelle famille la projection écrit.
pub const LAYOUT: crate::memory::Layout = crate::memory::Layout { structure: STRUCTURE, kind: KIND, projection: PROFIL };

// ── les réservés : ids PAR CONSTRUCTION (Takalaya::new les interne en premier, dans cet ordre, dans la table VOCABULARY — D55, pas 3.4)
// rôles 1..=20
pub const KIND: NodeId = 1;      pub const ASSOC: NodeId = 2;     pub const IS_A: NodeId = 3;     pub const EST: NodeId = 4;
pub const DENOTE: NodeId = 5;    pub const DE: NodeId = 6;        pub const TRADUIT: NodeId = 7;  pub const SIMILAIRE: NodeId = 8;
pub const INSTANCE: NodeId = 9;  pub const EXCEPTION: NodeId = 10; pub const POLARITE: NodeId = 11; pub const MODALITE: NodeId = 12;
pub const TEMPS: NodeId = 13;    pub const ASPECT: NodeId = 14;   pub const QUANT: NodeId = 15;   pub const VALEUR: NodeId = 16;
pub const CMP: NodeId = 17;      pub const CONTEXTE: NodeId = 18; pub const TETE: NodeId = 19;    pub const ATTRIBUT: NodeId = 20;
pub const ROLE_COUNT: NodeId = 20;
// natures 21..=35
pub const RESERVE: NodeId = 21;  pub const NOTION: NodeId = 22;   pub const COMPOSE: NodeId = 23; pub const EVENEMENT: NodeId = 24;
pub const GROUPE: NodeId = 25;   pub const QUANTITE: NodeId = 26; pub const NOMBRE: NodeId = 27;  pub const ROLE: NodeId = 28;
pub const INDIVIDU: NodeId = 29; pub const SCHEMA: NodeId = 30;   pub const MOTIF: NodeId = 31;   pub const LANGUE: NodeId = 32;
pub const VERBE: NodeId = 33;    pub const NOM: NodeId = 34;      pub const UNITE: NodeId = 35;
// portée (étape 4) 36..=46 — déclarées dès maintenant : `is_reserved_role` et `new()` en ont besoin
pub const NON: NodeId = 36;      pub const POSSIBLE: NodeId = 37; pub const OBLIGATOIRE: NodeId = 38; pub const SOUHAITABLE: NodeId = 39;
pub const PASSE: NodeId = 40;    pub const FUTUR: NodeId = 41;    pub const EN_COURS: NodeId = 42; pub const TOUS: NodeId = 43;
pub const CERTAINS: NodeId = 44; pub const AUCUN: NodeId = 45;    pub const LA_PLUPART: NodeId = 46;
// comparateurs (étape 4) 47..=52
pub const EGAL: NodeId = 47;     pub const SUP: NodeId = 48;      pub const INF: NodeId = 49;     pub const ENVIRON: NodeId = 50;
pub const SUP_EGAL: NodeId = 51; pub const INF_EGAL: NodeId = 52;
// rôles de comparaison 53..=55
pub const SUPERIEUR: NodeId = 53; pub const INFERIEUR: NodeId = 54; pub const AXE: NodeId = 55;
pub const RESERVED_COUNT: NodeId = 55;
pub fn is_reserved_role(node_id: NodeId) -> bool { (1..=ROLE_COUNT).contains(&node_id) || (SUPERIEUR..=AXE).contains(&node_id) }
```

`LAYOUT` est une constante **de type `memory::Layout`** (défini au §2.4) : c'est la façade qui remplit une struct que `memory/`
déclare sans en connaître les valeurs. `Takalaya::new` la passe à `Memory::new(LAYOUT)`. Au pas 3.4, D55 ajoute à ce fichier
`VOCABULARY`, `VOCABULARY_NAME` et `takes_vocabulary_value` (§3.4.4).

### 2.2 — `memory/adj.rs` : l'arête et sa table

```rust
use crate::{Count, NodeId, PMI};
use rkyv::{Archive, Deserialize, Serialize};
use std::collections::BTreeMap;

/// La clé d'une arête : famille (8 bits) ‖ rôle (24 bits), puis la cible. Triée → plages.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Archive, Serialize, Deserialize)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord, Hash))]     // EXIGÉ : la clé archivée d'un BTreeMap doit être Ord
pub struct Key { pub famrole: u32, pub node: NodeId }

impl Key {
    pub fn new(family: u8, role_node_id: NodeId, node_id: NodeId) -> Key { Key { famrole: Key::famrole(family, role_node_id), node: node_id } }
    pub fn famrole(family: u8, role_node_id: NodeId) -> u32 { (family as u32) << 24 | role_node_id }
    pub fn family(&self) -> u8 { (self.famrole >> 24) as u8 }
    pub fn role(&self) -> NodeId { self.famrole & 0x00FF_FFFF }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Archive, Serialize, Deserialize)]
pub struct Edge { pub count: Count, pub pmi: PMI }

pub const PROMOTE_AT: usize = 8;

/// Une seule forme d'adjacence : petit = tableau trié, grand = arbre ordonné (les plages marchent dans les deux).
#[derive(Archive, Serialize, Deserialize)]
pub enum Adj { Small(Vec<(Key, Edge)>), Large(BTreeMap<Key, Edge>) }
impl Default for Adj { fn default() -> Self { Adj::Small(Vec::new()) } }

impl Adj {
    pub fn get(&self, key: Key) -> Option<&Edge>;                                  // Small : binary_search_by_key ; Large : get
    pub fn get_mut(&mut self, key: Key) -> Option<&mut Edge>;
    pub fn entry(&mut self, key: Key) -> &mut Edge;                                // créée à sa place si absente ; > PROMOTE_AT → Large
    pub fn remove(&mut self, key: Key) -> Option<Edge>;
    pub fn slice(&self, famrole: u32) -> Box<dyn Iterator<Item = (&Key, &Edge)> + '_>;   // la tranche d'un (famille, rôle)
    pub fn family(&self, family: u8) -> Box<dyn Iterator<Item = (&Key, &Edge)> + '_>;    // la plage d'une famille
    pub fn iter(&self) -> Box<dyn Iterator<Item = (&Key, &Edge)> + '_>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn freeze(&mut self);                                                      // Large → Small (déjà ordonné) + shrink_to_fit
}
```

**Ce que chaque fonction réalise.** L'exemple : la table sortante de `army` est un `Small` de deux arêtes, triées par
clé : d'abord (PROFIL, agent, build) avec un compte de 3, puis (NATURE, est, notion) avec un compte de 1.

```rust
// dans impl Adj
/// À quoi ça sert : lire une arête précise : « army a-t-il été agent de build, combien de fois ? » (`weight`,
/// `has_part`, `is` s'en servent).
///
/// Exemple : la clé (PROFIL, agent, build) donne l'arête de compte 3 ; la clé (PROFIL, patient, build) donne rien.
///
/// Ce qu'elle fait : dans un `Small`, une recherche binaire sur la clé dans le tableau trié, et l'arête à l'index
/// trouvé ; dans un `Large`, la recherche de l'arbre.
pub fn get(&self, key: Key) -> Option<&Edge> {
    todo!()
}

// dans impl Adj
/// À quoi ça sert : modifier une arête qui existe déjà (le PMI, étape 10).
///
/// Ce qu'elle fait : la même recherche, en rendant une référence mutable ; rien si la clé est absente.
pub fn get_mut(&mut self, key: Key) -> Option<&mut Edge> {
    todo!()
}

// dans impl Adj
/// À quoi ça sert : la consolidation (étape 8) : un remplacement dans un calque efface les ajouts du dessous.
///
/// Exemple : retirer (PROFIL, agent, build) rend l'arête de compte 3 ; la table n'a plus qu'une arête.
///
/// Ce qu'elle fait : dans un `Small`, recherche binaire puis retrait à l'index ; dans un `Large`, le retrait de
/// l'arbre. Rend l'arête retirée, ou rien.
pub fn remove(&mut self, key: Key) -> Option<Edge> {
    todo!()
}

// dans impl Adj
/// À quoi ça sert : toute une famille d'un coup : le squelette d'un composé (STRUCTURE), le profil entier pour
/// `closests` et `recompute_margins` (PROFIL).
///
/// Ce qu'elle fait : calcule les deux bornes de la plage, la clé la plus basse de la famille (le numéro de famille
/// décalé de 24 bits, rôle 0) et la plus haute (le même, rôle maximal), puis fait comme `slice` entre ces deux bornes.
pub fn family(&self, family: u8) -> Box<dyn Iterator<Item = (&Key, &Edge)> + '_> {
    todo!()
}

// dans impl Adj
/// À quoi ça sert : tout parcourir (`clone_all`, la Snapshot, `to_text`).
///
/// Ce qu'elle fait : rend un itérateur sur toutes les paires (clé, arête), dans l'ordre trié, quelle que soit la
/// variante.
pub fn iter(&self) -> Box<dyn Iterator<Item = (&Key, &Edge)> + '_> {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : `edge_count`, et le test « aucune arête sortante » d'`insert_compound`.
///
/// Ce qu'elle fait : la longueur du tableau ou de l'arbre ; vrai si elle est nulle.
pub fn len(&self) -> usize {
    todo!()
}
pub fn is_empty(&self) -> bool {
    todo!()
}

// dans impl Adj
/// À quoi ça sert : le gel de l'étape 8. Une table `Large` (un arbre, gros, fait pour être modifié) redevient un
/// `Small` (un tableau compact) quand on n'écrit plus dedans.
///
/// Exemple : un hub à 50 000 arêtes en arbre devient un tableau de 50 000 paires : moins de mémoire, plus rapide à
/// lire.
///
/// Ce qu'elle fait : si la table est un `Large`, en sort l'arbre (`std::mem::take`, qui laisse un arbre vide à la
/// place), le vide dans un `Vec` (un arbre itère dans l'ordre : le tableau est déjà trié) et remplace `self` par un
/// `Small` de ce tableau ; puis, sur le `Small`, libère la capacité inutilisée (`shrink_to_fit`).
pub fn freeze(&mut self) {
    todo!()
}
```

```rust
// dans impl Adj
/// Ce qu'elle fait : dans un `Small`, trouve la première position dont la clé a un `famrole` supérieur ou égal à celui
/// demandé, puis la première position dont le `famrole` est strictement supérieur (deux `partition_point`, donc deux
/// recherches binaires) ; la tranche du tableau entre ces deux positions est le résultat. Dans un `Large`, demande à
/// l'arbre la plage de clés entre (`famrole`, nœud 0) et (`famrole`, nœud maximal). Les deux variantes produisent deux
/// types d'itérateurs différents : on les met dans une boîte (`Box<dyn Iterator>`) pour rendre un seul type.
pub fn slice(&self, famrole: u32) -> Box<dyn Iterator<Item = (&Key, &Edge)> + '_> {
    todo!()
}
```
- **`entry` et le piège d'emprunt de l'étape (E0506).** Ce qu'elle doit faire : si la clé existe, rendre son arête ;
  sinon l'insérer à sa place triée et la rendre ; et si le tableau est plein (huit arêtes, `PROMOTE_AT`) et qu'il faut
  insérer, passer d'abord en `Large`. Le piège : on ne peut pas remplacer `*self` pendant qu'on tient une référence sur
  son tableau. La solution en trois temps, séparés :
  1. *décider* : un booléen `must_promote`, vrai si la table est un `Small` d'au moins huit arêtes et que la clé n'y est
     pas (recherche binaire) ;
  2. *promouvoir* : si vrai, sortir le tableau de `self` par `std::mem::take` (d'où l'`impl Default`), le verser dans un
     arbre, et remplacer `self` par ce `Large` ;
  3. *insérer* : maintenant seulement, sur la variante courante : `Small` → recherche binaire, l'arête à l'index si
     trouvée, sinon insertion d'une arête à compte 0 à l'index rendu par la recherche ; `Large` → l'entrée de l'arbre,
     créée par défaut si absente.
  Le code du point 1, parce que le `matches!` avec garde n'est pas évident :
  ```rust
  let must_promote = matches!(self, Adj::Small(entries)
      if entries.len() >= PROMOTE_AT && entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key).is_err());
  ```  ```
- **Pourquoi un `BTreeMap` pour le grand, et pas une table de hachage** : une table de hachage ne sait pas rendre une plage ; or un hub
  (la table entrante de `build`, un million d'événements) se lit par tranche (« tous les événements build dont l'agent est… »). Un arbre ordonné rend
  la plage entre deux clés en temps logarithmique.

### 2.3 — `memory/nodes.rs` : le nœud et le magasin

```rust
use super::adj::Adj;
use super::FAMILIES;
use crate::NodeId;
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;

/// Un nœud : deux tables, et ses marges. Aucune famille n'y est spéciale : `margins[f]` existe pour toute f (D54).
#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node {
    pub(crate) out: Adj,
    pub(crate) r#in: Adj,                  // `in` est un mot-clé : r#in
    pub(crate) margins: [u64; FAMILIES],   // UNE marge PAR FAMILLE : Σ des comptes sortants + entrants de cette famille (D53, D54)
}

/// La base est DENSE (ids 1, 2, 3… → un Vec indexé par id) ; un calque (étape 8) est CREUX (D52.1).
#[derive(Archive, Serialize, Deserialize)]
pub enum NodeStore { Dense(Vec<Node>), Sparse(FxHashMap<NodeId, Node>) }
impl Default for NodeStore { fn default() -> Self { NodeStore::Dense(Vec::new()) } }

impl NodeStore {
    pub fn get(&self, node_id: NodeId) -> Option<&Node>;              // PIÈGE : node_id == 0 → None (la case 0 est un trou) ; Dense(nodes) => nodes.get(node_id as usize)
    pub fn get_mut(&mut self, node_id: NodeId) -> Option<&mut Node>;
    pub fn contains(&self, node_id: NodeId) -> bool;
    pub fn touch(&mut self, node_id: NodeId);                         // Dense : resize_with(node_id + 1, Node::default) si besoin
    pub fn ids(&self) -> Box<dyn Iterator<Item = NodeId> + '_>;       // Dense : 1..len — jamais 0
}
```

**Ce que chaque fonction réalise.** L'exemple : une base `Dense` où `touch(3)` a été appelé : le tableau a quatre cases,
la case 0 est un trou, les cases 1, 2, 3 sont des nœuds vides.

```rust
// dans impl NodeStore
/// À quoi ça sert : « ce nœud existe-t-il ? donne-le-moi » (`out`, `r#in`, `is`, `margin`).
///
/// Exemple : 2 donne le nœud de la case 2 ; 0 donne rien ; 9 donne rien.
///
/// Ce qu'elle fait : si l'id est 0, rend rien tout de suite (la case 0 n'est pas un nœud). Sinon, dans un `Dense`, la
/// case à cet index si elle existe ; dans un `Sparse`, l'entrée de la table.
pub fn get(&self, node_id: NodeId) -> Option<&Node> {
    todo!()
}

// dans impl NodeStore
/// À quoi ça sert : la même chose pour écrire (`link`, `set_count`).
///
/// Ce qu'elle fait : identique, en mutable.
pub fn get_mut(&mut self, node_id: NodeId) -> Option<&mut Node> {
    todo!()
}

// dans impl NodeStore
/// À quoi ça sert : `exists` de `Memory`, les vérifications de `link`.
///
/// Ce qu'elle fait : vrai si `get` rend quelque chose.
pub fn contains(&self, node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : faire exister un nœud. Le tampon l'appelle après chaque `ids.next()` ; un calque (étape 8)
/// l'appelle avant chaque `link`. Un nœud déjà là n'est pas modifié.
///
/// Exemple : `touch(6)` sur l'exemple : le tableau passe à sept cases, les cases 4, 5, 6 sont des nœuds vides ;
/// `touch(2)` : rien.
///
/// Ce qu'elle fait : dans un `Dense`, si le tableau est trop court, l'allonge jusqu'à l'index demandé inclus avec des
/// nœuds vides (`resize_with` et `Node::default`) ; dans un `Sparse`, crée l'entrée si elle manque.
pub fn touch(&mut self, node_id: NodeId) {
    todo!()
}

// dans impl NodeStore
/// À quoi ça sert : parcourir tous les nœuds (`global_pmi_update`, `clone_all`, la Snapshot).
///
/// Exemple : sur l'exemple, 1, 2, 3. Jamais 0. Après `touch(6)`, 4 et 5 seraient rendus aussi : des nœuds sans arête,
/// c'est accepté.
///
/// Ce qu'elle fait : dans un `Dense`, l'intervalle de 1 à la longueur du tableau exclue ; dans un `Sparse`, les clés de
/// la table.
pub fn ids(&self) -> Box<dyn Iterator<Item = NodeId> + '_> {
    todo!()
}
```

### 2.4 — `memory/mod.rs` : la struct, la disposition, la capacité

```rust
use crate::{ALPHA, Count, NodeId, PMI};
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use thiserror::Error;

pub mod adj;  pub mod nodes;
mod columns;  mod compound;  mod pmi;  mod reads;              // reads.rs : les lectures d'une famille (pas 3) ; pas de reserved.rs, pas de nature.rs ici (D54)
#[cfg(test)] mod tests;                                     // tests.rs EST le module (pas de `mod tests {}` dedans)
pub use adj::{Adj, ArchivedAdj, Edge, Key, PROMOTE_AT};
pub use compound::Skeleton;
pub use nodes::{ArchivedNodeStore, Node, NodeStore};

/// La CAPACITÉ en familles : la taille des tableaux de marges et de z_alpha. Un numéro de famille est un u8 < FAMILIES.
/// Ce n'est pas un sens, c'est une taille.
pub const FAMILIES: usize = 4;

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]      Reflexive,
    #[error("noeud inexistant")]   NENode,
    #[error("composé déjà posé")]  AlreadyCompound,          // insert_compound sur un nœud qui a déjà une structure
    #[error("famille hors capacité")] BadFamily,             // un numéro de famille ≥ FAMILIES
}

/// La DISPOSITION d'une base (D54) : ce que la façade décide à la création et que `compound.rs` lit.
/// `structure` : la famille dont la tranche est l'identité d'un composé (le squelette) ; `kind` : le rôle, dans cette
/// famille, qui porte la tête ; `projection` : la famille où l'existence d'un composé s'écrit sur ses parties.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Layout { pub structure: u8, pub kind: NodeId, pub projection: u8 }
impl Default for Layout { fn default() -> Self { Layout { structure: 0, kind: 1, projection: 1 } } }

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Memory {
    pub(crate) nodes: NodeStore,
    pub(crate) layout: Layout,                               // posée par new(layout) ; sauvegardée avec la base
    skeletons: FxHashMap<u64, NodeId>,                       // empreinte 64 bits → id, VÉRIFIÉE (D52.5)
    collisions: FxHashMap<u64, Vec<NodeId>>,                 // les rares empreintes partagées
    total_count: Count,
    update_count: Count,
    z_alpha: [f64; FAMILIES],                                // UN z_alpha PAR FAMILLE : Σ marge^α — entretenu par différence à chaque écriture (D53.2, D54)
    live_pmi: bool,                                          // étape 10
}
```

`Memory::new(layout: Layout) -> Memory` (la base dense) et `Memory::sparse(layout: Layout) -> Memory` (un calque, étape 8) prennent
la disposition ; `layout(&self) -> Layout` la rend. **Aucune constante de famille ou de rôle dans ce dossier** : un `grep PROFIL src/memory`
doit rendre zéro ligne, c'est le test de D54.

**Vert quand :** `cargo build` compile (les fonctions de l'étape 1 ne compilent plus — pas 3),
et dans `memory/tests.rs` :

```rust
    #[test]
    fn adj_slices_and_promotes() {
        let mut adjacency = Adj::default();
        for index in 0..20u32 { adjacency.entry(Key::new(PROFIL, 5, 100 - index)).count = index; }   // rôle 5, cibles décroissantes
        assert!(matches!(adjacency, Adj::Large(_)));                                // promu après 8
        assert_eq!(adjacency.get(Key::new(PROFIL, 5, 95)).map(|edge| edge.count), Some(5));
        assert_eq!(adjacency.slice(Key::famrole(PROFIL, 5)).count(), 20);
        assert_eq!(adjacency.slice(Key::famrole(PROFIL, 6)).count(), 0);
        adjacency.entry(Key::new(NATURE, EST, 22));
        assert_eq!(adjacency.family(NATURE).count(), 1);
        adjacency.freeze();
        assert!(matches!(adjacency, Adj::Small(_)));
        let target_node_ids: Vec<NodeId> = adjacency.slice(Key::famrole(PROFIL, 5)).map(|(key, _)| key.node).collect();
        assert!(target_node_ids.windows(2).all(|pair| pair[0] < pair[1]));          // triés par cible
    }
```

---

## Pas 3 — `memory/mod.rs` + `memory/reads.rs` + `memory/pmi.rs` : les deux écritures, les lectures d'une famille, le PMI d'une famille

### 3.1 — `mod.rs` : la vie d'un nœud et les DEUX écritures

```rust
impl Memory {
    pub fn new(layout: Layout) -> Memory;
    pub fn sparse(layout: Layout) -> Memory;                     // étape 8
    pub fn layout(&self) -> Layout;
    pub fn touch(&mut self, node_id: NodeId);                    // crée le nœud vide — la façade l'appelle après chaque ids.next()
    pub fn exists(&self, node_id: NodeId) -> bool;
    pub fn out(&self, node_id: NodeId) -> Option<&Adj>;
    pub fn r#in(&self, node_id: NodeId) -> Option<&Adj>;

    /// Ajouter delta : out[source] et in[target] (miroir), PUIS la marge des deux nœuds et le z_alpha de la famille —
    /// pour TOUTE famille, sans condition (D54). Les TROIS nœuds doivent exister.
    pub fn link(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count) -> Result<(), MemoryError> {
        self.validate_source_target(source_node_id, family, role_node_id, target_node_id)?;
        let (m_source_old, m_target_old) = (self.margin(source_node_id, family), self.margin(target_node_id, family));
        self.nodes.get_mut(source_node_id).unwrap().out.entry(Key::new(family, role_node_id, target_node_id)).count += delta;   // emprunt 1
        self.nodes.get_mut(target_node_id).unwrap().r#in.entry(Key::new(family, role_node_id, source_node_id)).count += delta;  // emprunt 2, après
        self.nodes.get_mut(source_node_id).unwrap().margins[family as usize] += delta as u64;
        self.nodes.get_mut(target_node_id).unwrap().margins[family as usize] += delta as u64;
        self.total_count += delta;
        self.update_count += 1;
        self.after_write(source_node_id, family, role_node_id, target_node_id, m_source_old, m_target_old);
        Ok(())
    }
    /// Poser un compte exact (un replace) : des deux côtés ; la marge bouge de la DIFFÉRENCE (elle peut baisser).
    pub fn set(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
    /// Les rejets (D12, D13) : réflexif, un des TROIS nœuds inexistant, ou une famille ≥ FAMILIES.
    fn validate_source_target(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError>;
    /// Après chaque écriture : z_alpha[family] ajusté par différence (D53.2) ; et, si live_pmi (étape 10), le PMI de l'arête écrite.
    fn after_write(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64);
    pub fn z_alpha(&self, family: u8) -> f64;                    // la valeur entretenue
    pub fn z_alpha_recount(&self, family: u8) -> f64;            // Σ pow_alpha(margin(id, family)) sur tous les ids — la valeur exacte
}
/// m^0,75 = √m · √√m : deux racines carrées au lieu d'un powf (~80 ns) — sur le chemin de CHAQUE écriture.
pub(crate) fn pow_alpha(margin: u64) -> f64 { const _: () = assert!(ALPHA == 0.75); let square_root = (margin as f64).sqrt(); square_root * square_root.sqrt() }
```

**Ce que chaque fonction réalise :**

```rust
// dans impl Memory
/// Ce qu'elle fait : `Memory { layout, ..Memory::default() }` — la disposition est le seul champ que la façade fournit
/// ; le reste est vide.
pub fn new(layout: Layout) -> Memory {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : faire exister un nœud (voir `NodeStore::touch`).
///
/// Ce qu'elle fait : délègue au magasin.
pub fn touch(&mut self, node_id: NodeId) {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : les refus `NENode`.
///
/// Ce qu'elle fait : délègue à `contains`.
pub fn exists(&self, node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : lire les deux tables d'un nœud. Rendent rien si le nœud n'existe pas : une lecture ne panique
/// jamais.
///
/// Ce qu'elle fait : prennent le nœud par `get` et rendent une référence sur sa table sortante, ou entrante.
pub fn out(&self, node_id: NodeId) -> Option<&Adj> {
    todo!()
}
pub fn r#in(&self, node_id: NodeId) -> Option<&Adj> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : les refus de D12 et D13, écrits une seule fois pour `link` et `set`. C'est ta fonction de l'étape
/// 1, avec le rôle et la famille en plus.
///
/// Exemple : (35, 1, agent, 35) est refusé, réflexif ; (35, 1, agent, 999) est refusé, 999 n'existe pas ; (35, 1, 999,
/// 36) est refusé aussi : le rôle est un nœud ; (35, 9, agent, 36) est refusé, il n'y a que quatre familles.
///
/// Ce qu'elle fait : source égale à cible → `Reflexive` ; un des trois nœuds absent → `NENode` ; `family as usize >=
/// FAMILIES` → `BadFamily` ; sinon rien à signaler.
fn validate_source_target(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la première des deux écritures : ajouter `delta` à une arête, des deux côtés, et tenir à jour ce
/// qui en dépend. Elle ne sait pas ce qu'est la famille qu'on lui donne ; elle fait la même chose pour toutes.
///
/// Exemple : (army, 1, agent, build, 1) : dans la table sortante de `army`, l'arête (1, agent, build) gagne 1, créée si
/// absente ; dans la table entrante de `build`, l'arête miroir (1, agent, army) gagne 1 ; `margins[1]` de army et de
/// build gagnent 1 ; `z_alpha[1]` gagne la différence.
///
/// Ce qu'elle fait : le corps ci-dessus. Les deux anciennes marges sont lues avant d'écrire (pour la différence de
/// `z_alpha`). Les `get_mut` sont des emprunts mutables successifs sur `self.nodes`, jamais deux en même temps.
pub fn link(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la seconde écriture, le `replace` de l'étape 1 : poser un compte exact, qui peut baisser.
///
/// Exemple : l'arête vaut 3, la marge de army vaut 10 ; `set` à 5 : l'arête vaut 5 des deux côtés, la marge passe à 10
/// + 5 − 3 = 12 ; `set` à 0 : l'arête vaut 0 et reste, la marge repasse à 7.
///
/// Ce qu'elle fait : valider ; lire l'ancien compte par `weight` (0 si l'arête n'existe pas) et les deux anciennes
/// marges ; poser `count` sur l'arête et son miroir par `entry` (le `=` remplace) ; sur chacun des deux nœuds,
/// `margins[family] = margins[family] + count − previous_count` (l'addition avant la soustraction : un `u64` ne descend
/// pas sous zéro) ; `update_count` monte de 1 ; `total_count` n'est pas touché (on ne sait pas de combien il a bougé ;
/// accepté) ; `after_write`.
pub fn set(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : ce qui suit toute écriture.
///
/// Ce qu'elle fait : lit les deux marges nouvelles ; ajoute à `z_alpha[family]` la différence `pow_alpha(nouvelle) −
/// pow_alpha(ancienne)` pour la source puis pour la cible (cours `10-z-alpha-entretenu.md`) ; puis, si `live_pmi`
/// (étape 10), copie `z_alpha[family]` dans une variable locale et pose le `pmi` de l'arête écrite par `get_mut` et
/// `pmi_value`.
fn after_write(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64) {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la valeur entretenue d'une famille, et la valeur exacte recomptée (une passe sur tous les nœuds) ;
/// elles doivent coïncider à 1e-9 près.
///
/// Ce qu'elle fait : rendre `self.z_alpha[family]` ; sommer `pow_alpha(margin(id, family))` sur `nodes.ids()`.
pub fn z_alpha(&self, family: u8) -> f64 {
    todo!()
}
pub fn z_alpha_recount(&self, family: u8) -> f64 {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : `m^0,75` en deux racines carrées au lieu d'un `powf` : mesuré, l'ingestion de 100 000 événements
/// reste à 180 ms avec l'entretien sur toutes les familles (elle passait à 336 ms avec `powf`).
///
/// Ce qu'elle fait : `√m · √√m`. Un `assert!` à la compilation vérifie que `ALPHA` vaut 0,75.
pub(crate) fn pow_alpha(margin: u64) -> f64 {
    todo!()
}
```

### 3.2 — `reads.rs` : les lectures d'une famille — n'importe laquelle

```rust
impl Memory {
    pub fn weight(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count>;   // out(source)?.get(Key::new(family, role, target))
    pub fn weight_all(&self, source_node_id: NodeId, family: u8, target_node_id: NodeId) -> Option<Count>;                    // la somme sur les rôles ; None si aucun
    pub fn pmi(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI>;
    pub fn has(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool;              // weight(…).is_some()
    pub fn links(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)>;                   // la tranche (famille, rôle), non triée
    pub fn links_all(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, Count)>;                                     // tous les rôles de la famille, fusionnés par cible
    pub fn links_typed(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, NodeId, Count)>;                           // (rôle, cible, compte)
    pub fn sources(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId>;                          // la tranche ENTRANTE : qui pointe vers moi avec ce rôle
    pub fn out_count(&self, source_node_id: NodeId, family: u8) -> Count;                                                    // Σ des comptes sortants de la famille
    pub fn global_links_count(&self, family: u8) -> usize;                                                                   // le NOMBRE d'arêtes sortantes de la famille, toute la base
}
```

**Ce que chaque fonction réalise.** Toutes prennent la famille en argument : c'est l'appelant qui dit laquelle il lit. L'exemple : la table sortante
de `army` contient, dans la famille 1, trois arêtes : agent vers build, compte 3 ; agent vers attack, compte 1 ; patient vers build, compte 2 ; et dans la
famille 2, (est, notion) 1.

```rust
// dans impl Memory
/// À quoi ça sert : « combien de fois cette source a-t-elle eu ce rôle vers cette cible, dans cette famille ? »
///
/// Exemple : (army, 1, agent, build) donne 3 ; (army, 1, lieu, build) donne rien ; (army, 2, est, notion) donne 1.
///
/// Ce qu'elle fait : prend la table sortante de la source (rien si le nœud n'existe pas), y cherche l'arête (famille,
/// rôle, cible) par `get`, rend son compte.
pub fn weight(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : le `weight` de l'étape 1, qui ne connaît pas les rôles : la somme sur tous les rôles d'une famille.
///
/// Exemple : (army, 1, build) donne 5, c'est-à-dire 3 plus 2 ; (army, 1, dam) donne rien, et « rien » n'est pas « un
/// lien à 0 ».
///
/// Ce qu'elle fait : parcourt la plage de la famille dans la table sortante ; pour chaque arête dont la cible est celle
/// demandée, ajoute son compte à une somme et note qu'on en a trouvé au moins une ; rend la somme si on en a trouvé,
/// rien sinon.
pub fn weight_all(&self, source_node_id: NodeId, family: u8, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : lire le PMI en cache d'une arête.
///
/// Ce qu'elle fait : comme `weight`, en rendant le champ `pmi` au lieu du compte.
pub fn pmi(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « cette arête existe-t-elle ? » — la façade s'en sert pour les natures (« build est-il déclaré
/// verbe ? »), `compound.rs` pour `has_part`.
///
/// Ce qu'elle fait : `weight(…).is_some()`.
pub fn has(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : les cibles d'un rôle donné.
///
/// Exemple : (army, 1, agent) donne build 3 et attack 1, dans l'ordre des ids, pas des comptes : c'est la façade qui
/// trie (D19).
///
/// Ce qu'elle fait : prend la table sortante ; prend la tranche (famille, rôle) ; rend chaque arête sous la forme
/// (cible, compte). Si le nœud n'existe pas, une liste vide.
pub fn links(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : le `links` de l'étape 1 : tous les rôles fusionnés par cible.
///
/// Exemple : (army, 1) donne build 5 et attack 1, dans un ordre quelconque.
///
/// Ce qu'elle fait : une table de sommes par cible ; pour chaque arête de la plage de la famille, ajoute son compte à
/// la somme de sa cible ; rend la table en liste.
pub fn links_all(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, Count)> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : une famille entière avec le rôle, ce que le raisonneur de l'étape 5 suit.
///
/// Exemple : (army, 1) donne (agent, build, 3), (agent, attack, 1), (patient, build, 2).
///
/// Ce qu'elle fait : parcourt la plage de la famille et rend chaque arête sous la forme (rôle, cible, compte).
pub fn links_typed(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, NodeId, Count)> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la lecture entrante : « qui pointe vers ce nœud, avec ce rôle, dans cette famille ? » — les
/// occurrences d'une partie (`compound.rs`), les membres d'une nature (façade).
///
/// Exemple : (build, 1, agent) donne army.
///
/// Ce qu'elle fait : prend la table entrante ; la tranche (famille, rôle) ; rend les cibles.
pub fn sources(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la masse sortante, pour l'opération `Diffuse` de l'étape 5.
///
/// Exemple : (army, 1) donne 6.
///
/// Ce qu'elle fait : la somme des comptes de la plage de la famille, 0 si le nœud n'existe pas.
pub fn out_count(&self, source_node_id: NodeId, family: u8) -> Count {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : le compteur de l'étape 1 : le nombre d'arêtes sortantes de la famille dans toute la base, sans les
/// miroirs.
///
/// Exemple : (1) donne 3.
///
/// Ce qu'elle fait : pour chaque id du magasin, compte les arêtes de la plage de la famille de sa table sortante ;
/// somme.
pub fn global_links_count(&self, family: u8) -> usize {
    todo!()
}
```

Le `set` et l'`accumulate` de l'étape 1 n'existent plus dans `Memory` : ce sont `set(…, PROFIL, …)` et `link(…, PROFIL, …)`, et c'est la façade (§3.4) qui écrit `PROFIL`.

### 3.3 — `pmi.rs` : la marge, le PMI et `closests` — sur la famille que l'appelant désigne

```rust
impl Memory {
    pub fn margin(&self, node_id: NodeId, family: u8) -> u64;                                    // une lecture de champ : Node.margins[family] (0 si le nœud n'existe pas)
    pub(crate) fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI;   // inchangée depuis l'étape 1
    pub fn update_pmi(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError>;
    pub fn global_pmi_update(&mut self, family: u8);                                              // z_alpha[family] resynchronisé, puis chaque arête de la famille, O(E)
    /// Voisins communs dans le MÊME (famille, rôle), harmonique (D21), sur les familles choisies.
    pub fn closests(&self, source_node_id: NodeId, families: &[u8]) -> Vec<(NodeId, f32)>;
}
```

**Ce que chaque fonction réalise.** Rien ici ne nomme une famille ; le PMI se calcule sur celle qu'on donne. Que ce soit la famille 1 (le profil) qui ait un sens
statistique est une décision de l'appelant, la façade, qui écrit `global_pmi_update(PROFIL)`.

```rust
// dans impl Memory
/// À quoi ça sert : la « masse » d'un nœud dans une famille : tout ce qui en sort plus tout ce qui y entre, en comptes
/// de cette famille. C'est le `m_source` et le `m_target` de la formule du PMI, et c'est ton `outbound_count +
/// inbound_count` de l'étape 1, un par famille (D53 : stockée, pas recalculée — recalculer coûterait le degré du nœud,
/// une milliseconde sur un hub à un million d'arêtes).
///
/// Exemple : les arêtes de famille 1 sortantes de army font 3 + 1 + 2, les entrantes font 4 : `margin(army, 1)` vaut 10
/// ; `margin(army, 2)` vaut 1 ; `margin(agent, 1)` vaut 0 (un rôle n'est ni source ni cible d'une arête, il est dans la
/// clé).
///
/// Ce qu'elle fait : `self.nodes.get(node_id).map(|node| node.margins[family as usize]).unwrap_or(0)`.
pub fn margin(&self, node_id: NodeId, family: u8) -> u64 {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la formule du cours 09, inchangée.
///
/// Ce qu'elle fait : si le compte, une des deux marges ou `z_alpha` est nul, rend 0 ; sinon le logarithme du compte,
/// plus celui de `z_alpha`, moins celui de la marge source, moins `ALPHA` fois celui de la marge cible ; ramené à 0
/// s'il est négatif.
pub(crate) fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : recalculer le PMI d'une seule arête (le test T2.15 et le cours). Depuis D53 et D53.2, elle ne
/// parcourt plus rien : deux champs et le `z_alpha` entretenu.
///
/// Ce qu'elle fait : lit le compte de l'arête par `weight` (refus `NENode` si elle n'existe pas) ; lit les deux marges
/// ; lit `self.z_alpha[family]` ; calcule la valeur ; l'écrit dans le champ `pmi` de l'arête, prise par `get_mut` (pas
/// `entry` : une lecture qui rate ne crée rien) sur la table sortante.
pub fn update_pmi(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : le « sommeil » sur une famille : tous les PMI de ses arêtes, en temps proportionnel au nombre
/// d'arêtes. C'est `sleep()` côté façade.
///
/// Ce qu'elle fait : pose `z_alpha[family] = z_alpha_recount(family)` — la resynchronisation qui efface les
/// micro-écarts de l'entretien par différence ; puis, pour chaque id, copie d'abord la liste de ses clés de la plage de
/// la famille dans un `Vec<Key>` (`Key` est `Copy` ; un `Vec` de références garderait l'emprunt pendant `update_pmi` :
/// E0502), puis appelle `update_pmi` sur chacune (`expect` : une arête lue dans `out` a toujours un compte).
pub fn global_pmi_update(&mut self, family: u8) {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « qui ressemble à ce nœud ? » : les nœuds qui partagent ses voisins dans le même rôle (D21), sur
/// les familles demandées. Le raisonneur (étape 5) demande `&[PROFIL]` ; rien n'interdit `&[STRUCTURE]` (« qui est
/// partie des mêmes composés ? »).
///
/// Exemple : math est associé à science (2) et calcul (3) ; physique à science (4) et calcul (1). Pour math, le seul
/// candidat est physique, avec un score de 1/(1/2 + 1/4) pour science plus 1/(1/3 + 1/1) pour calcul, soit 2,083.
///
/// Ce qu'elle fait : prend le nœud source, `s_node` (une liste vide s'il n'existe pas) ; une table `scores` de candidat
/// vers score. Pour chaque famille demandée, pour chaque arête `edge_sv` de cette famille dans la table sortante de la
/// source (sa clé est `key_sv`, sa cible `v`), en sautant les comptes nuls : prend le nœud cible `v_node`, et dans sa
/// table entrante, la tranche de la même clé (même famille, même rôle) : ce sont tous les nœuds qui pointent vers `v`
/// avec ce rôle. Pour chaque arête `edge_cv` de cette tranche, le candidat est sa cible `key_cv.node` ; on saute la
/// source elle-même et les comptes nuls ; on ajoute au score du candidat l'harmonique des deux comptes : 1 divisé par
/// (1 sur le compte de `edge_sv` plus 1 sur `w_cv`, le compte de `edge_cv`). À la fin, la table en liste.
pub fn closests(&self, source_node_id: NodeId, families: &[u8]) -> Vec<(NodeId, f32)> {
    todo!()
}
```

**Vert quand :** `cargo test --lib` (tes tests de `memory/tests.rs`, avec des **numéros** de famille définis dans le test : `const PROFIL: u8 = 1;` — le test décide, pas
`memory/`) : `link_adds_up_and_roles_are_slices`, `margins_and_z_alpha_follow_every_family` (une marge par famille ; `z_alpha(f)` égal à `z_alpha_recount(f)` à 1e-9 pour
chaque famille), `closest_is_harmonic`.

### 3.4 — `lib.rs` : les deux tables (D55), la couche « résoudre » et le profil par ids (D56) — c'est ICI que la famille et la langue sont nommées

Ce pas a deux parties. La première (3.4.1 à 3.4.4) décide **dans quelle table de `Symbols` chaque chaîne est cherchée**, et pose la seule couche
où une chaîne entre : « résoudre ». La seconde (3.4.5) remplace les fonctions de l'étape 1 par l'écriture et la lecture **par ids, rôle explicite**.

**Ton état (5 octobre)** : 3.4.3 et 3.4.4 sont faits dans ton code (`symbols.rs`, `reserved.rs`, `lang`, `new(lang_name)`, `intern`, `id`, `role`,
`vocabulary_id`, `name`, `text_lang`, `check_value`). Tu reprends au **3.4.5**.

#### 3.4.1 — Le problème : une seule table pour le vocabulaire et les mots

Au pas 1, `Symbols::new()` crée une table nommée « fr » à l'index 0, et `Symbols::id(text)` cherche dans la table 0. Au pas 4, `new()` y range
les 55 réservés (les rôles `kind`, `de`, `est`, `temps`…, les natures `nom`, `verbe`…, les valeurs de portée `non`, `passé`, `tous`…). Les mots
des textes vont dans la même table. Une chaîne de texte égale à un nom réservé **tombe donc sur le nœud réservé**.

Le cas. Une base neuve, puis Cortex envoie « le temps est beau » (l'événement être, agent temps, attribut beau). Dans la table 0, « temps » existe
déjà : c'est l'id 13, le rôle de temporalité. Le tampon le trouve et ne crée rien. Conséquences visibles :

- `notion_count()` ne compte pas le mot « temps » : il n'a jamais été créé.
- `to_text()` ne l'affiche pas : elle saute les ids 1 à 55.
- `is("temps", "rôle")` rend vrai ; le rôle 13 reçoit des liens de texte.
- « de », « est », « non », « tous » — les mots les plus fréquents du français — ont le même sort.

Et `id(text)` = `id_in(0, text)` décidait, sans le dire, que la langue de la façade était la table 0 nommée « fr » : `symbols.rs` choisissait une
langue, comme `memory/` choisissait une famille avant D54.

#### 3.4.2 — La décision (D55) : deux tables, la langue des textes fixée à la construction

`Takalaya::new` prend le nom de la langue des textes : `Takalaya::new("fr")`. Il crée **deux tables** dans `Symbols`, dans cet ordre :

- la **table 0**, nommée « vocabulaire » : les 55 réservés, et les noms de rôles créés au run (« agent », « patient »). Ce sont les mots du
  schéma de la base, ceux qui arrivent comme *nom de rôle* ou *nom de nature* dans un appel ;
- la **table 1**, nommée par l'appelant (« fr ») : les mots des textes. Son numéro est gardé dans un champ `lang` de `Takalaya`.

Le même cas, après `new("fr")`, « le temps est beau », puis « il est parti » (événement partir, agent il, temps passé) :

```
langs[0] = Language "vocabulaire" : by_string { "kind"→…, "temps"→…, "passé"→…, …, "agent"→…, "attribut"→… }   ← ids 1..=55, puis agent
langs[1] = Language "fr"          : by_string { "être"→…, "temps"→…, "beau"→…, "partir"→…, "il"→… }
Takalaya.lang = 1
```

Le mot « temps » est une notion neuve (57) ; le rôle `temps` reste 13 et ne reçoit aucun lien de texte. Dans « il est parti », « temps » est à la
place d'un **nom de rôle** : il est cherché dans la table 0 et donne 13 ; « passé » est la **valeur** du rôle `temps` : il est cherché aussi dans
la table 0 et donne 40. `notion_count()` compte « temps » ; `to_text()` l'affiche.

**Pourquoi une langue par base, fixée à la construction.** Trois façons de donner la langue ont été comparées :

- *Une langue à chaque appel de résolution* : `intern("fr", "math")`. Cortex répète « fr » à chaque mot d'un document de 10 000 phrases. Une faute
  de frappe (« Fr ») crée une table vide, et toutes les résolutions rendent rien.
- *Une langue courante modifiable* (`set_lang("en")`) : `id("chat")` répond selon le dernier `set_lang` appelé avant lui, n'importe où dans le
  programme.
- *Une langue par base, fixée par `new`* : retenue. Elle est sauvée avec la base ; `load` la restaure. Rien ne la change.

Un document dans une autre langue, ou mêlant deux langues, passe par l'étape 7 : `intern_in("en", "cat")` interne dans la table « en » et rend un id ;
le reste de l'API travaille sur des ids (D56) et ne voit pas la langue. C'est Cortex qui décide la langue de chaque mot. Une base reste **un** graphe
pour toutes les langues : « cat » et « chat » peuvent étiqueter le même nœud.

#### 3.4.3 — Ce qui change dans `symbols.rs` (quatre retouches, si ton pas 1 date d'avant D55)

1. **`Symbols::new()` ne crée aucune table.** Supprime ton `impl Default for Symbols` écrit à la main et ajoute `Default` à la liste des `derive`
   de `Symbols` : la liste `langs` part vide. *Exemple* : `Symbols::new().lang_id("fr")` rend rien ; puis `lang_id_or_create("vocabulaire")` rend 0
   et `lang_id_or_create("fr")` rend 1 : c'est l'ordre de création qui fait les numéros.
2. **`id(text)` disparaît.** Elle valait `id_in(0, text)`. La façade appelle `id_in` avec la table qu'elle choisit (3.4.4).
3. **`name(node_id)` change de sens.** Avant : `name_in(node_id, 0)`. Maintenant : **la première étiquette du nœud, quelle que soit sa table**.
   *Exemple* : le rôle 13 a une seule étiquette, (0, « temps ») : `name(13)` donne « temps ». Une notion créée par `intern_in("en", "cat")` puis
   nommée « chat » en fr : `name` donne « cat », sa première étiquette. Un composé n'a pas d'étiquette : rien.
   *Ce qu'elle fait* : prend la liste `of_notion` du nœud (rien si elle manque) ; prend sa première paire (langue, étiquette) (rien si la liste est
   vide) ; rend `label_text` de cette paire.
4. **Les tests unitaires.** `fresh()` crée la table 0 avant de rendre : `let mut symbols = Symbols::new(); assert_eq!(symbols.lang_id_or_create("fr"), 0);`.
   Dans `intern`, `empty_name_rejected` et `labels_are_not_nodes`, chaque `symbols.id(x)` devient `symbols.id_in(0, x)`. Deux tests de plus :

```rust
    #[test]
    fn new_creates_no_language() {
        let mut symbols = Symbols::new();
        assert_eq!(symbols.lang_id("fr"), None);
        assert_eq!(symbols.lang_id_or_create("vocabulaire"), 0); // l'ordre de création fait les numéros
        assert_eq!(symbols.lang_id_or_create("fr"), 1);
        assert_eq!(symbols.lang_id_or_create("vocabulaire"), 0);
    }

    #[test]
    fn name_is_the_first_label_any_language() {
        let (ids, mut symbols) = fresh();
        let en_lang_id = symbols.lang_id_or_create("en");
        let node_id = ids.next();
        symbols.bind(en_lang_id, "cat", node_id).unwrap();
        assert_eq!(symbols.name(node_id), Some("cat"));          // aucune étiquette en langue 0 : la première, en « en »
        symbols.bind(0, "chat", node_id).unwrap();
        assert_eq!(symbols.name(node_id), Some("cat"));          // la première reste la première
        assert_eq!(symbols.name_in(node_id, 0), Some("chat"));
    }
```

Rien d'autre ne change dans `symbols.rs`, ni dans cette étape ni après.

#### 3.4.4 — La couche « résoudre » : `reserved.rs`, et les fonctions où une chaîne entre (D55, D56)

**Le principe (D56).** Cortex analyse une phrase, puis **résout** chaque mot en notion : il choisit la bonne quand une chaîne en désigne plusieurs
(« souris », l'animal ou le périphérique). Il écrit ensuite le fait **par ids**, et lit par ids. Une chaîne n'entre donc dans takalaya qu'à un seul
endroit : la couche « résoudre ». Toutes les autres fonctions publiques prennent et rendent des ids. Et le rôle est toujours un argument : rien n'est
écrit dans un rôle caché.

Le même cas qu'en 3.4.1, côté Cortex, « le temps est beau » puis « il est parti » :

```rust
let mut t = Takalaya::new("fr");
let (etre, temps, beau) = (t.intern("être")?, t.intern("temps")?, t.intern("beau")?);   // trois MOTS : 56, 57, 58
let (agent, attribut) = (t.role("agent")?, t.role("attribut")?);                       // deux NOMS DE RÔLE : 59 (créé), 20 (réservé)
t.event(etre, &[(agent, temps), (attribut, beau)])?;
let (partir, il) = (t.intern("partir")?, t.intern("il")?);
let passe = t.vocabulary_id("passé").unwrap();                                           // la VALEUR du rôle temps : 40, dans le vocabulaire
t.event(partir, &[(agent, il), (TEMPS, passe)])?;
```

Le mot « temps » (57) et le rôle `temps` (13) sont deux nœuds, parce que Cortex a appelé `intern` pour l'un et `role` ou la constante pour l'autre.

**Dans `src/reserved.rs`**, sous l'import de `NodeId` :

```rust
pub const VOCABULARY: LangId = 0;              // la table du vocabulaire : la première créée par Takalaya::new
pub const VOCABULARY_NAME: &str = "vocabulaire";
/// Les rôles dont la VALEUR est un mot du vocabulaire : la portée et le comparateur.
pub fn takes_vocabulary_value(role_node_id: NodeId) -> bool;   // matches!(role_node_id, POLARITE | MODALITE | TEMPS | ASPECT | QUANT | CMP)
```

```rust
// fonction libre, hors de tout impl
/// À quoi ça sert : six rôles ont des valeurs fixées par le schéma : `polarité` (non), `modalité` (possible,
/// obligatoire, souhaitable), `temps` (passé, futur), `aspect` (en_cours), `quant` (tous, certains, aucun, la_plupart),
/// `cmp` (=, >, <, ~, >=, <=). Ces valeurs sont les réservés 36 à 52, dans le vocabulaire. Pour ces rôles, takalaya
/// refuse une valeur qui n'est pas un mot du vocabulaire.
///
/// Exemple : (POLARITE) vrai : `accumulate(pingouin, POLARITE, NON, 1)` passe, `accumulate(pingouin, POLARITE, nn, 1)`
/// avec « nn » un mot du texte est refusé. (un id de « agent ») faux.
///
/// Ce qu'elle fait : vrai si l'id est l'un des six.
pub fn takes_vocabulary_value(role_node_id: NodeId) -> bool {
    todo!()
}
```

**Dans `lib.rs`** :

```rust
#[derive(Debug, Error, PartialEq)]
pub enum TakalayaError { …, #[error("absent du vocabulaire : {0}")] NotInVocabulary(String) }   // une valeur de rôle fermé hors vocabulaire

impl Takalaya {
    fn notion_in(&mut self, lang_id: LangId, text: &str) -> Result<NodeId, TakalayaError>;     // le tampon (pas 1.4), PRIVÉ
    // ── résoudre : une chaîne → un id ──
    pub fn intern(&mut self, text: &str) -> Result<NodeId, TakalayaError>;                       // un MOT, créé s'il manque
    pub fn id(&self, text: &str) -> Option<NodeId>;                                               // un mot, lu
    pub fn role(&mut self, name: &str) -> Result<NodeId, TakalayaError>;                         // un NOM DE RÔLE, créé s'il manque
    pub fn vocabulary_id(&self, name: &str) -> Option<NodeId>;                                    // un nom du vocabulaire, lu
    // ── sortir : un id → une chaîne ──
    pub fn name(&self, node_id: NodeId) -> Option<&str>;
    fn role_name(&self, role_node_id: NodeId) -> &str;
    pub fn text_lang(&self) -> &str;
    // ── la règle des rôles fermés, vérifiée par les écritures ──
    fn check_value(&self, role_node_id: NodeId, value_node_id: NodeId) -> Result<(), TakalayaError>;
}
```

Les exemples supposent la base complète du pas 4 (les 55 réservés aux ids 1 à 55).

```rust
/// À quoi ça sert : résoudre un mot du texte, en le créant s'il est neuf. C'est le tampon `notion_in` dans la table de
/// la langue des textes.
///
/// Exemple : « army » donne 56 la première fois, 56 ensuite ; « » est refusé par `EmptyName`.
///
/// Ce qu'elle fait : `notion_in(self.lang, text)`. (C'est l'ancien `notion`, devenu public : Cortex l'appelle.)
pub fn intern(&mut self, text: &str) -> Result<NodeId, TakalayaError> {
    todo!()
}

// dans impl ArchivedView
/// À quoi ça sert : résoudre un mot sans rien créer.
///
/// Exemple : « army » donne 56 ; « licorne » donne rien, et rien n'est créé.
///
/// Ce qu'elle fait : `id_in(self.lang, text)` de `Symbols`.
pub fn id(&self, text: &str) -> Option<NodeId> {
    todo!()
}

/// À quoi ça sert : résoudre un nom de rôle, en le créant s'il est neuf.
///
/// Exemple : « agent » donne 59 la première fois ; « kind » donne 1 ; « temps » donne 13, même si le mot « temps »
/// existe dans la table des textes.
///
/// Ce qu'elle fait : `notion_in(VOCABULARY, name)`. Au pas 4, elle gagne la déclaration de la nature `rôle`.
pub fn role(&mut self, name: &str) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : résoudre un nom du vocabulaire sans rien créer : un rôle, une nature (« verbe » → 33), une valeur
/// de portée (« passé » → 40), un comparateur (« > » → 48). « army » donne rien : c'est un mot, pas un nom du
/// vocabulaire.
///
/// Ce qu'elle fait : `id_in(VOCABULARY, name)` de `Symbols`.
pub fn vocabulary_id(&self, name: &str) -> Option<NodeId> {
    todo!()
}

// dans impl ArchivedView
/// À quoi ça sert : le nom d'un nœud, pour afficher.
///
/// Exemple : 56 donne « army » ; 13 donne « temps » (sa seule étiquette, dans le vocabulaire) ; un composé donne rien.
///
/// Ce qu'elle fait : `name_in(node_id, self.lang)` de `Symbols` ; si elle rend rien, `name(node_id)` de `Symbols`, la
/// première étiquette (`or_else`).
pub fn name(&self, node_id: NodeId) -> Option<&str> {
    todo!()
}

/// À quoi ça sert : le nom d'un rôle dans `render` et `to_text`, sans `Option` à déballer.
///
/// Exemple : 58 donne « agent » ; 1 donne « kind ».
///
/// Ce qu'elle fait : `self.name(role_node_id).unwrap_or("?")` ; un rôle vient toujours de `role`, le « ? » ne se voit
/// jamais.
fn role_name(&self, role_node_id: NodeId) -> &str {
    todo!()
}

/// À quoi ça sert : savoir dans quelle langue la base attend ses textes (T2.8 vérifie qu'elle survit à `save`/`load`).
///
/// Exemple : une base créée par `new("fr")` donne « fr ».
///
/// Ce qu'elle fait : `self.symbols.lang_name(self.lang)`.
pub fn text_lang(&self) -> &str {
    todo!()
}

/// À quoi ça sert : la règle des rôles fermés, que `accumulate`, `replace` et `compound` appliquent avant d'écrire.
///
/// Exemple : (POLARITE, 36) passe ; (POLARITE, l'id du mot « nn ») est refusé par `NotInVocabulary("nn")` ; (agent,
/// n'importe quoi) passe.
///
/// Ce qu'elle fait : si `takes_vocabulary_value(role_node_id)` est vrai et que la première étiquette de la valeur n'est
/// pas dans le vocabulaire (`symbols.lang_of(value_node_id) != Some(VOCABULARY)`), rend l'erreur avec le nom de la
/// valeur (ou « #id » si elle n'en a pas) ; sinon `Ok(())`.
fn check_value(&self, role_node_id: NodeId, value_node_id: NodeId) -> Result<(), TakalayaError> {
    todo!()
}
```

**Pour une autre langue que celle des textes**, la résolution prend la langue en argument : `intern_in("en", "cat")`, `candidates("en", "cat")`
(étape 7). Le reste de l'API ne change pas : il travaille sur des ids, qui sont les mêmes nœuds quelle que soit la langue.

#### 3.4.5 — Écrire et lire par ids : le profil, rôle explicite

**Ce qui disparaît de l'étape 1, et pourquoi.** `accumulate(s, t, n)`, `replace(s, t, n)`, `weight(s, t)`, `pmi(s, t)`, `links(s)`, `closests(s)`
prenaient des chaînes et cachaient le rôle `assoc`. Elles mesuraient des choses différentes sous des noms jumeaux : après « army agent build »
vu 3 fois et « army patient build » vu 2 fois, `weight("army", "build")` rendait 5 (tous rôles), `pmi("army", "build")` rendait rien (le rôle
`assoc` seul, jamais écrit). **Supprime-les toutes de ton `lib.rs`**, avec `accumulate_role`, `replace_role`, `weight_role`, `pmi_role`,
`links_role` : elles sont remplacées par les fonctions ci-dessous. `to_text`, `save`, `load` restent.

**`accumulate` garde son nom, pas sa signature.** L'ancienne écrivait dans le rôle `assoc` sans le dire, et `accumulate_role` était la vraie
fonction. Il n'en reste qu'une : `accumulate(source, rôle, cible, n)`, par ids, le rôle en argument. La co-occurrence de l'étape 1 s'écrit
`accumulate(math, ASSOC, science, 2)` : le rôle est visible dans l'appel. (Le `link` de `Memory`, qui prend en plus la famille, est la couche du
dessous ; `accumulate` l'appelle avec `PROFIL`.)

```rust
impl Takalaya {
    // ── écrire : par ids, le rôle toujours explicite ──
    pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError>;
    pub fn replace(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError>;
    pub fn sleep(&mut self);                                                                 // global_pmi_update(PROFIL)
    // ── lire : par ids ──
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count>;   // UN rôle
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count>;                      // tous rôles sommés
    pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI>;
    pub fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;                      // tri D19
    pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)>;                                        // tri D19
    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)>;
    pub fn notion_count(&self) -> usize;
    pub fn global_links_count(&self) -> usize;
    pub fn allocated(&self) -> u32;
    pub fn memory(&self) -> &Memory;
}
/// Le tri D19, hors de l'impl : compte décroissant, puis id croissant.
fn sorted_by_count(results: Vec<(NodeId, Count)>) -> Vec<(NodeId, Count)>;
```

**Les deux règles de la façade.** Une écriture prend des ids déjà résolus ; elle vérifie la règle des rôles fermés (`check_value`) puis délègue à
`Memory` en nommant la famille : **c'est la façade qui écrit `PROFIL`** (D54) dans `self.memory.link(source, PROFIL, rôle, cible, count)`. Une
lecture prend des ids et rend des ids ; un id inconnu rend rien ou une liste vide, jamais une panique.

**Quand utiliser `accumulate`, quand utiliser `event`** (D56). Un fait lu dans une phrase (« l'armée construit le barrage ») passe par `event` (pas 7) :
le composé est créé, et sa projection écrit elle-même `army →agent→ build` dans le profil. `accumulate` sert aux relations qui ne viennent pas d'une
phrase : la co-occurrence de deux mots dans une fenêtre (le rôle `ASSOC`), une entrée de dictionnaire. Appeler les deux pour la même phrase compterait
le fait deux fois.

Dans les exemples : `army` = 56, `build` = 57, `agent` = 58, `patient` = 59, `dam` = 60, après `accumulate(army, agent, build, 3)` et
`accumulate(army, patient, build, 2)`.

```rust
/// À quoi ça sert : ajouter `count` au lien `source →rôle→ cible` du profil. C'est la seule écriture du profil, et le
/// rôle est toujours un argument.
///
/// Exemple : `accumulate(army, agent, build, 3)` puis `accumulate(army, agent, build, 1)` : le compte vaut 4.
/// `accumulate(army, POLARITE, nn, 1)`, avec « nn » un mot du texte, est refusé par `NotInVocabulary("nn")`.
/// `accumulate(x, agent, x, 1)` est refusé par `Memory(Reflexive)`.
///
/// Ce qu'elle fait : `self.check_value(role_node_id, target_node_id)?` ; puis `self.memory.link(source_node_id, PROFIL,
/// role_node_id, target_node_id, count)?` ; rend `Ok(())`.
pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
    todo!()
}

/// À quoi ça sert : remplacer le compte d'un lien, au lieu de l'ajouter : une correction humaine.
///
/// Exemple : après les deux écritures, `replace(army, agent, build, 10)` : `weight(army, agent, build)` vaut 10, pas 13
/// ; `weight_all(army, build)` vaut 12.
///
/// Ce qu'elle fait : comme `accumulate`, avec `self.memory.set(…)` au lieu de `self.memory.link(…)`.
pub fn replace(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
    todo!()
}

// dans impl View
/// À quoi ça sert : le compte d'un lien pour un rôle précis.
///
/// Exemple : (army, agent, build) donne `Some(3)` ; (army, agent, dam) donne `None`.
///
/// Ce qu'elle fait : `self.memory.weight(source_node_id, PROFIL, role_node_id, target_node_id)`.
pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl View
/// À quoi ça sert : le compte d'un lien, tous rôles additionnés — le nom le dit.
///
/// Exemple : (army, build) donne `Some(5)` (3 en agent + 2 en patient) ; (army, dam) donne `None`.
///
/// Ce qu'elle fait : `self.memory.weight_all(source_node_id, PROFIL, target_node_id)`.
pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
    todo!()
}

/// À quoi ça sert : le PMI en cache du lien d'un rôle précis (rempli par `sleep`, ou à l'écriture à l'étape 10).
///
/// Exemple : (army, ASSOC, build) donne `None` : aucun lien `assoc` n'a été écrit ; après `sleep()`, (army, agent,
/// build) donne un nombre.
///
/// Ce qu'elle fait : `self.memory.pmi(source_node_id, PROFIL, role_node_id, target_node_id)`.
pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
    todo!()
}

/// À quoi ça sert : les cibles d'un rôle, avec leurs comptes, les plus fortes d'abord.
///
/// Exemple : (army, agent) donne `[(57, 3)]` ; (army, lieu) donne `[]`.
///
/// Ce qu'elle fait : `sorted_by_count(self.memory.links(source_node_id, PROFIL, role_node_id))`.
pub fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
    todo!()
}

// dans impl ArchivedView
/// À quoi ça sert : les cibles, tous rôles additionnés.
///
/// Exemple : army donne `[(57, 5)]`.
///
/// Ce qu'elle fait : `sorted_by_count(self.memory.links_all(source_node_id, PROFIL))`.
pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : le tri D19, écrit une fois pour `links` et `links_all`. À compte égal, on départage par id, pas par
/// nom : le tri par nom est de la présentation, il appartient à l'appelant.
///
/// Exemple : `[(57, 2), (60, 5), (58, 2)]` donne `[(60, 5), (57, 2), (58, 2)]`.
///
/// Ce qu'elle fait : `results.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)))` — compte
/// décroissant, puis id croissant ; rend `results`.
fn sorted_by_count(mut results: Vec<(NodeId, Count)>) -> Vec<(NodeId, Count)> {
    todo!()
}

/// À quoi ça sert : les nœuds dont le profil ressemble à celui de la source, avec leur score, les plus proches d'abord
/// (D21). Rend tous les candidats : la limite appartient à l'appelant (D20).
///
/// Exemple : avec `accumulate(math, ASSOC, science, 2)`, `(math, ASSOC, calcul, 3)`, `(physique, ASSOC, science, 4)`,
/// `(physique, ASSOC, calcul, 1)`, `closests(math)` donne `[(physique, 4/3 + 0,75)]`.
///
/// Ce qu'elle fait : `let mut results = self.memory.closests(source_node_id, &[PROFIL]);` puis trie par score
/// décroissant avec `total_cmp` (un `f32` n'a pas d'ordre total), puis par id croissant ; rend `results`.
pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
    todo!()
}

/// À quoi ça sert : le nombre de nœuds nommés, sans les 55 réservés. Un rôle créé au run (« agent ») compte.
///
/// Exemple : une base neuve donne 0 ; après l'exemple, 5 (army, build, dam, agent, patient).
///
/// Ce qu'elle fait : `self.symbols.notion_count() - RESERVED.len()`.
pub fn notion_count(&self) -> usize {
    todo!()
}

/// À quoi ça sert : le nombre d'arêtes du profil, dans toute la base.
///
/// Exemple : après l'exemple, 2 (agent et patient sont deux arêtes).
///
/// Ce qu'elle fait : `self.memory.global_links_count(PROFIL)`.
pub fn global_links_count(&self) -> usize {
    todo!()
}

// dans impl IdSpace
/// À quoi ça sert : le prochain id libre, pour les tests (« une partie invalide n'a pas consommé d'id »).
///
/// Exemple : une base neuve donne 56.
///
/// Ce qu'elle fait : `self.ids.allocated()`.
pub fn allocated(&self) -> u32 {
    todo!()
}

/// À quoi ça sert : les tests d'intégration lisent la couche du dessous.
///
/// Exemple : `t.memory().links_all(army, PROFIL)`.
///
/// Ce qu'elle fait : `&self.memory`.
pub fn memory(&self) -> &Memory {
    todo!()
}

/// À quoi ça sert : le « sommeil » de D38 : recalculer le PMI de toutes les arêtes du profil (T2.15 vérifie les quatre
/// valeurs du cours 09).
///
/// Exemple : après `sleep()`, `pmi(army, agent, build)` n'est plus `Some(0.0)`.
///
/// Ce qu'elle fait : `self.memory.global_pmi_update(PROFIL)`.
pub fn sleep(&mut self) {
    todo!()
}
```

**`to_text`** reste par chaînes, parce que c'est une sortie : la liste vient de `notions()` de `Symbols`, chaque nom affiché passe par `name`.

**Les tests jouent le rôle de Cortex.** `code/tests/common/mod.rs` définit un trait `Texte` implémenté pour `Takalaya` : `t.accumulate_s("army",
"agent", "build", 1)` résout les trois chaînes (`intern`, `role`, et pour une valeur de rôle fermé `vocabulary_id`), puis appelle `accumulate`.
`t.assoc_s(s, c, n)` est `accumulate_s(s, "assoc", c, n)`, le rôle écrit en toutes lettres. Ce module n'est pas dans `src/` : takalaya n'a pas d'API par
chaînes. Tu n'as rien à y écrire.

**L'état de `lib.rs` à la fin de ce pas.**

```rust
pub mod ids;  pub mod memory;  pub mod reserved;  pub mod symbols;

use ids::IdSpace;
use memory::{Memory, MemoryError};                                            // Skeleton : à partir du pas 5
pub use reserved::*;
use symbols::{SymbolError, Symbols};

#[derive(Debug, Error, PartialEq)]
pub enum TakalayaError { Symbol(#[from] SymbolError), Memory(#[from] MemoryError), Io(String), Corrupt(String), NotInVocabulary(String) }   // NotANumber : étape 4

#[derive(Archive, Serialize, Deserialize)]                                    // pas de Default : une base n'a pas de langue par défaut (D55)
pub struct Takalaya { ids: IdSpace, symbols: Symbols, memory: Memory, lang: LangId }

impl Takalaya {
    pub fn new(lang_name: &str) -> Takalaya                                   // pas 1.4 ; les 55 réservés : pas 4
    fn notion_in(…)                                                           // pas 1.4 (la ligne declare(NOTION) : pas 4)
    pub fn intern / id / role / vocabulary_id / name / text_lang ; fn role_name / check_value     // pas 3.4.4 (la déclaration `rôle` : pas 4)
    pub fn accumulate / replace / weight / weight_all / pmi / links / links_all / closests / notion_count / global_links_count / allocated / memory / sleep   // pas 3.4.5
    pub fn to_text / save / load                                              // étape 1, to_text adapté au pas 1.4
    fn declare / has_nature ; pub fn is / members / role_count               // pas 4
    pub fn compound / event / group / find / compound_count / is_compound / skeleton_of / head / parts / occurrences / is_top_level / render   // pas 7
    pub fn matching                                                           // pas 8
}
fn sorted_by_count(…)                                                         // pas 3.4.5
```

**`role` s'écrit en deux temps.** Au pas 3.4, `role` = `self.notion_in(VOCABULARY, name)` ; au pas 4, il gagne
`if !self.has_nature(node_id, ROLE) { self.declare(node_id, ROLE)?; }`.

**Vert quand :** **`cargo test --test takalaya` → 20/20** (les tests passent par `common::Texte`), `cargo test --lib` (10 tests de `symbols.rs` ;
tes tests de memory : une aide `base(count: NodeId) -> Memory` qui `touch` `1..=count` ; rôle `ASSOC` ; `NENode` sur un id inconnu ; le miroir lu
dans `in`), et :

```rust
    #[test]
    fn accumulate_adds_up_and_roles_are_slices() {
        let mut memory = base(40);                     // base() : Memory::new(LAYOUT) où LAYOUT est une const DU TEST, et touch(1..=40)
        memory.link(35, PROFIL, 31, 34, 1).unwrap();   // PROFIL : `const PROFIL: u8 = 1;` en tête du fichier de tests — le test décide
        memory.link(35, PROFIL, 32, 34, 2).unwrap();
        assert_eq!(memory.weight(35, PROFIL, 31, 34), Some(1));
        assert_eq!(memory.weight_all(35, PROFIL, 34), Some(3));
        assert_eq!(memory.weight(34, PROFIL, 31, 35), None);   // dirigé
        assert_eq!(memory.links(35, PROFIL, 31), vec![(34, 1)]);
        assert_eq!(memory.global_links_count(PROFIL), 2);
    }
```

---

## Pas 4 — `lib.rs` : la nature, et les réservés par construction

**Il n'y a pas de `nature.rs` dans `memory/`** (D54). Une nature est une arête (NATURE, est, nature) comme une autre pour `Memory` ; ce qu'elle *veut dire*, et la règle
« un composé est un événement si sa tête est un verbe », sont des décisions de Cortex : elles vivent dans la façade, en deux fonctions privées.

```rust
impl Takalaya {
    /// « node_id est un nature_node_id » — monotone : rien ne retire une nature.
    fn declare(&mut self, node_id: NodeId, nature_node_id: NodeId) -> Result<(), MemoryError>;    // memory.link(node_id, NATURE, EST, nature_node_id, 1)
    /// Directement par l'arête ; pour un composé, DÉDUIT de sa tête (D52.3).
    fn has_nature(&self, node_id: NodeId, nature_node_id: NodeId) -> bool;
}
```

**Ce que chaque fonction réalise.** Une nature est une notion réservée (`verbe` est l'id 33, `rôle` l'id 28). « build est un verbe » est l'arête (2, est, 33) dans la table sortante
de build ; son miroir, (2, est, build) dans la table entrante de 33, fait que la table entrante de `verbe` est la liste de tous les verbes.

```rust
/// À quoi ça sert : poser une nature. Monotone : rien ne la retire ; la redéclarer fait monter un compte dont on ne se
/// sert pas.
///
/// Exemple : (build, VERBE). Attention : (21, 21), c'est-à-dire déclarer `réservé` comme `réservé`, est refusé réflexif
/// ; c'est le piège de `new()`.
///
/// Ce qu'elle fait : `self.memory.link(node_id, NATURE, EST, nature_node_id, 1)`.
fn declare(&mut self, node_id: NodeId, nature_node_id: NodeId) -> Result<(), MemoryError> {
    todo!()
}

/// À quoi ça sert : « ce nœud est-il un … ? ». Directement par l'arête pour une notion ; pour un composé, déduit de sa
/// tête (D52.3) : un composé n'a jamais d'arête NATURE.
///
/// Exemple : (build, VERBE) est vrai ; (63, EVENEMENT) est vrai parce que la tête de 63 est build et que build est un
/// verbe ; (63, COMPOSE) est vrai parce que 63 a une tête ; (army, EVENEMENT) est faux.
///
/// Ce qu'elle fait : si `self.memory.has(node_id, NATURE, EST, nature_node_id)`, vrai. Sinon la nature demandée se
/// traduit en la nature que la tête doit avoir : `événement` demande `verbe`, `groupe` demande `nom`, `quantité`
/// demande `unité`, `composé` n'exige rien ; toute autre nature n'est pas déductible, faux. Puis
/// `self.memory.head(node_id)` : pas de tête, faux ; une tête, vrai si la nature demandée est `composé`, sinon
/// `has_nature(tête, nature traduite)` (récursif).
fn has_nature(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
    todo!()
}
```

Façade :

```rust
/// Les 55 réservés, internés EN PREMIER par new() : ids 1..=55 par construction.
pub const RESERVED: [&str; 55] = [
    "kind", "assoc", "is_a", "est", "dénote", "de", "traduit", "≈", "instance", "exception",
    "polarité", "modalité", "temps", "aspect", "quant", "valeur", "cmp", "contexte", "tête", "attribut",
    "réservé", "notion", "composé", "événement", "groupe", "quantité", "nombre", "rôle", "individu",
    "schéma", "motif", "langue", "verbe", "nom", "unité",
    "non", "possible", "obligatoire", "souhaitable", "passé", "futur", "en_cours", "tous", "certains", "aucun", "la_plupart",
    "=", ">", "<", "~", ">=", "<=",
    "supérieur", "inférieur", "axe",
];

impl Takalaya {
    pub fn new(lang_name: &str) -> Takalaya;   // les deux tables (pas 3.4) ; puis pour chaque nom de RESERVED : ids.next() ; memory.touch ;
                                               // symbols.bind(VOCABULARY, name, id) ; puis pour id in 1..=55 : declare(id, RESERVE) sauf
                                               // id == RESERVE (réflexif !) ; declare(id, ROLE) si is_reserved_role(id)
    pub fn is(&self, node_id: NodeId, nature_node_id: NodeId) -> bool;   // = has_nature
    pub fn members(&self, nature_node_id: NodeId) -> Vec<NodeId>;        // triés par id
    pub fn role_count(&self) -> usize;
}
```

**Ce que chaque fonction de la façade réalise :**

```rust
/// À quoi ça sert : la base neuve, avec ses 55 réservés aux ids 1 à 55 par construction. C'est l'ordre du tableau
/// `RESERVED` qui fixe les ids ; les constantes de `src/reserved.rs` doivent lui correspondre exactement.
///
/// Ce qu'elle fait : ce qu'elle faisait au pas 3.4 — les deux tables, `Memory::new(LAYOUT)` (D54), `lang` — puis, pour
/// chaque nom du tableau, dans l'ordre : demande un id à l'`IdSpace`, le fait exister dans `Memory` par `touch`, le
/// relie au nom dans `Symbols` par `bind` dans la table `VOCABULARY` (D55 : jamais dans la langue des textes). Puis,
/// une fois que tous existent (une déclaration exige que la cible existe), pour chaque id de 1 à 55 : le déclare
/// `réservé`, sauf `réservé` lui-même (ce serait réflexif) ; et s'il est un rôle réservé (`is_reserved_role`), le
/// déclare `rôle`.
pub fn new(lang_name: &str) -> Takalaya {
    todo!()
}

/// À quoi ça sert : « ce nœud est-il un … ? », par ids (D56). La nature est une constante (`VERBE`, `ROLE`) ou se
/// résout par `vocabulary_id("verbe")`.
///
/// Exemple : `is(build, VERBE)` vrai ; `is(63, EVENEMENT)` vrai (déduit de la tête) ; `is(1, ROLE)` vrai.
///
/// Ce qu'elle fait : `has_nature(node_id, nature_node_id)`.
pub fn is(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
    todo!()
}

/// À quoi ça sert : « tous les … ».
///
/// Exemple : `members(VERBE)` donne [57, 63] ; `members(ROLE)` donne les 23 rôles réservés et les rôles créés depuis («
/// agent »).
///
/// Ce qu'elle fait : `self.memory.sources(nature_node_id, NATURE, EST)`, trié par id (`sort`).
pub fn members(&self, nature_node_id: NodeId) -> Vec<NodeId> {
    todo!()
}

/// À quoi ça sert : le nombre de rôles connus (T2.6).
///
/// Exemple : une base neuve donne 23 (les rôles réservés) ; après `role("agent")`, 24.
///
/// Ce qu'elle fait : `self.memory.sources(ROLE, NATURE, EST).len()`.
pub fn role_count(&self) -> usize {
    todo!()
}
```

Et `notion_in` gagne sa dernière ligne : `self.declare(node_id, NOTION)?;` ; `role` :
`if !self.has_nature(node_id, ROLE) { self.declare(node_id, ROLE)?; }`. **Deux pièges** : le
rôle de quantité s'appelle `valeur` (la chaîne "nombre" est la nature) ; `réservé` ne peut pas
se déclarer lui-même (`declare(21, 21)` = réflexif) — on le saute.

**Vert quand :** `cargo test --test roles` → **10/10** : T2.1 (`vocabulary_id("kind") == Some(1)` …
`vocabulary_id("axe") == Some(55)` ; `is(kind, ROLE)` ; `id("kind") == None` : un nom du
vocabulaire n'est pas un mot ; `notion_count() == 0` ; `global_links_count() == 0`), T2.2–T2.4,
T2.5 (`closests` par rôle : `renard` à 1,2, pas `souris`), T2.6 (`role_count() == 23 + 1`),
T2.7 (les erreurs des couches ; `save`/`load` ; `IdSpace` restauré ; **D37** : le refus réflexif
laisse `x` interné), **T2.8** (D55, par ids : le mot « temps » ≠ le rôle `TEMPS` ; `role("temps")`
rend 13 ; `accumulate(pingouin, POLARITE, NON, 1)` passe, `accumulate(pingouin, POLARITE, nn, 1)` est refusé
par `NotInVocabulary` ; `text_lang()` survit à `save`/`load` ; `new("en")` a le même vocabulaire aux
mêmes ids), **T2.9** (`new("vocabulaire")` s'arrête), **T2.10** (D56 : `weight` lit un rôle,
`weight_all` les somme, `pmi(army, ASSOC, build)` rend rien, `id("agent")` rend rien, un `event`
nourrit le profil par la projection).

---

## Pas 5 — `memory/compound.rs` : le squelette est une tranche ; l'empreinte

```rust
use super::*;
use std::hash::{Hash, Hasher};

/// La tranche « structure » sortante d'un composé, triée — (kind, tête) comprise. Quelle famille et quel rôle : ceux du `Layout` (D54).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton(pub Vec<Key>);

impl Skeleton {
    pub fn canonical(layout: &Layout, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Skeleton {      // parts = (rôle, partie)
        let mut keys: Vec<Key> = parts.iter().map(|&(role_node_id, part_node_id)| Key::new(layout.structure, role_node_id, part_node_id)).collect();
        keys.push(Key::new(layout.structure, layout.kind, head_node_id));
        keys.sort_unstable();                          // les doublons RESTENT (« chat et chien » = deux (agent, ·))
        Skeleton(keys)
    }
    pub fn fingerprint(&self) -> u64;                  // un FxHasher sur les clés triées — VÉRIFIÉ ensuite (D52.5)
    pub fn head(&self, layout: &Layout) -> Option<NodeId>;              // la clé de famrole == Key::famrole(layout.structure, layout.kind)
    pub fn parts(&self, layout: &Layout) -> Vec<(NodeId, NodeId)>;      // les autres clés, en (rôle, partie)
}

impl Memory {
    fn kind_famrole(&self) -> u32;                                                 // Key::famrole(self.layout.structure, self.layout.kind) — la clé de tête
    pub fn head(&self, node_id: NodeId) -> Option<NodeId>;                       // la première entrée de out.slice(kind_famrole)
    pub fn is_compound(&self, node_id: NodeId) -> bool;                          // head(node_id).is_some()
    pub fn compound_count(&self, node_id: NodeId) -> Option<Count>;              // le compte de l'arête kind (D52.4)
    pub fn parts(&self, node_id: NodeId) -> Vec<(NodeId, NodeId)>;              // (rôle, partie), sans kind, dans l'ordre trié
    pub fn skeleton_of(&self, node_id: NodeId) -> Option<Skeleton>;
    pub fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;   // sources(part, layout.structure, rôle) : les composés qui me contiennent
    pub fn is_top_level(&self, node_id: NodeId) -> bool;                         // composé ET in.family(layout.structure) vide
    fn skeleton_matches(&self, node_id: NodeId, skeleton: &Skeleton) -> bool;    // out.family(layout.structure) == skeleton.0, clé à clé
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId>;                   // skeletons[fp], puis collisions[fp] ; chacun VÉRIFIÉ
}
```

**Ce que chaque fonction réalise.** Tout ce fichier lit `self.layout` : `structure` (la famille du squelette), `kind` (le rôle de tête), `projection` (la famille où
la projection écrit). Aucune constante. L'exemple : le composé 63, `build{agent: army, patient: dam}` de « L'objet en mémoire », dans une base de disposition `LAYOUT`.
Sa table sortante contient trois arêtes de la famille 0 :
(kind, build) compte 1, (agent, army) compte 1, (patient, dam) compte 1.

```rust
// dans impl Skeleton
/// À quoi ça sert : la forme unique d'une structure, quel que soit l'ordre dans lequel on a donné les parties. C'est
/// elle qu'on empreint et qu'on compare. Le corps ci-dessus.
///
/// Exemple : (&LAYOUT, build, [(patient, dam), (agent, army)]) et (&LAYOUT, build, [(agent, army), (patient, dam)])
/// donnent le même `Skeleton`.
pub fn canonical(layout: &Layout, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Skeleton {
    todo!()
}

// dans impl Skeleton
/// À quoi ça sert : un résumé sur 64 bits du squelette, la clé de la table `skeletons`. Deux squelettes égaux ont la
/// même empreinte ; l'inverse n'est pas garanti (deux squelettes différents peuvent en avoir une commune, c'est rare),
/// d'où la vérification dans `find`.
///
/// Ce qu'elle fait : crée un `FxHasher` ; pour chaque clé, dans l'ordre trié, y verse `famrole` puis `node` ; rend le
/// condensé.
pub fn fingerprint(&self) -> u64 {
    todo!()
}

// dans impl Skeleton
/// Ce qu'elle fait : cherche dans les clés celle dont le `famrole` est (layout.structure, layout.kind) et rend son
/// nœud. `Skeleton::parts` rend les autres.
pub fn head(&self, layout: &Layout) -> Option<NodeId> {
    todo!()
}

/// À quoi ça sert : « de quoi ce composé est-il une instance ? », et le test « est-ce un composé ? ».
///
/// Exemple : 63 donne build ; army donne rien.
///
/// Ce qu'elle fait : prend la table sortante ; prend la tranche `kind_famrole()` ; rend le nœud de sa première arête,
/// s'il y en a une.
pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

/// Ce qu'elle fait : vrai si `head` rend quelque chose.
pub fn is_compound(&self, node_id: NodeId) -> bool {
    todo!()
}

// dans impl ArchivedView
/// À quoi ça sert : « combien de fois cette phrase a-t-elle été lue ? » Le compte vit sur l'arête `kind` (D52.4).
///
/// Exemple : après `bump(63, 2)`, 3.
///
/// Ce qu'elle fait : la même tranche que `head`, en rendant le compte de la première arête.
pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
    todo!()
}

/// À quoi ça sert : les participants, sans la tête, dans l'ordre des rôles.
///
/// Exemple : 63 donne (agent, army), (patient, dam).
///
/// Ce qu'elle fait : parcourt la famille `layout.structure` de la table sortante ; saute l'arête dont le rôle est
/// `layout.kind` ; rend les autres sous la forme (rôle, nœud). Liste vide si le nœud n'existe pas.
pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
    todo!()
}

/// À quoi ça sert : relire le squelette d'un composé existant ; la consolidation, la fusion des alias et la Snapshot le
/// retraduisent.
///
/// Ce qu'elle fait : copie toutes les clés de la famille `layout.structure` de la table sortante ; rend rien si la
/// liste est vide, sinon un `Skeleton` de ces clés (déjà triées).
pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « dans quels composés ce nœud est-il partie, à ce rôle ? » : la tranche structure de la table
/// entrante. C'est la base de `matching`, `top_level`, `schemas`.
///
/// Exemple : (army, agent) donne 63 ; (build, kind) donne tous les événements dont la tête est build.
///
/// Ce qu'elle fait : `self.sources(part_node_id, self.layout.structure, role_node_id)` (la lecture entrante générique
/// de `reads.rs`).
pub fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
    todo!()
}

/// À quoi ça sert : « ce composé n'est-il contenu par personne ? » (étape 3 : une proposition enchâssée n'est pas un
/// fait).
///
/// Exemple : 63 donne vrai.
///
/// Ce qu'elle fait : vrai si c'est un composé et que la famille `layout.structure` de sa table entrante est vide.
pub fn is_top_level(&self, compound_node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la vérification après l'empreinte : le composé trouvé a-t-il exactement ce squelette ?
///
/// Ce qu'elle fait : compare, clé à clé, la famille `layout.structure` de la table sortante du composé avec les clés du
/// squelette ; les deux sont triées, la comparaison est un simple `eq` d'itérateurs. Faux si le nœud n'existe pas.
fn skeleton_matches(&self, compound_node_id: NodeId, skeleton: &Skeleton) -> bool {
    todo!()
}

// dans impl View
/// À quoi ça sert : « ce composé existe-t-il déjà ? », le hash-consing.
///
/// Exemple : le squelette de build avec dam en patient et army en agent donne 63.
///
/// Ce qu'elle fait : calcule l'empreinte ; regarde dans `skeletons` ; si un id y est et que `skeleton_matches` le
/// confirme, le rend ; sinon regarde la liste de `collisions` pour cette empreinte et rend le premier id qui passe
/// `skeleton_matches` ; sinon rien.
pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
    todo!()
}
```

**Piège :** trier **avant** d'empreindre ; comparer **après** — `kind = 1` est le plus petit
rôle : l'arête de tête est toujours **la première** de la plage.

**Vert quand :**

```rust
    #[test]
    fn skeleton_is_order_independent() {
        let skeleton_a = Skeleton::canonical(&LAYOUT, 34, &[(32, 36), (31, 35)]);   // LAYOUT : la const du fichier de tests
        let skeleton_b = Skeleton::canonical(&LAYOUT, 34, &[(31, 35), (32, 36)]);
        assert_eq!(skeleton_a, skeleton_b);
        assert_eq!(skeleton_a.fingerprint(), skeleton_b.fingerprint());
        assert_ne!(skeleton_a.fingerprint(), Skeleton::canonical(&LAYOUT, 34, &[(31, 36), (32, 35)]).fingerprint());
        assert_eq!(skeleton_a.0[0], Key::new(STRUCTURE, KIND, 34));
        assert_eq!(skeleton_a.head(&LAYOUT), Some(34));
    }
```

---

## Pas 6 — `memory/compound.rs` : `insert_compound`, `bump`, la projection (D44)

```rust
impl Memory {
    /// Pose un composé NEUF : la structure (le compte sur kind, 1 sur les parties), l'empreinte, la projection.
    pub fn insert_compound(&mut self, compound_node_id: NodeId, skeleton: Skeleton, count: Count) -> Result<(), MemoryError>;
    /// Une occurrence de plus : +count sur kind (deux écritures), puis la projection.
    pub fn bump(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
    /// Chaque partie, et chaque tête de sa chaîne, reçoit `x →rôle→ tête` dans le profil.
    fn project(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
}
```

```rust
// dans impl Memory
///   1. `let head_node_id = skeleton.head(&self.layout).ok_or(MemoryError::NENode)?;` Vérifier avant d'écrire :
///      `compound_node_id` existe ; chaque `key.node` et chaque `key.role()` existent (`NENode`) ; `compound_node_id` n'a
///      aucune arête sortante (sinon `AlreadyCompound`).
///   2. `self.link(compound_node_id, self.layout.structure, self.layout.kind, head_node_id, count)?` — le compte vit
///      ici ; puis, pour chaque `key` de `skeleton.0` avec `key.role() != self.layout.kind` :
///      `self.link(compound_node_id, self.layout.structure, key.role(), key.node, 1)?`. Les miroirs sont les occurrences.
///   3. Nature : rien (D52.3).
///   4. `let fingerprint = skeleton.fingerprint();` — `skeletons.insert(fingerprint, compound_node_id)` si libre,
///      sinon `collisions.entry(fingerprint).or_default().push(compound_node_id)`.
///   5. `self.project(compound_node_id, count)`.
pub fn insert_compound(&mut self, compound_node_id: NodeId, skeleton: Skeleton, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : une occurrence de plus d'un composé déjà connu.
///
/// Ce qu'elle fait : prend la tête (refus `NENode` si ce n'est pas un composé) ; ajoute `count` à l'arête
/// (layout.structure, layout.kind, tête) par `link`, ce qui augmente le compte du composé (D52.4) et son miroir dans la
/// table entrante de la tête ; puis appelle `project`.
pub fn bump(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : écrire dans le profil ce que le composé apprend sur ses parties : « army a été agent de build ». Et
/// pas seulement sur la partie : sur toute sa chaîne de têtes. Si la partie est le groupe `army{attribut:
/// united_states}`, alors le groupe et `army` reçoivent l'arête.
///
/// Ce qu'elle fait : prend la tête ; pour chaque (rôle, partie) de `parts` : part de la partie ; en boucle, si le nœud
/// courant n'est pas la tête, écrit `link(courant, self.layout.projection, rôle, tête, count)` ; puis remonte : si le
/// nœud courant a lui-même une tête (c'est un composé), le nœud courant devient cette tête et on recommence ; sinon la
/// boucle s'arrête.
///
/// Piège : la projection cible la tête du composé, pas le composé : `army →agent→ build`, jamais `army →agent→ 63`.
fn project(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}
```

**Vert quand :**

```rust
    #[test]
    fn compound_projects_on_head_chain() {
        let mut memory = base(41);   // 31=agent 32=patient 33=attribut 34=build 35=army 36=dam 37=united_states
        memory.insert_compound(40, Skeleton::canonical(&LAYOUT, 35, &[(33, 37)]), 1).unwrap();           // army{attribut: united_states}
        memory.insert_compound(41, Skeleton::canonical(&LAYOUT, 34, &[(31, 40), (32, 36)]), 1).unwrap();  // build{agent: g, patient: dam}
        assert_eq!(memory.weight(40, PROFIL, 31, 34), Some(1));    // le groupe est agent de build (la projection écrit dans layout.projection = PROFIL)
        assert_eq!(memory.weight(35, PROFIL, 31, 34), Some(1));    // ET army, sa tête
        assert_eq!(memory.weight(37, PROFIL, 31, 34), None);       // pas le modificateur
        assert!(memory.occurrences(36, 32).contains(&41));
        assert!(memory.is_compound(41) && memory.head(41) == Some(34));   // la nature (événement ↔ tête verbe) se teste côté façade : roles.rs, compounds.rs
        assert_eq!(memory.compound_count(41), Some(1));
        assert_eq!(memory.find(&Skeleton::canonical(&LAYOUT, 34, &[(32, 36), (31, 40)])), Some(41));
        memory.bump(41, 2).unwrap();
        assert_eq!(memory.compound_count(41), Some(3));
        assert_eq!(memory.weight(35, PROFIL, 31, 34), Some(3));    // la projection suit
        assert!(memory.is_top_level(41) && !memory.is_top_level(40));
    }
```

`cargo test --lib` → 15 passés ; `cargo test --test takalaya` 20/20.

---

## Pas 7 — `lib.rs` : `compound`, `event`, `group`, et les lectures du composé — par ids (D56)

```rust
impl Takalaya {
    /// Le composé `tête{rôle: partie, …}` : rend (id, créé). Une partie invalide ne consomme pas d'id.
    pub fn compound(&mut self, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError>;   // parts = (rôle, partie)
    pub fn event(&mut self, verb_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError>;   // la tête est déclarée VERBE
    pub fn group(&mut self, noun_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError>;   // la tête est déclarée NOM
    fn head_of_nature(&mut self, head_node_id: NodeId, nature_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError>;

    pub fn find(&self, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Option<NodeId>;   // sans créer
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count>;
    pub fn is_compound(&self, node_id: NodeId) -> bool;
    pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton>;
    pub fn is_top_level(&self, compound_node_id: NodeId) -> bool;
    pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId>;
    pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)>;             // (rôle, partie), hors tête
    pub fn occurrences(&self, node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;    // les composés où ce nœud tient ce rôle
    /// Une notion → son nom ; un composé → `tête{rôle: rendu, …}`, récursif.
    pub fn render(&self, node_id: NodeId) -> String;
}
```

**Ce que chaque fonction réalise.** Exemple : `build` = 57 (verbe), `army` = 56, `dam` = 60, `agent` = 58, `patient` = 59 ; « l'armée construit
le barrage » est `event(build, &[(agent, army), (patient, dam)])`, l'id 63.

```rust
/// À quoi ça sert : le tampon d'unification pour un composé : la version de `notion_in` où la clé n'est pas une chaîne
/// mais un squelette.
///
/// Exemple : (57, [(58, 56), (59, 60)], 1) rend (63, vrai) ; le même appel rend (63, faux) et le compte du composé
/// passe à 2.
///
/// Ce qu'elle fait : `check_value` sur chaque (rôle, partie) — une partie de rôle fermé hors vocabulaire est refusée
/// avant tout ; construit le squelette canonique (`Skeleton::canonical(&LAYOUT, head_node_id, parts)`). Le cherche par
/// `find` de `Memory` : s'il existe, `bump` de `count` dessus et rend (id, faux). Sinon, avant d'allouer un id, vérifie
/// que chaque nœud et chaque rôle du squelette existent (sinon `NENode`, et aucun id n'a été consommé : T3.5). Puis
/// demande un id à l'`IdSpace`, le fait exister par `touch`, appelle `insert_compound`, et rend (id, vrai).
pub fn compound(&mut self, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
    todo!()
}

/// À quoi ça sert : le corps commun de `event`, `group` et `quantity` (étape 4) : poser la nature sur la tête (D52.3),
/// puis créer le composé.
///
/// Ce qu'elle fait : si la tête n'existe pas, `NENode` ; si elle n'a pas encore la nature (`has_nature`), la déclare
/// (`declare`) ; appelle `compound` avec un compte de 1 et rend l'id seul.
fn head_of_nature(&mut self, head_node_id: NodeId, nature_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : une phrase.
///
/// Exemple : rend 63 ; `build` devient un verbe, donc 63 est un événement.
///
/// Ce qu'elle fait : `head_of_nature(verbe, VERBE, parts)`. Une partie peut être un composé (« Chrystelle voit que [le
/// chat court] », étape 3) : c'est un id comme un autre.
pub fn event(&mut self, verb_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : un groupe nominal.
///
/// Exemple : (mouse, [(ATTRIBUT, blue)]).
///
/// Ce qu'elle fait : `head_of_nature(nom, NOM, parts)`.
pub fn group(&mut self, noun_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : chercher sans créer.
///
/// Exemple : (57, [(58, 56), (59, 60)]) rend 63 ; (57, [(58, 61)]) rend rien.
///
/// Ce qu'elle fait : `find` de `Memory` sur le squelette canonique.
pub fn find(&self, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Option<NodeId> {
    todo!()
}
```
Sept lectures déléguées à `Memory`, même nom, mêmes arguments (elles lisent `layout`, la façade n'a rien à passer) :

```rust
// dans impl ArchivedView
/// À quoi ça sert : combien de fois ce composé a été lu.
///
/// Exemple : 63 donne `Some(1)`, puis `Some(2)` après le même `event` ; 56 (army) donne `None`.
///
/// Ce qu'elle fait : `self.memory.compound_count(…)`.
pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
    todo!()
}

/// À quoi ça sert : distinguer un composé d'une notion.
///
/// Exemple : 63 vrai ; 56 faux.
///
/// Ce qu'elle fait : `self.memory.is_compound(node_id)`.
pub fn is_compound(&self, node_id: NodeId) -> bool {
    todo!()
}

/// À quoi ça sert : le squelette d'un composé (tête et parties triées), pour le comparer ou le reconstruire.
///
/// Exemple : 63 donne le squelette de `build{agent: army, patient: dam}`.
///
/// Ce qu'elle fait : `self.memory.skeleton_of(compound_node_id)`.
pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton> {
    todo!()
}

/// À quoi ça sert : un fait de premier plan, partie d'aucun autre composé (étape 3).
///
/// Exemple : 63 vrai.
///
/// Ce qu'elle fait : `self.memory.is_top_level(compound_node_id)`.
pub fn is_top_level(&self, compound_node_id: NodeId) -> bool {
    todo!()
}

/// À quoi ça sert : la tête d'un composé.
///
/// Exemple : 63 donne `Some(57)` ; 56 donne `None`.
///
/// Ce qu'elle fait : `self.memory.head(compound_node_id)`.
pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

/// À quoi ça sert : les (rôle, partie), hors tête, par id de rôle.
///
/// Exemple : 63 donne `[(58, 56), (59, 60)]`.
///
/// Ce qu'elle fait : `self.memory.parts(compound_node_id)`.
pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
    todo!()
}

/// À quoi ça sert : les composés où ce nœud tient ce rôle.
///
/// Exemple : (army, agent) donne `[63]` ; (dam, agent) donne `[]`.
///
/// Ce qu'elle fait : `self.memory.occurrences(node_id, role_node_id)`.
pub fn occurrences(&self, node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
    todo!()
}

/// À quoi ça sert : la forme lisible d'un id : un nom, ou `tête{rôle: partie, …}`, récursivement.
///
/// Exemple : 63 donne « build{agent: army, patient: dam} » ; 56 donne « army » ; un id sans nom ni tête donne « #63 ».
///
/// Ce qu'elle fait : si le nœud a un `name`, le rend. Sinon prend sa tête : s'il n'y en a pas, rend « # » suivi de
/// l'id. Sinon, pour chaque (rôle, partie) de `parts`, fabrique « nom du rôle: rendu de la partie » (`role_name`, puis
/// un appel récursif) ; rend le rendu de la tête, suivi de ces morceaux entre accolades, séparés par des virgules.
pub fn render(&self, node_id: NodeId) -> String {
    todo!()
}
```

`to_text` : les notions nommées **hors réservés**, triées par nom ; sous chacune, ses arêtes
PROFIL — `  cible n` pour `assoc` (le format de l'étape 1, **T1.12 reste vert**), `  --rôle-->
cible n` pour les autres ; puis les composés, par id : `#63 = build{agent: army, lieu: valley,
patient: dam} 1`.

**Vert quand :** `cargo test --test compounds t2_08` … `t2_16` (T2.8 même id, `créé` vrai/faux,
compte 2, projection à 2 ; T2.9 trois distinctions ; T2.10 `find`, une partie vide → `Err`
sans rien créer, le rendu ; T2.11 `to_text` et **`notion_count() == 7`** ; T2.12 persistance ;
T2.13 projection groupe **et** tête ; T2.14 ; T2.15 `sleep()` = `global_pmi_update` ; T2.16).

---

## Pas 8 — `memory/compound.rs` + `lib.rs` : `matching`, la subsomption (D47)

```rust
impl Memory {
    /// Intersection des tranches `in` des contraintes (famille, rôle, nœud) — et des groupes de tête de chaque nœud ;
    /// `forbidden` = des (rôle, nœud) que la structure du candidat ne doit PAS contenir.
    pub fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>;
}
impl Takalaya {
    pub fn matching(&self, head_node_id: Option<NodeId>, parts: &[(NodeId, NodeId)], forbidden: &[(NodeId, NodeId)], natures: &[NodeId]) -> Vec<NodeId>;
}
```

1. Pour chaque contrainte `(family, role_node_id, part_node_id)` : `sources(part_node_id, family, role_node_id)` en `Vec<NodeId>` ; si `family ==
   self.layout.structure`, **y ajouter** la même tranche de chaque `group_node_id` de `occurrences(part_node_id,
   self.layout.kind)` ; trier, dédoublonner.
2. Trier les ensembles par taille ; partir du plus petit ; garder les ids présents dans tous les
   autres (`binary_search`).
3. Filtrer par `forbidden` : aucune (rôle, nœud) interdite dans la structure du candidat (`has_part`).
4. Rendre les ids (la façade trie par `compound_count` décroissant). Façade, par ids (D56) : la tête →
   `(STRUCTURE, KIND, head_node_id)` ; chaque (rôle, partie) → `(STRUCTURE, rôle, partie)` ; chaque nature →
   `(NATURE, EST, nature_node_id)` ; `forbidden` passe tel quel à `Memory`. La résolution des chaînes est
   faite avant, par l'appelant. Les contraintes portent la famille en clair : `matching` est générique, c'est la façade qui
   dit « structure » et « nature » (D54) ; seule l'extension aux groupes de tête (point 1) lit `self.layout.structure` et `self.layout.kind`.

**Piège :** une nature seule (`natures = [EVENEMENT]`, sans tête) ne rend **rien** : la nature
d'un composé n'est pas une arête (D52.3).

**Vert quand :** `t2_17`, `t2_18` (« army » trouve l'événement dont l'agent est le groupe), et en
release `t2_19`.

---

## Pas 9 — La persistance et la performance

`save`/`load` ne changent pas (D18 bis) ; les derives posés aux pas 1 et 2 suffisent ; `IdSpace`
est restauré (T2.7), `skeletons` aussi (T2.12). Pour mémoire, **`save`** sérialise tout le `Takalaya` en octets avec rkyv (une erreur devient `Corrupt`) et les écrit dans le
fichier (une erreur devient `Io`). **`load`** lit le fichier en octets, les recopie dans un tampon aligné sur 16 octets (rkyv l'exige ; un `Vec<u8>` ordinaire ne le garantit pas),
puis désérialise un `Takalaya` depuis ce tampon (une erreur devient `Corrupt`). Le champ `lang` est sauvé comme les autres : `load` rend une base
qui attend toujours la même langue de textes (T2.8). `Takalaya` n'a **pas** d'`impl Default` (D55) : une valeur par défaut choisirait une langue en
silence, c'est exactement ce que D55 retire.

**Vert quand :** `cargo test` complet — `--lib` 16, `takalaya` 20, `roles` 10, `compounds` 11 —
puis en release les 4 perfs de l'étape 1 et T2.19. **L'étape 2 est finie.**

---

## Fin d'étape

- [ ] `takalaya` 20/20 + 4 perfs · `roles` 10/10 · `compounds` 11/11 + T2.19 · `--lib` 16 · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : D42, D44, D47, D48, D51, D52, D54, D55, D56 marqués « codés »
- [ ] **`git add -A && git commit && git push` — deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Dans `Memory` (entiers) | Dans `Takalaya` (résoudre, puis ids) |
|---|---|---|
| **3** | `depth`, `detours`, `has_part`, `part` (compound.rs) | `top_level(verb_node_id)` |
| **4** | des natures réservées de plus ; `columns.rs` (numbers, seen, provenance, surface, traits) | `number`, `quantity` |
| **5** | `walk.rs` lit `matching`, les tranches, `closests(node_id, families)` | la trace |
| **7** | rien | `intern_in(lang, text)` : d'autres langues que celle des textes, après les tables 0 et 1 ; `langs` s'allonge |
| **8** | `NodeStore::Sparse` pour un calque ; `Adj::freeze` ; la nuit écrit `DERIVE` | `resolve` |

**Le vocabulaire de l'étape** : *arête* = `(famille ‖ rôle, cible) → {count, pmi}` ; *famille* =
un régime d'écriture, une plage ; *tranche* = une plage `(famille, rôle)` ; *profil* = PROFIL
(l'héritage de l'étape 1) ; *structure* = STRUCTURE (le squelette) ; *nature* = déclaré, déduit
pour un composé ; *dérivé* = la nuit ; *projection* = l'écriture automatique du profil depuis la
structure, sur la chaîne des têtes ; *tampon d'unification* = `notion_in` + `IdSpace`.

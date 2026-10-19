# ÉTAPE 2 — Une arête, deux tables, des tranches : le profil par rôle, le composé, la nature

> **Réécrite le 6 septembre 2026** : chaque signature est **complète** (types des paramètres
> et du retour), et les noms suivent **ta convention de `memory.rs`** — `source_node_id`,
> `target_node_id`, `role_node_id`, `previous_count`, `label_id`, `lang_id` : un nom dit ce
> qu'est la chose. Tout a été compilé et testé sur l'implémentation de référence
> (`cours/reference/`, 118 tests). D51, D52 ; résumé validé : `../resume-in-out-bounds.md`.
> C'est **la** refonte de la roadmap — la seule. **D54 (23 septembre)** : `memory/` est agnostique — aucune constante de famille ni de rôle
> n'y entre ; la façade décide la disposition (`Layout`) et nomme les familles dans ses appels. **D57 (15 octobre)** : le `Layout` déclare aussi
> la famille STATISTIQUE (`stats`) — une seule marge par nœud, un seul `z_alpha` ; et la table entrante, le miroir, ne porte que le compte (`Adj<Count>`).
> **D58 (17 octobre)** : les familles appartiennent à la BASE. Celui qui la remplit choisit, à sa création, le numéro de chacune
> des quatre fonctions de famille (`Families { structure, stats, nature, derived }`) ; ils sont rangés dans le `Layout` de la base,
> et TOUT le code les y relit — la façade comprise. Plus aucune constante de famille : `PROFIL`, `NATURE`, `DERIVE`, `STRUCTURE`
> et `LAYOUT` n'existent plus, et `projection` est fondu dans `stats`. Ce qui change dans ton code déjà écrit :
> `short-updates/02-MISE-A-JOUR-D58.md`.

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
        Cortex (les tests jouent son rôle par les aides de tests/common/)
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

- **Une arête = `(famille ‖ rôle, cible) → Edge { count, pmi }`** dans la table sortante, quelle que soit la famille ;
  son miroir, dans la table entrante de la cible, ne porte que le compte (D57 : personne ne lit le PMI d'un miroir).
- **Une famille est un octet de la clé, et ce sont les données qui le choisissent (D58).** Les algorithmes de takalaya
  servent quatre FONCTIONS de famille : `structure` (l'identité d'un composé, immuable), `stats` (ce qui est compté :
  marge, PMI — l'étape 1), `nature` (déclaré, monotone), `derived` (la nuit, jetable). Quel octet porte quelle fonction,
  c'est celui qui remplit la base qui le décide à sa création : `Takalaya::new("fr", Families { structure: 0, stats: 1,
  nature: 2, derived: 3 })` dans les tests. Ces quatre numéros sont rangés dans la base, et le code les y relit
  (`self.families().stats`) ; aucun fichier de `src/` n'en écrit un. Tout autre octet est une famille libre (étape 10).
  Un rôle est un nœud quelconque. Le compte est un `u32` dont le SENS dépend de la fonction de la famille, et c'est
  `reserved.rs` qui le dit : occurrences (`stats` ; `structure` sur la tête), 1 (`nature` ; `structure` sur une partie),
  millièmes de confiance (`derived`).
- **Une famille est une plage** du tableau trié ; un (famille, rôle) une sous-plage ; les
  cibles y sont triées. Lire = deux recherches binaires. Intersecter = une fusion.
- **Une seule écriture**, `link` — `out[source]` et `in[target]`. Elle exige que **les trois
  nœuds existent** (source, cible, et le rôle) : c'est le tampon qui `touch` un nœud neuf.
- **Rien n'a de type** : composé = a une arête `(structure, kind, ·)` ; « est un verbe » =
  `(nature, est, verbe)`. La nature d'un composé se **déduit de sa tête** (D52.3).
- **`Memory` ne connaît ni chaîne ni allocation ; `Symbols` ne connaît pas le compteur.**

## L'objet en mémoire, avec des valeurs

Après `event("build", &[("agent","army"), ("patient","dam"), ("lieu","valley")])` sur une
base neuve. Réservés posés par `new()` : rôles `1 kind … 20 attribut`, natures `21 réservé …
35 unité`, portée `36..=46`, comparateurs `47..=52`, `53 supérieur, 54 inférieur, 55 axe`.
Internés à la volée : `build 56`, `agent 57`, `army 58`, `patient 59`, `dam 60`, `lieu 61`,
`valley 62` ; le composé reçoit `63`. La base a été créée avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }` :
c'est pourquoi l'octet du haut de chaque clé vaut 0, 1 ou 2. La colonne suivante nomme la fonction de cet octet.

```
nodes[63].out   (le composé — un seul tableau, trié par (famille ‖ rôle, cible))
  0x00_000001  structure kind    56 build     1      ← sa tête ; LE COMPTE du composé est ici (D52.4)
  0x00_000039  structure agent   58 army      1      ← ses parties (toujours 1 = présente) : LE SQUELETTE = cette plage
  0x00_00003B  structure patient 60 dam       1
  0x00_00003D  structure lieu    62 valley    1
  (pas de nature : « événement » se déduit — build est déclaré verbe par event(), D52.3)
nodes[63].in    (vide : contenu par personne — PREMIER PLAN)

nodes[58].out   (army)
  0x01_000039  stats     agent   56 build     1      ← la PROJECTION : army a été agent de build 1 fois
  0x02_000004  nature    est     22 notion    1      ← posé par le tampon à la création
nodes[58].in
  0x00_000039  structure agent   63           1      ← « les composés où je suis agent » (miroir)
nodes[56].out   (build)
  0x02_000004  nature    est     22 notion    1
  0x02_000004  nature    est     33 verbe     1      ← posé par event() : c'est ÇA qui fait de 63 un événement
nodes[56].in
  0x00_000001  structure kind    63           1      ← « les événements build » : build EST cette table
  0x01_000039  stats     agent   58 army      1      ← miroirs du profil
  0x01_00003B  stats     patient 60 dam       1
  0x01_00003D  stats     lieu    62 valley    1
nodes[57].out   (agent)
  0x02_000004  nature    est     22 notion    1      ← un rôle est une notion…
  0x02_000004  nature    est     28 rôle      1      ← …déclarée rôle à sa première utilisation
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

**`Symbols` ne crée aucune langue (D55).** C'est la façade qui crée ses tables : `Takalaya::new("fr", FAMILIES)` crée d'abord la table 0,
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
// dans impl Symbols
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

// dans impl Symbols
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
/// À quoi ça sert : « combien de notions ? », sous le nom de l'étape 1, gardé pour ne pas casser ses tests.
///
/// Exemple : après `bind(0, "math", 1)` et `bind(0, "science", 2)`, `len()` rend 2 ; une seconde étiquette sur la
/// notion 1, `bind(0, "maths", 1)`, ne change rien : 2 notions, 3 étiquettes.
///
/// Ce qu'elle fait : rend `self.notion_count()`.
pub fn len(&self) -> usize {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : « aucune notion ? », sous le nom de l'étape 1.
///
/// Exemple : `Symbols::new()` rend vrai, et encore vrai après `lang_id_or_create("fr")` : une langue n'est pas une
/// notion ; après le premier `bind`, faux.
///
/// Ce qu'elle fait : rend `self.of_notion.is_empty()`.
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
/// À quoi ça sert : le nom d'une notion dans UNE langue donnée (la façade s'en sert pour `name_in` et `to_text_in`,
/// étape 7) ; `name` ci-dessus rend le nom dans la langue de création, celle-ci dans la langue demandée.
///
/// Exemple : la notion 7 porte deux étiquettes, (1, « chat ») et (2, « cat ») ; `name_in(7, 2)` rend « cat » ;
/// `name_in(7, 3)` rend rien (aucune étiquette en langue 3) ; `name_in(99, 1)` rend rien (99 n'a pas d'étiquette).
///
/// Ce qu'elle fait : prend la liste `of_notion` de la notion (rend rien si la notion n'a pas d'étiquette) ; y cherche
/// la première paire dont la langue est `lang_id` ; rend le texte de cette étiquette par `label_text`. Une notion sans
/// étiquette dans cette langue donne rien.
pub fn name_in(&self, node_id: NodeId, lang_id: LangId) -> Option<&str> {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : toutes les notions nommées avec leur nom, pour `to_text` : c'est lui qui trie ensuite par nom.
///
/// Exemple : après « math » (1), « science » (2) et une seconde étiquette « maths » sur 1, l'itérateur donne deux paires,
/// (1, « math ») et (2, « science »), dans un ordre quelconque (celui d'une table de hachage) ; jamais « maths », qui
/// n'est pas la première étiquette de 1.
///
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
        Takalaya { ids: IdSpace::new(), symbols, memory: Memory::default(), lang }   // pas 2.4 : new reçoit `families`, Memory::new(Layout { families, kind: KIND })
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

Les tests de l'étape 1 construisent la base par `Takalaya::new("fr", FAMILIES)` : c'est la seule fois où la langue est dite, et les
numéros de famille aussi (D58 ; le second argument arrive au pas 2.4, d'ici là `new` ne prend que la langue). Une lecture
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

### 2.1 — `src/reserved.rs` : le vocabulaire de la façade — les 55 réservés, et aucune famille (D54, D58)

**Où il vit, et pourquoi.** À la racine du crate (`src/reserved.rs`, déclaré `pub mod reserved;` dans `lib.rs`), **pas dans
`memory/`**. C'est la règle D54 : `memory/` est **agnostique** — il ne connaît le sens d'aucune famille ni d'aucun rôle, il reçoit
des numéros. Ce fichier est l'endroit où la façade fixe son vocabulaire : que le rôle 1 est `kind`, que le nœud 33 est `verbe`.

**Pourquoi il ne contient aucune famille (D58).** Un numéro de famille n'est pas du vocabulaire : c'est un choix de celui qui
remplit la base. Exemple : Cortex crée sa base avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }` ; un autre
projet pourrait créer la sienne avec `stats: 5`. Si ce fichier écrivait `const PROFIL: u8 = 1`, le code de la façade lirait la
famille 1 dans la base du second projet, alors que ses comptes sont en 5 : `weight` rendrait rien, sans erreur. Les numéros sont
donc rangés dans la base elle-même (le `Layout`, §2.4), et tout le code les y relit. Les 55 réservés, eux, restent ici : `new` les
crée dans le même ordre pour toutes les bases, donc `EST` vaut 4 dans toutes, et aucun réglage ne peut le faire changer.

```rust
//! Le VOCABULAIRE de la façade : les 55 réservés — ids par construction. Aucune famille ici (D58).
use crate::NodeId;

// ── le SENS du compte d'une arête, par FONCTION de famille (D57, D58) — memory/ range un u32, la façade sait ce
//    qu'il vaut ; le numéro de chaque famille se lit dans `Families`, jamais ici :
//    families.structure : sur l'arête de tête (rôle KIND), le nombre d'occurrences du composé ; sur une partie, toujours 1.
//    families.stats     : le nombre d'occurrences de « source →rôle→ cible » (projection des composés + accumulate).
//    families.nature    : toujours 1 (un fait posé : « army est une notion »).
//    families.derived   : des millièmes de confiance (0,85 → 850), posés par la nuit, lus par `derived` en flottant.
//    une famille libre  : ce que le remplisseur a décidé ; takalaya ne l'interprète pas.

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

Le test de la règle : `grep -rwE "PROFIL|NATURE|DERIVE|STRUCTURE|LAYOUT" src` rend zéro ligne. Au pas 3.4, D55 ajoute à ce
fichier `VOCABULARY`, `VOCABULARY_NAME` et `takes_vocabulary_value` (§3.4.4).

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
    /// La clé d'une arête à partir de ses trois morceaux. Exemple : `Key::new(1, 58, 57)` (famille 1, agent, build) vaut
    /// `Key { famrole: 16_777_274, node: 57 }` : 1 décalé de 24 bits (16 777 216) plus 58.
    pub fn new(family: u8, role_node_id: NodeId, node_id: NodeId) -> Key { Key { famrole: Key::famrole(family, role_node_id), node: node_id } }
    /// La moitié haute de la clé : la famille dans l'octet du haut, le rôle dans les 24 bits du bas. C'est la borne
    /// que `slice` reçoit. Exemple : `Key::famrole(1, 58)` vaut 16 777 274 ; `Key::famrole(2, 58)` vaut 33 554 490.
    pub fn famrole(family: u8, role_node_id: NodeId) -> u32 { (family as u32) << 24 | role_node_id }
    /// Relire la famille d'une clé. Exemple : `Key::new(1, 58, 57).family()` vaut 1.
    pub fn family(&self) -> u8 { (self.famrole >> 24) as u8 }
    /// Relire le rôle d'une clé : les 24 bits du bas. Exemple : `Key::new(1, 58, 57).role()` vaut 58.
    pub fn role(&self) -> NodeId { self.famrole & 0x00FF_FFFF }
}

/// La valeur d'une arête SORTANTE : le compte, et le PMI (D38 : un cache à côté du compte, un seul accès).
/// Le PMI n'a de sens que dans la famille statistique (`families.stats` du `Layout`) ; ailleurs il reste à 0.0.
#[derive(Clone, Copy, Default, Debug, PartialEq, Archive, Serialize, Deserialize)]
pub struct Edge { pub count: Count, pub pmi: PMI }

pub const PROMOTE_AT: usize = 8;

/// Une seule forme d'adjacence : petit = tableau trié, grand = arbre ordonné (les plages marchent dans les deux).
/// `V` est la valeur rangée sous la clé : `Edge` dans une table sortante, `Count` dans une table entrante (D57).
#[derive(Archive, Serialize, Deserialize)]
pub enum Adj<V> { Small(Vec<(Key, V)>), Large(BTreeMap<Key, V>) }
impl<V> Default for Adj<V> { fn default() -> Self { Adj::Small(Vec::new()) } }

impl<V: Copy + Default> Adj<V> {
    pub fn get(&self, key: Key) -> Option<&V>;                                     // Small : binary_search_by_key ; Large : get
    pub fn get_mut(&mut self, key: Key) -> Option<&mut V>;
    pub fn entry(&mut self, key: Key) -> &mut V;                                   // créée à sa place (V::default()) si absente ; > PROMOTE_AT → Large
    pub fn remove(&mut self, key: Key) -> Option<V>;
    pub fn slice(&self, famrole: u32) -> Box<dyn Iterator<Item = (&Key, &V)> + '_>;      // la tranche d'un (famille, rôle)
    pub fn family(&self, family: u8) -> Box<dyn Iterator<Item = (&Key, &V)> + '_>;       // la plage d'une famille
    pub fn iter(&self) -> Box<dyn Iterator<Item = (&Key, &V)> + '_>;
    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;
    pub fn freeze(&mut self);                                                      // Large → Small (déjà ordonné) + shrink_to_fit
}
```

**Le paramètre de type `V`.** `Adj<V>` est une seule structure qui existe en deux versions, comme `Vec<u32>` et `Vec<String>`
sont le même `Vec`. La table sortante d'un nœud est une `Adj<Edge>` : chaque entrée fait 16 octets, la clé (8) plus le compte
(4) plus le PMI (4). Sa table entrante, le miroir, est une `Adj<Count>` : 12 octets l'entrée, la clé plus le compte. Le PMI d'un
miroir n'était lu par personne (`closests` lit le compte du miroir ; la nuit relit `out[candidat]` pour le PMI) : on ne le
range plus (D57). `impl<V: Copy + Default>` : les méthodes exigent que `V` se copie (une entrée se déplace dans le tableau)
et ait une valeur par défaut (`entry` crée l'entrée absente à `V::default()` : `Edge { count: 0, pmi: 0.0 }`, ou `0`).

**Ce que chaque fonction réalise.** L'exemple : la table sortante de `army` est un `Small` de deux arêtes, triées par
clé : d'abord (1, agent, build) avec un compte de 3, puis (2, est, notion) avec un compte de 1. `memory/` ne sait pas ce que
veulent dire 1 et 2 ; dans la base de l'exemple, créée avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }`, 1 est
la famille comptée et 2 celle des natures.

```rust
// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : lire une arête précise : « army a-t-il été agent de build, combien de fois ? » (`weight`,
/// `has_part`, `is` s'en servent).
///
/// Exemple : la clé (1, agent, build) donne l'arête de compte 3 ; la clé (1, patient, build) donne rien.
///
/// Ce qu'elle fait : dans un `Small`, une recherche binaire sur la clé dans le tableau trié, et la valeur à l'index
/// trouvé ; dans un `Large`, la recherche de l'arbre.
pub fn get(&self, key: Key) -> Option<&V> {
    todo!()
}

// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : modifier une arête qui existe déjà, sans jamais en créer : `update_pmi` écrit le PMI par elle.
///
/// Exemple : `get_mut(Key::new(1, agent, build))` rend `&mut` sur l'arête de compte 3 et `update_pmi` y pose
/// `pmi = 1.15` ; `get_mut(Key::new(1, patient, build))` rend rien, et la table n'a toujours que deux arêtes
/// (c'est `entry` qui crée).
///
/// Ce qu'elle fait : la même recherche que `get`, en rendant une référence mutable ; rien si la clé est absente.
pub fn get_mut(&mut self, key: Key) -> Option<&mut V> {
    todo!()
}

// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : la consolidation (étape 8) : un remplacement dans un calque efface les ajouts du dessous.
///
/// Exemple : retirer (1, agent, build) rend l'arête de compte 3 ; la table n'a plus qu'une arête.
///
/// Ce qu'elle fait : dans un `Small`, recherche binaire puis retrait à l'index ; dans un `Large`, le retrait de
/// l'arbre. Rend la valeur retirée, ou rien.
pub fn remove(&mut self, key: Key) -> Option<V> {
    todo!()
}

// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : toute une famille d'un coup : le squelette d'un composé (la famille `structure`), le profil entier pour
/// `closests` et `global_pmi_update` (la famille `stats`).
///
/// Exemple : sur la table de l'exemple, `family(1)` donne une arête, (1, agent, build) 3 ; `family(2)`
/// donne (2, est, notion) 1 ; `family(3)` ne donne rien.
///
/// Ce qu'elle fait : calcule les deux bornes de la plage, la clé la plus basse de la famille (le numéro de famille
/// décalé de 24 bits, rôle 0) et la plus haute (le même, rôle maximal), puis fait comme `slice` entre ces deux bornes.
pub fn family(&self, family: u8) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
    todo!()
}

// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : tout parcourir (`clone_all`, la Snapshot, `to_text`).
///
/// Exemple : sur la table de l'exemple, les deux arêtes dans cet ordre : (1, agent, build) 3, puis (2, est,
/// notion) 1 : la clé de famille 1 est plus petite que celle de famille 2.
///
/// Ce qu'elle fait : rend un itérateur sur toutes les paires (clé, valeur), dans l'ordre trié, quelle que soit la
/// variante.
pub fn iter(&self) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
    todo!()
}

// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : le nombre d'arêtes d'une table : `edge_count` de `Memory` les additionne.
///
/// Exemple : la table de l'exemple rend 2 ; la table sortante d'un nœud que `touch` vient de créer rend 0.
///
/// Ce qu'elle fait : la longueur du tableau (`Small`) ou de l'arbre (`Large`).
pub fn len(&self) -> usize {
    todo!()
}

// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : « aucune arête ? » : `insert_compound` (pas 6) refuse un composé dont le nœud a déjà des arêtes
/// sortantes, et c'est ce test qu'il pose.
///
/// Exemple : la table de l'exemple rend faux ; celle d'un nœud neuf rend vrai.
///
/// Ce qu'elle fait : `self.len() == 0`.
pub fn is_empty(&self) -> bool {
    todo!()
}

// dans impl<V: Copy + Default> Adj<V>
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
// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : la tranche d'un (famille, rôle) : « toutes les cibles de army en rôle agent, dans le profil »
/// (`links`), « tous les composés dont build est la tête » (dans le miroir, `occurrences`). L'argument est le
/// `famrole` d'une clé, obtenu par `Key::famrole(famille, rôle)`.
///
/// Exemple : `slice(Key::famrole(1, agent))` donne (1, agent, build) 3 ; `slice(Key::famrole(1, 
/// patient))` ne donne rien ; `slice(Key::famrole(2, est))` donne (2, est, notion) 1.
///
/// Ce qu'elle fait : dans un `Small`, trouve la première position dont la clé a un `famrole` supérieur ou égal à celui
/// demandé, puis la première position dont le `famrole` est strictement supérieur (deux `partition_point`, donc deux
/// recherches binaires) ; la tranche du tableau entre ces deux positions est le résultat. Dans un `Large`, demande à
/// l'arbre la plage de clés entre (`famrole`, nœud 0) et (`famrole`, nœud maximal). Les deux variantes produisent deux
/// types d'itérateurs différents : on les met dans une boîte (`Box<dyn Iterator>`) pour rendre un seul type.
pub fn slice(&self, famrole: u32) -> Box<dyn Iterator<Item = (&Key, &V)> + '_> {
    todo!()
}
```
```rust
// dans impl<V: Copy + Default> Adj<V>
/// À quoi ça sert : écrire une arête, qu'elle existe ou non : `link` et `set` l'appellent des deux côtés. C'est la seule
/// fonction qui crée une entrée.
///
/// Exemple : `entry(Key::new(1, agent, build))` rend `&mut` sur l'arête de compte 3, rien n'est créé ;
/// `entry(Key::new(1, patient, build))` insère `(clé, Edge { count: 0, pmi: 0.0 })` entre les deux arêtes
/// existantes (sa clé se range là) et rend `&mut` dessus : le tableau a trois arêtes. Sur une `Adj<Count>` (le miroir),
/// la valeur créée est `0`. La neuvième clé nouvelle d'un `Small` de huit entrées fait d'abord passer la table en
/// `Large`.
///
/// Ce qu'elle fait, en trois temps séparés, à cause du piège d'emprunt E0506 (on ne peut pas remplacer `*self` pendant
/// qu'on tient une référence sur son tableau) :
/// 1. *décider* : un booléen `must_promote`, vrai si la table est un `Small` d'au moins `PROMOTE_AT` (8) entrées et que
///    la clé n'y est pas (recherche binaire). Le code, parce que le `matches!` avec garde n'est pas évident :
///    `let must_promote = matches!(self, Adj::Small(entries) if entries.len() >= PROMOTE_AT && entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key).is_err());`
/// 2. *promouvoir* : si vrai, sortir le tableau de `self` par `std::mem::take` (d'où l'`impl Default`), le verser dans
///    un `BTreeMap` (`into_iter().collect()`), et remplacer `*self` par ce `Large` ;
/// 3. *insérer* : maintenant seulement, sur la variante courante : `Small` → recherche binaire ; trouvée, la valeur à
///    l'index ; sinon `insert(index, (key, V::default()))` à l'index rendu par la recherche, puis la valeur à cet index ;
///    `Large` → `map.entry(key).or_default()`.
pub fn entry(&mut self, key: Key) -> &mut V {
    todo!()
}
```
- **Pourquoi un `BTreeMap` pour le grand, et pas une table de hachage** : une table de hachage ne sait pas rendre une plage ; or un hub
  (la table entrante de `build`, un million d'événements) se lit par tranche (« tous les événements build dont l'agent est… »). Un arbre ordonné rend
  la plage entre deux clés en temps logarithmique.

### 2.3 — `memory/nodes.rs` : le nœud et le magasin

```rust
use super::adj::{Adj, Edge};
use crate::{Count, NodeId};
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;

/// Un nœud : deux tables, et sa marge. `memory/` ne nomme aucune famille (D54) ; la marge est celle de la famille
/// que le `Layout` déclare statistique (D57).
#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node {
    pub(crate) out: Adj<Edge>,     // la table sortante : (clé, compte + PMI)
    pub(crate) r#in: Adj<Count>,   // la table entrante, le miroir : (clé, compte) — `in` est un mot-clé : r#in
    pub(crate) margin: u64,        // Σ des comptes sortants + entrants de la famille `layout.families.stats` (D53, D57)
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
/// À quoi ça sert : la même chose pour écrire : `link` et `set` prennent le nœud source par elle pour pousser une arête
/// dans sa table sortante, puis le nœud cible pour le miroir.
///
/// Exemple : `get_mut(2)` rend le nœud de la case 2 en mutable ; `get_mut(0)` et `get_mut(9)` rendent rien, et rien
/// n'est créé (c'est `touch` qui crée).
///
/// Ce qu'elle fait : identique à `get`, en mutable (`get_mut` du `Vec` ou de la table).
pub fn get_mut(&mut self, node_id: NodeId) -> Option<&mut Node> {
    todo!()
}

// dans impl NodeStore
/// À quoi ça sert : `exists` de `Memory`, et le refus `NENode` de `link` (un des trois nœuds n'existe pas).
///
/// Exemple : `contains(3)` est vrai ; `contains(4)` est faux ; `contains(0)` est faux, toujours.
///
/// Ce qu'elle fait : vrai si `get` rend quelque chose.
pub fn contains(&self, node_id: NodeId) -> bool {
    todo!()
}

// dans impl NodeStore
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

### 2.4 — `memory/mod.rs` : la struct, la disposition de la base (ses familles)

**Ce que la base sait d'elle-même (D58).** Une base est créée une fois, par celui qui la remplit, et il dit à ce moment quel octet
porte chacune des quatre fonctions de famille. Ces quatre numéros sont rangés dans la base, `Memory.layout.families`, et sauvés avec
elle. Exemple : Cortex crée sa base avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }`. Six mois plus tard, il la
recharge : `memory.layout().families.stats` vaut 1, lu dans le fichier. Aucun code n'a eu besoin de savoir que c'était 1.

**Pourquoi `kind` est à part.** `kind` est le rôle qui porte la tête d'un composé. Ce n'est pas un numéro de famille : c'est un
nœud, le réservé n° 1, que `Takalaya::new` crée avant tout remplissage. Celui qui remplit la base ne peut pas le choisir, puisque
le nœud n'existe pas encore quand il crée la base. C'est donc la façade qui le fournit : `Layout { families, kind: KIND }`.

**Pourquoi il n'y a aucune valeur par défaut.** Une valeur par défaut serait un choix de familles écrit dans `memory/` : exactement
ce que D54 interdit. `Layout` et `Families` n'implémentent donc pas `Default`, et `Memory` non plus : ses constructeurs posent chaque
champ (`with_nodes`, ci-dessous).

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

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]      Reflexive,
    #[error("noeud inexistant")]   NENode,
    #[error("composé déjà posé")]  AlreadyCompound,          // insert_compound sur un nœud qui a déjà une structure
}

/// Les familles d'une base (D58) : quatre numéros CHOISIS PAR CELUI QUI LA REMPLIT, à sa création, et sauvés avec elle.
/// `structure` : la famille où un composé range sa tête et ses parties (son identité, le squelette) ;
/// `stats` : la famille COMPTÉE (accumulate, la projection des composés) — marge, z_alpha, PMI : la seule ;
/// `nature` : les « est un » (la façade la lit, pas memory/) ; `derived` : les déductions de la nuit (idem).
/// Toute autre valeur de 0 à 255 est une famille LIBRE : rangée et lue, jamais interprétée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Families { pub structure: u8, pub stats: u8, pub nature: u8, pub derived: u8 }

/// La DISPOSITION d'une base (D54, D58) : ses familles, et le rôle qui porte la tête d'un composé (fourni par la façade).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Layout { pub families: Families, pub kind: NodeId }

#[derive(Archive, Serialize, Deserialize)]                   // pas de Default (D58)
pub struct Memory {
    pub(crate) nodes: NodeStore,
    pub(crate) layout: Layout,                               // posée par new(layout) ; sauvegardée avec la base
    skeletons: FxHashMap<u64, NodeId>,                       // empreinte 64 bits → id, VÉRIFIÉE (D52.5)
    collisions: FxHashMap<u64, Vec<NodeId>>,                 // les rares empreintes partagées
    total_count: Count,
    update_count: Count,
    z_alpha: f64,                                            // Σ marge^α sur la famille `families.stats` — entretenu par différence (D53.2, D57)
    live_pmi: bool,                                          // étape 10
}
```

Les deux fonctions de `Families`, à écrire sous la struct :

```rust
impl Families {
    /// declares — À quoi ça sert : « cette famille remplit-elle une des quatre fonctions ? ». La façade s'en sert à l'étape 10
    /// pour refuser d'écrire dans une famille déclarée par la porte des familles libres.
    /// Exemple : avec `Families { structure: 0, stats: 1, nature: 2, derived: 3 }`, `declares(1)` est vrai, `declares(4)` faux.
    /// Ce qu'elle fait : vrai si `family` est égale à un des quatre champs.
    pub fn declares(&self, family: u8) -> bool {
        todo!()
    }

    /// are_distinct — À quoi ça sert : vérifier qu'aucune famille ne porte deux fonctions. Deux fonctions dans un même octet
    /// mêleraient leurs arêtes : une nature compterait dans la marge, un composé dans le profil. `Takalaya::new` le vérifie.
    /// Exemple : `{ 0, 1, 2, 3 }` rend vrai ; `{ structure: 0, stats: 1, nature: 1, derived: 3 }` rend faux.
    /// Ce qu'elle fait : range les quatre numéros dans un tableau `[u8; 4]`, puis vérifie, pour chaque paire d'indices
    /// `left < right`, que les deux valeurs diffèrent.
    pub fn are_distinct(&self) -> bool {
        todo!()
    }
}
```

**Ce qui change dans `lib.rs` à ce pas : `new` reçoit les familles.** C'est le seul endroit où la façade touche aux familles : elle les
reçoit de celui qui crée la base et les range dans `Memory`. Ajoute `use memory::{Layout, Memory, MemoryError};` et `pub use
memory::Families;` (les tests et Cortex construisent un `Families`), puis remplace ton `new` du pas 1.4 par celui-ci :

```rust
// dans impl Takalaya
/// new — À quoi ça sert : une base neuve, dont les textes sont en `lang_name` (D55) et dont les arêtes sont rangées selon
/// `families` (D58). Les deux sont des choix de celui qui remplit la base ; aucun n'a de valeur par défaut.
/// Exemple : `Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 })` : la table 0 « vocabulaire »,
/// la table 1 « fr », et une `Memory` dont `layout().families.stats` vaut 1. `Takalaya::new("fr", Families { structure: 0,
/// stats: 1, nature: 1, derived: 3 })` panique : deux fonctions dans la famille 1.
/// Ce qu'elle fait : 1. `assert!(families.are_distinct(), "deux fonctions de famille partagent un numéro : {families:?}");` ;
/// 2. crée les deux tables, comme au pas 1.4 ; 3. construit `Takalaya { …, memory: Memory::new(Layout { families, kind: KIND }), … }`
///    — `kind` vient de `reserved.rs` (le réservé n° 1), pas de l'appelant. Les 55 réservés : pas 4.
pub fn new(lang_name: &str, families: Families) -> Takalaya {
    todo!()
}
```

Les tests de l'étape 1 créent leurs bases par `Takalaya::new("fr", FAMILIES)` : `FAMILIES` est défini une fois, dans
`code/tests/common/profile.rs`. Ils compilent à partir du pas 3.4.5, quand les fonctions de ce fichier existent.

`Memory::new(layout: Layout) -> Memory` (la base dense) et `Memory::sparse(layout: Layout) -> Memory` (un calque, étape 8) prennent
la disposition ; `layout(&self) -> Layout` la rend (pas 3.1). **Aucune constante de famille ou de rôle dans ce dossier** : `grep -rwE
"PROFIL|NATURE|DERIVE|STRUCTURE" src` doit rendre zéro ligne, c'est le test de D54 et D58. Il n'y a pas de « capacité » en familles :
une famille est un octet de la clé, ses 256 valeurs sont valides (D57).

**Vert quand :** `cargo build` compile (les fonctions de l'étape 1 ne compilent plus — pas 3),
et dans `memory/tests.rs`. Le test joue celui qui remplit une base : il choisit ses propres numéros de famille, en tête du fichier.

```rust
use super::*;

const KIND: NodeId = 1;
const EST: NodeId = 4;
const ASSOC: NodeId = 2;
/// Les familles de ce test : ses numéros à lui (D58), comme une base que Cortex remplirait.
const FAMILIES: Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };
const TEST_LAYOUT: Layout = Layout { families: FAMILIES, kind: KIND };

    #[test]
    fn adj_slices_and_promotes() {
        let mut adjacency: Adj<Edge> = Adj::default();                                     // une table SORTANTE : la valeur est un Edge
        for index in 0..20u32 { adjacency.entry(Key::new(FAMILIES.stats, 5, 100 - index)).count = index; }   // rôle 5, cibles décroissantes
        assert!(matches!(adjacency, Adj::Large(_)));                                // promu après 8
        assert_eq!(adjacency.get(Key::new(FAMILIES.stats, 5, 95)).map(|edge| edge.count), Some(5));
        assert_eq!(adjacency.slice(Key::famrole(FAMILIES.stats, 5)).count(), 20);
        assert_eq!(adjacency.slice(Key::famrole(FAMILIES.stats, 6)).count(), 0);
        adjacency.entry(Key::new(FAMILIES.nature, EST, 22));
        assert_eq!(adjacency.family(FAMILIES.nature).count(), 1);
        adjacency.freeze();
        assert!(matches!(adjacency, Adj::Small(_)));
        let target_node_ids: Vec<NodeId> = adjacency.slice(Key::famrole(FAMILIES.stats, 5)).map(|(key, _)| key.node).collect();
        assert!(target_node_ids.windows(2).all(|pair| pair[0] < pair[1]));          // triés par cible
    }
```

La suite du fichier est dans la référence, `cours/reference/memory/tests.rs.txt` : copie-la entière quand tes pas 3 à 6 sont écrits.

---

## Pas 3 — `memory/mod.rs` + `memory/reads.rs` + `memory/pmi.rs` : les deux écritures, les lectures d'une famille, le PMI d'une famille

### 3.1 — `mod.rs` : la vie d'un nœud et les DEUX écritures

```rust
impl Memory {
    pub fn new(layout: Layout) -> Memory;
    pub fn sparse(layout: Layout) -> Memory;                     // étape 8
    fn with_nodes(layout: Layout, nodes: NodeStore) -> Memory;   // le constructeur commun : pas de Default (D58)
    pub fn layout(&self) -> Layout;
    pub fn touch(&mut self, node_id: NodeId);                    // crée le nœud vide — la façade l'appelle après chaque ids.next()
    pub fn exists(&self, node_id: NodeId) -> bool;
    pub fn out(&self, node_id: NodeId) -> Option<&Adj<Edge>>;    // la table sortante : compte + PMI
    pub fn r#in(&self, node_id: NodeId) -> Option<&Adj<Count>>;  // la table entrante : le compte seul (D57)

    /// Ajouter delta : out[source] (compte + PMI) et in[target] (le miroir : le compte seul). PUIS, si la famille est la
    /// famille statistique déclarée (layout.families.stats, D57, D58) : la marge des deux nœuds et le z_alpha. Les TROIS nœuds doivent exister.
    pub fn link(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count) -> Result<(), MemoryError> {
        self.validate_source_target(source_node_id, role_node_id, target_node_id)?;
        self.nodes.get_mut(source_node_id).unwrap().out.entry(Key::new(family, role_node_id, target_node_id)).count += delta;   // emprunt 1
        *self.nodes.get_mut(target_node_id).unwrap().r#in.entry(Key::new(family, role_node_id, source_node_id)) += delta;       // emprunt 2, après — un Count, pas un Edge
        self.total_count += delta;
        self.update_count += 1;
        if family == self.layout.families.stats {
            let (m_source_old, m_target_old) = (self.margin(source_node_id), self.margin(target_node_id));
            self.nodes.get_mut(source_node_id).unwrap().margin += delta as u64;
            self.nodes.get_mut(target_node_id).unwrap().margin += delta as u64;
            self.after_stats_write(source_node_id, role_node_id, target_node_id, m_source_old, m_target_old);
        }
        Ok(())
    }
    /// Poser un compte exact (un replace) : des deux côtés ; dans la famille statistique, la marge bouge de la DIFFÉRENCE (elle peut baisser).
    pub fn set(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
    /// Les rejets (D12, D13) : réflexif, ou un des TROIS nœuds inexistant. La famille est un octet de la clé : toutes ses valeurs sont valides.
    fn validate_source_target(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError>;
    /// Après chaque écriture dans la famille statistique : z_alpha ajusté par différence (D53.2) ; et, si live_pmi (étape 10), le PMI de l'arête écrite.
    fn after_stats_write(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64);
    pub fn z_alpha(&self) -> f64;                                // la valeur entretenue
    pub fn z_alpha_recount(&self) -> f64;                        // Σ pow_alpha(margin(id)) sur tous les ids — la valeur exacte
}
/// m^0,75 = √m · √√m : deux racines carrées au lieu d'un powf (~80 ns) — sur le chemin de CHAQUE écriture.
pub(crate) fn pow_alpha(margin: u64) -> f64 { const _: () = assert!(ALPHA == 0.75); let square_root = (margin as f64).sqrt(); square_root * square_root.sqrt() }
```

**Ce que chaque fonction réalise :**

```rust
// dans impl Memory
/// À quoi ça sert : la base, dense, de la façade. La disposition est le seul choix que `Memory` ne fait pas (D54) : la
/// façade la lui donne, et c'est tout ce qu'elle lui donne.
///
/// Exemple : `Memory::new(Layout { families: Families { structure: 0, stats: 1, nature: 2, derived: 3 }, kind: 1 })` : aucun
/// nœud, `z_alpha` à 0,0, `live_pmi` faux ; `exists(1)` est faux tant que `touch(1)` n'a pas été appelé.
///
/// Ce qu'elle fait : `Memory::with_nodes(layout, NodeStore::Dense(Vec::new()))`.
pub fn new(layout: Layout) -> Memory {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : une mémoire CREUSE, pour un calque de l'étape 8 (D52.1). Un calque touche quelques nœuds parmi des
/// millions ; un `Vec` indexé par id lui ferait allouer toutes les cases jusqu'au plus grand id touché.
///
/// Exemple : un calque qui écrit sur les nœuds 3 et 2 000 000 : en `Dense`, deux millions de cases ; en `Sparse`, deux
/// entrées dans une table de hachage. Tu peux la poser dès maintenant (une ligne) ou au pas 8 de l'étape 8.
///
/// Ce qu'elle fait : `Memory::with_nodes(layout, NodeStore::Sparse(FxHashMap::default()))`. Rien d'autre ne change :
/// `link`, `set` et les lectures passent par `NodeStore`, qui a les deux variantes.
pub fn sparse(layout: Layout) -> Memory {
    todo!()
}

// dans impl Memory
/// with_nodes — À quoi ça sert : le constructeur commun de `new` et `sparse`. `Memory` n'a pas de `Default` (D58 : une
/// valeur par défaut contiendrait un `Layout` par défaut, c'est-à-dire des familles choisies dans `memory/`) ; ce
/// constructeur pose donc chaque champ, une fois, au lieu de `..Memory::default()`.
///
/// Exemple : `with_nodes(layout, NodeStore::Dense(Vec::new()))` rend une base vide de cette disposition.
///
/// Ce qu'elle fait : rend `Memory { nodes, layout, … }` avec chaque autre champ à vide : les tables de hachage à
/// `FxHashMap::default()`, `total_count` et `update_count` à 0, `z_alpha` à 0.0, `live_pmi` à faux. Quand un pas ajoute un
/// champ à `Memory` (les colonnes du pas 4 de l'étape 4, les motifs de l'étape 5), il l'ajoute ici aussi : le compilateur
/// le réclame.
fn with_nodes(layout: Layout, nodes: NodeStore) -> Memory {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : relire la disposition. La façade y lit les numéros de famille de la base (`layout().families.stats`) ;
/// `compound.rs` (pas 5) en tire `families.structure` et `kind` ; un calque (étape 8) se crée avec celle de sa base.
///
/// Exemple : dans la base de l'exemple de `new`, `layout().families.stats` vaut 1 et `layout().kind` vaut 1.
///
/// Ce qu'elle fait : rend `self.layout` : `Layout` est `Copy` (quatre octets et un `NodeId`), on le copie.
pub fn layout(&self) -> Layout {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : faire exister un nœud. La façade l'appelle après chaque `ids.next()` ; un nœud qui n'a pas été
/// touché n'est ni source, ni rôle, ni cible : `link` le refuse (`NENode`).
///
/// Exemple : après `touch(1)` et `touch(2)`, `touch(3)` : le tableau du magasin passe à quatre cases, la case 3 est un
/// nœud vide (deux tables vides, marge 0) ; `touch(3)` une seconde fois ne change rien.
///
/// Ce qu'elle fait : délègue au magasin, `self.nodes.touch(node_id)`.
pub fn touch(&mut self, node_id: NodeId) {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « ce nœud existe-t-il ? » : les refus `NENode`, et la façade avant de créer un composé.
///
/// Exemple : `exists(3)` est vrai après `touch(3)` ; `exists(4)` est faux ; `exists(0)` est faux, toujours.
///
/// Ce qu'elle fait : délègue à `self.nodes.contains(node_id)`.
pub fn exists(&self, node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : lire la table sortante d'un nœud : toutes les lectures de `reads.rs` commencent par là. Rend rien si
/// le nœud n'existe pas : une lecture ne panique jamais.
///
/// Exemple : `out(army)` rend la table sortante de army, deux arêtes : (1, agent, build) compte 3, (2, est, notion)
/// compte 1 ; `out(999)` rend rien.
///
/// Ce qu'elle fait : prend le nœud par `get` et rend une référence sur son champ `out`.
pub fn out(&self, node_id: NodeId) -> Option<&Adj<Edge>> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : lire la table entrante d'un nœud, le miroir : `sources` (« qui pointe vers build en rôle agent ? »)
/// et `closests` la lisent. Le nom s'écrit `r#in` parce que `in` est un mot-clé de Rust ; le `r#` le rend utilisable
/// comme nom.
///
/// Exemple : `r#in(build)` rend la table entrante de build : (1, agent, army) compte 3 : un compte seul, pas d'`Edge`
/// (D57) ; `r#in(999)` rend rien.
///
/// Ce qu'elle fait : prend le nœud par `get` et rend une référence sur son champ `r#in`.
pub fn r#in(&self, node_id: NodeId) -> Option<&Adj<Count>> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : les refus de D12 et D13, écrits une seule fois pour `link` et `set`. C'est ta fonction de l'étape
/// 1, avec le rôle en plus. La famille n'est pas vérifiée : c'est un octet de la clé, toutes ses valeurs sont valides (D57).
///
/// Exemple : (35, agent, 35) est refusé, réflexif ; (35, agent, 999) est refusé, 999 n'existe pas ; (35, 999, 36) est
/// refusé aussi : le rôle est un nœud.
///
/// Ce qu'elle fait : source égale à cible → `Reflexive` ; un des trois nœuds absent → `NENode` ; sinon rien à signaler.
fn validate_source_target(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la première des deux écritures : ajouter `delta` à une arête, des deux côtés, et tenir à jour ce
/// qui en dépend. Elle ne sait pas ce que VEUT DIRE la famille qu'on lui donne ; elle sait seulement, par le `Layout`,
/// si c'est la famille statistique.
///
/// Exemple : (army, 1, agent, build, 1) avec `layout.families.stats` = 1 : dans la table sortante de `army`, l'arête (1, agent,
/// build) gagne 1, créée si absente ; dans la table entrante de `build`, le compte miroir sous la clé (1, agent, army)
/// gagne 1 ; la famille 1 est `families.stats` : `margin` de army et de build gagnent 1, `z_alpha` gagne la différence.
/// (army, 2, est, notion, 1) : les deux tables sont écrites de la même façon ; la famille 2 n'est pas `families.stats` : ni
/// marge ni `z_alpha` ne bougent.
///
/// Ce qu'elle fait : le corps ci-dessus. Les deux tables d'abord, pour toute famille ; puis, si `family ==
/// self.layout.families.stats` : les deux anciennes marges sont lues avant d'écrire (pour la différence de `z_alpha`), les deux
/// marges montent de `delta`, `after_stats_write`. Les `get_mut` sont des emprunts mutables successifs sur
/// `self.nodes`, jamais deux en même temps. Côté entrant, `entry` rend un `&mut Count` : on écrit `*… += delta`.
pub fn link(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la seconde écriture, le `replace` de l'étape 1 : poser un compte exact, qui peut baisser.
///
/// Exemple : l'arête de profil vaut 3, la marge de army vaut 10 ; `set` à 5 : l'arête vaut 5 des deux côtés, la marge
/// passe à 10 + 5 − 3 = 12 ; `set` à 0 : l'arête vaut 0 et reste, la marge repasse à 7.
///
/// Ce qu'elle fait : valider ; lire l'ancien compte par `weight` (0 si l'arête n'existe pas) ; poser `count` sur
/// l'arête (`.count = count`) et sur son miroir (`*… = count`) par `entry` ; `update_count` monte de 1 ; `total_count`
/// n'est pas touché (on ne sait pas de combien il a bougé ; accepté). Puis, si la famille est `self.layout.families.stats` :
/// lire les deux anciennes marges ; sur chacun des deux nœuds, `margin = margin + count − previous_count` (l'addition
/// avant la soustraction : un `u64` ne descend pas sous zéro) ; `after_stats_write`.
pub fn set(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : ce qui suit toute écriture dans la famille statistique, écrit une fois pour `link` et `set` : tenir
/// `z_alpha` à jour par différence (D53.2), et, à l'étape 10, le PMI de l'arête écrite. Les deux derniers arguments
/// sont les marges AVANT l'écriture, que `link` et `set` ont lues avant de les faire monter.
///
/// Exemple : `link(army, 1, agent, build, 1)` avec `margin(army)` = 10 et `margin(build)` = 20 avant : `link` fait
/// passer les marges à 11 et 21, puis appelle `after_stats_write(army, agent, build, 10, 20)` ; `z_alpha` gagne
/// (11^0,75 − 10^0,75) + (21^0,75 − 20^0,75) = 0,417 + 0,352 = 0,769.
///
/// Ce qu'elle fait : lit les deux marges nouvelles ; ajoute à `z_alpha` la différence `pow_alpha(nouvelle) −
/// pow_alpha(ancienne)` pour la source puis pour la cible (cours `10-z-alpha-entretenu.md`) ; puis, si `live_pmi`
/// (étape 10), copie `z_alpha` dans une variable locale et pose le `pmi` de l'arête écrite, clé
/// `Key::new(self.layout.families.stats, rôle, cible)`, par `get_mut` et `pmi_value`.
fn after_stats_write(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64) {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : le `z_alpha` entretenu : la somme des marges à la puissance 0,75, le dénominateur de la formule du
/// PMI (cours 09). Lu par `update_pmi` à chaque calcul, sans rien parcourir.
///
/// Exemple : deux nœuds de marge 10 et 20, les autres à 0 : `z_alpha()` vaut 5,623 + 9,457 = 15,08 ; `pow_alpha(0)`
/// vaut 0, les nœuds sans arête de profil ne pèsent rien.
///
/// Ce qu'elle fait : rend `self.z_alpha`.
pub fn z_alpha(&self) -> f64 {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la même valeur, recomptée depuis zéro : une passe sur tous les nœuds. `global_pmi_update` la pose
/// dans `self.z_alpha` pour effacer les micro-écarts de l'entretien par différence ; le test T2.19 compare les deux.
///
/// Exemple : sur la base de l'exemple, 15,08 aussi ; après 100 000 écritures, l'entretenue et la recomptée diffèrent de
/// moins de 1e-9.
///
/// Ce qu'elle fait : somme `pow_alpha(self.margin(id))` sur `self.nodes.ids()`.
pub fn z_alpha_recount(&self) -> f64 {
    todo!()
}

// fonction libre, hors de tout impl
/// À quoi ça sert : `m^0,75` en deux racines carrées au lieu d'un `powf` : mesuré, l'ingestion de 100 000 événements
/// reste à 180 ms avec l'entretien de la marge (elle passait à 336 ms avec `powf`).
///
/// Exemple : `pow_alpha(16)` vaut √16 · √√16 = 4 · 2 = 8, et 16^0,75 vaut bien 8 ; `pow_alpha(10)` vaut 5,623 ;
/// `pow_alpha(0)` vaut 0.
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
    pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI>;                // la famille `stats`, pas d'argument (D57)
    pub fn has(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId) -> bool;              // weight(…).is_some()
    pub fn links(&self, source_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<(NodeId, Count)>;                   // la tranche (famille, rôle), non triée
    pub fn links_all(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, Count)>;                                     // tous les rôles de la famille, fusionnés par cible
    pub fn links_typed(&self, source_node_id: NodeId, family: u8) -> Vec<(NodeId, NodeId, Count)>;                           // (rôle, cible, compte)
    pub fn sources(&self, target_node_id: NodeId, family: u8, role_node_id: NodeId) -> Vec<NodeId>;                          // la tranche ENTRANTE : qui pointe vers moi avec ce rôle
    pub fn out_count(&self, source_node_id: NodeId, family: u8) -> Count;                                                    // Σ des comptes sortants de la famille
    pub fn global_links_count(&self, family: u8) -> usize;                                                                   // le NOMBRE d'arêtes sortantes de la famille, toute la base
}
```

**Ce que chaque fonction réalise.** Toutes prennent la famille en argument, sauf `pmi` : c'est l'appelant qui dit laquelle il lit, et le PMI
n'existe que dans la famille statistique du `Layout` (D57). L'exemple : la table sortante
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
/// À quoi ça sert : lire le PMI en cache d'une arête de la famille statistique.
///
/// Exemple : (army, agent, build) donne le PMI posé par `global_pmi_update` (ou 0.0 avant le premier sommeil) ; il n'y a
/// pas d'argument famille : la clé est construite avec `self.layout.families.stats`.
///
/// Ce qu'elle fait : comme `weight`, avec la clé `Key::new(self.layout.families.stats, rôle, cible)`, en rendant le champ `pmi`
/// au lieu du compte.
pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « cette arête existe-t-elle ? » — la façade s'en sert pour les natures (« build est-il déclaré
/// verbe ? »), `compound.rs` pour `has_part`.
///
/// Exemple : (build, 2, est, verbe) est vrai après `declare(build, VERBE)` ; (army, 1, agent, dam) est faux ; (army, 1,
/// agent, build) est vrai même si `set` a ramené son compte à 0 : l'arête reste.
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

Le `set` et l'`accumulate` de l'étape 1 n'existent plus dans `Memory` : ce sont `set(…, famille, …)` et `link(…, famille, …)`, et c'est la
façade (§3.4) qui leur passe la famille comptée de la base, relue dans son `Layout` (`self.families().stats`, D58).

### 3.3 — `pmi.rs` : la marge, le PMI et `closests` — sur la famille statistique du `Layout`

```rust
impl Memory {
    pub fn margin(&self, node_id: NodeId) -> u64;                                                // une lecture de champ : Node.margin (0 si le nœud n'existe pas)
    pub(crate) fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI;   // inchangée depuis l'étape 1
    pub fn update_pmi(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError>;
    pub fn global_pmi_update(&mut self);                                                         // z_alpha resynchronisé, puis chaque arête de la famille stats, O(E)
    /// Voisins communs dans le MÊME (famille, rôle), harmonique (D21), dans la famille statistique.
    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)>;
}
```

**Ce que chaque fonction réalise.** Rien ici ne nomme une famille : chaque fonction lit `self.layout.families.stats`, le numéro que celui
qui a rempli la base a choisi à sa création. Que ce soit la famille 1 qui soit comptée est une décision rangée dans la base (D58) ;
`memory/` ne fait que la lire (D57).

```rust
// dans impl Memory
/// À quoi ça sert : la « masse » d'un nœud dans la famille statistique : tout ce qui en sort plus tout ce qui y entre,
/// en comptes de cette famille. C'est le `m_source` et le `m_target` de la formule du PMI, et c'est ton
/// `outbound_count + inbound_count` de l'étape 1 (D53 : stockée, pas recalculée — recalculer coûterait le degré du
/// nœud, une milliseconde sur un hub à un million d'arêtes).
///
/// Exemple : avec `layout.families.stats` = 1, les arêtes de famille 1 sortantes de army font 3 + 1 + 2, les entrantes font 4 :
/// `margin(army)` vaut 10 ; l'arête (2, est, notion) n'y compte pas ; `margin(agent)` vaut 0 (un rôle n'est ni source
/// ni cible d'une arête, il est dans la clé).
///
/// Ce qu'elle fait : `self.nodes.get(node_id).map(|node| node.margin).unwrap_or(0)`.
pub fn margin(&self, node_id: NodeId) -> u64 {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la formule du cours 09, inchangée, sous forme de fonction pure : quatre nombres entrent, le PMI
/// sort. `update_pmi` et `after_stats_write` l'appellent ; le test du cours la vérifie seule.
///
/// Exemple : `pmi_value(3, 10, 20, 100.0)` vaut ln 3 + ln 100 − ln 10 − 0,75 · ln 20 = 1,099 + 4,605 − 2,303 − 2,247
/// = 1,154 ; `pmi_value(1, 50, 50, 100.0)` donnerait −2,24 : rendu 0 ; `pmi_value(0, 10, 20, 100.0)` vaut 0.
///
/// Ce qu'elle fait : si le compte, une des deux marges ou `z_alpha` est nul, rend 0 ; sinon le logarithme du compte,
/// plus celui de `z_alpha`, moins celui de la marge source, moins `ALPHA` fois celui de la marge cible ; ramené à 0
/// s'il est négatif.
pub(crate) fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : recalculer le PMI d'une seule arête de la famille statistique (le test T2.15 et le cours). Depuis
/// D53 et D53.2, elle ne parcourt plus rien : deux champs et le `z_alpha` entretenu.
///
/// Exemple : army →agent→ build compte 3, `margin(army)` = 10, `margin(build)` = 20, `z_alpha` = 100 :
/// `update_pmi(army, agent, build)` écrit 1,154 dans le champ `pmi` de l'arête, et `pmi(army, agent, build)` le rend
/// ensuite ; `update_pmi(army, lieu, build)` rend `Err(NENode)` : pas d'arête.
///
/// Ce qu'elle fait : construit la clé `Key::new(self.layout.families.stats, rôle, cible)` ; lit le compte de l'arête dans la
/// table sortante (refus `NENode` si elle n'existe pas) ; lit les deux marges ; calcule la valeur avec `self.z_alpha` ;
/// l'écrit dans le champ `pmi` de l'arête, prise par `get_mut` (pas `entry` : une lecture qui rate ne crée rien).
pub fn update_pmi(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : le « sommeil » : tous les PMI des arêtes de la famille statistique, en temps proportionnel au
/// nombre d'arêtes. C'est `sleep()` côté façade.
///
/// Exemple : une base de trois arêtes de profil et une de nature : trois `update_pmi`, l'arête de nature garde `pmi`
/// à 0,0 ; T2.15 vérifie les quatre valeurs du cours 09 après `sleep()`.
///
/// Ce qu'elle fait : pose `self.z_alpha = self.z_alpha_recount()` — la resynchronisation qui efface les micro-écarts
/// de l'entretien par différence ; puis, pour chaque id, copie d'abord la liste de ses clés de la plage
/// `family(self.layout.families.stats)` dans un `Vec<Key>` (`Key` est `Copy` ; un `Vec` de références garderait l'emprunt
/// pendant `update_pmi` : E0502), puis appelle `update_pmi` sur chacune (`expect` : une arête lue dans `out` a toujours
/// un compte).
pub fn global_pmi_update(&mut self) {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « qui ressemble à ce nœud ? » : les nœuds qui partagent ses voisins dans le même rôle (D21), dans
/// la famille statistique. Le raisonneur (étape 5) et la façade l'appellent sans rien préciser : la famille vient du
/// `Layout`.
///
/// Exemple : math est associé à science (2) et calcul (3) ; physique à science (4) et calcul (1). Pour math, le seul
/// candidat est physique, avec un score de 1/(1/2 + 1/4) pour science plus 1/(1/3 + 1/1) pour calcul, soit 2,083.
///
/// Ce qu'elle fait : prend le nœud source, `s_node` (une liste vide s'il n'existe pas) ; une table `scores` de candidat
/// vers score. Pour chaque arête `edge_sv` de la plage `family(self.layout.families.stats)` de la table sortante de la source
/// (sa clé est `key_sv`, sa cible `v`), en sautant les comptes nuls : prend le nœud cible `v_node`, et dans sa table
/// entrante, la tranche de la même clé (même famille, même rôle) : ce sont tous les nœuds qui pointent vers `v` avec ce
/// rôle. La table entrante est une `Adj<Count>` : chaque entrée de la tranche est `(key_cv, &w_cv)`, un compte, pas un
/// `Edge`. Le candidat est `key_cv.node` ; on saute la source elle-même et les comptes nuls ; on ajoute au score du
/// candidat l'harmonique des deux comptes : 1 divisé par (1 sur le compte de `edge_sv` plus 1 sur `w_cv`). À la fin, la
/// table en liste.
pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
    todo!()
}
```

**Vert quand :** `cargo test --lib` (tes tests de `memory/tests.rs`, avec des **numéros** de famille définis dans le test : `const FAMILIES:
Families = Families { structure: 0, stats: 1, nature: 2, derived: 3 };` et `TEST_LAYOUT = Layout { families: FAMILIES, kind: KIND }` — le test
décide, pas `memory/`) : `link_adds_up_and_roles_are_slices`, `margin_and_z_alpha_follow_the_stats_family_only`
(une arête de la famille `FAMILIES.nature` ne bouge ni la marge ni `z_alpha` ; `z_alpha()` égal à `z_alpha_recount()` à 1e-9 ; `pmi(35, 31, 34)` vaut `Some(0.0)` avant
`global_pmi_update()` et un nombre ≥ 0 après), `closest_is_harmonic`.

### 3.4 — `lib.rs` : les deux tables (D55), la couche « résoudre » et le profil par ids (D56) — la façade relit ses familles dans la base (D58)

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

`Takalaya::new` prend le nom de la langue des textes (et, depuis le pas 2.4, les familles de la base, D58) : `Takalaya::new("fr", FAMILIES)`.
Il crée **deux tables** dans `Symbols`, dans cet ordre :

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
let mut t = Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 });
let (etre, temps, beau) = (t.intern("être")?, t.intern("temps")?, t.intern("beau")?);   // trois MOTS : 56, 57, 58
let (agent, attribut) = (t.role("agent")?, t.role("attribut")?);                       // deux NOMS DE RÔLE : 59 (créé), 20 (réservé)
t.event(etre, &[(agent, temps), (attribut, beau)])?;
let (partir, il) = (t.intern("partir")?, t.intern("il")?);
let passe = t.vocabulary_id("passé").unwrap();                                           // la VALEUR du rôle temps : 40, dans le vocabulaire
t.event(partir, &[(agent, il), (TEMPS, passe)])?;
```

Le mot « temps » (57) et le rôle `temps` (13) sont deux nœuds, parce que Cortex a appelé `intern` pour l'un et `role` ou la constante pour l'autre.

**Le bloc à copier dans `src/reserved.rs`**, sous l'import de `NodeId` (`LangId` s'importe de `crate`) :

```rust
/// VOCABULARY — le numéro de la table du vocabulaire dans `Symbols` : 0, parce que `Takalaya::new` la crée la première.
pub const VOCABULARY: LangId = 0;
/// VOCABULARY_NAME — le nom de cette table. `Takalaya::new` refuse qu'une langue de textes porte ce nom.
pub const VOCABULARY_NAME: &str = "vocabulaire";

/// takes_vocabulary_value — À quoi ça sert : dire si un rôle est « fermé », c'est-à-dire si sa valeur doit être un mot du
/// vocabulaire. Six rôles le sont : polarité (non), modalité (possible, obligatoire, souhaitable), temps (passé, futur),
/// aspect (en_cours), quant (tous, certains, aucun, la_plupart), cmp (=, >, <, ~, >=, <=). Leurs valeurs sont les
/// réservés 36 à 52. Pour tous les autres rôles, la valeur est un mot du texte.
/// Exemple : `takes_vocabulary_value(POLARITE)` rend vrai, donc `accumulate(pingouin, POLARITE, NON, 1)` passe et
/// `accumulate(pingouin, POLARITE, nn, 1)`, avec « nn » un mot du texte, sera refusé ; `takes_vocabulary_value(agent)` rend faux.
/// Ce qu'elle fait : rend `matches!(role_node_id, POLARITE | MODALITE | TEMPS | ASPECT | QUANT | CMP)`.
pub fn takes_vocabulary_value(role_node_id: NodeId) -> bool {
    todo!()
}
```

**Le bloc à copier dans `lib.rs`.** La variante d'erreur s'ajoute à ton `enum TakalayaError` ; les fonctions vont dans ton `impl Takalaya`.
Les exemples supposent la base complète du pas 4 (les 55 réservés aux ids 1 à 55), puis `intern("army")` → 56, `role("agent")` → 58.

```rust
#[derive(Debug, Error, PartialEq)]
pub enum TakalayaError {
    // … tes variantes Symbol, Memory, Io, Corrupt …
    /// NotInVocabulary — la valeur d'un rôle fermé n'est pas un mot du vocabulaire ; le texte est le nom de la valeur.
    #[error("absent du vocabulaire : {0}")]
    NotInVocabulary(String),
}

impl Takalaya {
    // ════ résoudre : une chaîne → un id ════

    /// intern — À quoi ça sert : résoudre un MOT du texte, en le créant s'il est neuf. C'est le tampon `notion_in`,
    /// dans la table de la langue des textes. (C'est l'ancien `notion`, devenu public : Cortex l'appelle.)
    /// Exemple : `intern("army")` rend 56 la première fois, 56 ensuite ; `intern("")` est refusé par `EmptyName`.
    /// Ce qu'elle fait : rend `self.notion_in(self.lang, text)`.
    pub fn intern(&mut self, text: &str) -> Result<NodeId, TakalayaError> {
        todo!()
    }

    /// id — À quoi ça sert : résoudre un mot du texte sans rien créer.
    /// Exemple : `id("army")` rend `Some(56)` ; `id("licorne")` rend `None`, et rien n'est créé.
    /// Ce qu'elle fait : rend `self.symbols.id_in(self.lang, text)`.
    pub fn id(&self, text: &str) -> Option<NodeId> {
        todo!()
    }

    /// role — À quoi ça sert : résoudre un NOM DE RÔLE, en le créant s'il est neuf, dans la table du vocabulaire.
    /// Exemple : `role("agent")` rend 58 la première fois ; `role("kind")` rend 1 ; `role("temps")` rend 13, même si le
    /// mot « temps » existe aussi dans la table des textes.
    /// Ce qu'elle fait, À CE PAS : rend `self.notion_in(VOCABULARY, name)`. Au pas 4, elle gagne la déclaration `rôle`.
    pub fn role(&mut self, name: &str) -> Result<NodeId, TakalayaError> {
        todo!()
    }

    /// vocabulary_id — À quoi ça sert : résoudre un nom du vocabulaire sans rien créer : un rôle, une nature
    /// (« verbe » → 33), une valeur de portée (« passé » → 40), un comparateur (« > » → 48).
    /// Exemple : `vocabulary_id("passé")` rend `Some(40)` ; `vocabulary_id("army")` rend `None` : c'est un mot, pas un
    /// nom du vocabulaire.
    /// Ce qu'elle fait : rend `self.symbols.id_in(VOCABULARY, name)`.
    pub fn vocabulary_id(&self, name: &str) -> Option<NodeId> {
        todo!()
    }

    // ════ sortir : un id → une chaîne ════

    /// name — À quoi ça sert : le nom d'un nœud, pour afficher.
    /// Exemple : `name(56)` rend `Some("army")` ; `name(13)` rend `Some("temps")` (sa seule étiquette est dans le
    /// vocabulaire) ; un composé rend `None`.
    /// Ce qu'elle fait : 1. cherche l'étiquette dans la langue des textes : `self.symbols.name_in(node_id, self.lang)` ;
    /// 2. si elle n'existe pas, prend la première étiquette du nœud, toutes tables : `.or_else(|| self.symbols.name(node_id))`.
    pub fn name(&self, node_id: NodeId) -> Option<&str> {
        todo!()
    }

    /// role_name — (privée) À quoi ça sert : le nom d'un rôle dans `render` et `to_text`, sans `Option` à déballer.
    /// Exemple : `role_name(58)` rend "agent" ; `role_name(1)` rend "kind".
    /// Ce qu'elle fait : rend `self.name(role_node_id).unwrap_or("?")` ; un rôle vient toujours de `role`, le « ? » ne se
    /// voit jamais.
    fn role_name(&self, role_node_id: NodeId) -> &str {
        todo!()
    }

    /// text_lang — À quoi ça sert : savoir dans quelle langue la base attend ses textes (T2.8 vérifie qu'elle survit à
    /// `save` et `load`).
    /// Exemple : une base créée par `new("fr")` rend "fr".
    /// Ce qu'elle fait : rend `self.symbols.lang_name(self.lang)`.
    pub fn text_lang(&self) -> &str {
        todo!()
    }

    // ════ la règle des rôles fermés, appliquée par les écritures ════

    /// check_value — (privée) À quoi ça sert : refuser la valeur d'un rôle fermé quand elle n'est pas un mot du
    /// vocabulaire. `accumulate`, `replace` (pas 3.4.5) et `compound` (pas 7) l'appellent avant d'écrire.
    /// Exemple : `check_value(POLARITE, 36)` rend `Ok(())` (36 = « non ») ; `check_value(POLARITE, nn)`, avec nn l'id du
    /// mot « nn », rend `Err(NotInVocabulary("nn"))` ; `check_value(58, n'importe quoi)` rend `Ok(())` (agent n'est pas fermé).
    /// Ce qu'elle fait : 1. si `takes_vocabulary_value(role_node_id)` est vrai ET que la première étiquette de la valeur
    /// n'est pas dans le vocabulaire (`self.symbols.lang_of(value_node_id) != Some(VOCABULARY)`) : rend
    /// `Err(NotInVocabulary(nom))`, avec `nom` = `self.name(value_node_id)`, ou `format!("#{value_node_id}")` si elle
    /// n'en a pas ; 2. sinon rend `Ok(())`.
    fn check_value(&self, role_node_id: NodeId, value_node_id: NodeId) -> Result<(), TakalayaError> {
        todo!()
    }
}
```

**Pour une autre langue que celle des textes**, la résolution prend la langue en argument : `intern_in("en", "cat")`, `candidates("en", "cat")`
(étape 7). Le reste de l'API ne change pas : il travaille sur des ids, qui sont les mêmes nœuds quelle que soit la langue.

#### 3.4.5 — Écrire et lire par ids : le profil, rôle explicite

**Ce qui disparaît de l'étape 1, et pourquoi.** `accumulate(s, t, n)`, `replace(s, t, n)`, `weight(s, t)`, `pmi(s, t)`, `links(s)`, `closests(s)`
prenaient des chaînes et cachaient le rôle `assoc`. Elles mesuraient des choses différentes sous des noms jumeaux : après « army agent build »
vu 3 fois et « army patient build » vu 2 fois, `weight("army", "build")` rendait 5 (tous rôles), `pmi("army", "build")` rendait rien (le rôle
`assoc` seul, jamais écrit). **Supprime-les toutes de ton `lib.rs`**, avec `accumulate_role`, `replace_role`, `weight_role`, `pmi_role`,
`links_role` : elles sont remplacées par les fonctions ci-dessous. Supprime aussi ton ancien `notion_count` et ton ancien
`global_links_count` : le bloc les redonne, et deux fonctions du même nom dans un `impl` ne compilent pas. `save` et `load` restent telles
quelles. `to_text` reste par chaînes, mais son corps change : l'ancien appelle `self.memory.links(id)`, et cette fonction de `Memory` prend
depuis le pas 3.2 une famille et un rôle (`links(source, family, role)`) ; `cargo build` s'arrête dessus. Son nouveau corps est dans le bloc
ci-dessous, en dernier.

**`accumulate` garde son nom, pas sa signature.** L'ancienne écrivait dans le rôle `assoc` sans le dire, et `accumulate_role` était la vraie
fonction. Il n'en reste qu'une : `accumulate(source, rôle, cible, n)`, par ids, le rôle en argument. La co-occurrence de l'étape 1 s'écrit
`accumulate(math, ASSOC, science, 2)` : le rôle est visible dans l'appel. (Le `link` de `Memory`, qui prend en plus la famille, est la couche du
dessous ; `accumulate` l'appelle avec la famille comptée de la base, `self.families().stats`.)

**Les deux règles de la façade.** Une écriture prend des ids déjà résolus ; elle vérifie la règle des rôles fermés (`check_value`) puis délègue à
`Memory` en lui passant la famille de sa fonction, **relue dans la base** (D58) : `accumulate` passe `self.families().stats`, la famille comptée
que celui qui a rempli la base a choisie à sa création. Aucune fonction n'écrit un numéro de famille. Une lecture prend des ids et rend des ids ;
un id inconnu rend rien ou une liste vide, jamais une panique.

**Où la façade trouve la famille : `families`.** C'est la première fonction du bloc. Elle relit les quatre numéros dans le `Layout` de la base,
`self.memory.layout().families`. Exemple : dans une base créée par `Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 })`,
`self.families().stats` vaut 1 ; dans une base créée avec `stats: 5`, il vaut 5, et `weight` lit la famille 5 sans qu'une ligne change.

**Un piège d'emprunt, dans les écritures.** `self.memory.link(source, self.families().stats, …)` demande `self.memory` en mutable pendant que
l'argument relit `self` : écris d'abord `let stats_family = self.families().stats;`, puis `self.memory.link(source, stats_family, …)`. Les lectures
(`&self` des deux côtés) n'ont pas ce problème.

**Quand utiliser `accumulate`, quand utiliser `event`** (D56). Un fait lu dans une phrase (« l'armée construit le barrage ») passe par `event` (pas 7) :
le composé est créé, et sa projection écrit elle-même `army →agent→ build` dans le profil. `accumulate` sert aux relations qui ne viennent pas d'une
phrase : la co-occurrence de deux mots dans une fenêtre (le rôle `ASSOC`), une entrée de dictionnaire. Appeler les deux pour la même phrase compterait
le fait deux fois.

Dans les exemples : `army` = 56, `build` = 57, `agent` = 58, `patient` = 59, `dam` = 60, après `accumulate(56, 58, 57, 3)` (army agent build,
3 fois) et `accumulate(56, 59, 57, 2)` (army patient build, 2 fois). Ce sont les ids de la base complète, où `new` a d'abord créé les 55
réservés (pas 4). **À ce pas, ta base n'a pas encore les réservés** : le premier mot interné reçoit l'id 1. Mesuré sur une base au pas 3.4.5,
`intern("army")`, `intern("build")`, `role("agent")`, `role("patient")`, `intern("dam")` rendent 1, 2, 3, 4, 5, et `allocated()` vaut ensuite 6.
Les tests ne dépendent pas de ces valeurs : ils relisent les ids par `id` et `vocabulary_id`.

**Le bloc à copier dans `lib.rs`.** Ces fonctions vont dans ton `impl Takalaya` (pas dans un second `impl` : copie l'intérieur du bloc) ;
`sorted_by_count` va **après** l'accolade fermante de l'`impl`, au niveau du fichier. Chaque `todo!()` est à remplacer par ton code ; tant qu'il
est là, le fichier compile et la fonction s'arrête si on l'appelle.

```rust
impl Takalaya {
    // ════ la disposition de la base ════

    /// families — À quoi ça sert : les numéros de famille de cette base, choisis par celui qui l'a remplie, à sa création (D58).
    /// Toute fonction de la façade qui parle à `Memory` y lit sa famille : aucune n'en écrit le numéro.
    /// Exemple : après `Takalaya::new("fr", Families { structure: 0, stats: 1, nature: 2, derived: 3 })`, `families().stats` vaut 1 ;
    /// une base rechargée par `load` rend les mêmes quatre numéros, lus dans le fichier.
    /// Ce qu'elle fait : rend `self.memory.layout().families` (`Families` est `Copy`).
    pub fn families(&self) -> Families {
        todo!()
    }

    // ════ écrire : par ids, le rôle toujours en argument ════

    /// accumulate — À quoi ça sert : ajouter `count` au lien `source →rôle→ cible` du profil. C'est la seule écriture du
    /// profil, et le rôle est toujours un argument.
    /// Exemple : `accumulate(56, 58, 57, 3)` puis `accumulate(56, 58, 57, 1)` : le compte de army →agent→ build vaut 4.
    /// `accumulate(56, POLARITE, nn, 1)`, avec « nn » un mot du texte, est refusé par `NotInVocabulary("nn")`.
    /// `accumulate(56, 58, 56, 1)` (army agent army) est refusé par `Memory(Reflexive)`, l'erreur de `Memory`.
    /// Ce qu'elle fait : 1. `self.check_value(role_node_id, target_node_id)?` ;
    /// 2. `let stats_family = self.families().stats;` (avant l'appel : voir le piège d'emprunt) ;
    /// 3. `self.memory.link(source_node_id, stats_family, role_node_id, target_node_id, count)?` — le `?` convertit le
    ///    `MemoryError` en `TakalayaError` (le `#[from]` de l'enum) ; 4. rend `Ok(())`.
    pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        todo!()
    }

    /// replace — À quoi ça sert : remplacer le compte d'un lien au lieu de l'ajouter : une correction humaine.
    /// Exemple : après les deux écritures, `replace(56, 58, 57, 10)` : `weight(56, 58, 57)` vaut 10 (pas 13), et
    /// `weight_all(56, 57)` vaut 12 (10 en agent + 2 en patient).
    /// Ce qu'elle fait : comme `accumulate`, avec `self.memory.set(…)` au lieu de `self.memory.link(…)`.
    pub fn replace(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        todo!()
    }

    /// sleep — À quoi ça sert : le « sommeil » (D38) : recalculer le PMI de toutes les arêtes du profil. Le PMI est rangé
    /// dans chaque arête sortante (`Edge.pmi`) et n'est pas mis à jour à chaque écriture : `sleep` le remet à jour d'un coup.
    /// Exemple : avant `sleep()`, `pmi(56, 58, 57)` rend `Some(0.0)` (jamais calculé) ; après, un nombre (T2.15 vérifie
    /// les quatre valeurs du cours 09).
    /// Ce qu'elle fait : `self.memory.global_pmi_update()` — sans argument : `memory/` lit la famille comptée dans le
    /// `Layout` de la base (`layout.families.stats`, D57, D58).
    pub fn sleep(&mut self) {
        todo!()
    }

    // ════ lire : par ids ════

    /// weight — À quoi ça sert : le compte d'un lien du profil pour UN rôle précis : combien de fois `accumulate` a écrit
    /// `source →rôle→ cible`.
    /// La famille n'est pas un argument : `weight` lit là où `accumulate` écrit, dans la famille comptée. Son numéro est rangé
    /// dans la base (D58) et se relit par `self.families().stats`. Avec les familles des tests (`stats: 1`), `Memory::weight`
    /// reçoit (56, 1, 58, 57) : il cherche l'arête (famille 1, rôle agent, cible build) dans la table sortante d'army.
    /// Le rôle, lui, est un argument : c'est la question de l'appelant (agent ? patient ?). L'appelant l'a résolu avant, par
    /// `role("agent")` ou `vocabulary_id("agent")` (§3.4.4), et `weight` le passe tel quel à `Memory::weight`.
    /// Exemple : `weight(56, 58, 57)` (army agent build) rend `Some(3)` ; `weight(56, 58, 60)` (army agent dam) rend `None`.
    /// Ce qu'elle fait : rend `self.memory.weight(source_node_id, self.families().stats, role_node_id, target_node_id)`.
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        todo!()
    }

    /// weight_all — À quoi ça sert : le compte d'un lien, TOUS rôles additionnés ; le nom le dit.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Exemple : `weight_all(56, 57)` (army → build) rend `Some(5)` : 3 en agent + 2 en patient ; `weight_all(56, 60)` rend `None`.
    /// Ce qu'elle fait : rend `self.memory.weight_all(source_node_id, self.families().stats, target_node_id)`.
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count> {
        todo!()
    }

    /// pmi — À quoi ça sert : le PMI rangé dans l'arête d'un rôle précis : à quel point ce lien est plus fréquent que le
    /// hasard (le cours 09). Rempli par `sleep`, ou à chaque écriture à l'étape 10.
    /// Exemple : `pmi(56, ASSOC, 57)` rend `None` : aucun lien `assoc` n'a été écrit ; après `sleep()`, `pmi(56, 58, 57)`
    /// rend un nombre.
    /// Ce qu'elle fait : rend `self.memory.pmi(source_node_id, role_node_id, target_node_id)` — pas de famille : le PMI
    /// n'existe que dans la famille comptée, que `memory/` lit dans le `Layout` (D57, D58).
    pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI> {
        todo!()
    }

    /// links — À quoi ça sert : les cibles d'un rôle, avec leurs comptes, les plus fortes d'abord.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Le rôle est un argument, comme pour `weight` : l'appelant l'a résolu par `role` ou `vocabulary_id`, et `links` le passe
    /// tel quel à `Memory::links`.
    /// Exemple : `links(56, 58)` (army, agent) rend `[(57, 3)]` ; `links(56, lieu)` rend `[]`.
    /// Ce qu'elle fait : rend `sorted_by_count(self.memory.links(source_node_id, self.families().stats, role_node_id))`.
    pub fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)> {
        todo!()
    }

    /// links_all — À quoi ça sert : les cibles, tous rôles additionnés, les plus fortes d'abord.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Exemple : `links_all(56)` rend `[(57, 5)]`.
    /// Ce qu'elle fait : rend `sorted_by_count(self.memory.links_all(source_node_id, self.families().stats))`.
    pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)> {
        todo!()
    }

    /// closests — À quoi ça sert : les nœuds dont le profil ressemble à celui de la source, avec leur score, les plus
    /// proches d'abord. Rend tous les candidats : c'est l'appelant qui garde les k premiers (D20).
    /// Exemple : avec math →assoc→ science 2, math →assoc→ calcul 3, physique →assoc→ science 4, physique →assoc→ calcul 1,
    /// `closests(math)` rend `[(physique, 4/3 + 0,75)]` (le score se calcule dans `Memory::closests`, pas 3.3).
    /// Ce qu'elle fait : 1. `let mut results = self.memory.closests(source_node_id);` (la famille vient du `Layout`, D57, D58) ;
    /// 2. trie par score décroissant avec `total_cmp` (un `f32` n'a pas d'ordre total : `cmp` n'existe pas), puis par id
    ///    croissant à score égal ; 3. rend `results`.
    pub fn closests(&self, source_node_id: NodeId) -> Vec<(NodeId, f32)> {
        todo!()
    }

    /// notion_count — À quoi ça sert : le nombre de nœuds nommés. Un rôle créé au run (« agent ») compte ; les 55 réservés,
    /// à partir du pas 4, ne comptent pas.
    /// Exemple : une base neuve rend 0 ; après l'exemple, 5 (army, build, dam, agent, patient).
    /// Ce qu'elle fait, À CE PAS : rend `self.symbols.notion_count()`. Au pas 4, quand `new` crée les 55 réservés, elle
    /// devient `self.symbols.notion_count() - RESERVED.len()` : le tableau `RESERVED` n'existe qu'à partir de ce pas.
    pub fn notion_count(&self) -> usize {
        todo!()
    }

    /// global_links_count — À quoi ça sert : le nombre d'arêtes du profil, dans toute la base.
    /// La famille n'est pas un argument, comme pour `weight` : c'est la famille comptée, `self.families().stats`.
    /// Exemple : après l'exemple, 2 : army →agent→ build et army →patient→ build sont deux arêtes.
    /// Ce qu'elle fait : rend `self.memory.global_links_count(self.families().stats)`.
    pub fn global_links_count(&self) -> usize {
        todo!()
    }

    /// allocated — À quoi ça sert : le prochain id libre, pour les tests (« une partie invalide n'a pas consommé d'id »).
    /// Exemple, à ce pas : une base neuve rend 1 ; après l'exemple, 6. Au pas 4, une base neuve rend 56 (les 55 réservés ont
    /// pris 1 à 55) et l'exemple mène à 61.
    /// Ce qu'elle fait : rend `self.ids.allocated()`. C'est un relais d'une ligne : le compteur d'ids est `IdSpace`, dans
    /// `ids.rs`, et son `allocated` est déjà écrit depuis le pas 1.1. `Symbols` ne connaît pas ce compteur : il range des noms.
    pub fn allocated(&self) -> u32 {
        todo!()
    }

    /// memory — À quoi ça sert : laisser les tests d'intégration lire la couche du dessous.
    /// Exemple : `t.memory().links_all(56, t.families().stats)` rend les mêmes liens que `t.links_all(56)`, sans le tri.
    /// Ce qu'elle fait : rend `&self.memory`.
    pub fn memory(&self) -> &Memory {
        todo!()
    }

    /// to_text — À quoi ça sert : la forme lisible de la base, pour un humain qui la relit et pour T1.12 : chaque notion
    /// nommée, triée par nom, et sous elle ses liens du profil, les plus forts d'abord. Elle reste par chaînes : c'est une
    /// sortie, Cortex ne la lit pas.
    /// Exemple : après `assoc_s("math", "science", 2)`, `assoc_s("math", "calcul", 3)`, `accumulate_s("army", "agent", "build", 3)`
    /// et `accumulate_s("army", "patient", "build", 2)`, elle rend ces 12 lignes (mesuré à ce pas) :
    /// `agent` / `army` / `  --agent--> build 3` / `  --patient--> build 2` / `assoc` / `build` / `calcul` / `math` /
    /// `  calcul 3` / `  science 2` / `patient` / `science`.
    /// Une notion sans lien sortant a sa ligne seule (build, calcul). « assoc » a la sienne à ce pas, parce que `assoc_s`
    /// l'a créé comme un rôle neuf ; au pas 4, c'est le réservé n° 2 et `to_text` le saute.
    /// Ce qu'elle fait :
    ///   1. `let mut names: Vec<(NodeId, &str)> = self.symbols.notions().filter_map(|(node_id, _)| self.name(node_id).map(|name| (node_id, name))).collect();`
    ///      — `notions()` donne chaque nœud nommé ; `self.name` prend son nom dans la langue des textes s'il en a un ;
    ///   2. trie `names` par nom : `names.sort_by_key(|&(_, name)| name);` ;
    ///   3. pour chaque `(node_id, name)` : écrit `name` puis `'\n'` ; prend ses arêtes du profil,
    ///      `self.memory.out(node_id).unwrap().family(self.families().stats)` (le `unwrap` est sûr : `notion_in` a fait `touch`,
    ///      donc tout nœud nommé a sa table sortante), et en fait des triplets `Vec<(&str, &str, Count)>` :
    ///      `(self.role_name(key.role()), self.name(key.node).unwrap_or("?"), edge.count)` ;
    ///   4. trie les triplets par compte décroissant, puis par nom de cible croissant (le même `sort_by` que `sorted_by_count`,
    ///      sur `.2` puis `.1`) ;
    ///   5. écrit chaque triplet sur une ligne : `format!("  {cible} {compte}\n")` si le nom du rôle est "assoc" (le format de
    ///      l'étape 1, que T1.12 cherche : « calcul 3 »), `format!("  --{rôle}--> {cible} {compte}\n")` sinon ;
    ///   6. rend le texte.
    pub fn to_text(&self) -> String {
        todo!()
    }
}

/// sorted_by_count — À quoi ça sert : le tri D19, écrit une fois pour `links` et `links_all`. Fonction libre, après l'`impl`.
/// À compte égal, on départage par id et non par nom : le tri par nom est de la présentation, il appartient à l'appelant.
/// Exemple : `[(57, 2), (60, 5), (58, 2)]` rend `[(60, 5), (57, 2), (58, 2)]`.
/// Ce qu'elle fait : 1. `results.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));` —
/// compte décroissant (`right` avant `left`), puis id croissant ; 2. rend `results`. Le paramètre est `mut` parce
/// qu'on trie le `Vec` reçu sur place.
fn sorted_by_count(mut results: Vec<(NodeId, Count)>) -> Vec<(NodeId, Count)> {
    todo!()
}
```

**`to_text` change encore deux fois.** Au pas 4, elle saute les 55 réservés ; au pas 7, elle affiche les composés. Chacun de ces pas porte
sa retouche.

**Les tests jouent le rôle de Cortex.** Les tests écrivent avec des chaînes (« army », « agent ») pour rester lisibles ; une aide les résout en
ids, puis appelle l'API par ids. Ces aides sont dans `code/tests/common/`, un fichier par étape, et chaque fichier de test n'inclut que ceux de son
étape : il compile dès que les fonctions de son pas existent. Celles du profil sont dans `common/profile.rs` (le trait `Profil`), et
`tests/takalaya.rs` n'inclut que lui. Exemple : `t.accumulate_s("army", "agent", "build", 1)` appelle `intern("army")` (56), `role("agent")`
(58), `intern("build")` (57), puis `accumulate(56, 58, 57, 1)`. `t.assoc_s(s, c, n)` est `accumulate_s(s, "assoc", c, n)` : le rôle est écrit en toutes
lettres. Ces fichiers ne sont pas dans `src/` : takalaya n'a pas d'API par chaînes. Tu n'as rien à y écrire.

**L'état de `lib.rs` à la fin de ce pas.**

```rust
pub mod ids;  pub mod memory;  pub mod reserved;  pub mod symbols;

use ids::IdSpace;
use memory::{Layout, Memory, MemoryError};                                    // Skeleton : à partir du pas 5
pub use memory::Families;                                                     // D58 : Cortex et les tests construisent leurs familles
pub use reserved::*;
use symbols::{SymbolError, Symbols};

#[derive(Debug, Error, PartialEq)]
pub enum TakalayaError { Symbol(#[from] SymbolError), Memory(#[from] MemoryError), Io(String), Corrupt(String), NotInVocabulary(String) }   // NotANumber : étape 4

#[derive(Archive, Serialize, Deserialize)]                                    // pas de Default : une base n'a pas de langue par défaut (D55)
pub struct Takalaya { ids: IdSpace, symbols: Symbols, memory: Memory, lang: LangId }

impl Takalaya {
    pub fn new(lang_name: &str, families: Families) -> Takalaya              // pas 1.4 ; `families` : pas 2.4 ; les 55 réservés : pas 4
    fn notion_in(…)                                                           // pas 1.4 (la ligne declare(NOTION) : pas 4)
    pub fn intern / id / role / vocabulary_id / name / text_lang ; fn role_name / check_value     // pas 3.4.4 (la déclaration `rôle` : pas 4)
    pub fn families / accumulate / replace / weight / weight_all / pmi / links / links_all / closests / notion_count / global_links_count / allocated / memory / sleep   // pas 3.4.5
    pub fn to_text                                                            // pas 3.4.5 (les réservés sautés : pas 4 ; les composés : pas 7)
    pub fn save / load                                                        // étape 1
    fn declare / has_nature ; pub fn is / members / role_count               // pas 4
    pub fn compound / event / group / find / compound_count / is_compound / skeleton_of / head / parts / occurrences / is_top_level / render   // pas 7
    pub fn matching                                                           // pas 8
}
fn sorted_by_count(…)                                                         // pas 3.4.5
```

**`role` s'écrit en deux temps.** Au pas 3.4, `role` = `self.notion_in(VOCABULARY, name)` ; au pas 4, il gagne
`if !self.has_nature(node_id, ROLE) { self.declare(node_id, ROLE)?; }`.

**Vert quand :** **`cargo test --test takalaya` → 19/20** à ce pas, **20/20 au pas 4** (les tests passent par `common/profile.rs`). Le test qui
attend, T1.10, compte les notions après trois `assoc_s` et attend 4 (math, science, calcul, physique). À ce pas, la base n'a pas encore ses
55 réservés : `assoc_s` appelle `role("assoc")`, qui crée « assoc » comme un rôle neuf, et `notion_count` rend 5. Au pas 4, « assoc » est le
réservé n° 2, créé par `new`, et `notion_count` ne compte plus les réservés : 4. `cargo test --lib` (10 tests de `symbols.rs` ;
tes tests de memory : une aide `base(count: NodeId) -> Memory` qui `touch` `1..=count` ; rôle `ASSOC` ; `NENode` sur un id inconnu ; le miroir lu
dans `in`), et :

```rust
    #[test]
    fn link_adds_up_and_roles_are_slices() {
        let mut memory = base(40);                             // base() : Memory::new(TEST_LAYOUT), une const DU TEST, et touch(1..=40)
        memory.link(35, FAMILIES.stats, 31, 34, 1).unwrap();   // FAMILIES : la const du test (pas 2.4) — le test décide des numéros
        memory.link(35, FAMILIES.stats, 32, 34, 2).unwrap();
        assert_eq!(memory.weight(35, FAMILIES.stats, 31, 34), Some(1));
        assert_eq!(memory.weight_all(35, FAMILIES.stats, 34), Some(3));
        assert_eq!(memory.weight(34, FAMILIES.stats, 31, 35), None);   // dirigé
        assert_eq!(memory.links(35, FAMILIES.stats, 31), vec![(34, 1)]);
        assert_eq!(memory.global_links_count(FAMILIES.stats), 2);
    }
```

---

## Pas 4 — `lib.rs` : les natures, et les 55 réservés posés par `new`

**Ce que tu fais dans ce pas** — tout se passe dans `lib.rs` :

1. tu ajoutes le tableau `RESERVED` (les 55 noms du vocabulaire) ;
2. tu écris deux fonctions privées, `declare` (écrire une nature) et `has_nature` (la lire) ;
3. tu complètes `new` : elle crée les 55 réservés et leur donne leurs natures ;
4. tu ajoutes une ligne à `notion_in`, une à `role`, et un filtre à `to_text` ;
5. tu écris trois fonctions publiques : `is`, `members`, `role_count`.

Rien ne change dans `memory/` : une nature s'écrit avec le `link` que tu as déjà (pas 3.1), et se lit avec `has` et `sources` (pas 3.2).

**La base qui sert d'exemple jusqu'au pas 8.** `let mut t = Takalaya::new("en", FAMILIES);` (les familles des tests : `structure` 0,
`stats` 1, `nature` 2, `derived` 3) crée les 55 réservés, ids 1 à 55. Puis
`t.intern("build")` → 56, `t.intern("army")` → 57, `t.intern("dam")` → 58, `t.role("agent")` → 59, `t.role("patient")` → 60.

### 4.1 — Ce qu'est une nature, et où elle est rangée

**Une nature, c'est la catégorie d'un nœud** : « build est un verbe », « army est une notion », « agent est un rôle ». Cortex s'en sert pour
filtrer : `matching` (pas 8) peut demander « seulement les événements » ; `event` (pas 7) déclare que sa tête est un verbe.

**Une nature est une arête ordinaire**, dans la famille des natures de la base (`families.nature` : le numéro 2 dans la base de
l'exemple), avec le rôle `est` (l'id 4), vers le nœud de la nature (`verbe` est l'id 33). Après « build est un verbe », sur le disque :

```
out[56] : (2, est, 33) compte 1      ← dans la table sortante de build : « build est un verbe »
in[33]  : (2, est, 56) compte 1      ← le miroir, dans la table entrante de verbe
```

Le miroir rend une question gratuite : « quels sont tous les verbes ? » est la tranche `(2, est)` de la table entrante de 33, c'est-à-dire
`self.memory.sources(VERBE, self.families().nature, EST)`.

**Pourquoi ces fonctions vont dans `lib.rs` et pas dans un fichier de `memory/`.** Pour `Memory`, `(2, 4, 33)` est un triplet de nombres comme
un autre : il ne sait pas que 2 veut dire « nature » ni que 4 veut dire « est » (D54). Celui qui le sait, c'est la façade : elle lit dans la
base quelle famille porte les natures (`self.families().nature`, D58), et elle connaît le rôle `EST` par `reserved.rs`. Donc `declare` et
`has_nature` sont des méthodes de `Takalaya`, privées : Cortex ne les appelle pas directement.

**Un composé n'a jamais d'arête de nature.** L'événement « l'armée construit le barrage » (le composé 61, créé au pas 7) est un événement
**parce que sa tête, build, est un verbe**. Rien n'est écrit sur 61 : sa nature se déduit en lisant sa tête. Sur 100 000 phrases, cela fait
100 000 arêtes de moins. La règle de déduction :

| on demande si le composé est un… | il l'est si sa tête est un… |
|---|---|
| événement (24) | verbe (33) |
| groupe (25) | nom (34) |
| quantité (26) | unité (35) |
| composé (23) | (il suffit qu'il ait une tête) |

Les composés n'existent qu'au pas 7. **Au pas 4, `has_nature` ne lit donc que l'arête** ; la déduction par la tête s'ajoute au pas 7
(`self.memory.head` n'existe qu'au pas 5).

### 4.2 — Les 55 réservés

**Un réservé est un nom dont la base a besoin avant tout texte** : les rôles de structure (`kind`, `assoc`, `est`, `temps`…), les natures
(`réservé`, `notion`, `verbe`, `rôle`…), les valeurs de portée (`non`, `passé`, `tous`…) et les comparateurs (`=`, `>`…). `new` les crée **en
premier**, dans l'ordre du tableau `RESERVED` : le premier nom reçoit l'id 1, le dernier 55. C'est ce qui rend vraies les constantes de
`reserved.rs` : `KIND = 1` parce que « kind » est le premier du tableau, `VERBE = 33` parce que « verbe » est le 33ᵉ. Si tu changes l'ordre du
tableau, toutes les constantes deviennent fausses.

Chaque réservé reçoit ensuite deux natures possibles : tous sont `réservé` (21), et les 23 qui sont des rôles (1 à 20, puis 53 à 55, ce que dit
`is_reserved_role`) sont aussi `rôle` (28). **Piège** : `réservé` lui-même ne peut pas être déclaré `réservé`, car ce serait l'arête
`21 → 21`, refusée par `Memory` (`Reflexive`). On le saute.

À recopier tel quel (ce sont des données, pas du code à inventer), **dans `lib.rs`, au niveau du fichier**, juste après
`pub const ALPHA`, hors de l'`impl Takalaya`. **`reserved.rs` ne change pas à ce pas** : ses constantes (`KIND = 1`… `AXE = 55`) et
`RESERVED_COUNT` y sont depuis le pas 2.1 ; le tableau ne fait que créer, dans cet ordre, les nœuds que ces constantes désignent déjà.
Avant ce pas, `KIND` valait 1 mais aucun nœud 1 n'existait ; après, le nœud 1 existe et s'appelle « kind ».


```rust
/// Les 55 noms réservés, dans l'ordre de leurs ids : le premier reçoit l'id 1, le dernier l'id 55.
/// Chaque constante de `reserved.rs` vaut la position de son nom ici (KIND = 1 ↔ "kind", AXE = 55 ↔ "axe").
pub const RESERVED: [&str; 55] = [
    // rôles 1..=20
    "kind", "assoc", "is_a", "est", "dénote", "de", "traduit", "≈", "instance", "exception",
    "polarité", "modalité", "temps", "aspect", "quant", "valeur", "cmp", "contexte", "tête", "attribut",
    // natures 21..=35
    "réservé", "notion", "composé", "événement", "groupe", "quantité", "nombre", "rôle", "individu",
    "schéma", "motif", "langue", "verbe", "nom", "unité",
    // valeurs de portée 36..=46 (étape 4)
    "non", "possible", "obligatoire", "souhaitable", "passé", "futur", "en_cours", "tous", "certains", "aucun", "la_plupart",
    // comparateurs 47..=52 (étape 4)
    "=", ">", "<", "~", ">=", "<=",
    // rôles de comparaison 53..=55
    "supérieur", "inférieur", "axe",
];
```

### 4.3 — Les fonctions

**Où les mettre.** Toutes vont dans ton `impl Takalaya` existant, pas dans un second `impl` :
- `new` **remplace** ta fonction `new` du pas 3.4 (les deux boucles s'ajoutent à la fin, avant de rendre la struct) ;
- `declare`, `has_nature`, `is`, `members`, `role_count` sont **nouvelles** : place-les ensemble, par exemple dans une section
  `// ════ les natures ════` juste après `families` ;
- `notion_count` **remplace** le corps écrit au §3.4.5.

```rust
/// À quoi ça sert : écrire « ce nœud est un … ». C'est la seule façon de poser une nature. Rien ne la retire :
/// il n'y a pas de fonction inverse.
///
/// Exemple : `declare(56, VERBE)` écrit (2, est, 33) dans la table sortante de build, et le miroir dans la
/// table entrante de verbe. L'appeler une seconde fois fait passer le compte de l'arête à 2 : sans effet, puisque
/// `has_nature` ne regarde que la présence de l'arête. `declare(21, RESERVE)` est refusé par `MemoryError::Reflexive`.
///
/// Ce qu'elle fait : deux lignes, `let nature_family = self.families().nature;` puis
/// `self.memory.link(node_id, nature_family, EST, nature_node_id, 1)` (la famille lue avant l'emprunt mutable de
/// `self.memory`, §3.4.5). L'erreur de `Memory` (un nœud qui n'existe pas, un lien d'un nœud vers lui-même) est
/// rendue telle quelle.
fn declare(&mut self, node_id: NodeId, nature_node_id: NodeId) -> Result<(), MemoryError> {
    todo!()
}

/// À quoi ça sert : répondre « ce nœud est-il un … ? ».
///
/// Exemple : `has_nature(56, VERBE)` est vrai après `declare(56, VERBE)` ; `has_nature(57, VERBE)` est faux ;
/// `has_nature(1, ROLE)` est vrai (posé par `new`).
///
/// Ce qu'elle fait, À CE PAS : rend `self.memory.has(node_id, self.families().nature, EST, nature_node_id)`.
/// Au pas 7, elle gagne la déduction par la tête pour les composés (le tableau du §4.1).
fn has_nature(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
    todo!()
}

/// À quoi ça sert : créer une base vide, prête à recevoir des textes en `lang_name`, avec ses 55 réservés aux ids
/// 1 à 55 et leurs natures.
///
/// Exemple : après `new("en", FAMILIES)` : `allocated()` vaut 56 (le prochain id libre) ; `vocabulary_id("kind")` vaut 1 et
/// `vocabulary_id("axe")` 55 ; `is(1, ROLE)` et `is(1, RESERVE)` sont vrais ; `is(33, ROLE)` est faux (verbe est une
/// nature, pas un rôle) ; `notion_count()` vaut 0 ; `role_count()` vaut 23.
///
/// Ce qu'elle fait :
///   1. Ce qu'elle fait déjà depuis le pas 3.4 : refuser "vocabulaire", vérifier `families.are_distinct()` (pas 2.4),
///      créer les deux tables, construire la struct avec `Memory::new(Layout { families, kind: KIND })`.
///      La struct doit être dans une variable mutable (`let mut takalaya = Takalaya { … };`) : on écrit dedans ensuite.
///   2. Pour chaque nom de `RESERVED`, dans l'ordre : `let node_id = takalaya.ids.next();` ;
///      `takalaya.memory.touch(node_id);` ; `takalaya.symbols.bind(VOCABULARY, nom, node_id)`.
///      Pas `notion_in` : elle déclarerait chaque réservé `notion`, alors que le nœud `notion` (22) n'existe pas
///      encore pendant les 21 premiers tours.
///   3. Une fois les 55 créés, pour chaque `node_id` de 1 à `RESERVED_COUNT` : si `node_id != RESERVE`,
///      `declare(node_id, RESERVE)` ; si `is_reserved_role(node_id)`, `declare(node_id, ROLE)`. Cette boucle vient après
///      la première parce qu'une arête exige que sa cible existe : déclarer `kind` (1) rôle demande que 28 existe.
///   4. Rend `takalaya`.
/// Les `unwrap()` sur `bind` et `declare` sont justifiés ici : ces écritures ne peuvent pas échouer (tous les nœuds
/// existent, aucune n'est réflexive) ; si elles échouaient, ce serait un bug de `new` lui-même.
pub fn new(lang_name: &str, families: Families) -> Takalaya {
    todo!()
}

/// À quoi ça sert : la même question que `has_nature`, pour Cortex. La nature est une constante de `reserved.rs`
/// (`VERBE`, `ROLE`…) ou un id obtenu par `vocabulary_id("verbe")`.
///
/// Exemple : `is(57, NOTION)` est vrai (army a été créé par `intern`) ; `is(59, ROLE)` est vrai ; `is(57, ROLE)` est faux.
///
/// Ce qu'elle fait : rend `self.has_nature(node_id, nature_node_id)`.
pub fn is(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
    todo!()
}

/// À quoi ça sert : la liste de tous les nœuds qui ont cette nature.
///
/// Exemple : `members(ROLE)` donne les 23 rôles réservés, puis 59 et 60 (agent, patient) : 25 ids, triés.
/// `members(VERBE)` donne une liste vide tant qu'aucun `event` n'a déclaré de verbe (pas 7).
///
/// Ce qu'elle fait : prend `self.memory.sources(nature_node_id, self.families().nature, EST)` (la tranche entrante de la nature) ;
/// la trie par id (`sort`) ; la rend.
pub fn members(&self, nature_node_id: NodeId) -> Vec<NodeId> {
    todo!()
}

/// À quoi ça sert : le nombre de rôles connus.
///
/// Exemple : une base neuve donne 23 (les 20 rôles 1 à 20, plus supérieur, inférieur, axe) ; après `role("agent")`, 24.
///
/// Ce qu'elle fait : rend `self.memory.sources(ROLE, self.families().nature, EST).len()`.
pub fn role_count(&self) -> usize {
    todo!()
}

/// notion_count — la retouche de ce pas. À quoi ça sert : le nombre de nœuds nommés, sans les 55 réservés que `new` crée
/// désormais. Un rôle créé au run (« agent ») compte toujours.
///
/// Exemple : après `new("en", FAMILIES)`, 0 (les 55 réservés sont nommés mais ne comptent pas) ; après `assoc_s("math",
/// "science", 1)`, 2 : « assoc » est le réservé n° 2, il n'est plus créé à la volée (T1.10 passe à ce pas).
///
/// Ce qu'elle fait : rend `self.symbols.notion_count() - RESERVED.len()` — remplace le corps écrit au §3.4.5.
pub fn notion_count(&self) -> usize {
    todo!()
}
```

**Les retouches** (en plus de `notion_count`, ci-dessus).

- Dans `notion_in`, après le `bind`, ajoute `self.declare(node_id, NOTION)?;` : toute notion créée par le tampon est déclarée `notion`.
  Exemple : après `intern("army")`, `is(57, NOTION)` est vrai, et `members(NOTION)` contient 57.
- Dans `role`, après le `notion_in(VOCABULARY, name)`, ajoute
  `if !self.has_nature(node_id, ROLE) { self.declare(node_id, ROLE)?; }` puis rends `Ok(node_id)`.
  Exemple : `role("agent")` crée 59 et le déclare rôle ; le rappeler rend 59 sans redéclarer ; `role("kind")` rend 1, déjà rôle.
- Dans `to_text`, à l'étape 1 (la liste des noms), ajoute `.filter(|&(node_id, _)| node_id > RESERVED_COUNT)` entre `notions()` et le
  `filter_map` : les 55 réservés sont nommés, mais ce sont des mots du vocabulaire, pas du contenu de la base.
  Exemple : sur l'exemple du bloc `to_text` du §3.4.5, la ligne `assoc` disparaît (réservé n° 2) ; `agent` et `patient` restent, créés
  par `role` après les 55. Il reste 11 lignes (mesuré).

**Vert quand :** `cargo test --test roles` → **10/10**, et `cargo test --test takalaya` → **20/20** (T1.10 passe : « assoc » est réservé). Ce que chaque
test de `roles` vérifie :

- **T2.1** — les ids des réservés : `vocabulary_id("kind")` vaut 1 … `vocabulary_id("axe")` vaut 55 ; `kind` est réservé et rôle, `verbe` est
  réservé mais pas rôle ; `id("kind")` rend rien (un nom du vocabulaire n'est pas un mot des textes) ; `notion_count()` et `global_links_count()`
  valent 0 (les natures ne sont pas dans le profil).
- **T2.2 à T2.4** — le profil par rôle (pas 3.4.5) : une tranche par rôle, deux rôles font deux arêtes, un rôle inconnu à la lecture ne crée rien.
- **T2.5** — `closests` ne compte que les voisins communs dans le même rôle : renard est proche de chat (tous deux agents de courir), pas souris.
- **T2.6** — les natures se lisent : army et build sont des notions ; agent est un rôle et une notion ; `role_count()` vaut 24.
- **T2.7** — les erreurs des couches remontent (nom vide, lien réflexif) ; après `save` puis `load`, les liens, les rôles et le compteur d'ids
  sont restaurés.
- **T2.8 et T2.9** — les deux tables de D55 (pas 3.4.2).
- **T2.10** — l'API par ids de D56 : `weight` lit un rôle, `weight_all` les additionne.

---

## Pas 5 — `memory/compound.rs` : le squelette d'un composé, et comment le retrouver

**Ce que tu fais dans ce pas** :

1. dans `memory/compound.rs`, vide jusqu'ici : la struct `Skeleton` et ses quatre fonctions ;
2. dans le même fichier, un `impl Memory` avec les lectures d'un composé : `kind_famrole`, `head`, `is_compound`, `compound_count`, `parts`,
   `skeleton_of`, `occurrences`, `is_top_level`, `skeleton_matches`, `find` ;
3. dans `memory/mod.rs`, dé-commente `mod compound;` et `pub use compound::Skeleton;` ; dans `lib.rs`, remets `Skeleton` dans
   `use memory::{Layout, Memory, MemoryError, Skeleton};`.

Rien n'écrit encore de composé : c'est le pas 6. Ici tu écris seulement de quoi **lire** un composé et de quoi le **retrouver**.

### 5.1 — Ce qu'est un composé, sur le disque

**Un composé est un nœud sans nom qui représente une structure** : une phrase, un groupe nominal, une quantité. « L'armée construit le barrage »
sera le composé 61. Il n'a pas d'étiquette dans `Symbols` ; tout ce qu'il est tient dans sa table sortante, dans la famille des structures de la base (`families.structure` : le numéro 0 dans
la base de l'exemple) :

```
out[61] : (0, kind,    56) compte 1   ← sa TÊTE : build. Le compte de cette arête = combien de fois la phrase a été lue.
          (0, agent,   57) compte 1   ← army, en rôle agent
          (0, patient, 58) compte 1   ← dam, en rôle patient
in[56]  : (0, kind,    61)            ← les miroirs, dans la table entrante de chaque partie :
in[57]  : (0, agent,   61)               « army est agent dans 61 »
in[58]  : (0, patient, 61)
```

Trois questions se lisent directement sur ces tables :

- **« est-ce un composé ? »** — le nœud a-t-il une arête `(0, kind, ·)` ? 61 oui, army (57) non ;
- **« combien de fois a-t-il été lu ? »** — le compte de cette arête `kind` ;
- **« dans quels composés army est-il agent ? »** — la tranche `(0, agent)` de la table **entrante** de 57 : `[61]`.

**`memory/` ne connaît pas les numéros 0 et 1.** La famille de structure et le rôle de tête sont ceux du `Layout` de la base (pas 2.4) :
`self.layout.families.structure` et `self.layout.kind`. Tu n'écris jamais un numéro de famille ni `KIND` dans ce fichier.

Dans les exemples de ce pas et du suivant, `layout` désigne la disposition de la base de l'exemple, `Layout { families: FAMILIES,
kind: 1 }` : `self.layout` dans `Memory`, `self.memory.layout()` dans la façade, `TEST_LAYOUT` dans `memory/tests.rs`.

### 5.2 — Le squelette et l'empreinte

**Le problème.** Cortex lit « l'armée construit le barrage » une deuxième fois, et donne les parties dans l'autre ordre : `(patient, dam)` puis
`(agent, army)`. Ce doit être **le même composé 61**, dont le compte passe à 2, et non un composé 62. Cette règle — un contenu identique, un seul id —
s'appelle le *hash-consing*. Pour l'appliquer, il faut pouvoir comparer deux structures quel que soit l'ordre de leurs parties.

**Le squelette** est cette forme comparable : la liste des clés du composé (la tête et les parties), **triée**. Les deux lectures donnent la même :

```
Skeleton::canonical(&layout, 56, &[(60, 58), (59, 57)])     ← patient d'abord
Skeleton::canonical(&layout, 56, &[(59, 57), (60, 58)])     ← agent d'abord
   → Skeleton([ Key { famrole: (0 << 24) | 1,  node: 56 },   ← la tête : kind vaut 1, le plus petit rôle, donc toujours en premier
                Key { famrole: (0 << 24) | 59, node: 57 },   ← agent
                Key { famrole: (0 << 24) | 60, node: 58 } ])  ← patient
```

Les doublons restent : « le chat et le chien mangent » a deux clés `(agent, ·)`.

**L'empreinte.** Comparer le squelette neuf à chacun des 100 000 composés existants serait trop lent. `Memory` garde donc une table
`skeletons: FxHashMap<u64, NodeId>` (déclarée au pas 2.4) : **l'empreinte**, un nombre de 64 bits calculé à partir des clés du squelette, donne
l'id du composé. Retrouver un composé coûte un calcul d'empreinte et une lecture de table. Deux squelettes différents peuvent, rarement, avoir la
même empreinte. Donc :

- après avoir trouvé un id par l'empreinte, on **vérifie** que ce composé a bien ce squelette (`skeleton_matches`) ;
- le second composé qui tombe sur une empreinte déjà prise va dans `collisions: FxHashMap<u64, Vec<NodeId>>`, que `find` parcourt aussi.

### 5.3 — Les fonctions

`Skeleton` et ses fonctions, à recopier en tête de `compound.rs` :

```rust
use super::*;
use std::hash::{Hash, Hasher};

/// Les clés d'un composé (sa tête et ses parties), triées : la forme qui ne dépend pas de l'ordre des parties.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton(pub Vec<Key>);

// dans impl Skeleton
/// À quoi ça sert : construire le squelette d'une structure donnée par sa tête et ses parties, dans n'importe quel
/// ordre. C'est lui que `find` cherche et que `insert_compound` (pas 6) range.
///
/// Exemple : `canonical(&layout, 56, &[(60, 58), (59, 57)])` et `canonical(&layout, 56, &[(59, 57), (60, 58)])`
/// rendent le même squelette, celui du §5.2.
///
/// Ce qu'elle fait :
///   1. transforme chaque paire (rôle, partie) en `Key::new(layout.families.structure, rôle, partie)` et les met dans un `Vec` ;
///   2. y ajoute la clé de la tête, `Key::new(layout.families.structure, layout.kind, head_node_id)` ;
///   3. trie le `Vec` (`sort_unstable` : l'ordre des clés égales n'a pas d'importance) ; ne retire pas les doublons ;
///   4. rend `Skeleton(keys)`.
pub fn canonical(layout: &Layout, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Skeleton {
    todo!()
}

// dans impl Skeleton
/// À quoi ça sert : l'empreinte du squelette, la clé de la table `skeletons`. Deux squelettes égaux ont toujours la
/// même empreinte ; deux squelettes différents en ont presque toujours une différente.
///
/// Exemple : les deux squelettes du §5.2 ont la même empreinte ; celui de « army construit dam » avec les rôles
/// échangés, `canonical(&layout, 56, &[(59, 58), (60, 57)])`, en a une autre.
///
/// Ce qu'elle fait : crée un `rustc_hash::FxHasher::default()` ; pour chaque clé, dans l'ordre du `Vec`, appelle
/// `key.famrole.hash(&mut hasher)` puis `key.node.hash(&mut hasher)` ; rend `hasher.finish()`.
/// (`hash` vient du trait `Hash`, `finish` du trait `Hasher` : d'où le `use std::hash::{Hash, Hasher};`.)
pub fn fingerprint(&self) -> u64 {
    todo!()
}

// dans impl Skeleton
/// À quoi ça sert : la tête d'un squelette.
///
/// Exemple : le squelette du §5.2 donne `Some(56)`.
///
/// Ce qu'elle fait : calcule `Key::famrole(layout.families.structure, layout.kind)` ; cherche (`find`) la première clé qui a ce
/// `famrole` ; rend son `node`.
pub fn head(&self, layout: &Layout) -> Option<NodeId> {
    todo!()
}

// dans impl Skeleton
/// À quoi ça sert : les parties d'un squelette, sans la tête, en (rôle, partie).
///
/// Exemple : le squelette du §5.2 donne `[(59, 57), (60, 58)]`.
///
/// Ce qu'elle fait : garde les clés dont le `famrole` n'est pas celui de la tête ; rend `(key.role(), key.node)` pour
/// chacune.
pub fn parts(&self, layout: &Layout) -> Vec<(NodeId, NodeId)> {
    todo!()
}
```

Les lectures de `Memory`, dans un `impl Memory { … }` du même fichier. Les exemples supposent le composé 61 du §5.1 déjà posé (au pas 6).

```rust
// dans impl Memory
/// À quoi ça sert : le `famrole` de l'arête de tête, calculé une fois, pour ne pas le réécrire dans chaque fonction.
///
/// Exemple : dans la base de l'exemple (`families.structure` 0, `kind` 1), rend `(0 << 24) | 1`, c'est-à-dire 1.
///
/// Ce qu'elle fait : rend `Key::famrole(self.layout.families.structure, self.layout.kind)`.
fn kind_famrole(&self) -> u32 {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : la tête d'un composé. Sert aussi de test « est-ce un composé ? ».
///
/// Exemple : `head(61)` rend `Some(56)` ; `head(57)` rend `None` (army n'est pas un composé) ; un id inexistant, `None`.
///
/// Ce qu'elle fait : prend la table sortante (`self.out(id)?`) ; prend sa tranche `slice(self.kind_famrole())` ; rend
/// le `node` de la première arête de la tranche (`next()`), s'il y en a une.
pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « ce nœud est-il un composé ? ».
///
/// Exemple : 61 vrai ; 57 faux.
///
/// Ce qu'elle fait : rend `self.head(node_id).is_some()`.
pub fn is_compound(&self, node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : le nombre de fois où ce composé a été lu. Il est rangé dans le compte de l'arête de tête.
///
/// Exemple : `compound_count(61)` rend `Some(1)` ; après une deuxième lecture de la phrase, `Some(2)` ; `compound_count(57)`, `None`.
///
/// Ce qu'elle fait : la même tranche que `head`, mais rend le `count` de la première arête au lieu de son `node`.
pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : les parties d'un composé, sans la tête : ce que `render` affiche, ce que la projection (pas 6) parcourt.
///
/// Exemple : `parts(61)` rend `[(59, 57), (60, 58)]` ; `parts(57)` rend `[]`.
///
/// Ce qu'elle fait : si la table sortante existe, parcourt sa famille `self.layout.families.structure` (`family(…)`), écarte
/// l'arête dont `key.role()` vaut `self.layout.kind`, rend `(key.role(), key.node)` pour les autres ; sinon une liste vide.
pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : relire le squelette d'un composé existant (la nuit et l'export, étapes 8 et 9, s'en servent pour
/// le reconstruire ailleurs).
///
/// Exemple : `skeleton_of(61)` rend le squelette du §5.2 ; `skeleton_of(57)` rend `None`.
///
/// Ce qu'elle fait : copie (`*key`) toutes les clés de la famille `self.layout.families.structure` de la table sortante dans un
/// `Vec<Key>` ; s'il est vide, rend `None` ; sinon `Some(Skeleton(keys))`. Les clés sont déjà triées : la table l'est.
pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : les composés dans lesquels ce nœud tient ce rôle. C'est la lecture de base de `matching` (pas 8).
///
/// Exemple : `occurrences(57, 59)` (army, agent) rend `[61]` ; `occurrences(56, 1)` (build, kind) rend tous les
/// composés dont build est la tête.
///
/// Ce qu'elle fait : rend `self.sources(part_node_id, self.layout.families.structure, role_node_id)` (la lecture de la table
/// entrante écrite au pas 3.2).
pub fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « ce composé est-il un fait de premier plan ? » — c'est-à-dire : n'est-il la partie d'aucun autre
/// composé ? Dans « les scientifiques croient que la Terre se réchauffe », « la Terre se réchauffe » est une partie : ce
/// n'est pas un fait affirmé (étape 3).
///
/// Exemple : `is_top_level(61)` rend vrai : aucun composé ne contient 61. `is_top_level(57)` rend faux : army n'est pas
/// un composé.
///
/// Ce qu'elle fait : vrai si `self.is_compound(id)` ET si la famille `self.layout.families.structure` de sa table entrante est
/// vide (`family(…).next().is_none()`) ; une table entrante absente compte comme vide.
pub fn is_top_level(&self, compound_node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : vérifier que le composé trouvé par l'empreinte a bien ce squelette (§5.2).
///
/// Exemple : (61, le squelette du §5.2) rend vrai ; (61, le squelette des rôles échangés) rend faux.
///
/// Ce qu'elle fait : prend la table sortante (faux si elle n'existe pas) ; compare les clés de sa famille
/// `self.layout.families.structure` aux clés du squelette, une à une, dans l'ordre : les deux listes sont triées, donc
/// `iterateur_des_clés.eq(skeleton.0.iter().copied())` suffit.
fn skeleton_matches(&self, compound_node_id: NodeId, skeleton: &Skeleton) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « ce composé existe-t-il déjà ? » — le hash-consing, sans rien créer.
///
/// Exemple : `find(&canonical(&layout, 56, &[(60, 58), (59, 57)]))` rend `Some(61)` ;
/// `find(&canonical(&layout, 56, &[(59, 57)]))` rend `None` (pas la même structure : une partie de moins).
///
/// Ce qu'elle fait :
///   1. calcule `skeleton.fingerprint()` ;
///   2. si `self.skeletons` contient cette empreinte et que `skeleton_matches` confirme l'id trouvé, rend cet id ;
///   3. sinon, prend la liste `self.collisions` de cette empreinte (rien si elle n'existe pas) et rend le premier id
///      qui passe `skeleton_matches` ;
///   4. sinon `None`.
/// Idiome : l'étape 2 s'écrit `if let Some(&id) = self.skeletons.get(&fp) && self.skeleton_matches(id, skeleton) { return Some(id); }`.
pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId> {
    todo!()
}
```

**Vert quand :** dans `memory/tests.rs`, ce test (déjà dans la référence, à recopier) passe. Il construit deux fois le même squelette avec les
parties dans un ordre différent, vérifie qu'ils sont égaux et ont la même empreinte, qu'un squelette aux rôles échangés a une autre empreinte, et
que la tête est la première clé :

```rust
#[test]
fn skeleton_is_order_independent() {
    let first_skeleton = Skeleton::canonical(&TEST_LAYOUT, 34, &[(32, 36), (31, 35)]);
    let second_skeleton = Skeleton::canonical(&TEST_LAYOUT, 34, &[(31, 35), (32, 36)]);
    assert_eq!(first_skeleton, second_skeleton);
    assert_eq!(first_skeleton.fingerprint(), second_skeleton.fingerprint());
    assert_ne!(first_skeleton.fingerprint(), Skeleton::canonical(&TEST_LAYOUT, 34, &[(31, 36), (32, 35)]).fingerprint());
    assert_eq!(first_skeleton.0[0], Key::new(FAMILIES.structure, KIND, 34)); // kind = 1 : le plus petit rôle, donc premier
    assert_eq!(first_skeleton.head(&TEST_LAYOUT), Some(34));
}
```

---

## Pas 6 — `memory/compound.rs` : poser un composé, compter une lecture de plus, et la projection

**Ce que tu fais dans ce pas** — trois fonctions de plus dans l'`impl Memory` de `compound.rs` :

1. `insert_compound` : poser un composé neuf ;
2. `bump` : compter une lecture de plus d'un composé déjà posé ;
3. `project` (privée) : écrire dans le profil ce que le composé apprend sur ses parties.

### 6.1 — Poser un composé

Le composé 61 du pas 5 (« l'armée construit le barrage ») est posé par `insert_compound(61, squelette, 1)`. L'id 61 a été demandé à l'`IdSpace`
et le nœud créé par `touch` **avant** l'appel : ce sont la façade et son tampon qui allouent (pas 7), `Memory` ne fait que remplir. Poser, c'est
écrire les trois arêtes du §5.1 : la tête avec le compte (1), chaque partie avec le compte 1. Le compte d'un composé ne vit **que** sur l'arête de
tête : c'est elle que `compound_count` lit, et elle seule que `bump` augmente.

### 6.2 — La projection

**Le problème.** Le profil (la famille comptée, `families.stats`, celle de `weight` et de `closests`) ne doit pas ignorer les phrases. Après « l'armée construit le
barrage », `weight(army, agent, build)` doit valoir 1 : army a été agent de build.

**La projection** écrit ces liens à partir du composé. Pour chaque partie, une arête `partie →rôle→ tête` dans la famille comptée,
`self.layout.families.stats` (D58 : il n'y a plus de champ `projection` à part ; une occurrence lue dans une phrase est une occurrence
comptée, et T2.15 exige que les marges suivent la projection) :

```
après insert_compound(61, …) :   army(57) →agent(59)→ build(56)    compte +1
                                 dam(58)  →patient(60)→ build(56)  compte +1
```

**La cible est la tête du composé, pas le composé** : `army →agent→ build`, jamais `army →agent→ 61`. Le profil parle de notions ; 61 n'en est pas une.

**La chaîne des têtes.** Une partie peut être elle-même un composé. Dans « l'armée américaine construit le barrage », l'agent est le groupe 63 =
`army{attribut: united_states}`. La projection écrit l'arête sur le groupe **et** sur sa tête, army : sinon `weight(army, agent, build)` ignorerait
toutes les phrases où l'armée est qualifiée. Elle ne l'écrit pas sur `united_states`, qui n'est pas la tête du groupe :

```
groupe 63 →agent→ build    +1     ← la partie elle-même
army   57 →agent→ build    +1     ← la tête de la partie
united_states              rien   ← une partie de la partie, pas sa tête
```

### 6.3 — Les fonctions

```rust
// dans impl Memory
/// À quoi ça sert : poser un composé neuf, dont l'id existe déjà (créé par la façade : `ids.next()` puis `touch`).
///
/// Exemple : sur la base du pas 4, après `touch(61)`, `insert_compound(61, canonical(&layout, 56, &[(59, 57), (60, 58)]), 1)`
/// écrit les trois arêtes du §5.1, range l'empreinte, et projette : ensuite `compound_count(61)` vaut `Some(1)`,
/// `weight(57, 1, 59, 56)` (1 : la famille comptée de la base) vaut `Some(1)`, `find(…le même squelette…)` rend `Some(61)`.
/// Refus : un nœud du squelette (partie ou rôle) qui n'existe pas → `NENode` ; un id qui a déjà des arêtes sortantes
/// → `AlreadyCompound`. Dans les deux cas, rien n'est écrit.
///
/// Ce qu'elle fait :
///   1. Vérifier, AVANT toute écriture : `compound_node_id` existe (sinon `NENode`) ; pour chaque clé du squelette,
///      `key.node` et `key.role()` existent (sinon `NENode`) ; la table sortante de `compound_node_id` est vide
///      (sinon `AlreadyCompound`). Vérifier d'abord évite de laisser un composé à moitié écrit.
///   2. Prendre la tête : `skeleton.head(&self.layout)` (sinon `NENode`).
///   3. Écrire l'arête de tête avec le compte : `self.link(id, self.layout.families.structure, self.layout.kind, tête, count)?`.
///   4. Écrire chaque partie avec le compte 1 : pour chaque clé dont `key.role() != self.layout.kind`,
///      `self.link(id, self.layout.families.structure, key.role(), key.node, 1)?`. Les miroirs écrits par `link` sont les
///      occurrences du pas 5.
///   5. Ranger l'empreinte : `let fingerprint = skeleton.fingerprint();` ; si `self.skeletons` ne la contient pas,
///      `self.skeletons.insert(fingerprint, id)` ; sinon `self.collisions.entry(fingerprint).or_default().push(id)`.
///   6. Projeter : `self.project(id, count)`.
/// Aucune nature n'est écrite : celle d'un composé se déduit de sa tête (pas 4, §4.1).
pub fn insert_compound(&mut self, compound_node_id: NodeId, skeleton: Skeleton, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : compter une lecture de plus d'un composé déjà posé (c'est ce que fait le hash-consing quand `find`
/// le retrouve), et projeter cette lecture.
///
/// Exemple : `bump(61, 2)` : `compound_count(61)` passe de 1 à 3, et `weight(57, 1, 59, 56)` (army →agent→ build)
/// passe de 1 à 3. `bump(57, 1)` est refusé par `NENode` : army n'est pas un composé.
///
/// Ce qu'elle fait :
///   1. prend la tête : `self.head(id).ok_or(MemoryError::NENode)?` ;
///   2. `self.link(id, self.layout.families.structure, self.layout.kind, tête, count)?` : le compte de l'arête de tête monte ;
///   3. `self.project(id, count)`.
pub fn bump(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : écrire dans le profil ce que le composé apprend sur ses parties et sur leurs têtes (§6.2).
///
/// Exemple : pour 61, écrit army →agent→ build et dam →patient→ build, chacun avec `count`. Pour un composé dont
/// l'agent est le groupe 63 = army{attribut: united_states}, écrit 63 →agent→ build ET army →agent→ build.
///
/// Ce qu'elle fait :
///   1. prend la tête du composé (sinon `NENode`) ;
///   2. pour chaque (rôle, partie) de `self.parts(id)` :
///        a. `let mut current = partie;`
///        b. en boucle : si `current != tête`, écrit `self.link(current, self.layout.families.stats, rôle, tête, count)?` ;
///           puis, si `current` a une tête (`self.head(current)`), `current` devient cette tête et on recommence ;
///           sinon on sort de la boucle ;
///   3. rend `Ok(())`.
/// Le test `current != tête` évite un lien réflexif quand une partie a la même tête que le composé (un groupe
/// `build{…}` dans un événement de tête build) : `link` le refuserait.
/// Idiome : `self.parts(id)` rend un `Vec` (une copie), donc la boucle peut appeler `self.link` (qui emprunte
/// `self` en mutable) sans conflit d'emprunt.
fn project(&mut self, compound_node_id: NodeId, count: Count) -> Result<(), MemoryError> {
    todo!()
}
```

**Vert quand :** dans `memory/tests.rs`, ce test (dans la référence, à recopier) passe. Sur une mémoire où les nœuds 1 à 41 existent, il pose
le groupe 40 = `army{attribut: united_states}`, puis l'événement 41 = `build{agent: 40, patient: dam}`, et vérifie : la projection sur le groupe
et sur army, pas sur united_states ; les occurrences ; le compte ; `find` ; puis `bump` ; puis le premier plan. La dernière ligne (`matching`)
attend le pas 8 : laisse-la en commentaire jusque-là.

```rust
#[test]
fn compound_projects_on_head_chain() {
    let mut m = base(41); // 31=agent 32=patient 33=attribut 34=build 35=army 36=dam 37=united_states
    m.insert_compound(40, Skeleton::canonical(&TEST_LAYOUT, 35, &[(33, 37)]), 1).unwrap(); // army{attribut: united_states}
    m.insert_compound(41, Skeleton::canonical(&TEST_LAYOUT, 34, &[(31, 40), (32, 36)]), 1).unwrap(); // build{agent: 40, patient: dam}
    assert_eq!(m.weight(40, FAMILIES.stats, 31, 34), Some(1)); // le groupe est agent de build (la projection écrit dans la famille comptée)
    assert_eq!(m.weight(35, FAMILIES.stats, 31, 34), Some(1)); // ET army, sa tête
    assert_eq!(m.weight(37, FAMILIES.stats, 31, 34), None); // pas le modificateur
    assert!(m.occurrences(36, 32).contains(&41)); // dam apparaît en patient dans 41
    assert!(m.is_compound(41) && m.head(41) == Some(34));
    assert_eq!(m.compound_count(41), Some(1));
    assert_eq!(m.find(&Skeleton::canonical(&TEST_LAYOUT, 34, &[(32, 36), (31, 40)])), Some(41));
    m.bump(41, 2).unwrap();
    assert_eq!(m.compound_count(41), Some(3));
    assert_eq!(m.weight(35, FAMILIES.stats, 31, 34), Some(3));
    assert!(m.is_top_level(41) && !m.is_top_level(40));
    // assert_eq!(m.matching(&[(FAMILIES.structure, 31, 35)], &[]), vec![41]); // ← pas 8 : « army agent » trouve 41 via le groupe
}
```

Et `cargo test --test takalaya` reste à 20/20 : rien de ce que ces tests appellent n'a changé.

---

## Pas 7 — `lib.rs` : créer un composé depuis la façade, et le lire

**Ce que tu fais dans ce pas** — tout dans `lib.rs` :

1. `compound` : le tampon d'unification des composés (trouver le composé s'il existe, sinon l'allouer et le poser) ;
2. `event`, `group`, et leur corps commun `head_of_nature` ;
3. `find`, `render`, et sept lectures déléguées à `Memory` ;
4. la seconde moitié de `has_nature` : la déduction par la tête (§4.1) ;
5. dans `to_text`, la liste des composés.

### 7.1 — Ce que la façade ajoute au pas 6

`Memory::insert_compound` (pas 6) pose un composé dont l'id existe déjà. Trois choses manquent pour que Cortex puisse écrire « l'armée
construit le barrage » en un appel :

- **retrouver avant de créer** : si ce squelette existe déjà, c'est une lecture de plus (`bump`), pas un nouveau composé ;
- **allouer l'id** : `ids.next()` puis `memory.touch`, comme `notion_in` le fait pour une notion — c'est le même tampon d'unification, avec un
  squelette pour clé au lieu d'une chaîne ;
- **poser la nature sur la tête** : `event` déclare sa tête `verbe`, `group` la déclare `nom`.

Sur la base du pas 4, `t.event(56, &[(59, 57), (60, 58)])` alloue 61, pose `build{agent: army, patient: dam}`, et déclare build verbe.
Le même appel, parties dans l'autre ordre, rend encore 61, et `compound_count(61)` passe à 2.

**Une partie invalide ne consomme pas d'id.** Si une partie n'existe pas, `compound` refuse **avant** `ids.next()` : sinon chaque refus ferait
un trou dans la numérotation (T3.5 à l'étape 3 le vérifie avec `allocated()`).

### 7.2 — Les fonctions

**Où les mettre.** Toutes les fonctions du pas 7 sont des méthodes de la façade : elles vont dans ton `impl Takalaya`
existant de `lib.rs`, pas dans `memory/`. Ce sont elles que Cortex appelle ; elles délèguent à `Memory` (`find`, `insert_compound`, `bump`,
écrits aux pas 5 et 6). Place-les ensemble, dans une section `// ════ les composés (pas 7) ════`, par exemple après les natures.
Plusieurs de ces noms existent aussi dans `Memory` (`find`, `head`, `parts`, `is_compound`…) : ce n'est pas un conflit, ce sont deux types différents —
`t.find(56, &parts)` appelle celle de `Takalaya`, qui construit le squelette puis appelle `self.memory.find(&squelette)`.

```rust
// dans impl Takalaya
/// À quoi ça sert : créer ou retrouver le composé `tête{rôle: partie, …}`. Rend (l'id, vrai s'il vient d'être créé).
///
/// Exemple : `compound(56, &[(59, 57), (60, 58)], 1)` rend `(61, true)` ; `compound(56, &[(60, 58), (59, 57)], 1)`
/// rend ensuite `(61, false)`, et `compound_count(61)` vaut 2. `compound(56, &[(59, 999)], 1)` est refusé par `NENode`
/// et `allocated()` n'a pas bougé. `compound(56, &[(POLARITE, 57)], 1)` est refusé par `NotInVocabulary("army")` :
/// la valeur d'une polarité doit être un mot du vocabulaire (pas 3.4.4).
///
/// Ce qu'elle fait :
///   1. pour chaque (rôle, partie) : `self.check_value(rôle, partie)?` ;
///   2. `let skeleton = Skeleton::canonical(&self.memory.layout(), head_node_id, parts);` (la disposition de la base, D58) ;
///   3. si `self.memory.find(&skeleton)` rend un id : `self.memory.bump(id, count)?` et rend `Ok((id, false))` ;
///   4. sinon, AVANT d'allouer : pour chaque clé du squelette, si `key.node` ou `key.role()` n'existe pas
///      (`self.memory.exists`), rend `Err(MemoryError::NENode.into())` ;
///   5. `let id = self.ids.next();` ; `self.memory.touch(id);` ; `self.memory.insert_compound(id, skeleton, count)?;` ;
///   6. rend `Ok((id, true))`.
pub fn compound(&mut self, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError> {
    todo!()
}

/// À quoi ça sert : le corps commun de `event`, `group` et (étape 4) `quantity` : déclarer la nature de la tête, puis
/// créer le composé avec un compte de 1.
///
/// Exemple : `head_of_nature(56, VERBE, &[(59, 57), (60, 58)])` déclare build verbe (s'il ne l'était pas) et rend 61.
/// `head_of_nature(999, VERBE, …)` est refusé par `NENode` : la tête n'existe pas.
///
/// Ce qu'elle fait :
///   1. si `!self.memory.exists(head_node_id)`, rend `Err(MemoryError::NENode.into())` (sans ce test, `declare`
///      refuserait aussi, mais l'erreur viendrait d'une écriture de nature, ce qui est moins clair) ;
///   2. si `!self.has_nature(head_node_id, nature_node_id)`, `self.declare(head_node_id, nature_node_id)?` ;
///   3. rend l'id de `self.compound(head_node_id, parts, 1)?` (le booléen « créé » est jeté).
fn head_of_nature(&mut self, head_node_id: NodeId, nature_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : écrire une phrase : un composé dont la tête est un verbe.
///
/// Exemple : `event(56, &[(59, 57), (60, 58)])` rend 61 ; ensuite `is(56, VERBE)` et `is(61, EVENEMENT)` sont vrais.
/// Une partie peut être un composé : « les scientifiques croient que [la Terre se réchauffe] » met l'id du composé
/// intérieur en patient (étape 3).
///
/// Ce qu'elle fait : rend `self.head_of_nature(verb_node_id, VERBE, parts)`.
pub fn event(&mut self, verb_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : écrire un groupe nominal : un composé dont la tête est un nom.
///
/// Exemple : avec `united_states` = 62, `group(57, &[(ATTRIBUT, 62)])` rend 63 = `army{attribut: united_states}` ;
/// ensuite `is(57, NOM)` et `is(63, GROUPE)` sont vrais, et 63 peut être agent d'un `event`.
///
/// Ce qu'elle fait : rend `self.head_of_nature(noun_node_id, NOM, parts)`.
pub fn group(&mut self, noun_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : chercher un composé sans le créer.
///
/// Exemple : `find(56, &[(60, 58), (59, 57)])` rend `Some(61)` ; `find(56, &[(59, 57)])` rend `None` : une partie de
/// moins, ce n'est pas la même structure (pour « contient au moins », c'est `matching`, au pas 8).
///
/// Ce qu'elle fait : rend `self.memory.find(&Skeleton::canonical(&self.memory.layout(), head_node_id, parts))`.
pub fn find(&self, head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Option<NodeId> {
    todo!()
}

/// À quoi ça sert : la forme lisible d'un nœud, pour afficher et pour les tests : un nom, ou `tête{rôle: partie, …}`.
///
/// Exemple : `render(61)` rend "build{agent: army, patient: dam}" ; `render(57)` rend "army" ; un composé dont une
/// partie est un groupe rend le groupe entre accolades : "build{agent: army{attribut: united_states}, patient: dam}".
/// Un id qui n'a ni nom ni tête rend "#" suivi de l'id.
///
/// Ce qu'elle fait :
///   1. si `self.name(node_id)` rend un nom, le rend (en `String`) ;
///   2. sinon, si `self.memory.head(node_id)` ne rend rien, rend `format!("#{node_id}")` ;
///   3. sinon, pour chaque (rôle, partie) de `self.memory.parts(node_id)`, fabrique la chaîne
///      `format!("{}: {}", self.role_name(rôle), self.render(partie))` (un appel récursif : la partie peut être un composé) ;
///   4. rend `format!("{}{{{}}}", self.render(tête), morceaux.join(", "))` (`{{` et `}}` écrivent une accolade).
pub fn render(&self, node_id: NodeId) -> String {
    todo!()
}
```

Sept lectures que la façade passe telles quelles à `Memory` (même nom, mêmes arguments ; `Memory` lit lui-même son `Layout`), elles aussi
dans `impl Takalaya` :

```rust
// dans impl Takalaya
/// À quoi ça sert : combien de fois ce composé a été lu. Exemple : 61 rend `Some(1)`, puis `Some(2)` ; 57, `None`.
/// Ce qu'elle fait : rend `self.memory.compound_count(compound_node_id)`.
pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count> {
    todo!()
}

/// À quoi ça sert : distinguer un composé d'une notion. Exemple : 61 vrai ; 57 faux.
/// Ce qu'elle fait : rend `self.memory.is_compound(node_id)`.
pub fn is_compound(&self, node_id: NodeId) -> bool {
    todo!()
}

/// À quoi ça sert : le squelette d'un composé, pour le comparer ou le reconstruire. Exemple : 61 rend celui du pas 5, §5.2.
/// Ce qu'elle fait : rend `self.memory.skeleton_of(compound_node_id)`.
pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton> {
    todo!()
}

/// À quoi ça sert : « est-ce un fait de premier plan ? » (pas 5). Exemple : 61 vrai ; le groupe 63, agent d'un événement, faux.
/// Ce qu'elle fait : rend `self.memory.is_top_level(compound_node_id)`.
pub fn is_top_level(&self, compound_node_id: NodeId) -> bool {
    todo!()
}

/// À quoi ça sert : la tête d'un composé. Exemple : 61 rend `Some(56)` ; 57, `None`.
/// Ce qu'elle fait : rend `self.memory.head(compound_node_id)`.
pub fn head(&self, compound_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

/// À quoi ça sert : les parties d'un composé, en (rôle, partie), sans la tête. Exemple : 61 rend `[(59, 57), (60, 58)]`.
/// Ce qu'elle fait : rend `self.memory.parts(compound_node_id)`.
pub fn parts(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
    todo!()
}

/// À quoi ça sert : les composés où ce nœud tient ce rôle. Exemple : `occurrences(57, 59)` rend `[61]` ; `occurrences(58, 59)`, `[]`.
/// Ce qu'elle fait : rend `self.memory.occurrences(node_id, role_node_id)`.
pub fn occurrences(&self, node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId> {
    todo!()
}
```

### 7.3 — Les deux retouches

**`has_nature` gagne la déduction par la tête** (le tableau du pas 4, §4.1). Remplace son corps par :

```rust
// dans impl Takalaya
/// À quoi ça sert : « ce nœud est-il un … ? », pour une notion (par son arête) comme pour un composé (par sa tête).
///
/// Exemple : `has_nature(56, VERBE)` vrai (l'arête existe) ; `has_nature(61, EVENEMENT)` vrai : 61 n'a aucune arête de
/// nature, mais sa tête 56 est un verbe ; `has_nature(61, COMPOSE)` vrai : 61 a une tête ; `has_nature(57, EVENEMENT)`
/// faux : army n'a pas de tête ; `has_nature(61, ROLE)` faux : rôle ne se déduit pas.
///
/// Ce qu'elle fait :
///   1. si `self.memory.has(node_id, self.families().nature, EST, nature_node_id)`, rend vrai ;
///   2. traduit la nature demandée en la nature que la tête doit avoir : EVENEMENT → VERBE, GROUPE → NOM,
///      QUANTITE → UNITE, COMPOSE → 0 (aucune condition) ; pour toute autre nature, rend faux ;
///   3. si `self.memory.head(node_id)` ne rend rien, rend faux ;
///   4. sinon, si la nature demandée est COMPOSE, rend vrai ; sinon rend `self.has_nature(tête, nature traduite)`
///      (récursif : une tête peut être elle-même un composé).
/// Idiome : l'étape 2 est un `match nature_node_id { EVENEMENT => VERBE, GROUPE => NOM, QUANTITE => UNITE, COMPOSE => 0,
/// _ => return false }` ; les constantes de `reserved.rs` sont des `const`, elles s'écrivent dans un motif.
fn has_nature(&self, node_id: NodeId, nature_node_id: NodeId) -> bool {
    todo!()
}
```

**`to_text` affiche les composés.** Deux changements : une cible peut maintenant être un composé, qui n'a pas de nom (`render` l'écrit) ;
et chaque composé reçoit sa ligne, après les notions. Remplace ton `to_text` par :

```rust
// dans impl Takalaya
/// to_text — À quoi ça sert : la forme lisible de la base : les notions nommées hors réservés, triées par nom, chacune avec
/// ses liens du profil ; puis les composés, par id croissant.
/// Exemple : sur la base du pas 4 (build 56, army 57, dam 58, agent 59, patient 60), après
/// `event(56, &[(59, 57), (60, 58)])` qui rend 61, elle rend ces 8 lignes (mesuré) :
/// `agent` / `army` / `  --agent--> build 1` / `build` / `dam` / `  --patient--> build 1` / `patient` /
/// `#61 = build{agent: army, patient: dam} 1`. Les deux liens `--agent-->` et `--patient-->` sont écrits par la projection.
/// Ce qu'elle fait :
///   1. à 4. comme au §3.4.5, avec le filtre du pas 4, sauf le nom de la cible : `self.render(key.node)` au lieu de `self.name(key.node).unwrap_or("?")`.
///      `render` rend un `String` : les triplets deviennent `Vec<(&str, String, Count)>` ;
///   5. inchangée (`  cible n` pour "assoc", `  --rôle--> cible n` sinon) ;
///   6. les composés : les ids de 1 à `self.ids.allocated() - 1` pour lesquels `self.memory.is_compound(id)` est vrai, par
///      id croissant ; pour chacun, `format!("#{id} = {} {}\n", self.render(id), self.memory.compound_count(id).unwrap_or(0))` ;
///   7. rend le texte.
pub fn to_text(&self) -> String {
    todo!()
}
```

**`compounds.rs` appelle aussi `matching`, qui n'arrive qu'au pas 8.** Pour que le fichier compile dès maintenant, ajoute sa signature avec un
corps provisoire ; tu le remplaceras au pas 8 :

```rust
// dans impl Takalaya
/// matching — À quoi ça sert : chercher les composés qui contiennent au moins les parties demandées (la subsomption, pas 8).
/// Exemple : `matching(Some(56), &[(60, 58)], &[], &[])` rendra `[61, 64]` au pas 8 ; à ce pas, l'appeler arrête le test.
/// Ce qu'elle fait, À CE PAS : rien (`todo!()`) ; son corps s'écrit au pas 8, §8.2.
pub fn matching(&self, head_node_id: Option<NodeId>, parts: &[(NodeId, NodeId)], forbidden: &[(NodeId, NodeId)], natures: &[NodeId]) -> Vec<NodeId> {
    todo!() // pas 8
}
```

**Vert quand :** `cargo test --test compounds` → **10 verts, 2 en échec** : T2.17 et T2.18 s'arrêtent sur le `todo!()` de `matching`, c'est
attendu jusqu'au pas 8. Ce que chaque test vérifie :

- **T2.8** — le même squelette, parties dans l'autre ordre, rend le même id ; `créé` vaut vrai puis faux ; le compte vaut 2, et la projection aussi.
- **T2.9** — trois structures différentes donnent trois ids : rôles échangés ; un groupe et sa classe (`chat{attribut: bleu}` ≠ `chat`) ; une
  tête sans partie et la notion seule (`pleuvoir{}` ≠ `pleuvoir`).
- **T2.10** — `find` retrouve sans créer ; `skeleton_of` relit le squelette ; une partie vide est refusée sans rien créer ; `render`.
- **T2.11** — `render` et `to_text` (avec la ligne `#… = eat{agent: cat, patient: mouse} 1`) ; `notion_count()` vaut 7.
- **T2.12** — après `save` et `load` : `find`, le compte, les occurrences, et la nature déduite (`événement`).
- **T2.13** — la projection sur le groupe et sur sa tête, pas sur le modificateur.
- **T2.14 et T2.15** — `weight_all` et `links` ; les marges suivent la projection (le PMI n'est pas nul après `sleep`).
- **T2.16** — les occurrences et les parties lisibles.
- **T2.20** — un `event` nourrit le profil en plus d'un `accumulate` : 3 + 1 = 4 ; la nature de l'événement se déduit de sa tête.

---

## Pas 8 — `memory/compound.rs` + `lib.rs` : `matching`, chercher les composés qui contiennent au moins une question

**Ce que tu fais dans ce pas** :

1. dans l'`impl Memory` de `compound.rs` : `matching`, sur des contraintes en nombres ;
2. dans `lib.rs` : remplace le `todo!()` de `matching` (pas 7) par la vraie fonction, qui traduit la question en contraintes ;
3. dans `memory/tests.rs`, dé-commente la dernière ligne de `compound_projects_on_head_chain`.

### 8.1 — Ce que fait `matching`, et en quoi c'est différent de `find`

La base des exemples : celle du pas 7, plus `united_states` = 62, le groupe 63 = `army{attribut: united_states}`, et l'événement 64 =
`build{agent: 63, patient: dam}` (« l'armée américaine construit le barrage »). Donc deux événements : 61 (agent army) et 64 (agent le groupe 63).

- `find(56, &[(60, 58)])` cherche **exactement** `build{patient: dam}`, sans autre partie : il rend `None`, car 61 et 64 ont aussi un agent.
- `matching(Some(56), &[(60, 58)], &[], &[])` cherche les composés de tête build qui **contiennent au moins** `(patient, dam)`, quelles que soient
  leurs autres parties : il rend `[61, 64]`. C'est la question « qui a construit le barrage ? ». Cette relation « la question est incluse dans le
  composé » s'appelle la *subsomption*.

**Comment `matching` répond sans parcourir tous les composés.** Chaque condition de la question est une tranche d'une table **entrante** :
« patient dam » est la tranche `(0, patient)` de `in[58]` (0 : la famille des structures de la base de l'exemple), la liste des composés
où dam est patient ; « de tête build » est la tranche `(0, kind)` de `in[56]`. La réponse est l'intersection de ces listes :

```
(0, patient, 58)  → in[58] tranche (0, patient) → [61, 64]
(0, kind,    56)  → in[56] tranche (0, kind)    → [61, 64]
                                                     intersection → [61, 64]
```

**Les groupes de tête.** « Où army est-il agent ? » doit trouver 61 **et** 64, car l'agent de 64 est un groupe dont army est la tête. La
tranche `(0, agent)` de `in[57]` ne contient que 61. On y ajoute donc, pour chaque groupe dont army est la tête (`occurrences(57, kind)`
= `[63]`), la même tranche de ce groupe (`in[63]` en agent = `[64]`). Résultat : `[61, 64]`. Un seul niveau de groupe est suivi.

**Les parties interdites.** `forbidden` exclut les composés qui contiennent une paire (rôle, partie) donnée. Exemple : `forbidden = [(POLARITE, NON)]`
écarte « l'armée ne construit pas le barrage » (étape 4) des réponses.

**Les natures.** Une contrainte de nature `(2, est, ÉVÉNEMENT)` (2 : la famille des natures de la base) lit la tranche entrante de la nature. **Piège** : un composé n'a jamais
d'arête de nature (pas 4, §4.1), donc `natures = [EVENEMENT]` **seule** ne rend rien. Une nature ne sert qu'à filtrer des notions, ou avec une tête.

**`Memory` reste agnostique** : il reçoit des contraintes `(famille, rôle, nœud)` en nombres, et ne lit `self.layout` que pour l'extension aux
groupes (`families.structure` et `kind`). C'est la façade qui construit « la tête, c'est `(families.structure, KIND, …)` », avec la famille lue
dans la base.

### 8.2 — Les fonctions

```rust
// dans impl Memory
/// À quoi ça sert : les composés qui satisfont toutes les contraintes, et ne contiennent aucune paire interdite.
/// Une contrainte (famille, rôle, nœud) veut dire « le candidat a l'arête (famille, rôle, nœud) dans sa table sortante » ;
/// elle se lit dans la table entrante du nœud.
///
/// Exemple (0 : la famille des structures de la base) : `matching(&[(0, 1, 56), (0, 60, 58)], &[])` rend `[61, 64]` ; `matching(&[(0, 59, 57)], &[])`
/// rend `[61, 64]` (64 par le groupe 63) ; `matching(&[], &[])` rend `[]`.
///
/// Ce qu'elle fait :
///   1. si `constraints` est vide, rend une liste vide ;
///   2. pour chaque contrainte (famille, rôle, nœud), construit la liste de ses candidats :
///        a. `self.sources(nœud, famille, rôle)` ;
///        b. si `famille == self.layout.families.structure` : pour chaque groupe de `self.occurrences(nœud, self.layout.kind)`,
///           y ajoute `self.sources(groupe, famille, rôle)` ;
///        c. trie la liste (`sort_unstable`) et retire les doublons (`dedup`) ;
///   3. trie les listes par longueur, la plus courte d'abord (`sort_by_key(|liste| liste.len())`) ;
///   4. garde les ids de la plus courte qui sont présents dans toutes les autres (`binary_search`, les listes sont triées) ;
///   5. écarte ceux qui contiennent une paire de `forbidden` (`self.has_part(id, rôle, partie)`, écrit à l'étape 3 —
///      en attendant, `self.has(id, self.layout.families.structure, rôle, partie)` fait la même chose) ;
///   6. rend la liste.
/// Idiome : `let (smallest, others) = candidate_sets.split_first().unwrap();` sépare la plus courte des autres.
pub fn matching(&self, constraints: &[(u8, NodeId, NodeId)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId> {
    todo!()
}

/// À quoi ça sert : la même question depuis Cortex : une tête facultative, des parties, des parties interdites, des
/// natures ; les réponses les plus lues d'abord.
///
/// Exemple : `matching(Some(56), &[(60, 58)], &[], &[])` rend `[61, 64]` ; si 61 a été lu 3 fois et 64 une fois, l'ordre
/// est `[61, 64]` ; `matching(None, &[(59, 57)], &[], &[])` rend aussi les deux ; `matching(Some(56), &[(60, 999)], &[], &[])`
/// rend `[]` (999 n'existe pas : sa table entrante est vide).
///
/// Ce qu'elle fait :
///   1. lit `let families = self.families();` puis construit un `Vec<(u8, NodeId, NodeId)>` de contraintes : si une tête
///      est donnée, `(families.structure, KIND, tête)` ; pour chaque (rôle, partie), `(families.structure, rôle, partie)` ;
///      pour chaque nature, `(families.nature, EST, nature)` ;
///   2. `let mut results = self.memory.matching(&contraintes, forbidden);` ;
///   3. trie par compte décroissant : `results.sort_by_key(|&id| std::cmp::Reverse(self.memory.compound_count(id).unwrap_or(0)))` ;
///   4. rend `results`.
pub fn matching(&self, head_node_id: Option<NodeId>, parts: &[(NodeId, NodeId)], forbidden: &[(NodeId, NodeId)], natures: &[NodeId]) -> Vec<NodeId> {
    todo!()
}
```

**Vert quand :** `cargo test --test compounds` → **12/12** (T2.17 : `matching` trouve les composés qui contiennent la question, et seulement
eux ; T2.18 : army trouve l'événement dont l'agent est le groupe `army{…}`), et `cargo test --lib` avec la ligne dé-commentée de
`compound_projects_on_head_chain`. En release, `cargo test --release --test compounds -- --ignored` lance T2.19 : 100 000 événements, puis
`matching` et `occurrences` en moins d'une milliseconde chacun.

---

## Pas 9 — Sauver et recharger : vérifier que tout survit

**Ce que tu fais dans ce pas** : vérifier, rien d'autre. `save` et `load` existent depuis l'étape 1 et ne changent pas. Ils sérialisent la
struct `Takalaya` entière avec rkyv : tout champ dont le type dérive `Archive, Serialize, Deserialize` est sauvé sans une ligne de plus. Ce qui
doit survivre, et le test qui le vérifie :

| ce qui doit survivre | où il vit | le test |
|---|---|---|
| le compteur d'ids | `Takalaya.ids` (`IdSpace`, pas 1.1) | T2.7 : une notion neuve après `load` ne réutilise pas un id |
| la langue des textes | `Takalaya.lang` (pas 3.4) | T2.8 : `text_lang()` vaut toujours "fr" |
| les rôles et leurs natures | les arêtes de `Memory` | T2.7 : agent est toujours un rôle |
| les composés, leurs comptes, leurs empreintes | les arêtes, `skeletons`, `collisions` | T2.12 : `find` retrouve l'événement, son compte vaut 2 |

Si un `load` échoue à la compilation avec « the trait `Archive` is not implemented », c'est qu'un champ ajouté depuis l'étape 1 n'a pas les
trois `derive` : ajoute-les sur son type (`Families`, `Layout`, `Node`, `NodeStore`, `Adj`, `Key`, `Edge`, `Language`, `Label`, `Form`, `IdSpace`).

`Takalaya` n'a pas d'`impl Default` (D55) : une valeur par défaut choisirait une langue en silence. Si ton code de l'étape 1 en a un, retire-le.

**Vert quand :** `cargo test` complet, puis les tests de performance en release :

| commande | attendu |
|---|---|
| `cargo test --lib` | 17 : les 10 de `symbols.rs`, les 7 de `memory/tests.rs` de l'étape 2 (le 8ᵉ de la référence, `nesting_is_read_from_in_structure`, est celui de l'étape 3) |
| `cargo test --test takalaya` | 20 |
| `cargo test --test roles` | 10 |
| `cargo test --test compounds` | 12 |
| `cargo test --release --test takalaya --test compounds -- --ignored` | les 4 tests de performance de l'étape 1, et T2.19 |

**L'étape 2 est finie.**

---

## Fin d'étape

- [ ] `cargo test` : `--lib` 17 · `takalaya` 20 · `roles` 10 · `compounds` 12 ; en release, les 4 perfs de l'étape 1 et T2.19 ; `cargo clippy` sans avertissement
- [ ] `SPECS-A-CADRER.md` : D42, D44, D47, D48, D51, D52, D54, D55, D56, D57 marqués « codés »
- [ ] **`git add -A && git commit && git push` — deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Dans `Memory` (entiers) | Dans `Takalaya` (résoudre, puis ids) |
|---|---|---|
| **3** | `depth`, `detours`, `has_part`, `part` (compound.rs) | `top_level(verb_node_id)` |
| **4** | des natures réservées de plus ; `columns.rs` (numbers, seen, provenance, surface, traits) | `number`, `quantity` |
| **5** | `walk.rs` lit `matching`, les tranches, `closests(node_id)` | la trace |
| **7** | rien | `intern_in(lang, text)` : d'autres langues que celle des textes, après les tables 0 et 1 ; `langs` s'allonge |
| **8** | `NodeStore::Sparse` pour un calque ; `Adj::freeze` ; la nuit écrit dans `families.derived` | `resolve` |

**Le vocabulaire de l'étape** : *arête* = `(famille ‖ rôle, cible) → {count, pmi}` en sortie, `→ count` en entrée (D57) ; *famille* =
un régime d'écriture, une plage, dont le numéro est choisi par celui qui remplit la base (D58) ; *tranche* = une plage
`(famille, rôle)` ; *profil* = la famille comptée, `families.stats` (l'héritage de l'étape 1) ; *structure* = la famille
`families.structure` (le squelette) ; *nature* = déclaré, déduit
pour un composé ; *dérivé* = la nuit ; *projection* = l'écriture automatique du profil depuis la
structure, sur la chaîne des têtes ; *tampon d'unification* = `notion_in` + `IdSpace`.

# ÉTAPE 2 — Une arête, deux tables, des tranches : le profil par rôle, le composé, la nature

> **Réécrite le 6 septembre 2026** : chaque signature est **complète** (types des paramètres
> et du retour), et les noms suivent **ta convention de `memory.rs`** — `source_node_id`,
> `target_node_id`, `role_node_id`, `previous_count`, `label_id`, `lang_id` : un nom dit ce
> qu'est la chose. Tout a été compilé et testé sur l'implémentation de référence
> (`cours/reference/`, 118 tests). D51, D52 ; résumé validé : `../resume-in-out-bounds.md`.
> C'est **la** refonte de la roadmap — la seule.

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
        Cortex, les tests, l'humain
                 │  des CHAÎNES : accumulate_role("army", "agent", "build", 1)
                 │                event("build", &[("agent","army"), ("patient","dam")])
                 ▼
┌─ Takalaya (lib.rs) ─ MINCE ─────────────────────────────────────────────────┐
│  LE TAMPON D'UNIFICATION (notion_in) : chaîne connue → son id ;              │
│  inconnue → ids.next() → memory.touch → symbols.bind → memory.declare        │
│  puis TRADUIT, DÉLÈGUE, PRÉSENTE                                              │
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
« army » ─────────────► │ symbols.id_in(0, "army") ?   Some(node_id) → node_id            │
                        │                              None → node_id = ids.next()        │
                        │                                     memory.touch(node_id)       ← injecté
                        │                                     symbols.bind(0, "army", node_id) ← relié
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
regroupe les langues dans un `Vec<Language>` (`LangId` = l'index, `"fr"` = 0) et garde **un**
index inverse global, `of_notion` : notion → `[(langue, étiquette)]`. Un `LabelId` est l'index
d'une étiquette **dans sa langue** : `(lang_id, label_id)` désigne une étiquette ; `label_id`
seul ne veut rien dire.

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

Deux fonctions manipulent cette liste : **`denotes_of`** la **lit** (c'est ce que `candidates`
rend à Cortex pour qu'il choisisse selon le contexte) ; **`denote`** l'**écrit** (« cette étiquette
désigne aussi cette notion, `count` fois de plus »). Qui écrit : `bind` quand la chaîne existe déjà ;
la nuit (étape 8) quand l'alignement découvre que `(en, "cat")` parle de la même notion que
`(fr, "chat")` ; l'import d'une Snapshot (étape 9).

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

#[derive(Archive, Serialize, Deserialize)]                   // PAS de Default dérivé : langs doit contenir "fr"
pub struct Symbols {
    pub(crate) langs: Vec<Language>,                                 // LangId = l'index ; "fr" = 0
    pub(crate) of_notion: FxHashMap<NodeId, Vec<(LangId, LabelId)>>, // L'INVERSE, global : notion → ses étiquettes, toutes langues
}

impl Default for Symbols {
    fn default() -> Self {
        Symbols { langs: vec![Language { name: "fr".to_string(), ..Language::default() }], of_notion: FxHashMap::default() }
    }
}
```

`pub(crate)` sur les champs : `export.rs` (étape 9) et `archive.rs` (étape 8) les lisent ;
personne d'autre. **Pourquoi `Box<str>` en clé et non `(LangId, Box<str>)`** : avec la table par
langue, la porte se lit avec un `&str` nu (`by_string.get(text)`, par `Borrow<str>`) — zéro
allocation par lecture ; l'ancienne clé composée en imposait une à chaque `id()`.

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
    pub fn id(&self, text: &str) -> Option<NodeId>;                              // = id_in(0, text)
    pub fn name_in(&self, node_id: NodeId, lang_id: LangId) -> Option<&str>;      // la première étiquette de cette langue
    pub fn name(&self, node_id: NodeId) -> Option<&str>;                         // = name_in(node_id, 0)
    pub fn labels_of(&self, node_id: NodeId) -> &[(LangId, LabelId)];            // toutes langues
    pub fn notions(&self) -> impl Iterator<Item = (NodeId, &str)> + '_;          // les notions NOMMÉES — pour to_text
    pub fn notion_count(&self) -> usize;                                         // = of_notion.len() — un composé n'y est pas
    pub fn len(&self) -> usize;                                                  // alias de notion_count (l'étape 1)
    pub fn is_empty(&self) -> bool;
}
```

**Ce que chaque fonction réalise** (`bind`, `denote`, `name_in`, `notions` : ci-dessous) :

- `new` → `Symbols::default()` : `langs = vec![Language { name: "fr", ..Default::default() }]`, `of_notion` vide.
- `lang_id` → `self.langs.iter().position(|language| language.name == lang_name)`, converti en `LangId`.
- `lang_id_or_create` → `lang_id(lang_name)` ; sinon `self.langs.push(Language { name: lang_name.to_string(), ..Default::default() })`
  et rendre `(self.langs.len() - 1) as LangId`.
- `lang_name` → `&self.langs[lang_id as usize].name`.
- `lang_of` → `self.of_notion.get(&node_id)?.first()` → sa langue (`.0`). Sert à la nuit (étape 8 : deux notions
  ne fusionnent que si leurs premières étiquettes sont dans la même langue).
- `label_of` → `self.langs.get(lang_id as usize)?.by_string.get(text).copied()` — `get` (pas `[]`) : une langue
  inconnue rend `None`, elle ne panique pas.
- `label_text` → `&self.langs[lang_id as usize].labels[label_id as usize].text`.
- `denotes_of` → **lire** la liste des notions que l'étiquette désigne, avec leurs comptes, triée par compte décroissant :
  `&self.langs[lang_id as usize].labels[label_id as usize].denotes`. Sur l'exemple : `denotes_of(0, 3) == &[(56, 900), (57, 140)]`.
  Aucune copie (une tranche empruntée) ; une étiquette qui n'existe pas panique : on ne l'appelle qu'avec un `label_id` rendu par `label_of` ou `bind`.
- `candidates` → `label_of(lang_id, text)` ; `Some(label_id)` → `denotes_of(lang_id, label_id)` ; `None` → `&[]`.
- `id_in` → `candidates(lang_id, text).first()` → son `.0` (la notion la plus comptée, `denotes` étant trié).
- `id` → `id_in(0, text)`. `name` → `name_in(node_id, 0)`.
- `labels_of` → `self.of_notion.get(&node_id)` en tranche, ou `&[]`.
- `notion_count` → `self.of_notion.len()`. `len` → `notion_count()`. `is_empty` → `self.of_notion.is_empty()`.

**L'algorithme de `bind`** :
1. `text.is_empty()` → `Err(SymbolError::EmptyName)`.
2. `self.langs[lang_id as usize].by_string.get(text)` — connue → `let label_id = *…` ;
   `self.denote(lang_id, label_id, node_id, 1)` ; `Ok(label_id)`.
3. Inconnue : `let language = &mut self.langs[lang_id as usize]` ;
   `let label_id = language.labels.len() as LabelId` ;
   `language.labels.push(Label { text: Box::from(text), denotes: vec![(node_id, 1)] })` ;
   `language.by_string.insert(Box::from(text), label_id)` ;
   `language.by_len.entry(text.chars().count()).or_default().push(label_id)` ;
   `self.of_notion.entry(node_id).or_default().push((lang_id, label_id))` ; `Ok(label_id)`.
   *Idiome d'emprunt* : `language` emprunte `self.langs` en `&mut` ; `self.of_notion` est un
   **autre champ** — accepté (emprunts disjoints), tant que tu n'appelles pas une méthode de `self` entre les deux.

**`denote(lang_id, label_id, node_id, count)`** — **écrire** « l'étiquette `(lang_id, label_id)` désigne aussi la notion
`node_id`, `count` fois de plus ». Sur l'exemple, `denote(0, 3, 57, 10)` fait passer `denotes` à `[(56, 900), (57, 150)]` ;
`denote(0, 3, 58, 2000)` ajoute la notion 58 et la met en tête : `[(58, 2000), (56, 900), (57, 150)]`, et `of_notion[58]` reçoit `(0, 3)`.
Les étapes :
1. `let denotes = &mut self.langs[lang_id as usize].labels[label_id as usize].denotes;`
2. `match denotes.iter_mut().find(|(denoted_node_id, _)| *denoted_node_id == node_id)` :
   `Some(entry)` → `entry.1 += count` (la notion y était : son compte monte) ;
   `None` → `denotes.push((node_id, count))` **et** `self.of_notion.entry(node_id).or_default().push((lang_id, label_id))`
   (la notion est neuve pour cette étiquette : l'index inverse doit l'apprendre, sinon `name_in(node_id, lang_id)` ne la trouvera pas).
3. `denotes.sort_by_key(|denote| std::cmp::Reverse(denote.1));` — le plus compté en premier, c'est l'invariant que `id_in` et `candidates` supposent.
Ne rend rien ; ne crée jamais de notion ni d'étiquette (c'est `bind` et le tampon qui créent).
**`name_in`** : `self.of_notion.get(&node_id)?` → la première paire dont `.0 == lang_id`,
rendre `self.label_text(lang_id, label_id)`.
**`notions`** : `self.of_notion.keys()` → `(node_id, self.name(node_id)?)`.

### 1.4 — `src/lib.rs` : la façade et le tampon

```rust
pub mod ids;
use ids::IdSpace;

#[derive(Archive, Serialize, Deserialize)]           // plus de Default dérivé : Default = new()
pub struct Takalaya {
    ids: IdSpace,
    symbols: Symbols,
    memory: Memory,
}

impl Takalaya {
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
    fn notion(&mut self, text: &str) -> Result<NodeId, TakalayaError> { self.notion_in(0, text) }
}
```

- `accumulate` et `replace` de l'étape 1 : `let source_node_id = self.notion(source_symbol)?;
  let target_node_id = self.notion(target_symbol)?;` puis la délégation, comme avant.
- **`to_text` change dès ce pas** : les ids ne sont plus `0..len` —
  `let mut names: Vec<(NodeId, &str)> = self.symbols.notions().collect(); names.sort_by_key(|&(_, name)| name);`
  puis la même boucle.

### 1.5 — Les tests unitaires de `symbols.rs`

Les 7 tests existants gardent leur sens ; ils passent par une aide qui rejoue le tampon en
miniature (la façade n'est pas visible depuis `symbols.rs`) :

```rust
    fn fresh() -> (IdSpace, Symbols) { (IdSpace::new(), Symbols::new()) }
    /// Le tampon d'unification, en miniature : connu → son id ; sinon un id neuf, relié.
    fn intern(ids: &IdSpace, symbols: &mut Symbols, text: &str) -> Result<NodeId, SymbolError> {
        if text.is_empty() { return Err(SymbolError::EmptyName); }
        if let Some(node_id) = symbols.id(text) { return Ok(node_id); }
        let node_id = ids.next();
        symbols.bind(0, text, node_id)?;
        Ok(node_id)
    }
```

**Les ids partent de 1** : `ids_are_contiguous_from_one` (1, 2, 1 ; `ids.allocated() == 3`),
`ten_thousand_distinct_symbols` (`i + 1`) ; `empty_name_rejected` vérifie aussi
`symbols.bind(0, "", 7) == Err(EmptyName)` et `ids.allocated() == 1`. Le 8ᵉ :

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
        assert_eq!(symbols.id("chat"), Some(cat_node_id));
        assert_eq!(symbols.name_in(cat_node_id, en_lang_id), Some("cat"));
    }
```

**Vert quand :** `cargo test --lib` → 11 passés (8 symbols + tes 3 de memory), et
**`cargo test --test takalaya` → 20/20** — l'étape 1 ne voit pas la différence.

---

## Pas 2 — `memory/` : la forme unique — `Key`, `Edge`, `Adj`, `Node`, `NodeStore`

C'est ici que `memory.rs` devient un dossier : `mod.rs` (la struct, `link`), `adj.rs`,
`nodes.rs`, `reserved.rs`, puis un fichier par famille (`profile.rs`, `pmi.rs`, `nature.rs`,
`compound.rs`, `columns.rs`) et `tests.rs`. Les sous-modules voient les champs privés de
`Memory` (définie dans `mod.rs`) ; `mod.rs` ré-exporte (`pub use adj::Key;` …) pour que
`takalaya::memory::Key` reste le chemin public.

### 2.1 — `memory/reserved.rs` : les familles et les réservés

```rust
use crate::NodeId;

pub const STRUCTURE: u8 = 0;   pub const PROFIL: u8 = 1;   pub const NATURE: u8 = 2;   pub const DERIVE: u8 = 3;

// rôles 1..=20 — l'ordre de RESERVED (lib.rs) : ids par construction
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
// portée 36..=46 (étape 4) : NON, POSSIBLE, OBLIGATOIRE, SOUHAITABLE, PASSE, FUTUR, EN_COURS, TOUS, CERTAINS, AUCUN, LA_PLUPART
// comparateurs 47..=52 : EGAL, SUP, INF, ENVIRON, SUP_EGAL, INF_EGAL
// rôles de comparaison 53..=55 : SUPERIEUR, INFERIEUR, AXE
pub const RESERVED_COUNT: NodeId = 55;
pub fn is_reserved_role(node_id: NodeId) -> bool { (1..=ROLE_COUNT).contains(&node_id) || (SUPERIEUR..=AXE).contains(&node_id) }
```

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

**Ce que chaque fonction réalise** (`entry`, `slice`, `family` : ci-dessous) :

- `get` → `Small(entries)` : `entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key).ok().map(|index| &entries[index].1)` ;
  `Large(map)` : `map.get(&key)`.
- `get_mut` → pareil, `Ok(index) => Some(&mut entries[index].1)`, `Err(_) => None` ; `map.get_mut(&key)`.
- `remove` → `Small` : `binary_search_by_key(…).ok().map(|index| entries.remove(index).1)` ; `Large` : `map.remove(&key)`.
- `iter` → `Small` : `entries.iter().map(|(entry_key, edge)| (entry_key, edge))` ; `Large` : `map.iter()` — chacun dans un `Box::new(…)`.
- `len` → `entries.len()` ou `map.len()`. `is_empty` → `self.len() == 0`.
- `freeze` → si `Large(map)` : `let entries: Vec<(Key, Edge)> = std::mem::take(map).into_iter().collect(); *self = Adj::Small(entries)`
  (un `BTreeMap` itère trié : le Vec l'est déjà) ; puis si `Small(entries)` : `entries.shrink_to_fit()`.

- `slice`/`family`/`iter` rendent **`Box<dyn Iterator>`** : les deux variantes produisent deux
  types d'itérateurs, une boîte les unifie. `Small` : `let lo = entries.partition_point(|(key, _)|
  key.famrole < famrole); let hi = entries.partition_point(|(key, _)| key.famrole <= famrole);
  entries[lo..hi].iter()` ; `Large` : `map.range(Key { famrole, node: 0 }..=Key { famrole, node: u32::MAX })`.
  `family(family)` : entre `(family as u32) << 24` et `… | 0x00FF_FFFF`.
- **`entry` — LE piège d'emprunt de l'étape (E0506)** : on ne peut pas remplacer `*self` en
  tenant `entries`. Trois temps : *décider* — `let must_promote = matches!(self, Adj::Small(entries)
  if entries.len() >= PROMOTE_AT && entries.binary_search_by_key(&key, |(entry_key, _)| *entry_key).is_err());` ;
  *promouvoir* — `let entries = match std::mem::take(self) { Adj::Small(entries) => entries, Adj::Large(_) =>
  unreachable!() }; *self = Adj::Large(entries.into_iter().collect());` ; *insérer* — `match self
  { Adj::Small(entries) => …binary_search → Ok(index) => &mut entries[index].1 / Err(index) => entries.insert(index,
  (key, Edge::default())) … ; Adj::Large(map) => map.entry(key).or_default() }`.
  `mem::take` exige `Default` — d'où l'`impl`.
- **Pourquoi `BTreeMap` et pas `FxHashMap`** : une table de hachage ne rend pas de plage ; un hub
  (`in[build]`, un million d'événements) est lu **par tranche**.

### 2.3 — `memory/nodes.rs` : le nœud et le magasin

```rust
use super::adj::Adj;
use crate::NodeId;
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;

/// Un nœud : deux tables. C'est tout.
#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node { pub(crate) out: Adj, pub(crate) r#in: Adj }       // `in` est un mot-clé : r#in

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

**Ce que chaque fonction réalise :**

- `get` → `if node_id == 0 { return None; }` puis `Dense(nodes) => nodes.get(node_id as usize)`, `Sparse(nodes) => nodes.get(&node_id)`.
- `get_mut` → la même chose avec `get_mut`.
- `contains` → `self.get(node_id).is_some()`.
- `touch` → `Dense(nodes)` : `if nodes.len() <= node_id as usize { nodes.resize_with(node_id as usize + 1, Node::default) }` ;
  `Sparse(nodes)` : `nodes.entry(node_id).or_default();`. Un nœud déjà là n'est pas touché.
- `ids` → `Dense(nodes)` : `Box::new(1..nodes.len() as NodeId)` ; `Sparse(nodes)` : `Box::new(nodes.keys().copied())`.

### 2.4 — `memory/mod.rs` : la struct

```rust
use crate::{ALPHA, Count, NodeId, PMI};
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;
use thiserror::Error;

pub mod adj;  pub mod nodes;  pub mod reserved;
mod columns;  mod compound;  mod nature;  mod pmi;  mod profile;
#[cfg(test)] mod tests;                                     // tests.rs EST le module (pas de `mod tests {}` dedans)
pub use adj::{Adj, ArchivedAdj, Edge, Key, PROMOTE_AT};
pub use compound::Skeleton;
pub use nodes::{ArchivedNodeStore, Node, NodeStore};
pub use reserved::*;

#[derive(Debug, Error, PartialEq)]
pub enum MemoryError {
    #[error("lien réflexif")]      Reflexive,
    #[error("noeud inexistant")]   NENode,
    #[error("composé déjà posé")]  AlreadyCompound,          // insert_compound sur un nœud qui a déjà une structure
}

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Memory {
    pub(crate) nodes: NodeStore,
    skeletons: FxHashMap<u64, NodeId>,                       // empreinte 64 bits → id, VÉRIFIÉE (D52.5)
    collisions: FxHashMap<u64, Vec<NodeId>>,                 // les rares empreintes partagées
    total_count: Count,
    update_count: Count,
}
```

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

## Pas 3 — `memory/mod.rs` + `memory/profile.rs` : `link`, et l'étape 1 rejouée sur PROFIL

### 3.1 — `mod.rs` : la vie d'un nœud et l'unique écriture

```rust
impl Memory {
    pub fn new() -> Memory;
    pub fn touch(&mut self, node_id: NodeId);                    // crée le nœud vide — la façade l'appelle après chaque ids.next()
    pub fn exists(&self, node_id: NodeId) -> bool;
    pub fn out(&self, node_id: NodeId) -> Option<&Adj>;
    pub fn r#in(&self, node_id: NodeId) -> Option<&Adj>;

    /// L'UNIQUE écriture : out[source] et in[target], miroir. Les TROIS nœuds doivent exister.
    pub fn link(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, delta: Count) -> Result<(), MemoryError> {
        self.validate_source_target(source_node_id, role_node_id, target_node_id)?;   // ta fonction de l'étape 1, avec le rôle en plus
        self.nodes.get_mut(source_node_id).unwrap().out.entry(Key::new(family, role_node_id, target_node_id)).count += delta;   // emprunt 1
        self.nodes.get_mut(target_node_id).unwrap().r#in.entry(Key::new(family, role_node_id, source_node_id)).count += delta;  // emprunt 2, après
        self.total_count += delta;
        self.update_count += 1;
        Ok(())
    }
    /// Les rejets (D12, D13) : réflexif, ou un des TROIS nœuds inexistant (source, cible, rôle).
    fn validate_source_target(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError>;
    /// Poser un compte exact (un replace) : des deux côtés. Un replace peut BAISSER.
    fn set_count(&mut self, source_node_id: NodeId, family: u8, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;
}
```

**Ce que chaque fonction réalise :**

- `new` → `Memory::default()` (le `#[derive(Default)]` suffit : `NodeStore::Dense(vec![])`, tables vides, compteurs à 0).
- `touch` → `self.nodes.touch(node_id)`. `exists` → `self.nodes.contains(node_id)`.
- `out` → `self.nodes.get(node_id).map(|node| &node.out)` ; `r#in` → `… &node.r#in`.
- `validate_source_target` → `source_node_id == target_node_id` → `Err(Reflexive)` ; un des trois `!exists` → `Err(NENode)` ; sinon `Ok(())`.
- `link` → le corps ci-dessus : valider, `out[source].entry(Key::new(family, role, target)).count += delta`,
  `in[target].entry(Key::new(family, role, source)).count += delta`, `total_count += delta`, `update_count += 1`.
- `set_count` → valider ; `out[source].entry(…).count = count` et `in[target].entry(…).count = count` (le `=` remplace : un
  `replace` peut baisser) ; `update_count += 1` ; **pas** `total_count` (on ne sait pas de combien il a bougé — accepté).

### 3.2 — `profile.rs` : la famille PROFIL

```rust
impl Memory {
    pub fn set(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;        // set_count(…, PROFIL, …)
    pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>; // link(…, PROFIL, …)
    pub fn weight(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count>;   // out(source)?.get(Key::new(PROFIL, role, target))
    pub fn weight_all(&self, source_node_id: NodeId, target_node_id: NodeId) -> Option<Count>;                    // la somme sur les rôles ; None si aucun
    pub fn pmi(&self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<PMI>;
    pub fn links(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Count)>;                   // la tranche, non triée
    pub fn links_all(&self, source_node_id: NodeId) -> Vec<(NodeId, Count)>;                                     // tous les rôles, fusionnés par cible
    pub fn links_typed(&self, source_node_id: NodeId) -> Vec<(NodeId, NodeId, Count)>;                           // (rôle, cible, compte) — pour l'étape 5
    pub fn out_count(&self, source_node_id: NodeId) -> Count;                                                    // Σ des comptes sortants de PROFIL
    pub fn global_links_count(&self) -> usize;                                                                   // Σ sur nodes.ids() de out.family(PROFIL).count()
}
```

**Ce que chaque fonction réalise :**

- `set` → `self.set_count(source_node_id, PROFIL, role_node_id, target_node_id, count)`.
- `accumulate` → `self.link(source_node_id, PROFIL, role_node_id, target_node_id, count)`.
- `weight` → `self.out(source_node_id)?.get(Key::new(PROFIL, role_node_id, target_node_id)).map(|edge| edge.count)`.
- `weight_all` → parcourir `self.out(source_node_id)?.family(PROFIL)` ; pour chaque `(key, edge)` avec `key.node == target_node_id` :
  `sum += edge.count`, `found = true` ; rendre `Some(sum)` si `found`, sinon `None` (aucun lien ≠ un lien à 0).
- `pmi` → comme `weight`, avec `.map(|edge| edge.pmi)`.
- `links` → `self.out(source_node_id)` : `Some(adjacency)` → `adjacency.slice(Key::famrole(PROFIL, role_node_id)).map(|(key, edge)| (key.node, edge.count)).collect()` ;
  `None` → `Vec::new()`. Pas de tri ici (la façade trie, D19).
- `links_all` → une `sums: FxHashMap<NodeId, Count>` ; pour chaque `(key, edge)` de `family(PROFIL)` : `*sums.entry(key.node).or_insert(0) += edge.count` ;
  `sums.into_iter().collect()`.
- `links_typed` → `family(PROFIL).map(|(key, edge)| (key.role(), key.node, edge.count)).collect()`.
- `out_count` → `self.out(source_node_id).map(|adjacency| adjacency.family(PROFIL).map(|(_, edge)| edge.count).sum()).unwrap_or(0)`.
- `derived` (étape 5, même fichier) → comme `links` avec `Key::famrole(DERIVE, role_node_id)`.
- `global_links_count` → `self.nodes.ids().filter_map(|node_id| self.out(node_id)).map(|adjacency| adjacency.family(PROFIL).count()).sum()`.

### 3.3 — `pmi.rs` : marges CALCULÉES, `closests` par rôle

```rust
impl Memory {
    pub(crate) fn margin(&self, node_id: NodeId, family: u8) -> u64;               // Σ comptes de out.family(f) + in.family(f)
    pub(crate) fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI;   // inchangée
    pub fn update_pmi(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError>;
    pub fn global_pmi_update(&mut self);                                           // deux passes : les marges de tous les ids, z_alpha, puis chaque arête PROFIL
    /// Voisins communs dans le MÊME (famille, rôle), harmonique (D21), sur les familles choisies.
    pub fn closests(&self, source_node_id: NodeId, families: &[u8]) -> Vec<(NodeId, f32)>;
}
```

**Ce que chaque fonction réalise :**

- `margin` → `let node = self.nodes.get(node_id).unwrap()` ; `node.out.family(family).map(|(_, edge)| edge.count as u64).sum::<u64>()`
  `+ node.r#in.family(family).map(…).sum::<u64>()`. Plus de `outbound_count`/`inbound_count` stockés : la marge se **calcule** (D51).
- `pmi_value` → inchangée depuis l'étape 1 : `0.0` si un des quatre est nul ; sinon
  `(count.ln() + z_alpha.ln() − m_source.ln() − ALPHA · m_target.ln()).max(0.0) as PMI`.
- `update_pmi` → `let count = self.weight(source_node_id, role_node_id, target_node_id).ok_or(NENode)?` ;
  `m_source`, `m_target` par `margin(…, PROFIL)` ; `let z_alpha = self.z_alpha_recount()` (étape 10 : la somme des `margin^ALPHA` sur `nodes.ids()`) ;
  `pmi = Self::pmi_value(count, m_source, m_target, z_alpha)` ; l'écrire dans `out[source].get_mut(Key::new(PROFIL, role, target)).ok_or(NENode)?.pmi`.
- `global_pmi_update` → (1) `node_ids: Vec<NodeId> = self.nodes.ids().collect()` ; `margins: FxHashMap<NodeId, u64>` = chaque id → `margin(id, PROFIL)` ;
  `z_alpha = Σ margin^ALPHA` (et `self.z_alpha = z_alpha`, étape 10) ; (2) pour chaque `source_node_id` : `m_source = margins[&source_node_id]`,
  `s_node = self.nodes.get_mut(source_node_id).unwrap()`, `keys: Vec<Key> = s_node.out.family(PROFIL).map(|(key, _)| *key).collect()`
  (copier les clés d'abord : on ne peut pas itérer `out` et le modifier) ; pour chaque `key` : `edge = s_node.out.get_mut(key).unwrap()`,
  `edge.pmi = pmi_value(edge.count, m_source, margins[&key.node], z_alpha)`.

`closests` : `let Some(s_node) = self.nodes.get(source_node_id) else { return Vec::new() }` ; pour chaque
`(key_sv, edge_sv)` de `s_node.out.family(family)` avec `edge_sv.count > 0`, les candidats sont
**`v_node.r#in.slice(key_sv.famrole)`** (`v_node = self.nodes.get(key_sv.node)`) — le même (famille, rôle) ;
pour chaque `(key_cv, edge_cv)` : `let candidate = key_cv.node` ; sauter si `candidate == source_node_id`
ou `edge_cv.count == 0` ; `let w_cv = edge_cv.count` ;
`*scores.entry(candidate).or_insert(0.0) += 1.0 / (1.0 / edge_sv.count as f32 + 1.0 / w_cv as f32)`.
`closests(a)` de l'étape 1 = `closests(a, &[PROFIL])`.

### 3.4 — `lib.rs` : l'étape 1 sur `PROFIL ‖ assoc`, et le profil par rôle

```rust
impl Takalaya {
    /// Un rôle : une notion, déclarée `rôle` à sa première utilisation (declare : pas 4).
    fn role(&mut self, text: &str) -> Result<NodeId, TakalayaError>;

    pub fn accumulate(&mut self, source_symbol: &str, target_symbol: &str, count: Count) -> Result<(), TakalayaError>;   // = accumulate_role(s, "assoc", t, count)
    pub fn replace(&mut self, source_symbol: &str, target_symbol: &str, count: Count) -> Result<(), TakalayaError>;
    pub fn weight(&self, source_symbol: &str, target_symbol: &str) -> Option<Count>;                                     // weight_all
    pub fn pmi(&self, source_symbol: &str, target_symbol: &str) -> Option<PMI>;                                          // rôle ASSOC
    pub fn links(&self, source_symbol: &str) -> Vec<(&str, Count)>;                                                     // links_all, puis tri D19
    pub fn closests(&self, source_symbol: &str) -> Vec<(&str, f32)>;                                                    // closests(id, &[PROFIL]), filter_map(name), total_cmp
    pub fn notion_count(&self) -> usize;                                                                                 // symbols.notion_count() − RESERVED.len()
    pub fn global_links_count(&self) -> usize;

    pub fn accumulate_role(&mut self, source_symbol: &str, role_symbol: &str, target_symbol: &str, count: Count) -> Result<(), TakalayaError>;
    pub fn replace_role(&mut self, source_symbol: &str, role_symbol: &str, target_symbol: &str, count: Count) -> Result<(), TakalayaError>;
    pub fn weight_role(&self, source_symbol: &str, role_symbol: &str, target_symbol: &str) -> Option<Count>;            // symbols.id : ne crée rien
    pub fn links_role(&self, source_symbol: &str, role_symbol: &str) -> Vec<(&str, Count)>;                            // tri D19
    pub fn find_id(&self, text: &str) -> Option<NodeId>;                                                                 // = symbols.id
    pub fn allocated(&self) -> u32;                                                                                      // = ids.allocated — pour les tests
}
```

**Ce que chaque fonction réalise :**

- `role` → `let node_id = self.notion(text)?` ; `if !self.memory.is(node_id, ROLE) { self.memory.declare(node_id, ROLE)?; }` (pas 4) ; `Ok(node_id)`.
- `role_name(&self, role_node_id: NodeId) -> &str` (privée) → `self.symbols.name(role_node_id).unwrap_or("?")` — pour `render`, `to_text`.
- `accumulate` → `self.accumulate_role(source_symbol, "assoc", target_symbol, count)`. `replace` → `replace_role(…, "assoc", …)`.
- `weight` → `self.memory.weight_all(self.symbols.id(source_symbol)?, self.symbols.id(target_symbol)?)` — `id()` : une lecture ne crée rien.
- `pmi` → `self.memory.pmi(self.symbols.id(source_symbol)?, ASSOC, self.symbols.id(target_symbol)?)`.
- `links` → `source_node_id = self.symbols.id(source_symbol)` sinon `Vec::new()` ; `results = self.memory.links_all(source_node_id)` traduit
  `(target_node_id, count)` → `(self.symbols.name(target_node_id).unwrap(), count)` ; tri D19 :
  `results.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(right.0)))`.
- `closests` → `self.memory.closests(source_node_id, &[PROFIL])`, `filter_map` sur `symbols.name` (un composé n'a pas de nom : ignoré),
  tri par `right.1.total_cmp(&left.1)` puis nom.
- `notion_count` → `self.symbols.notion_count() - RESERVED.len()`. `global_links_count` → délégué.
- `accumulate_role` → `source_node_id = self.notion(source_symbol)?`, `role_node_id = self.role(role_symbol)?`, `target_node_id = self.notion(target_symbol)?` ;
  `self.memory.accumulate(source_node_id, role_node_id, target_node_id, count)?`. (**D37** : les trois internements précèdent le refus réflexif — `x` reste interné.)
- `replace_role` → pareil avec `self.memory.set(…)`.
- `weight_role` → `self.memory.weight(self.symbols.id(source_symbol)?, self.symbols.id(role_symbol)?, self.symbols.id(target_symbol)?)`.
- `weight_role_id(&self, source_node_id: NodeId, role_symbol: &str, target_symbol: &str) -> Option<Count>` → pareil, la source déjà en id (un composé).
- `pmi_role(&self, source_symbol: &str, role_symbol: &str, target_symbol: &str) -> Option<PMI>` et
  `pmi_role_id(&self, source_node_id: NodeId, role_symbol: &str, target_symbol: &str) -> Option<PMI>` → `self.memory.pmi(…)`.
- `links_role` → `self.memory.links(source_node_id, role_node_id)` traduit en noms, tri D19.
- `find_id` → `self.symbols.id(text)`. `allocated` → `self.ids.allocated()`.
- `memory(&self) -> &Memory` → `&self.memory` (les tests d'intégration lisent la couche du dessous par ce chemin).

`closests` : un candidat composé n'a pas de nom → `filter_map(|(candidate_node_id, score)|
self.symbols.name(candidate_node_id).map(|name| (name, score)))`.

**Vert quand :** **`cargo test --test takalaya` → 20/20**, `cargo test --lib` (tes tests de
memory adaptés : une aide `base(count: NodeId) -> Memory` qui `touch` `1..=count` ; rôle `ASSOC` ;
`NENode` sur un id inconnu ; le miroir lu dans `in`), et :

```rust
    #[test]
    fn accumulate_adds_up_and_roles_are_slices() {
        let mut memory = base(40);
        memory.accumulate(35, 31, 34, 1).unwrap();     // 31 = un rôle « agent » touché par base()
        memory.accumulate(35, 32, 34, 2).unwrap();     // 32 = « patient »
        assert_eq!(memory.weight(35, 31, 34), Some(1));
        assert_eq!(memory.weight_all(35, 34), Some(3));
        assert_eq!(memory.weight(34, 31, 35), None);   // dirigé
        assert_eq!(memory.links(35, 31), vec![(34, 1)]);
        assert_eq!(memory.global_links_count(), 2);
    }
```

---

## Pas 4 — `memory/nature.rs` + `lib.rs` : la nature, et les réservés par construction

```rust
impl Memory {
    /// « node_id est un nature_node_id » — monotone : rien ne retire une nature.
    pub fn declare(&mut self, node_id: NodeId, nature_node_id: NodeId) -> Result<(), MemoryError>;   // link(node_id, NATURE, EST, nature_node_id, 1)
    /// Directement, ou — pour un composé — déduit de sa tête (D52.3).
    pub fn is(&self, node_id: NodeId, nature_node_id: NodeId) -> bool;
    pub fn members(&self, nature_node_id: NodeId) -> Vec<NodeId>;                                   // in(nature).slice(Key::famrole(NATURE, EST))
}
```

**Ce que chaque fonction réalise :**

- `declare` → `self.link(node_id, NATURE, EST, nature_node_id, 1)` — le compte monte à chaque déclaration, on ne s'en sert pas.
- `is` → `let Some(node) = self.nodes.get(node_id) else { return false }` ; `node.out.get(Key::new(NATURE, EST, nature_node_id)).is_some()` → `true` ;
  sinon la déduction par la tête, décrite ci-dessous.
- `members` → `self.r#in(nature_node_id)` : `Some(adjacency)` → `adjacency.slice(Key::famrole(NATURE, EST)).map(|(key, _)| key.node).collect()` ; `None` → vide.

`is` : l'arête `(NATURE, est, nature)` de `node_id` ; sinon
`let head_nature_node_id = match nature_node_id { EVENEMENT => VERBE, GROUPE => NOM, QUANTITE => UNITE, COMPOSE => 0, _ => return false };`
puis `match self.head(node_id) { Some(head_node_id) => nature_node_id == COMPOSE || self.is(head_node_id, head_nature_node_id), None => false }`
(`head` : pas 5 — écris-le en même temps, trois lignes).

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
    pub fn new() -> Takalaya;      // pour chaque nom de RESERVED : ids.next() ; memory.touch ; symbols.bind(0, name, id) ; puis
                                   // pour id in 1..=55 : declare(id, RESERVE) sauf id == RESERVE (réflexif !) ; declare(id, ROLE) si is_reserved_role(id)
    pub fn is(&self, symbol: &str, nature_symbol: &str) -> bool;
    pub fn is_id(&self, node_id: NodeId, nature_symbol: &str) -> bool;
    pub fn members(&self, nature_symbol: &str) -> Vec<&str>;        // trié
    pub fn role_count(&self) -> usize;                             // members(ROLE).len()
}
```

**Ce que chaque fonction de la façade réalise :**

- `new` → `let mut takalaya = Takalaya { ids: IdSpace::new(), symbols: Symbols::new(), memory: Memory::new() }` ; pour chaque `reserved_name` de `RESERVED` :
  `let node_id = takalaya.ids.next(); takalaya.memory.touch(node_id); takalaya.symbols.bind(0, reserved_name, node_id).unwrap();` ;
  **puis** (tous doivent exister avant `declare`) pour `node_id in 1..=RESERVED_COUNT` : `if node_id != RESERVE { declare(node_id, RESERVE) }` ;
  `if is_reserved_role(node_id) { declare(node_id, ROLE) }`.
- `is` → `(self.symbols.id(symbol), self.symbols.id(nature_symbol))` ; les deux `Some` → `self.memory.is(node_id, nature_node_id)` ; sinon `false`.
- `is_id` → `self.symbols.id(nature_symbol).map(|nature_node_id| self.memory.is(node_id, nature_node_id)).unwrap_or(false)`.
- `members` → `self.memory.members(nature_node_id)`, `filter_map(symbols.name)`, `results.sort()`.
- `role_count` → `self.memory.members(ROLE).len()`.

Et `notion_in` gagne sa dernière ligne : `self.memory.declare(node_id, NOTION)?;` ; `role` :
`if !self.memory.is(node_id, ROLE) { self.memory.declare(node_id, ROLE)?; }`. **Deux pièges** : le
rôle de quantité s'appelle `valeur` (la chaîne "nombre" est la nature) ; `réservé` ne peut pas
se déclarer lui-même (`declare(21, 21)` = réflexif) — on le saute.

**Vert quand :** `cargo test --test roles` → **7/7** : T2.1 (`find_id("kind") == Some(1)` …
`find_id("axe") == Some(55)` ; `is("kind", "rôle")` ; `notion_count() == 0` ;
`global_links_count() == 0`), T2.2–T2.4, T2.5 (`closests` par rôle : `renard` à 1,2, pas
`souris`), T2.6 (`role_count() == 23 + 1`), T2.7 (les erreurs des couches ; `save`/`load` ;
`IdSpace` restauré ; **D37** : le refus réflexif laisse `x` interné).

---

## Pas 5 — `memory/compound.rs` : le squelette est une tranche ; l'empreinte

```rust
use super::*;
use std::hash::{Hash, Hasher};

/// La tranche STRUCTURE sortante d'un composé, triée — (kind, tête) comprise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skeleton(pub Vec<Key>);

impl Skeleton {
    pub fn canonical(head_node_id: NodeId, parts: &[(NodeId, NodeId)]) -> Skeleton {      // parts = (rôle, partie)
        let mut keys: Vec<Key> = parts.iter().map(|&(role_node_id, part_node_id)| Key::new(STRUCTURE, role_node_id, part_node_id)).collect();
        keys.push(Key::new(STRUCTURE, KIND, head_node_id));
        keys.sort_unstable();                          // les doublons RESTENT (« chat et chien » = deux (agent, ·))
        Skeleton(keys)
    }
    pub fn fingerprint(&self) -> u64;                  // un FxHasher sur les clés triées — VÉRIFIÉ ensuite (D52.5)
    pub fn head(&self) -> Option<NodeId>;              // la clé de famrole == Key::famrole(STRUCTURE, KIND)
}

impl Memory {
    pub fn head(&self, node_id: NodeId) -> Option<NodeId>;                       // la première entrée de out.slice(STRUCTURE ‖ KIND)
    pub fn is_compound(&self, node_id: NodeId) -> bool;                          // head(node_id).is_some()
    pub fn compound_count(&self, node_id: NodeId) -> Option<Count>;              // le compte de l'arête kind (D52.4)
    pub fn parts(&self, node_id: NodeId) -> Vec<(NodeId, NodeId)>;              // (rôle, partie), sans kind, dans l'ordre trié
    pub fn skeleton_of(&self, node_id: NodeId) -> Option<Skeleton>;
    pub fn occurrences(&self, part_node_id: NodeId, role_node_id: NodeId) -> Vec<NodeId>;   // in(part).slice(STRUCTURE ‖ rôle) : les composés qui me contiennent
    pub fn is_top_level(&self, node_id: NodeId) -> bool;                         // composé ET in.family(STRUCTURE) vide
    fn skeleton_matches(&self, node_id: NodeId, skeleton: &Skeleton) -> bool;    // out.family(STRUCTURE) == skeleton.0, clé à clé
    pub fn find(&self, skeleton: &Skeleton) -> Option<NodeId>;                   // skeletons[fp], puis collisions[fp] ; chacun VÉRIFIÉ
}
```

**Ce que chaque fonction réalise :**

- `Skeleton::fingerprint` → `let mut hasher = rustc_hash::FxHasher::default()` ; pour chaque `key` de `self.0` : `key.famrole.hash(&mut hasher); key.node.hash(&mut hasher)` ;
  `hasher.finish()`.
- `Skeleton::head` → `self.0.iter().find(|key| key.famrole == Key::famrole(STRUCTURE, KIND)).map(|key| key.node)`.
- `head` → `self.out(compound_node_id)?.slice(Key::famrole(STRUCTURE, KIND)).next().map(|(key, _)| key.node)`.
- `is_compound` → `self.head(node_id).is_some()`.
- `compound_count` → la même tranche, `.map(|(_, edge)| edge.count)`.
- `parts` → `self.out(compound_node_id)` : `family(STRUCTURE).filter(|(key, _)| key.role() != KIND).map(|(key, _)| (key.role(), key.node)).collect()` ; sinon vide.
- `skeleton_of` → `keys: Vec<Key> = self.out(compound_node_id)?.family(STRUCTURE).map(|(key, _)| *key).collect()` ; vide → `None`, sinon `Some(Skeleton(keys))`.
- `occurrences` → `self.r#in(part_node_id)` : `slice(Key::famrole(STRUCTURE, role_node_id)).map(|(key, _)| key.node).collect()` ; sinon vide.
- `is_top_level` → `self.is_compound(compound_node_id) && self.r#in(compound_node_id).map(|adjacency| adjacency.family(STRUCTURE).next().is_none()).unwrap_or(true)`.
- `skeleton_matches` → `self.out(compound_node_id)` : `adjacency.family(STRUCTURE).map(|(key, _)| *key).eq(skeleton.0.iter().copied())` (les deux sont triés : une
  comparaison clé à clé) ; `None` → `false`.
- `find` → `fingerprint = skeleton.fingerprint()` ; `if let Some(&compound_node_id) = self.skeletons.get(&fingerprint)` et `skeleton_matches` → `Some` ;
  sinon `self.collisions.get(&fingerprint)?.iter().copied().find(|&compound_node_id| self.skeleton_matches(compound_node_id, skeleton))`.

**Piège :** trier **avant** d'empreindre ; comparer **après** — `kind = 1` est le plus petit
rôle : l'arête de tête est toujours **la première** de la plage.

**Vert quand :**

```rust
    #[test]
    fn skeleton_is_order_independent() {
        let skeleton_a = Skeleton::canonical(34, &[(32, 36), (31, 35)]);
        let skeleton_b = Skeleton::canonical(34, &[(31, 35), (32, 36)]);
        assert_eq!(skeleton_a, skeleton_b);
        assert_eq!(skeleton_a.fingerprint(), skeleton_b.fingerprint());
        assert_ne!(skeleton_a.fingerprint(), Skeleton::canonical(34, &[(31, 36), (32, 35)]).fingerprint());
        assert_eq!(skeleton_a.0[0], Key::new(STRUCTURE, KIND, 34));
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

**`insert_compound`** :
1. `let head_node_id = skeleton.head().ok_or(MemoryError::NENode)?;` **Vérifier avant d'écrire** :
   `compound_node_id` existe ; chaque `key.node` **et chaque `key.role()`** existent (`NENode`) ;
   `compound_node_id` n'a **aucune** arête sortante (sinon `AlreadyCompound`).
2. `self.link(compound_node_id, STRUCTURE, KIND, head_node_id, count)?` — **le compte vit ici** ;
   puis, pour chaque `key` de `skeleton.0` avec `key.role() != KIND` :
   `self.link(compound_node_id, STRUCTURE, key.role(), key.node, 1)?`. Les miroirs sont les occurrences.
3. Nature : **rien** (D52.3).
4. `let fingerprint = skeleton.fingerprint();` — `skeletons.insert(fingerprint, compound_node_id)` si
   libre, sinon `collisions.entry(fingerprint).or_default().push(compound_node_id)`.
5. `self.project(compound_node_id, count)`.

**`bump`** : `let head_node_id = self.head(compound_node_id).ok_or(MemoryError::NENode)?` ;
`self.link(compound_node_id, STRUCTURE, KIND, head_node_id, count)?` (le compte du composé, D52.4, et son miroir dans `in[head]`) ;
`self.project(compound_node_id, count)`.

**`project`** : `let head_node_id = self.head(compound_node_id).ok_or(MemoryError::NENode)?` ; pour chaque `(role_node_id,
part_node_id)` de `self.parts(compound_node_id)` :
```
let mut current_node_id = part_node_id;
loop {
    if current_node_id != head_node_id { self.link(current_node_id, PROFIL, role_node_id, head_node_id, count)?; }
    match self.head(current_node_id) { Some(parent_head_node_id) => current_node_id = parent_head_node_id, None => break }
}
```
**Piège :** la projection cible la **tête du composé**, pas le composé : `army →agent→ build`,
jamais `army →agent→ 63`.

**Vert quand :**

```rust
    #[test]
    fn compound_projects_on_head_chain() {
        let mut memory = base(41);   // 31=agent 32=patient 33=attribut 34=build 35=army 36=dam 37=united_states
        memory.declare(34, VERBE).unwrap(); memory.declare(35, NOM).unwrap();          // ce que event()/group() font sur les TÊTES
        memory.insert_compound(40, Skeleton::canonical(35, &[(33, 37)]), 1).unwrap();           // army{attribut: united_states}
        memory.insert_compound(41, Skeleton::canonical(34, &[(31, 40), (32, 36)]), 1).unwrap();  // build{agent: g, patient: dam}
        assert_eq!(memory.weight(40, 31, 34), Some(1));            // le groupe est agent de build
        assert_eq!(memory.weight(35, 31, 34), Some(1));            // ET army, sa tête
        assert_eq!(memory.weight(37, 31, 34), None);               // pas le modificateur
        assert!(memory.occurrences(36, 32).contains(&41));
        assert!(memory.is(41, EVENEMENT) && memory.is(40, GROUPE) && memory.is(41, COMPOSE));   // déduit de la tête
        assert_eq!(memory.compound_count(41), Some(1));
        assert_eq!(memory.find(&Skeleton::canonical(34, &[(32, 36), (31, 40)])), Some(41));
        memory.bump(41, 2).unwrap();
        assert_eq!(memory.compound_count(41), Some(3));
        assert_eq!(memory.weight(35, 31, 34), Some(3));            // la projection suit
        assert!(memory.is_top_level(41) && !memory.is_top_level(40));
    }
```

`cargo test --lib` → 14 passés ; `cargo test --test takalaya` 20/20.

---

## Pas 7 — `lib.rs` : `compound`, `event`, `group`, `event_ids`, et les lectures rendues

```rust
impl Takalaya {
    /// Le composé par ses noms : rend (id, créé). Une partie invalide ne consomme pas d'id.
    pub fn compound(&mut self, head_symbol: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError>;   // parts = (rôle, partie)
    /// Le composé par des ids (les parties peuvent être des composés : réification, étape 3).
    pub fn compound_ids(&mut self, head_node_id: NodeId, parts: Vec<(NodeId, NodeId)>, count: Count) -> Result<(NodeId, bool), TakalayaError>;
    pub fn event(&mut self, verb_symbol: &str, participants: &[(&str, &str)]) -> Result<NodeId, TakalayaError>;       // declare(verbe, VERBE) sur la TÊTE, puis compound(…, 1)
    pub fn event_ids(&mut self, verb_symbol: &str, participants: &[(&str, NodeId)]) -> Result<NodeId, TakalayaError>;
    pub fn group(&mut self, noun_symbol: &str, modifiers: &[(&str, &str)]) -> Result<NodeId, TakalayaError>;         // declare(nom, NOM)

    pub fn find(&self, head_symbol: &str, parts: &[(&str, &str)]) -> Option<NodeId>;   // sans créer
    pub fn compound_count(&self, compound_node_id: NodeId) -> Option<Count>;
    pub fn is_compound(&self, node_id: NodeId) -> bool;
    pub fn skeleton_of(&self, compound_node_id: NodeId) -> Option<Skeleton>;
    pub fn is_top_level(&self, compound_node_id: NodeId) -> bool;
    /// Une notion → son nom ; un composé → `tête{rôle: rendu, …}`, récursif.
    pub fn render(&self, node_id: NodeId) -> String;
    pub fn participants(&self, compound_node_id: NodeId) -> Vec<(&str, String)>;   // (nom du rôle, rendu de la partie)
    pub fn occurrences_of(&self, symbol: &str, role_symbol: &str) -> Vec<NodeId>;
}
```

**Ce que chaque fonction réalise** (`compound_ids` : ci-dessous) :

- `compound` → `head_node_id = self.notion(head_symbol)?` ; `part_node_ids: Vec<(NodeId, NodeId)>` = pour chaque `(role_symbol, part_symbol)` :
  `(self.role(role_symbol)?, self.notion(part_symbol)?)` ; `self.compound_ids(head_node_id, part_node_ids, count)`.
- `event` → `verb_node_id = self.notion(verb_symbol)?` ; `if !self.memory.is(verb_node_id, VERBE) { declare(verb_node_id, VERBE)? }` (la nature va sur la **tête**, D52.3) ;
  `self.compound(verb_symbol, participants, 1).map(|(compound_node_id, _)| compound_node_id)`.
- `event_ids` → pareil, mais les parties sont `(self.role(role_symbol)?, *part_node_id)` puis `compound_ids(verb_node_id, part_node_ids, 1)`.
- `group` → comme `event` avec `NOM` sur `noun_node_id`.
- `find` → `head_node_id = self.symbols.id(head_symbol)?` ; chaque partie par `symbols.id` (un nom inconnu → `None`, rien créé) ;
  `self.memory.find(&Skeleton::canonical(head_node_id, &part_node_ids))`.
- `compound_count`, `is_compound`, `skeleton_of`, `is_top_level` → délégués à `Memory`, même nom.
- `render` → `if let Some(name) = self.symbols.name(node_id) { return name.to_string() }` ; sinon `self.memory.head(node_id)` : `None` → `format!("#{node_id}")` ;
  `Some(head_node_id)` → `rendered_parts: Vec<String>` = pour chaque `(role_node_id, part_node_id)` de `parts(node_id)` :
  `format!("{}: {}", self.role_name(role_node_id), self.render(part_node_id))` (récursif) ; `format!("{}{{{}}}", self.render(head_node_id), rendered_parts.join(", "))`.
- `participants` → `self.memory.parts(compound_node_id)` → `(self.role_name(role_node_id), self.render(part_node_id))`.
- `occurrences_of` → `(symbols.id(symbol), symbols.id(role_symbol))` les deux `Some` → `self.memory.occurrences(node_id, role_node_id)` ; sinon vide.

**`compound_ids`** : `let skeleton = Skeleton::canonical(head_node_id, &parts);` ; `find` →
`bump(found_node_id, count)`, `Ok((found_node_id, false))` ; sinon **vérifier les parties avant
d'allouer** (`exists(key.node)`, `exists(key.role())` → `NENode`) ; `let compound_node_id =
self.ids.next(); self.memory.touch(compound_node_id); self.memory.insert_compound(compound_node_id,
skeleton, count)?; Ok((compound_node_id, true))`.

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
    pub fn matching(&self, head_symbol: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)], natures: &[&str]) -> Vec<NodeId>;
}
```

1. Pour chaque contrainte `(family, role_node_id, part_node_id)` : `let famrole = Key::famrole(family,
   role_node_id);` la tranche `in(part_node_id).slice(famrole)` en `Vec<NodeId>` ; si `family ==
   STRUCTURE`, **y ajouter** la même tranche de chaque `group_node_id` de `occurrences(part_node_id,
   KIND)` ; trier, dédoublonner.
2. Trier les ensembles par taille ; partir du plus petit ; garder les ids présents dans tous les
   autres (`binary_search`).
3. Filtrer par `forbidden` : aucune `Key::new(STRUCTURE, role_node_id, node_id)` interdite dans `out(candidate)`.
4. Rendre les ids (la façade trie par `compound_count` décroissant). Façade : `head_symbol` →
   `(STRUCTURE, KIND, head_node_id)` ; chaque nature → `(NATURE, EST, nature_node_id)` ; un nom
   inconnu → `Vec::new()`, rien créé.

**Piège :** une nature seule (`natures = ["événement"]`, sans tête) ne rend **rien** : la nature
d'un composé n'est pas une arête (D52.3).

**Vert quand :** `t2_17`, `t2_18` (« army » trouve l'événement dont l'agent est le groupe), et en
release `t2_19`.

---

## Pas 9 — La persistance et la performance

`save`/`load` ne changent pas (D18 bis) ; les derives posés aux pas 1 et 2 suffisent ; `IdSpace`
est restauré (T2.7), `skeletons` aussi (T2.12). Pour mémoire :
`save(&self, path: &Path) -> Result<(), TakalayaError>` → `let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(self)` (erreur → `Corrupt`) ;
`std::fs::write(path, &bytes)` (erreur → `Io`). `load(path: &Path) -> Result<Takalaya, TakalayaError>` → `raw_bytes = std::fs::read(path)` ;
`let mut aligned_bytes = rkyv::util::AlignedVec::<16>::new(); aligned_bytes.extend_from_slice(&raw_bytes)` (rkyv exige 16 octets d'alignement) ;
`rkyv::from_bytes::<Takalaya, rkyv::rancor::Error>(&aligned_bytes)` (erreur → `Corrupt`). `Takalaya` n'a plus `#[derive(Default)]` :
`impl Default { fn default() -> Self { Takalaya::new() } }`.

**Vert quand :** `cargo test` complet — `--lib` 14, `takalaya` 20, `roles` 7, `compounds` 11 —
puis en release les 4 perfs de l'étape 1 et T2.19. **L'étape 2 est finie.**

---

## Fin d'étape

- [ ] `takalaya` 20/20 + 4 perfs · `roles` 7/7 · `compounds` 11/11 + T2.19 · `--lib` 14 · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : D42, D44, D47, D48, D51, D52 marqués « codés »
- [ ] **`git add -A && git commit && git push` — deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Dans `Memory` (entiers) | Dans `Takalaya` (chaînes) |
|---|---|---|
| **3** | `depth`, `detours`, `has_part`, `part` (compound.rs) | `top_level(verb_symbol)` |
| **4** | des natures réservées de plus ; `columns.rs` (numbers, seen, provenance, surface, traits) | `number`, `quantity` |
| **5** | `walk.rs` lit `matching`, les tranches, `closests(node_id, families)` | la trace |
| **7** | rien | `intern_in(lang, text)`, `langs` s'allonge |
| **8** | `NodeStore::Sparse` pour un calque ; `Adj::freeze` ; la nuit écrit `DERIVE` | `resolve` |

**Le vocabulaire de l'étape** : *arête* = `(famille ‖ rôle, cible) → {count, pmi}` ; *famille* =
un régime d'écriture, une plage ; *tranche* = une plage `(famille, rôle)` ; *profil* = PROFIL
(l'héritage de l'étape 1) ; *structure* = STRUCTURE (le squelette) ; *nature* = déclaré, déduit
pour un composé ; *dérivé* = la nuit ; *projection* = l'écriture automatique du profil depuis la
structure, sur la chaîne des têtes ; *tampon d'unification* = `notion_in` + `IdSpace`.

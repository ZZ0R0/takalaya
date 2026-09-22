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

**Ce que chaque fonction réalise.** Pour chacune : à quoi elle sert et qui l'appelle, un exemple, puis ce qu'elle fait,
en français. La base de l'exemple : la langue 0 est « fr » ; elle contient `"chat"` (étiquette 0, qui désigne la notion 56)
et `"souris"` (étiquette 3, qui désigne 57 vue 940 fois puis 56 vue 900 fois) ; la langue 1 est « en » ; elle contient
`"cat"` (étiquette 0, qui désigne 56 vue 10 fois).

- **`new`** — *À quoi ça sert* : construire la table vide. Elle n'est pas tout à fait vide : la langue 0, « fr », existe
  déjà, parce que l'étape 1 ne nomme jamais de langue et travaille toujours dans celle-là.
  *Ce qu'elle fait* : appelle `Default`, que tu écris à la main : la liste des langues contient une seule `Language` nommée « fr »,
  tous ses autres champs vides ; l'index inverse `of_notion` est vide.
- **`lang_id`** — *À quoi ça sert* : retrouver le numéro d'une langue depuis son nom, sans rien créer. Les lectures de la
  façade (`name_in`, `candidates`) passent par là.
  *Exemple* : « en » donne 1 ; « ja » donne rien.
  *Ce qu'elle fait* : parcourt la liste des langues et rend la position de celle dont le nom est égal à `lang_name`, ou rien.
- **`lang_id_or_create`** — *À quoi ça sert* : la même chose pour les écritures (`intern_in`, `denote`, `set_surface`) :
  une langue inconnue est créée au passage.
  *Exemple* : « ja » n'existe pas ; l'appel ajoute une `Language` nommée « ja » en fin de liste et rend 2.
  *Ce qu'elle fait* : appelle `lang_id` ; si elle rend un numéro, c'est fini ; sinon pousse une `Language` neuve portant ce nom
  et rend le dernier index de la liste.
- **`lang_name`** — *À quoi ça sert* : l'inverse, pour afficher. *Exemple* : 1 donne « en ».
  *Ce qu'elle fait* : rend le champ `name` de la langue à cet index.
- **`lang_of`** — *À quoi ça sert* : savoir dans quelle langue une notion a été nommée en premier. La nuit (étape 8) ne
  fusionne deux notions que si leurs premières étiquettes sont dans la même langue.
  *Exemple* : 56 donne 0 (nommée « chat » en fr avant « cat » en en) ; un composé, qui n'a pas d'étiquette, donne rien.
  *Ce qu'elle fait* : prend la liste des étiquettes de la notion dans `of_notion` ; si elle existe, rend la langue de sa
  première paire.
- **`bind`** — *À quoi ça sert* : la porte d'écriture : relier une chaîne à un id que le tampon vient de créer.
  Décrite plus bas, après cette liste.
- **`denote`** — *À quoi ça sert* : dire qu'une étiquette désigne aussi une notion (le tableau de §1.2). Décrite plus bas.
- **`label_of`** — *À quoi ça sert* : savoir si une chaîne existe dans une langue, et sous quel numéro d'étiquette.
  C'est la porte de lecture ; `candidates`, `id_in`, `denote` côté façade passent toutes par elle.
  *Exemple* : (0, « souris ») donne 3 ; (1, « souris ») donne rien ; (7, « x ») donne rien, sans paniquer, la langue 7 n'existant pas.
  *Ce qu'elle fait* : prend la langue à cet index avec `get` (pas avec des crochets : un index faux doit rendre rien, pas
  planter) ; cherche la chaîne dans sa table `by_string` ; rend le numéro trouvé. La table a des clés `Box<str>` mais se
  consulte avec un `&str` : aucune allocation pour lire.
- **`label_text`** — *À quoi ça sert* : retrouver la chaîne depuis le numéro d'étiquette (`name_in`, `nearest`, `lemma_of`).
  *Exemple* : (0, 3) donne « souris ».
  *Ce qu'elle fait* : rend le champ `text` de l'étiquette à cet index dans cette langue. Elle panique sur un numéro faux :
  on ne l'appelle qu'avec un numéro rendu par `label_of` ou `bind`.
- **`denotes_of`** — *À quoi ça sert* : lire la liste des notions qu'une étiquette désigne, avec leurs comptes, la plus
  comptée en premier (§1.2).
  *Exemple* : (0, 3) donne la liste `(57, 940), (56, 900)`.
  *Ce qu'elle fait* : rend une tranche empruntée sur le champ `denotes` de l'étiquette, sans copie.
- **`candidates`** — *À quoi ça sert* : la question que Cortex pose : « à quoi peut renvoyer cette chaîne ? » Il reçoit
  les notions et leurs comptes et choisit selon le contexte (étape 5).
  *Exemple* : (0, « souris ») donne `(57, 940), (56, 900)` ; (0, « licorne ») donne une liste vide, et rien n'a été créé.
  *Ce qu'elle fait* : appelle `label_of` ; si une étiquette existe, rend `denotes_of` sur elle ; sinon rend la tranche vide.
- **`id_in`** — *À quoi ça sert* : la lecture par défaut d'une chaîne dans une langue : la notion la plus comptée.
  C'est ce que le tampon `notion_in` demande avant de décider de créer.
  *Exemple* : (0, « souris ») donne 57 ; (0, « licorne ») donne rien.
  *Ce qu'elle fait* : prend la première paire de `candidates` et rend sa notion.
- **`id`** — *À quoi ça sert* : `id_in` en langue 0. Toutes les lectures de la façade (`weight`, `links`…) l'appellent,
  parce qu'une lecture ne doit rien créer. *Ce qu'elle fait* : appelle `id_in` avec la langue 0.
- **`name_in`** — *À quoi ça sert* : le nom d'une notion dans une langue, pour rendre et afficher. Décrite plus bas.
  *Exemple* : (56, 0) donne « chat » ; (56, 1) donne « cat » ; (57, 1) donne rien.
- **`name`** — *À quoi ça sert* : `name_in` en langue 0 : le nom que `render`, `links`, `to_text` affichent.
  *Ce qu'elle fait* : appelle `name_in` avec la langue 0.
- **`labels_of`** — *À quoi ça sert* : toutes les étiquettes d'une notion, dans toutes les langues. `sounds_like`
  (étape 7) y filtre la langue « phon ».
  *Exemple* : 56 donne `(0, 0), (1, 0)` : l'étiquette 0 de fr et l'étiquette 0 de en ; un composé donne une liste vide.
  *Ce qu'elle fait* : rend la liste de `of_notion` pour cette notion, en tranche, ou la tranche vide.
- **`notions`** — *À quoi ça sert* : parcourir les notions qui ont un nom, pour `to_text`. Un composé n'y est pas ;
  un réservé si. Décrite plus bas.
- **`notion_count`** — *À quoi ça sert* : combien de notions ont au moins une étiquette. C'est le `notion_count` de
  l'étape 1 ; la façade en retire les réservés.
  *Exemple* : 2 sur la base de l'exemple (56 et 57 ; « cat » n'a pas créé de notion à elle).
  *Ce qu'elle fait* : rend le nombre d'entrées de `of_notion`.
- **`len`** et **`is_empty`** — *À quoi ça sert* : les noms de l'étape 1, gardés pour ne pas casser ses tests.
  *Ce qu'elles font* : `len` rend `notion_count` ; `is_empty` rend vrai si `of_notion` est vide.

**`bind(lang_id, text, node_id)`** — *À quoi ça sert* : c'est la seule façon d'écrire une chaîne dans `Symbols`. Le tampon
a déjà créé l'id (`ids.next()`) et l'a injecté dans `Memory` (`touch`) ; `bind` relie la chaîne à cet id. Elle rend le
numéro d'étiquette. *Exemple* : (0, « army », 58) sur une base où « army » n'existe pas : une étiquette neuve, qui désigne
58 une fois ; le même appel avec (0, « army », 61) ensuite : pas de seconde étiquette, « army » désigne maintenant aussi 61.
*Ce qu'elle fait* :
1. Si la chaîne est vide, refuse avec `EmptyName`.
2. Cherche la chaîne dans la table `by_string` de la langue. Si elle y est, c'est une étiquette connue : appelle `denote`
   avec cette étiquette, cet id et un compte de 1, puis rend le numéro de l'étiquette.
3. Sinon, c'est une chaîne neuve. Le numéro de la nouvelle étiquette est la longueur actuelle de la liste des étiquettes de
   la langue (on ajoute en fin). Pousse un `Label` avec la chaîne et une liste `denotes` contenant la seule paire
   (id, 1). Inscrit la chaîne dans `by_string` avec ce numéro. Inscrit le numéro dans `by_len` sous la longueur de la
   chaîne en caractères (l'index de l'étape 7, posé dès maintenant). Inscrit (langue, numéro) dans la liste `of_notion`
   de l'id (créée si absente). Rend le numéro.

L'idiome d'emprunt du point 3 : tu prends `&mut` sur la langue (un élément de `self.langs`) et tu modifies ensuite
`self.of_notion`. Le compilateur l'accepte parce que ce sont deux champs différents de `self`, à condition de ne pas
appeler une méthode de `self` entre les deux (une méthode emprunterait `self` en entier).

**`denote(lang_id, label_id, node_id, count)`** — *À quoi ça sert* : écrire « cette étiquette désigne aussi cette notion,
`count` fois de plus ». Elle ne crée jamais de notion ni d'étiquette : c'est `bind` et le tampon qui créent. Elle ne rend rien.
*Exemple* : « souris » désigne `(56, 900), (57, 140)`. L'appel (0, 3, 57, 10) donne `(56, 900), (57, 150)` : 57 était là,
son compte monte. L'appel (0, 3, 58, 2000) donne `(58, 2000), (56, 900), (57, 150)` : 58 est ajoutée, puis passe en tête au tri,
et la liste `of_notion` de 58 reçoit (0, 3).
*Ce qu'elle fait* :
1. Prend en `&mut` la liste `denotes` de l'étiquette (langue `lang_id`, étiquette `label_id`).
2. Cherche dans cette liste une paire dont la notion est `node_id`, par un parcours (une liste de 1 à 5 paires).
   Si elle existe, ajoute `count` à son compte.
   Si elle n'existe pas, ajoute la paire (`node_id`, `count`) en fin de liste, **et** inscrit (`lang_id`, `label_id`) dans la
   liste `of_notion` de `node_id`, créée si absente. Sans cette inscription, `name_in` ne retrouverait jamais cette étiquette
   depuis la notion.
3. Trie la liste par compte décroissant. C'est l'invariant sur lequel `id_in` et `candidates` s'appuient : la première paire est
   la lecture par défaut.

**`name_in(node_id, lang_id)`** — *Ce qu'elle fait* : prend la liste `of_notion` de la notion (rend rien si la notion n'a pas
d'étiquette) ; y cherche la première paire dont la langue est `lang_id` ; rend le texte de cette étiquette par `label_text`.
Une notion sans étiquette dans cette langue donne rien.

**`notions()`** — *Ce qu'elle fait* : parcourt les clés de `of_notion` (toutes les notions qui ont au moins une étiquette)
et rend, pour chacune, la paire (id, son nom en langue 0). Une notion qui n'aurait pas de nom en langue 0 est sautée.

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

**Ce que chaque fonction réalise.** L'exemple : la table sortante de `army` est un `Small` de deux arêtes, triées par
clé : d'abord (PROFIL, agent, build) avec un compte de 3, puis (NATURE, est, notion) avec un compte de 1.

- **`get`** — *À quoi ça sert* : lire une arête précise : « army a-t-il été agent de build, combien de fois ? »
  (`weight`, `has_part`, `is` s'en servent).
  *Exemple* : la clé (PROFIL, agent, build) donne l'arête de compte 3 ; la clé (PROFIL, patient, build) donne rien.
  *Ce qu'elle fait* : dans un `Small`, une recherche binaire sur la clé dans le tableau trié, et l'arête à l'index trouvé ;
  dans un `Large`, la recherche de l'arbre.
- **`get_mut`** — *À quoi ça sert* : modifier une arête qui existe déjà (le PMI, étape 10).
  *Ce qu'elle fait* : la même recherche, en rendant une référence mutable ; rien si la clé est absente.
- **`entry`** — *À quoi ça sert* : « l'arête, créée à sa place si elle manque ». C'est ce que `link` utilise pour ajouter
  `delta`. Décrite plus bas, avec le piège d'emprunt.
  *Exemple* : `entry` sur (PROFIL, patient, dam) insère une arête neuve à compte 0, à sa place triée entre les deux existantes,
  et la rend ; `link` fait ensuite `+= delta` dessus.
- **`remove`** — *À quoi ça sert* : la consolidation (étape 8) : un remplacement dans un calque efface les ajouts du dessous.
  *Exemple* : retirer (PROFIL, agent, build) rend l'arête de compte 3 ; la table n'a plus qu'une arête.
  *Ce qu'elle fait* : dans un `Small`, recherche binaire puis retrait à l'index ; dans un `Large`, le retrait de l'arbre.
  Rend l'arête retirée, ou rien.
- **`slice`** — *À quoi ça sert* : toutes les cibles d'un couple (famille, rôle) : `links(army, agent)`, `occurrences`,
  `members`. Décrite plus bas.
  *Exemple* : la tranche (PROFIL, agent) contient la seule arête vers build ; la tranche (PROFIL, patient) est vide.
- **`family`** — *À quoi ça sert* : toute une famille d'un coup : le squelette d'un composé (STRUCTURE), le profil entier
  pour `closests` et `recompute_margins` (PROFIL).
  *Ce qu'elle fait* : calcule les deux bornes de la plage, la clé la plus basse de la famille (le numéro de famille décalé de
  24 bits, rôle 0) et la plus haute (le même, rôle maximal), puis fait comme `slice` entre ces deux bornes.
- **`iter`** — *À quoi ça sert* : tout parcourir (`clone_all`, la Snapshot, `to_text`).
  *Ce qu'elle fait* : rend un itérateur sur toutes les paires (clé, arête), dans l'ordre trié, quelle que soit la variante.
- **`len`** et **`is_empty`** — *À quoi ça sert* : `edge_count`, et le test « aucune arête sortante » d'`insert_compound`.
  *Ce qu'elles font* : la longueur du tableau ou de l'arbre ; vrai si elle est nulle.
- **`freeze`** — *À quoi ça sert* : le gel de l'étape 8. Une table `Large` (un arbre, gros, fait pour être modifié) redevient
  un `Small` (un tableau compact) quand on n'écrit plus dedans.
  *Exemple* : un hub à 50 000 arêtes en arbre devient un tableau de 50 000 paires : moins de mémoire, plus rapide à lire.
  *Ce qu'elle fait* : si la table est un `Large`, en sort l'arbre (`std::mem::take`, qui laisse un arbre vide à la place),
  le vide dans un `Vec` (un arbre itère dans l'ordre : le tableau est déjà trié) et remplace `self` par un `Small` de ce
  tableau ; puis, sur le `Small`, libère la capacité inutilisée (`shrink_to_fit`).

- **`slice`** — *Ce qu'elle fait* : dans un `Small`, trouve la première position dont la clé a un `famrole` supérieur ou
  égal à celui demandé, puis la première position dont le `famrole` est strictement supérieur (deux `partition_point`,
  donc deux recherches binaires) ; la tranche du tableau entre ces deux positions est le résultat. Dans un `Large`,
  demande à l'arbre la plage de clés entre (`famrole`, nœud 0) et (`famrole`, nœud maximal). Les deux variantes
  produisent deux types d'itérateurs différents : on les met dans une boîte (`Box<dyn Iterator>`) pour rendre un seul type.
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
use crate::NodeId;
use rkyv::{Archive, Deserialize, Serialize};
use rustc_hash::FxHashMap;

/// Un nœud : deux tables. C'est tout.
#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Node {
    pub(crate) out: Adj,
    pub(crate) r#in: Adj,       // `in` est un mot-clé : r#in
    pub(crate) margin: u64,     // la marge de profil : Σ des comptes PROFIL sortants + entrants (D53) — entretenue par profile.rs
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

- **`get`** — *À quoi ça sert* : « ce nœud existe-t-il ? donne-le-moi » (`out`, `r#in`, `is`, `margin`).
  *Exemple* : 2 donne le nœud de la case 2 ; 0 donne rien ; 9 donne rien.
  *Ce qu'elle fait* : si l'id est 0, rend rien tout de suite (la case 0 n'est pas un nœud). Sinon, dans un `Dense`, la case à
  cet index si elle existe ; dans un `Sparse`, l'entrée de la table.
- **`get_mut`** — *À quoi ça sert* : la même chose pour écrire (`link`, `set_count`). *Ce qu'elle fait* : identique, en mutable.
- **`contains`** — *À quoi ça sert* : `exists` de `Memory`, les vérifications de `link`. *Ce qu'elle fait* : vrai si `get` rend quelque chose.
- **`touch`** — *À quoi ça sert* : faire exister un nœud. Le tampon l'appelle après chaque `ids.next()` ; un calque (étape 8)
  l'appelle avant chaque `link`. Un nœud déjà là n'est pas modifié.
  *Exemple* : `touch(6)` sur l'exemple : le tableau passe à sept cases, les cases 4, 5, 6 sont des nœuds vides ; `touch(2)` : rien.
  *Ce qu'elle fait* : dans un `Dense`, si le tableau est trop court, l'allonge jusqu'à l'index demandé inclus avec des nœuds
  vides (`resize_with` et `Node::default`) ; dans un `Sparse`, crée l'entrée si elle manque.
- **`ids`** — *À quoi ça sert* : parcourir tous les nœuds (`global_pmi_update`, `clone_all`, la Snapshot).
  *Exemple* : sur l'exemple, 1, 2, 3. Jamais 0. Après `touch(6)`, 4 et 5 seraient rendus aussi : des nœuds sans arête, c'est accepté.
  *Ce qu'elle fait* : dans un `Dense`, l'intervalle de 1 à la longueur du tableau exclue ; dans un `Sparse`, les clés de la table.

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
    z_alpha: f64,                                            // Σ marge^α sur tous les nœuds — entretenu PAR DIFFÉRENCE par accumulate/set (D53.2)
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

- **`new`** — *Ce qu'elle fait* : rend `Memory::default()` ; le `#[derive(Default)]` suffit (un magasin dense vide, des tables vides, des compteurs à zéro).
- **`touch`** — *À quoi ça sert* : faire exister un nœud (voir `NodeStore::touch`). *Ce qu'elle fait* : délègue au magasin.
- **`exists`** — *À quoi ça sert* : les refus `NENode`. *Ce qu'elle fait* : délègue à `contains`.
- **`out`** et **`r#in`** — *À quoi ça sert* : lire les deux tables d'un nœud. Rendent rien si le nœud n'existe pas : une lecture ne panique jamais.
  *Ce qu'elles font* : prennent le nœud par `get` et rendent une référence sur sa table sortante, ou entrante.
- **`validate_source_target`** — *À quoi ça sert* : les deux refus de D12 et D13, écrits une seule fois pour `link` et `set_count`.
  C'est ta fonction de l'étape 1, avec le rôle en plus.
  *Exemple* : (35, agent, 35) est refusé, réflexif ; (35, agent, 999) est refusé, 999 n'existe pas ; (35, 999, 36) est refusé aussi : le rôle est un nœud, il doit exister.
  *Ce qu'elle fait* : si la source est égale à la cible, `Reflexive` ; si l'un des trois nœuds n'existe pas, `NENode` ; sinon rien à signaler.
- **`link`** — *À quoi ça sert* : l'unique écriture : ajouter `delta` à une arête, des deux côtés. Toutes les familles passent par elle.
  *Exemple* : (army, PROFIL, agent, build, 1) : dans la table sortante de `army`, l'arête (PROFIL, agent, build) gagne 1, créée si absente ;
  dans la table entrante de `build`, l'arête miroir (PROFIL, agent, army) gagne 1 aussi.
  *Ce qu'elle fait* : le corps ci-dessus : valider, `entry` sur la table sortante de la source et ajouter `delta` au compte,
  `entry` sur la table entrante de la cible avec la clé miroir et ajouter `delta`, puis augmenter `total_count` de `delta` et `update_count` de 1.
  Les deux `entry` sont deux emprunts mutables successifs sur `self.nodes`, l'un après l'autre, jamais en même temps.
- **`set_count`** — *À quoi ça sert* : le `replace` de l'étape 1 : poser un compte exact, qui peut baisser.
  *Exemple* : après un `link` de 5, `set_count` à 2 : l'arête vaut 2 des deux côtés ; à 0 : elle vaut 0 et reste dans la table.
  *Ce qu'elle fait* : comme `link`, mais le compte est remplacé au lieu d'être augmenté, des deux côtés ; `update_count` monte de 1 ;
  `total_count` n'est pas touché, parce qu'on ne sait pas de combien il a bougé. C'est accepté.

**Ce que `link` et `set_count` ne font pas** : elles ne touchent pas à `Node.margin`. Elles ne connaissent pas les familles, et la marge est
une propriété de la famille PROFIL ; ce sont `accumulate` et `set` (§3.2) qui l'entretiennent, parce qu'elles sont les seules à écrire
dans cette famille (D53). Aucun `if family == PROFIL` nulle part.

### 3.2 — `profile.rs` : la famille PROFIL

```rust
impl Memory {
    pub fn set(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>;        // set_count(…, PROFIL, …) + la marge
    pub fn accumulate(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId, count: Count) -> Result<(), MemoryError>; // link(…, PROFIL, …) + la marge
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

**Ce que chaque fonction réalise.** L'exemple : la table sortante de `army` contient trois arêtes de profil :
agent vers build, compte 3 ; agent vers attack, compte 1 ; patient vers build, compte 2.

- **`accumulate`** — *À quoi ça sert* : l'`accumulate` de l'étape 1, restreint à la famille PROFIL, et le seul endroit (avec `set`) qui entretient la marge (D53).
  *Exemple* : (army, agent, build, 1) sur l'exemple : l'arête passe à 4, la marge de army passe de 10 à 11, celle de build aussi.
  *Ce qu'elle fait* : lit les deux marges (`m_source_old`, `m_target_old`) ; appelle `link` avec la famille PROFIL (le refus, s'il y en a un, sort ici, avant toute marge) ;
  ajoute `count` à `margin` de la source et à `margin` de la cible (deux `get_mut` successifs sur `self.nodes`) ; appelle `update_z_alpha` avec les deux anciennes marges (D53.2).
  À l'étape 10 : `refresh_live_pmi` après, si `live_pmi`.
- **`set`** — *À quoi ça sert* : le `replace` de l'étape 1 sur PROFIL ; comme un `replace` peut baisser, la marge bouge de la **différence**.
  *Exemple* : l'arête (army, agent, build) vaut 3 ; `set` à 5 : la marge de army passe de 10 à 12 ; `set` à 0 : elle repasse à 7.
  *Ce qu'elle fait* : lit l'ancien compte par `weight` (0 si l'arête n'existe pas), `previous_count` ; lit les deux marges ; appelle `set_count` avec la famille PROFIL ;
  puis pose `margin = m_old + count − previous_count` sur les deux nœuds (en `u64`, l'addition avant la soustraction : jamais négatif) ; `update_z_alpha`. Étape 10 : `refresh_live_pmi` après.
- **`update_z_alpha(&mut self, source_node_id: NodeId, target_node_id: NodeId, m_source_old: u64, m_target_old: u64)`** (privée, D53.2) — *À quoi ça sert* : garder `z_alpha`
  (la somme, sur tous les nœuds, de leur marge à la puissance `ALPHA` : le terme global du PMI) juste après chaque écriture, sans jamais reparcourir la base.
  *Exemple* : la marge de army passe de 10 à 11 : `z_alpha` gagne 11^0,75 − 10^0,75 = 0,428 ; celle de build de 40 à 41 : + 0,299.
  *Ce qu'elle fait* : lit les deux marges nouvelles ; ajoute à `self.z_alpha` la différence (nouvelle^α − ancienne^α) pour la source, puis pour la cible. Deux `powf` par écriture ;
  mesuré : aucun ralentissement visible de l'ingestion (T2.19 : 180 ms pour 100 000 événements). Les micro-écarts flottants qui s'accumulent sont effacés par `global_pmi_update`
  (cours `10-z-alpha-entretenu.md`).
- **`weight`** — *À quoi ça sert* : « combien de fois cette source a-t-elle eu ce rôle vers cette cible ? »
  *Exemple* : (army, agent, build) donne 3 ; (army, lieu, build) donne rien.
  *Ce qu'elle fait* : prend la table sortante de la source (rien si le nœud n'existe pas), y cherche l'arête (PROFIL, rôle, cible) par `get`, rend son compte.
- **`weight_all`** — *À quoi ça sert* : le `weight` de l'étape 1, qui ne connaît pas les rôles : la somme sur tous les rôles.
  *Exemple* : (army, build) donne 5, c'est-à-dire 3 plus 2 ; (army, dam) donne rien, et « rien » n'est pas « un lien à 0 ».
  *Ce qu'elle fait* : parcourt la famille PROFIL de la table sortante ; pour chaque arête dont la cible est celle demandée, ajoute son compte à une somme
  et note qu'on en a trouvé au moins une ; rend la somme si on en a trouvé, rien sinon.
- **`pmi`** — *À quoi ça sert* : lire le PMI en cache d'une arête. *Ce qu'elle fait* : comme `weight`, en rendant le champ `pmi` au lieu du compte.
- **`links`** — *À quoi ça sert* : les cibles d'un rôle donné. *Exemple* : (army, agent) donne build 3 et attack 1, dans l'ordre des ids, pas des comptes : c'est la façade qui trie (D19).
  *Ce qu'elle fait* : prend la table sortante ; prend la tranche (PROFIL, rôle) ; rend chaque arête sous la forme (cible, compte). Si le nœud n'existe pas, une liste vide.
- **`links_all`** — *À quoi ça sert* : le `links` de l'étape 1 : tous les rôles fusionnés par cible. *Exemple* : army donne build 5 et attack 1, dans un ordre quelconque.
  *Ce qu'elle fait* : une table de sommes par cible ; pour chaque arête de la famille PROFIL, ajoute son compte à la somme de sa cible ; rend la table en liste.
- **`links_typed`** — *À quoi ça sert* : le profil complet avec le rôle, ce que le raisonneur de l'étape 5 suit.
  *Exemple* : army donne (agent, build, 3), (agent, attack, 1), (patient, build, 2).
  *Ce qu'elle fait* : parcourt la famille PROFIL et rend chaque arête sous la forme (rôle, cible, compte).
- **`out_count`** — *À quoi ça sert* : la masse sortante, pour l'opération `Diffuse` de l'étape 5. *Exemple* : army donne 6.
  *Ce qu'elle fait* : la somme des comptes de la famille PROFIL, 0 si le nœud n'existe pas.
- **`derived`** (étape 5, même fichier) — *À quoi ça sert* : lire les arêtes que la nuit écrit (`≈`, `instance`, `exception`) ; leur compte est la confiance multipliée par 1000, arrondie.
  *Exemple* : (chat, ≈) donne (renard, 820). *Ce qu'elle fait* : comme `links`, sur la famille DERIVE.
- **`global_links_count`** — *À quoi ça sert* : le compteur de l'étape 1 : le nombre d'arêtes PROFIL sortantes de toute la base, sans les miroirs. *Exemple* : 3.
  *Ce qu'elle fait* : pour chaque id du magasin, compte les arêtes de la famille PROFIL de sa table sortante ; somme.

### 3.3 — `pmi.rs` : la marge STOCKÉE (D53), `closests` par rôle

```rust
impl Memory {
    pub(crate) fn margin(&self, node_id: NodeId) -> u64;                           // une lecture de champ : Node.margin (0 si le nœud n'existe pas)
    pub(crate) fn recompute_margins(&mut self);                                     // Σ des tranches PROFIL de out + in, pour chaque nœud — après un rejeu brut (étape 8)
    pub(crate) fn pmi_value(count: Count, m_source: u64, m_target: u64, z_alpha: f64) -> PMI;   // inchangée
    pub fn z_alpha(&self) -> f64;                                                  // la valeur entretenue (D53.2)
    pub fn z_alpha_recount(&self) -> f64;                                          // Σ margin(id)^α sur tous les ids — la valeur exacte, pour resynchroniser et vérifier
    pub fn update_pmi(&mut self, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Result<(), MemoryError>;
    pub fn global_pmi_update(&mut self);                                           // deux passes : z_alpha resynchronisé (recount), puis chaque arête PROFIL
    /// Voisins communs dans le MÊME (famille, rôle), harmonique (D21), sur les familles choisies.
    pub fn closests(&self, source_node_id: NodeId, families: &[u8]) -> Vec<(NodeId, f32)>;
}
```

**Ce que chaque fonction réalise :**

- **`margin`** — *À quoi ça sert* : la « masse » d'un nœud dans le profil : tout ce qui en sort plus tout ce qui y entre, en comptes PROFIL. C'est le `m_source` et le `m_target`
  de la formule du PMI. C'est ton `outbound_count + inbound_count` de l'étape 1, en un seul champ (la marge est non directionnelle, monde A) : entretenu par `accumulate` et `set`
  (§3.2), lu ici. Pourquoi stocké et pas recalculé (D53) : recalculer coûte le degré du nœud ; sur un hub à un million d'arêtes entrantes, le PMI vivant (étape 10) paierait une
  milliseconde par écriture.
  *Exemple* : les arêtes PROFIL sortantes de army font 3 + 1 + 2, les entrantes font 4 : la marge est 10.
  *Ce qu'elle fait* : `self.nodes.get(node_id).map(|node| node.margin).unwrap_or(0)`.
- **`recompute_margins`** — *À quoi ça sert* : les écritures brutes de l'étape 8 (`link_raw`, `set_raw`, `clone_all` par `entry`) rejouent des arêtes PROFIL sans passer par
  `accumulate` : après une consolidation ou une fusion d'alias, on recalcule toutes les marges une fois, depuis les arêtes. Une passe sur la base.
  *Ce qu'elle fait* : pour chaque id, la somme des comptes de la tranche PROFIL de sa table sortante plus ceux de sa table entrante ; posée dans `margin` ; puis `z_alpha` resynchronisé
  par `z_alpha_recount` (les marges ont changé en bloc).
- **`pmi_value`** — *À quoi ça sert* : la formule du cours 09, inchangée depuis l'étape 1.
  *Ce qu'elle fait* : si le compte, une des deux marges ou `z_alpha` est nul, rend 0 ; sinon calcule le logarithme du compte, plus celui de `z_alpha`, moins celui de la marge source,
  moins `ALPHA` fois celui de la marge cible ; rend le résultat, ramené à 0 s'il est négatif.
- **`update_pmi`** — *À quoi ça sert* : recalculer le PMI d'une seule arête (le test T2.15 et le cours).
  *Ce qu'elle fait* : lit le compte de l'arête par `weight` (refus `NENode` si elle n'existe pas) ; lit les deux marges ; lit `self.z_alpha` (entretenu, D53.2 — plus aucun parcours) ;
  calcule la valeur ; l'écrit dans le champ `pmi` de l'arête, prise par `get_mut` sur la table sortante.
- **`z_alpha`** et **`z_alpha_recount`** — *À quoi ça sert* : la valeur entretenue, et la valeur exacte recomptée (une passe sur tous les nœuds) ; les deux doivent coïncider à
  1e-6 près (T10.8). *Ce qu'elles font* : rendre le champ ; sommer `margin(id)` à la puissance `ALPHA` sur `nodes.ids()`.
- **`global_pmi_update`** — *À quoi ça sert* : le « sommeil » : recalculer les PMI de toutes les arêtes PROFIL, en deux passes, en temps proportionnel au nombre d'arêtes.
  C'est `sleep()` côté façade.
  *Ce qu'elle fait* : première passe : la liste de tous les ids ; une table `margins` qui donne la marge de chaque id ; `z_alpha` recalculé comme la somme de ces marges à la puissance
  `ALPHA`, **et posé dans le champ** : c'est la resynchronisation qui efface les micro-écarts de l'entretien par différence. Seconde passe : pour chaque source, sa marge `m_source` lue dans la table ; son nœud pris en mutable ; **la liste de ses clés PROFIL
  copiée d'abord** (on ne peut pas parcourir la table et la modifier en même temps) ; puis pour chaque clé, l'arête par `get_mut`, et son `pmi` recalculé avec sa marge, la marge de sa cible
  lue dans `margins`, et `z_alpha`.
- **`closests`** — *À quoi ça sert* : « qui ressemble à ce nœud ? » : les nœuds qui partagent ses voisins dans le même rôle (D21). Décrite plus bas.
  *Exemple* : math est associé à science (2) et calcul (3) ; physique à science (4) et calcul (1). Pour math, le seul candidat est physique, avec un score de
  1/(1/2 + 1/4) pour science plus 1/(1/3 + 1/1) pour calcul, soit 2,083.

**`closests`** — *Ce qu'elle fait* : prend le nœud source, `s_node` (une liste vide s'il n'existe pas) ; une table `scores` de candidat vers score.
Pour chaque famille demandée, pour chaque arête `edge_sv` de cette famille dans la table sortante de la source (sa clé est `key_sv`, sa cible `v`), en sautant les comptes nuls :
prend le nœud cible `v_node`, et dans **sa table entrante**, la tranche de la **même clé** (même famille, même rôle) : ce sont tous les nœuds qui pointent vers `v` avec ce rôle.
Pour chaque arête `edge_cv` de cette tranche, le candidat est sa cible `key_cv.node` ; on saute la source elle-même et les comptes nuls ; on ajoute au score du candidat
l'harmonique des deux comptes : 1 divisé par (1 sur le compte de `edge_sv` plus 1 sur `w_cv`, le compte de `edge_cv`). À la fin, la table en liste. Le `closests` de l'étape 1 est
celui-ci avec la seule famille PROFIL.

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

**Ce que chaque fonction réalise.** La règle de la façade : une **écriture** passe par le tampon (`notion`, `role` créent
ce qui manque) ; une **lecture** passe par `symbols.id`, qui ne crée rien : `weight("licorne", "x")` rend rien, et `notion_count` n'a pas bougé.

- **`role`** — *À quoi ça sert* : interner un rôle. Un rôle est une notion comme une autre, déclarée `rôle` la première fois qu'on la voit à cette place.
  *Exemple* : « agent » donne 57, et désormais `is("agent", "rôle")` est vrai.
  *Ce qu'elle fait* : interne le texte par `notion` ; si la notion n'a pas encore la nature `ROLE`, la déclare (pas 4) ; rend l'id.
- **`role_name(&self, role_node_id: NodeId) -> &str`** (privée) — *À quoi ça sert* : afficher un rôle (`render`, `to_text`).
  *Ce qu'elle fait* : le nom de la notion, ou « ? » si elle n'en a pas ; un rôle vient toujours d'un internement, le « ? » ne se voit jamais.
- **`accumulate`** et **`replace`** — *À quoi ça sert* : l'API de l'étape 1, inchangée : le rôle est « assoc ».
  *Ce qu'elles font* : appellent `accumulate_role`, respectivement `replace_role`, avec le rôle « assoc ».
- **`weight`** — *À quoi ça sert* : l'étape 1 : le compte tous rôles confondus. *Exemple* : (« army », « build ») donne 5.
  *Ce qu'elle fait* : traduit les deux noms en ids par `symbols.id` (rien si l'un manque) ; rend `weight_all` de `Memory`.
- **`pmi`** — *À quoi ça sert* : l'étape 1, rôle « assoc ». *Ce qu'elle fait* : traduit les deux noms ; rend `pmi` de `Memory` avec le rôle `ASSOC`.
- **`links`** — *À quoi ça sert* : l'étape 1 : les voisins, par compte décroissant puis par nom (D19). *Exemple* : « army » donne (« build », 5), (« attack », 1).
  *Ce qu'elle fait* : traduit le nom (liste vide s'il est inconnu) ; prend `links_all` de `Memory` ; remplace chaque id de cible par son nom ; trie par compte décroissant,
  puis par nom croissant à compte égal.
- **`closests`** — *À quoi ça sert* : l'étape 1, sur la famille PROFIL. *Ce qu'elle fait* : traduit le nom ; prend `closests` de `Memory` ; ne garde que les candidats qui ont un nom
  (un composé n'en a pas : il est ignoré) ; trie par score décroissant avec `total_cmp` (un `f32` n'a pas d'ordre total), puis par nom.
- **`notion_count`** — *À quoi ça sert* : l'étape 1 : les notions nommées, sans les 55 réservés. *Ce qu'elle fait* : `notion_count` de `Symbols` moins la longueur de `RESERVED`.
- **`global_links_count`** — délégué à `Memory`.
- **`accumulate_role`** — *À quoi ça sert* : le profil par rôle, la nouveauté de l'étape. *Exemple* : (« army », « agent », « build », 1).
  *Ce qu'elle fait* : interne la source par `notion`, le rôle par `role`, la cible par `notion` ; appelle `accumulate` de `Memory`.
  D37 : les trois internements précèdent le refus réflexif. Après (« x », « assoc », « x », 1), l'appel est refusé, mais « x » existe.
- **`replace_role`** — *Ce qu'elle fait* : la même chose avec `set` de `Memory`.
- **`weight_role`** — *À quoi ça sert* : lire un rôle précis. *Exemple* : (« army », « agent », « build ») donne 3.
  *Ce qu'elle fait* : traduit les trois noms ; rend `weight` de `Memory`.
- **`weight_role_id(&self, source_node_id: NodeId, role_symbol: &str, target_symbol: &str) -> Option<Count>`** — *À quoi ça sert* : la même lecture quand la source est un
  composé, qui n'a pas de nom mais un id. *Ce qu'elle fait* : traduit le rôle et la cible ; rend `weight` de `Memory`.
- **`pmi_role(&self, source_symbol: &str, role_symbol: &str, target_symbol: &str) -> Option<PMI>`** et
  **`pmi_role_id(&self, source_node_id: NodeId, role_symbol: &str, target_symbol: &str) -> Option<PMI>`** — *À quoi ça sert* : le PMI d'un rôle précis (tests T2.15, T10).
  *Ce qu'elles font* : traduisent les noms ; rendent `pmi` de `Memory`.
- **`links_role`** — *À quoi ça sert* : les cibles d'un rôle, par compte. *Exemple* : (« army », « agent ») donne (« build », 3), (« attack », 1).
  *Ce qu'elle fait* : traduit les deux noms ; prend `links` de `Memory` ; remplace les ids par les noms ; trie comme `links`.
- **`find_id`** — *À quoi ça sert* : les tests (« `kind` est bien l'id 1 ? »). *Ce qu'elle fait* : `symbols.id`.
- **`allocated`** — *À quoi ça sert* : les tests (« une partie invalide n'a pas consommé d'id »). *Ce qu'elle fait* : `allocated` de l'`IdSpace`.
- **`memory(&self) -> &Memory`** — *À quoi ça sert* : les tests d'intégration lisent la couche du dessous par ce chemin. *Ce qu'elle fait* : rend une référence sur `self.memory`.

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

**Ce que chaque fonction réalise.** Une nature est une notion réservée (`verbe` est l'id 33, `rôle` l'id 28). « build est un verbe » est l'arête
(NATURE, est, 33) dans la table sortante de build ; son miroir, (NATURE, est, build) dans la table entrante de 33, fait que la table entrante de `verbe` est la liste de tous les verbes.

- **`declare`** — *À quoi ça sert* : poser une nature. Monotone : rien ne la retire ; la redéclarer fait monter un compte dont on ne se sert pas.
  *Exemple* : (build, VERBE). Attention : (21, 21), c'est-à-dire déclarer `réservé` comme `réservé`, est refusé réflexif ; c'est le piège de `new()`.
  *Ce qu'elle fait* : appelle `link` avec la famille NATURE, le rôle `EST`, la nature comme cible et un delta de 1.
- **`is`** — *À quoi ça sert* : « ce nœud est-il un … ? ». Directement par l'arête pour une notion ; pour un composé, déduit de sa tête (D52.3) : un composé n'a jamais d'arête NATURE.
  *Exemple* : (build, VERBE) est vrai ; (63, EVENEMENT) est vrai parce que la tête de 63 est build et que build est un verbe ; (63, COMPOSE) est vrai parce que 63 a une tête ;
  (army, EVENEMENT) est faux.
  *Ce qu'elle fait* : prend le nœud (faux s'il n'existe pas) ; si sa table sortante contient l'arête (NATURE, est, nature), vrai ; sinon la déduction par la tête, décrite plus bas.
- **`members`** — *À quoi ça sert* : « tous les … » : la tranche entrante de la nature. *Exemple* : `ROLE` donne les 23 rôles réservés plus ceux internés depuis.
  *Ce qu'elle fait* : prend la table entrante de la nature (liste vide si le nœud n'existe pas) ; prend la tranche (NATURE, est) ; rend les cibles.

La déduction de `is` par la tête : la nature demandée se traduit en la nature que la tête doit avoir : `événement` demande une tête `verbe`, `groupe` une tête `nom`,
`quantité` une tête `unité`, `composé` n'exige rien de la tête ; toute autre nature n'est pas déductible, on rend faux. Puis on prend la tête du nœud (`head`, pas 5, trois lignes : écris-la
maintenant) : s'il n'en a pas, ce n'est pas un composé, faux ; s'il en a une, vrai si la nature demandée est `composé`, sinon vrai si la tête a la nature traduite (un appel récursif à `is`).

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

- **`new`** — *À quoi ça sert* : la base neuve, avec ses 55 réservés aux ids 1 à 55 par construction. C'est l'ordre du tableau `RESERVED` qui fixe les ids ; les constantes de
  `reserved.rs` doivent lui correspondre exactement.
  *Ce qu'elle fait* : construit un `Takalaya` avec un `IdSpace` neuf, un `Symbols` neuf, une `Memory` neuve. Pour chaque nom du tableau, dans l'ordre : demande un id à l'`IdSpace`,
  le fait exister dans `Memory` par `touch`, le relie au nom dans `Symbols` par `bind` en langue 0. Puis, **une fois que tous existent** (une déclaration exige que la cible existe),
  pour chaque id de 1 à 55 : le déclare `réservé`, sauf `réservé` lui-même (ce serait réflexif) ; et s'il est un rôle réservé (`is_reserved_role`), le déclare `rôle`.
- **`is`** — *À quoi ça sert* : `is("build", "verbe")` par les noms ; un nom inconnu donne faux, rien n'est créé.
  *Ce qu'elle fait* : traduit les deux noms par `symbols.id` ; si les deux existent, rend `is` de `Memory` ; sinon faux.
- **`is_id`** — *À quoi ça sert* : la même question pour un composé, qui n'a pas de nom (`is_id(63, "événement")`).
  *Ce qu'elle fait* : traduit le nom de la nature ; rend `is` de `Memory`, faux si la nature est inconnue.
- **`members`** — *À quoi ça sert* : `members("verbe")` donne « build », « eat », trié.
  *Ce qu'elle fait* : traduit le nom ; prend `members` de `Memory` ; garde ceux qui ont un nom ; trie.
- **`role_count`** — *À quoi ça sert* : T2.6. *Ce qu'elle fait* : la longueur de `members(ROLE)` de `Memory`.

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

**Ce que chaque fonction réalise.** L'exemple : le composé 63, `build{agent: army, patient: dam}` de « L'objet en mémoire ». Sa table sortante contient trois arêtes STRUCTURE :
(kind, build) compte 1, (agent, army) compte 1, (patient, dam) compte 1.

- **`Skeleton::canonical`** — *À quoi ça sert* : la forme unique d'une structure, quel que soit l'ordre dans lequel on a donné les parties. C'est elle qu'on empreint et qu'on compare. Le corps ci-dessus.
  *Exemple* : (build, [(patient, dam), (agent, army)]) et (build, [(agent, army), (patient, dam)]) donnent le même `Skeleton`.
- **`Skeleton::fingerprint`** — *À quoi ça sert* : un résumé sur 64 bits du squelette, la clé de la table `skeletons`. Deux squelettes égaux ont la même empreinte ; l'inverse n'est pas
  garanti (deux squelettes différents peuvent en avoir une commune, c'est rare), d'où la vérification dans `find`.
  *Ce qu'elle fait* : crée un `FxHasher` ; pour chaque clé, dans l'ordre trié, y verse `famrole` puis `node` ; rend le condensé.
- **`Skeleton::head`** — *Ce qu'elle fait* : cherche dans les clés celle dont le `famrole` est (STRUCTURE, kind) et rend son nœud.
- **`head`** — *À quoi ça sert* : « de quoi ce composé est-il une instance ? », et le test « est-ce un composé ? ». *Exemple* : 63 donne build ; army donne rien.
  *Ce qu'elle fait* : prend la table sortante ; prend la tranche (STRUCTURE, kind) ; rend le nœud de sa première arête, s'il y en a une.
- **`is_compound`** — *Ce qu'elle fait* : vrai si `head` rend quelque chose.
- **`compound_count`** — *À quoi ça sert* : « combien de fois cette phrase a-t-elle été lue ? » Le compte vit sur l'arête `kind` (D52.4). *Exemple* : après `bump(63, 2)`, 3.
  *Ce qu'elle fait* : la même tranche que `head`, en rendant le compte de la première arête.
- **`parts`** — *À quoi ça sert* : les participants, sans la tête, dans l'ordre des rôles. *Exemple* : 63 donne (agent, army), (patient, dam).
  *Ce qu'elle fait* : parcourt la famille STRUCTURE de la table sortante ; saute l'arête dont le rôle est `kind` ; rend les autres sous la forme (rôle, nœud). Liste vide si le nœud n'existe pas.
- **`skeleton_of`** — *À quoi ça sert* : relire le squelette d'un composé existant ; la consolidation, la fusion des alias et la Snapshot le retraduisent.
  *Ce qu'elle fait* : copie toutes les clés de la famille STRUCTURE de la table sortante ; rend rien si la liste est vide, sinon un `Skeleton` de ces clés (déjà triées).
- **`occurrences`** — *À quoi ça sert* : « dans quels composés ce nœud est-il partie, à ce rôle ? » : la tranche STRUCTURE de la table **entrante**. C'est la base de `matching`,
  `top_level`, `schemas`. *Exemple* : (army, agent) donne 63 ; (build, kind) donne tous les événements dont la tête est build.
  *Ce qu'elle fait* : prend la table entrante du nœud ; prend la tranche (STRUCTURE, rôle) ; rend les cibles, qui sont les composés.
- **`is_top_level`** — *À quoi ça sert* : « ce composé n'est-il contenu par personne ? » (étape 3 : une proposition enchâssée n'est pas un fait). *Exemple* : 63 donne vrai.
  *Ce qu'elle fait* : vrai si c'est un composé et que la famille STRUCTURE de sa table entrante est vide.
- **`skeleton_matches`** — *À quoi ça sert* : la vérification après l'empreinte : le composé trouvé a-t-il exactement ce squelette ?
  *Ce qu'elle fait* : compare, clé à clé, la famille STRUCTURE de la table sortante du composé avec les clés du squelette ; les deux sont triées, la comparaison est un simple `eq` d'itérateurs.
  Faux si le nœud n'existe pas.
- **`find`** — *À quoi ça sert* : « ce composé existe-t-il déjà ? », le hash-consing. *Exemple* : le squelette de build avec dam en patient et army en agent donne 63.
  *Ce qu'elle fait* : calcule l'empreinte ; regarde dans `skeletons` ; si un id y est et que `skeleton_matches` le confirme, le rend ; sinon regarde la liste de `collisions` pour cette
  empreinte et rend le premier id qui passe `skeleton_matches` ; sinon rien.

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

**`bump`** — *À quoi ça sert* : une occurrence de plus d'un composé déjà connu. *Ce qu'elle fait* : prend la tête (refus `NENode` si ce n'est pas un composé) ; ajoute `count` à
l'arête (STRUCTURE, kind, tête) par `link`, ce qui augmente le compte du composé (D52.4) et son miroir dans la table entrante de la tête ; puis appelle `project`.

**`project`** — *À quoi ça sert* : écrire dans le profil ce que le composé apprend sur ses parties : « army a été agent de build ». Et pas seulement sur la partie : sur toute
sa chaîne de têtes. Si la partie est le groupe `army{attribut: united_states}`, alors le groupe **et** `army` reçoivent l'arête. *Ce qu'elle fait* : prend la tête ; pour chaque
(rôle, partie) de `parts` : part de la partie ; en boucle, si le nœud courant n'est pas la tête, écrit `link(courant, PROFIL, rôle, tête, count)` ; puis remonte : si le nœud
courant a lui-même une tête (c'est un composé), le nœud courant devient cette tête et on recommence ; sinon la boucle s'arrête.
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

**Ce que chaque fonction réalise** (`compound_ids` : plus bas) :

- **`compound`** — *À quoi ça sert* : une structure donnée par ses noms : l'interner, ou la retrouver, et rendre (id, créé).
  *Exemple* : (« build », [(« agent », « army »), (« patient », « dam »)], 1) rend (63, vrai) ; le même appel rend (63, faux) et le compte du composé passe à 2.
  *Ce qu'elle fait* : interne la tête par `notion` ; pour chaque (rôle, partie), interne le rôle par `role` et la partie par `notion` ; appelle `compound_ids`.
- **`event`** — *À quoi ça sert* : une phrase : la tête est un verbe. *Exemple* : (« build », …) rend 63 ; « build » est un verbe, donc 63 est un événement.
  *Ce qu'elle fait* : interne le verbe ; s'il n'a pas encore la nature `verbe`, la déclare (sur la tête, D52.3) ; appelle `compound` avec un compte de 1 et rend l'id seul.
- **`event_ids`** — *À quoi ça sert* : une phrase dont un participant est un composé (étape 3 : « Chrystelle voit que [le chat court] »).
  *Ce qu'elle fait* : comme `event`, mais chaque participant est donné par son id : on interne seulement le rôle, et on appelle `compound_ids`.
- **`group`** — *À quoi ça sert* : un groupe nominal : la tête est un nom. *Exemple* : (« mouse », [(« attribut », « blue »)]).
  *Ce qu'elle fait* : comme `event` avec la nature `nom`.
- **`find`** — *À quoi ça sert* : chercher sans créer. *Exemple* : (« build », [(« agent », « army »), (« patient », « dam »)]) rend 63 ; (« build », [(« agent », « licorne »)])
  rend rien, et « licorne » n'existe toujours pas.
  *Ce qu'elle fait* : traduit la tête, chaque rôle et chaque partie par `symbols.id` (rien dès qu'un nom manque) ; construit le squelette canonique ; rend `find` de `Memory`.
- **`compound_count`**, **`is_compound`**, **`skeleton_of`**, **`is_top_level`** — délégués à `Memory`, même nom.
- **`render`** — *À quoi ça sert* : la forme lisible d'un id : un nom, ou `tête{rôle: partie, …}`, récursivement. *Exemple* : 63 donne « build{agent: army, patient: dam} » ;
  army donne « army » ; un id sans nom ni tête donne « #63 ».
  *Ce qu'elle fait* : si la notion a un nom, le rend. Sinon prend sa tête : s'il n'y en a pas, rend « # » suivi de l'id. Sinon, pour chaque (rôle, partie) de `parts`, fabrique
  « nom du rôle: rendu de la partie » (un appel récursif) ; rend le rendu de la tête, suivi de ces morceaux entre accolades, séparés par des virgules.
- **`participants`** — *À quoi ça sert* : les parties, lisibles. *Exemple* : 63 donne (« agent », « army »), (« patient », « dam »).
  *Ce qu'elle fait* : pour chaque (rôle, partie) de `parts`, rend (nom du rôle, rendu de la partie).
- **`occurrences_of`** — *À quoi ça sert* : `occurrences` par les noms. *Exemple* : (« army », « agent ») donne 63.
  *Ce qu'elle fait* : traduit les deux noms ; si les deux existent, rend `occurrences` de `Memory` ; sinon une liste vide.

**`compound_ids`** — *À quoi ça sert* : le tampon d'unification pour un composé : la version de `notion_in` où la clé n'est pas une chaîne mais un squelette.
*Ce qu'elle fait* : construit le squelette canonique de la tête et des parties. Le cherche par `find` : s'il existe, `bump` de `count` dessus et rend (id, faux). Sinon, **avant
d'allouer un id**, vérifie que chaque nœud et chaque rôle du squelette existent (sinon refus `NENode`, et aucun id n'a été consommé : c'est ce que T3.5 vérifie). Puis demande
un id à l'`IdSpace`, le fait exister par `touch`, appelle `insert_compound`, et rend (id, vrai).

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
est restauré (T2.7), `skeletons` aussi (T2.12). Pour mémoire, **`save`** sérialise tout le `Takalaya` en octets avec rkyv (une erreur devient `Corrupt`) et les écrit dans le
fichier (une erreur devient `Io`). **`load`** lit le fichier en octets, les recopie dans un tampon aligné sur 16 octets (rkyv l'exige ; un `Vec<u8>` ordinaire ne le garantit pas),
puis désérialise un `Takalaya` depuis ce tampon (une erreur devient `Corrupt`). `Takalaya` n'a plus `#[derive(Default)]` :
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

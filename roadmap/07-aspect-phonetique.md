# ÉTAPE 7 — Les langues (dont le son)

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`code/tests/languages.rs`
> 6/6). D48 amendée : les étiquettes vivent dans `Symbols`, par langue. L'ancienne « colonne
> `aspect` » et le « calque phonétique » sont deux cas de la même chose : **une langue de
> plus dans `Symbols`**.

**Objectif :** plusieurs langues sur les mêmes notions — le français, l'anglais, le rust, et
**le son** (`/vɛʁ/` est une « langue » : une chaîne qui dénote des notions). La thèse en
miniature : *une phrase lue en anglais est interrogeable en français sans traduction pivot ;
`ver`, `verre`, `vert` se retrouvent par leur son.*

**Le contrat, c'est les tests** : `code/tests/languages.rs` (T7.1–T7.6).

> **Codée et verte le 25 octobre 2026** (`cargo test --test languages` 6/6, `cargo clippy` 0). **Aucune structure
ne change** : `Symbols` est **une `Language` par langue** depuis l'étape 2 (`langs[lang_id]`,
avec `by_len` et `forms` déjà déclarés) ; `traits` et `surface` par langue depuis l'étape 4.

---

## L'architecture — une langue est une table de plus, pas un type de plus

```
symbols.langs[0] = Language "vocabulaire" : les 55 réservés et les noms de rôles (D55) — jamais un mot de texte
symbols.langs[1] = Language "fr"   : by_string {"chat" → 0, "chats" → 1}     labels [ L0 { "chat", denotes [(4711, 12 400)] }, L1 { "chats", … } ]
                                     by_len {4 → [0], 5 → [1]}              ← l'index par longueur (mots inconnus, pas 2)
                                     forms {"chats" → [Form { lemma_label_id: 0, traits: [(Number, plural)] }]}   ← pas 3
symbols.langs[2] = Language "en"   : by_string {"cat" → 0, "chat" → 1}      labels [ L0 { "cat",  denotes [(4711, 9 800)] },   ← la MÊME notion : traduction = partage
                                                                                     L1 { "chat", denotes [(9034, 7 200)] } ]  ← homonymie inter-langues : autre langue, autre étiquette
symbols.langs[3] = Language "phon" : by_string {"/vɛʁ/" → 0}               labels [ L0 { "/vɛʁ/", denotes [(verre, 5), (vert, 4), (ver, 3)] } ]   ← homophones
symbols.of_notion : 4711 → [(1, 0), (2, 0)]                                ← (langue, étiquette) : chat et cat
```
`LangId` 0 et 1 : créés par `Takalaya::new("fr", FAMILIES)` (le vocabulaire, puis la langue des textes, D55) ; 2, 3… : créés à la demande par
`lang_id_or_create`. Un `LabelId` ne vaut que dans sa langue.

**Seule la résolution voit la langue** (D56) : `intern("chat")` et `id("chat")` cherchent dans la langue des textes, fixée par `new` ; les fonctions de
cette étape nomment leur langue (`intern_in("en", "cat")`, `candidates("en", "cat")`) et rendent des ids. Tout le reste de l'API (`accumulate`, `event`,
`weight`…) travaille sur des ids : un document anglais dans une base « fr » s'écrit exactement comme un document français, une fois ses mots résolus.

- **Traduire = partager une notion** : pas d'arête `traduit`. Le partage vient de l'ingestion
  (un dictionnaire, un lien interlangue) ou de la nuit (l'alignement, D49) — par `denote`.
- **Le son est une langue** : les homophones sont une étiquette `phon` à plusieurs `denotes`.
  Aucun nœud « son » dans `Memory` : `closests` n'est jamais pollué, par construction.
- **Une notion neuve par étiquette neuve** (1 : 1 à la création) : `intern_in("en", "cat")` fait
  une notion distincte de `chat` **jusqu'à** ce qu'un `denote` les lie.

---

## Pas 1 — `symbols.rs` + `lib.rs` : les langues, `intern_in`, `name_in`, `denote`

`Symbols` a déjà tout ce qu'il faut depuis l'étape 2 (roadmap 02, §1.3) : `lang_id`, `lang_id_or_create`, `lang_of` (la langue de la
première étiquette d'une notion), `label_of`, `denote`. Cette étape ajoute seulement des fonctions de la façade, qui **nomment** leur langue
par une chaîne et la traduisent en `LangId`. L'exemple : `chat` = 56 interné en fr ; puis `intern_in("en", "cat")` rend 57 ; puis
`denote("en", "cat", 56, 10)`.

```rust
impl Takalaya {
    /// lang — À quoi ça sert : obtenir, ou créer, l'index d'une langue, pour les appels qui prennent un `LangId` (`add_trait`).
    /// Exemple : dans une base `new("fr", FAMILIES)`, `lang("fr")` rend 1 et `lang("en")`, la première fois, 2 (la table 0 est le
    /// vocabulaire, D55).
    /// Ce qu'elle fait : rend `self.symbols.lang_id_or_create(lang_name)`.
    pub fn lang(&mut self, lang_name: &str) -> LangId {
        todo!()
    }

    /// intern_in — À quoi ça sert : interner une chaîne dans une langue donnée : le tampon `notion_in`, langue choisie. Une étiquette
    /// neuve fait une notion neuve : « cat » n'est pas « chat » tant que rien ne les a liés.
    /// Exemple : `intern_in("en", "cat")` rend 57, différent de 56 ; le même appel rend 57 encore.
    /// Ce qu'elle fait : `let lang_id = self.symbols.lang_id_or_create(lang_name);` puis rend `self.notion_in(lang_id, text)`.
    pub fn intern_in(&mut self, lang_name: &str, text: &str) -> Result<NodeId, TakalayaError> {
        todo!()
    }

    /// name_in — À quoi ça sert : le nom d'une notion dans une langue.
    /// Exemple : `name_in(56, "en")` rend rien avant le `denote`, « cat » après ; `name_in(56, "ja")` rend rien, sans créer « ja ».
    /// Ce qu'elle fait : rend `self.symbols.name_in(node_id, self.symbols.lang_id(lang_name)?)` : la langue est traduite sans
    /// création ; une langue inconnue rend rien.
    pub fn name_in(&self, node_id: NodeId, lang_name: &str) -> Option<&str> {
        todo!()
    }

    /// candidates — À quoi ça sert : « à quoi renvoie cette chaîne dans cette langue ? » (roadmap 02, §1.2), pour que Cortex
    /// désambiguïse.
    /// Exemple : après le `denote`, `candidates("en", "cat")` rend `[(56, 10), (57, 1)]` ; `candidates("ja", "x")` rend `[]`, sans
    /// créer la langue « ja ».
    /// Ce qu'elle fait : si `self.symbols.lang_id(lang_name)` trouve la langue, rend `self.symbols.candidates(lang_id, text)` ;
    /// sinon la tranche vide `&[]`.
    pub fn candidates(&self, lang_name: &str, text: &str) -> &[(NodeId, Count)] {
        todo!()
    }

    /// denote — À quoi ça sert : « dans cette langue, cette chaîne désigne aussi cette notion » : l'écriture de l'alignement (une
    /// traduction, un dictionnaire, la nuit). Après elle, « cat » et « chat » sont la même notion 56 vue depuis deux langues ;
    /// 57 reste, moins comptée.
    /// Exemple : `denote("en", "cat", 56, 10)` : `candidates("en", "cat")` passe de `[(57, 1)]` à `[(56, 10), (57, 1)]`, et
    /// `name_in(56, "en")` rend « cat ».
    /// Ce qu'elle fait : 1. `let lang_id = self.symbols.lang_id_or_create(lang_name);` ; 2. cherche l'étiquette par
    ///    `self.symbols.label_of(lang_id, text)` ; si elle n'existe pas, la crée en internant le texte par `self.notion_in(lang_id,
    ///    text)?` (ce qui crée aussi une notion pour elle : c'est accepté), puis la retrouve par `label_of` ; 3. appelle
    ///    `self.symbols.denote(lang_id, label_id, node_id, count)` ; 4. rend `Ok(())`.
    pub fn denote(&mut self, lang_name: &str, text: &str, node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
        todo!()
    }

    /// to_text_in — À quoi ça sert : le texte de la base dans une langue ; une notion qui n'y a pas de nom est marquée
    /// `[sans nom en L]` (SPEC 3.6.6).
    /// Exemple : `to_text_in("en")` rend « cat\n[sans nom en en]\n » si 56 a son nom anglais et 58 n'en a pas ; `to_text_in("ja")`
    /// rend une chaîne vide.
    /// Ce qu'elle fait : 1. traduit la langue par `self.symbols.lang_id` (chaîne vide si elle est inconnue) ; 2. prend les ids des
    ///    notions nommées (`notions()`), sans les réservés (id au-delà de `RESERVED_COUNT`), triés ; 3. pour chacune, une ligne : son
    ///    nom dans cette langue, ou `[sans nom en {lang_name}]`, suivi d'un saut de ligne ; rend le tout.
    pub fn to_text_in(&self, lang_name: &str) -> String {
        todo!()
    }
}
```

**Vert quand :** `t7_01` (`chat` et `cat` : deux notions ; `name_in(chat, "en") == None` ;
`denote("en","cat", chat, 10)` → `candidates("en","cat")[0] == chat`, `name_in(chat,"en") ==
Some("cat")`), `t7_02` (`(fr, "chat")` ≠ `(en, "chat")` ; une langue inconnue rend vide sans
rien créer), `t7_03` (la polysémie : `souris` dénote deux notions, par compte décroissant).

---

## Pas 2 — `symbols.rs` : `nearest`, le Levenshtein sur l'index par longueur

**Ce qui existe déjà.** `Language.by_len: FxHashMap<usize, Vec<LabelId>>` : les étiquettes d'une langue rangées par leur nombre de
caractères, posé par `bind` depuis l'étape 2. Rien à ajouter à la structure.

```rust
// fonction libre, hors de tout impl
/// À quoi ça sert : la distance d'édition entre deux chaînes : le nombre minimal de lettres à insérer, supprimer ou
/// remplacer.
///
/// Exemple : `levenshtein("chattes", "chatte") == 1`, `levenshtein("chattes", "chats") == 2`, `levenshtein("chattes",
/// "chien") == 4`.
///
/// Ce qu'elle fait : la programmation dynamique classique, sur les caractères (pas les octets : « é » compte pour un),
/// avec deux lignes seulement au lieu de toute la matrice. La ligne précédente commence à 0, 1, 2… jusqu'à la longueur
/// de la seconde chaîne. Pour chaque caractère de la première chaîne, on construit la ligne courante : sa première case
/// est l'index plus un ; chaque case suivante est le minimum de trois valeurs : la case en diagonale de la ligne
/// précédente plus le coût de substitution (0 si les deux caractères sont égaux, 1 sinon), la case du dessus plus un,
/// la case de gauche plus un. La ligne courante devient la précédente. Le résultat est la dernière case de la dernière
/// ligne.
pub fn levenshtein(left: &str, right: &str) -> usize {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : un mot inconnu ou mal orthographié → les étiquettes proches de la même langue (Cortex choisit
/// ensuite).
///
/// Exemple : `nearest(1, "chattes", 2)` (1 = « fr ») sur `chat, chats, chien, chatte, chapeau` → `[(id de "chatte", 1),
/// (id de "chats", 2)]` — `chien` (4) et `chapeau` (4) sont écartés, et seules les longueurs 5 à 9 ont été regardées.
///
/// Ce qu'elle fait : prend la langue (liste vide si l'index est inconnu) ; compte les caractères du texte ; pour chaque
/// longueur candidate entre cette longueur moins la distance maximale (bornée à 0) et cette longueur plus la distance
/// maximale, prend dans `by_len` les étiquettes de cette longueur, et pour chacune calcule `levenshtein` avec le texte
/// ; garde celles dont la distance ne dépasse pas le maximum, sous la forme (numéro d'étiquette, distance) ; trie par
/// distance puis par numéro. L'index par longueur évite de comparer le texte à toute la langue : une chaîne de longueur
/// 12 ne peut pas être à distance 2 d'une chaîne de longueur 7.
pub fn nearest(&self, lang_id: LangId, text: &str, max_distance: usize) -> Vec<(LabelId, usize)> {
    todo!()
}
```

Dans `lib.rs`, la même chose par nom de langue, avec des textes au lieu de numéros d'étiquette :

```rust
impl Takalaya {
    /// nearest — À quoi ça sert : les mots proches d'un mot inconnu, pour Cortex, qui choisit.
    /// Exemple : `nearest("fr", "chattes", 2)` rend `[("chatte", 1), ("chats", 2)]` ; `nearest("ja", "x", 2)` rend `[]`.
    /// Ce qu'elle fait : 1. traduit la langue par `self.symbols.lang_id` (liste vide si elle est inconnue : `let … else`) ;
    /// 2. prend `self.symbols.nearest(lang_id, text, max_distance)` ; 3. traduit chaque numéro d'étiquette en texte par
    /// `self.symbols.label_text(lang_id, label_id)` et rend les paires (texte, distance).
    pub fn nearest(&self, lang_name: &str, text: &str, max_distance: usize) -> Vec<(&str, usize)> {
        todo!()
    }
}
```

**Vert quand :** `t7_04` (`chat, chats, chien, chatte, chapeau` ; `nearest("fr", "chattes", 2)` :
`("chatte", 1)` en premier, `chats` à 2, pas `chien` ; en `en` → vide).

---

## Pas 3 — `symbols.rs` : les formes fléchies

**Ce qui existe déjà.** Le type `Form` et la table `Language.forms`, déclarés à l'étape 2 :

```rust
pub struct Form { pub lemma_label_id: LabelId, pub traits: Vec<(u8, u8)> }   // le lemme est une étiquette de LA MÊME langue
// Language.forms: FxHashMap<Box<str>, Vec<Form>>   — une chaîne peut avoir PLUSIEURS analyses (« court »)
```

Un trait est une paire (trait, catégorie) de petits entiers choisis par Cortex : (1, 1) pour (nombre, pluriel) dans les exemples.

```rust
// dans impl Symbols
/// À quoi ça sert : enregistrer « `chats` est la forme de `chat` avec le trait (Number, plural) » — la morphologie, par
/// langue, dans `Symbols` et pas dans le graphe.
///
/// Exemple : `add_form(1, "chats", label de "chat", vec![(1, 1)])` ; `add_form(1, "court", label de "courir", …)` puis
/// `add_form(1, "court", label de "court", …)` : deux analyses pour une chaîne.
///
/// Ce qu'elle fait : dans la table `forms` de la langue, prend la liste des analyses de cette chaîne, créée vide si
/// elle manque, et y ajoute une `Form` avec ce lemme et ces traits.
pub fn add_form(&mut self, lang_id: LangId, text: &str, lemma_label_id: LabelId, traits: Vec<(u8, u8)>) {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : « de quel lemme cette forme vient-elle, avec quels traits ? » (la lecture).
///
/// Exemple : (1, « chats ») donne une `Form` dont le lemme est l'étiquette de « chat » et les traits (1, 1) ; (1, «
/// court ») donne deux `Form`.
///
/// Ce qu'elle fait : prend la langue (rien si l'index est inconnu), la liste des analyses de la chaîne dans `forms`, et
/// la rend en références ; une liste vide si la chaîne n'a pas de forme.
pub fn lemma_of(&self, lang_id: LangId, text: &str) -> Vec<&Form> {
    todo!()
}

// dans impl Symbols
/// À quoi ça sert : l'inverse, la génération (SPEC 3.6.5) : « le lemme chat au pluriel ? » donne « chats ».
///
/// Exemple : (1, l'étiquette de « chat », [(1, 1)]) donne « chats » ; (1, l'étiquette de « chat », [(1, 2)]) donne rien.
///
/// Ce qu'elle fait : parcourt toutes les entrées de `forms` de la langue et rend la première chaîne dont une analyse a
/// exactement ce lemme et ces traits. Un parcours linéaire de toutes les formes de la langue : accepté, la génération
/// est rare.
pub fn form_of(&self, lang_id: LangId, lemma_label_id: LabelId, traits: &[(u8, u8)]) -> Option<&str> {
    todo!()
}
```

Dans `lib.rs`, les trois par nom de langue et par texte de lemme. La morphologie est par langue et dans `Symbols` — jamais dans
`Memory` (D33).

```rust
impl Takalaya {
    /// add_form — À quoi ça sert : enregistrer une forme fléchie depuis Cortex, avec le lemme en texte.
    /// Exemple : `add_form("fr", "chats", "chat", &[(1, 1)])` ; si « chat » n'existait pas encore en fr, il est interné.
    /// Ce qu'elle fait : 1. `let lang_id = self.symbols.lang_id_or_create(lang_name);` ; 2. l'étiquette du lemme par
    ///    `self.symbols.label_of(lang_id, lemma_text)` ; si elle manque, `self.notion_in(lang_id, lemma_text)?` puis `label_of`
    ///    encore ; 3. `self.symbols.add_form(lang_id, text, lemma_label_id, traits.to_vec())` ; 4. rend `Ok(())`.
    pub fn add_form(&mut self, lang_name: &str, text: &str, lemma_text: &str, traits: &[(u8, u8)]) -> Result<(), TakalayaError> {
        todo!()
    }

    /// lemma_of — À quoi ça sert : les analyses d'une forme, avec le lemme en texte.
    /// Exemple : `lemma_of("fr", "chats")` rend `[("chat", vec![(1, 1)])]` ; `lemma_of("fr", "court")` rend deux analyses ;
    /// `lemma_of("ja", "x")` rend `[]`.
    /// Ce qu'elle fait : traduit la langue par `self.symbols.lang_id` (liste vide si inconnue) ; pour chaque `Form` de
    /// `self.symbols.lemma_of(lang_id, text)`, rend (le texte du lemme par `label_text`, les traits copiés par `clone`).
    pub fn lemma_of(&self, lang_name: &str, text: &str) -> Vec<(&str, Vec<(u8, u8)>)> {
        todo!()
    }

    /// form_of — À quoi ça sert : la génération, depuis Cortex : « chat » au pluriel.
    /// Exemple : `form_of("fr", "chat", &[(1, 1)])` rend `Some("chats")`.
    /// Ce qu'elle fait : `let lang_id = self.symbols.lang_id(lang_name)?;` puis rend `self.symbols.form_of(lang_id,
    /// self.symbols.label_of(lang_id, lemma_text)?, traits)`.
    pub fn form_of(&self, lang_name: &str, lemma_text: &str, traits: &[(u8, u8)]) -> Option<&str> {
        todo!()
    }
}
```

**Vert quand :** `t7_05` (`chats` → `chat` + `[(Number, plural)]` ; `form_of` l'inverse ;
`court` a deux analyses).

---

## Pas 4 — Le son

**Le son est une langue.** On écrit le son d'un mot comme une étiquette de la langue « phon » : `denote("phon", "/vɛʁ/", ver, 3)`,
`denote("phon", "/vɛʁ/", verre, 5)`, `denote("phon", "/vɛʁ/", vert, 4)`. Les homophones sont alors une étiquette `phon` qui dénote plusieurs
notions. Rien n'est ajouté à `Memory` : `closests` n'est jamais pollué par un nœud « son ». Une seule fonction de lecture :

```rust
impl Takalaya {
    /// sounds_like — À quoi ça sert : les mots qui se prononcent comme celui-ci.
    /// Exemple : après les trois `denote` ci-dessus, `sounds_like(ver)` rend `[verre, vert]` (triés par id) ; un mot sans étiquette
    /// `phon` rend `[]`.
    /// Ce qu'elle fait : 1. le numéro de la langue « phon » par `self.symbols.lang_id("phon")` (liste vide si elle n'existe pas) ;
    /// 2. pour chaque (langue, étiquette) de `self.symbols.labels_of(node_id)` dont la langue est « phon » : chaque notion de
    ///    `self.symbols.denotes_of(langue, étiquette)`, sauf `node_id` lui-même, GARDÉE SEULEMENT si elle a un nom dans la langue des
    ///    textes (`self.symbols.name_in(notion, self.lang)` rend quelque chose) ; 3. trie par id, retire les doublons (`dedup`), rend.
    /// PIÈGE (D55) : la notion que `denote` crée pour l'étiquette « /vɛʁ/ » elle-même n'a d'étiquette qu'en « phon » ; sans le
    /// filtre du point 2, elle entrerait dans la liste.
    pub fn sounds_like(&self, node_id: NodeId) -> Vec<NodeId> {
        todo!()
    }
}
```

**Vert quand :** `t7_06` (`sounds_like_s("ver") == ["verre", "vert"]` ; `closests_s("ver")` vide :
rien à polluer). **L'étape 7 est finie.**

---

## Fin d'étape

- [x] `languages` 6/6 · étapes 1–5 vertes · `cargo clippy` 0 · le pont Python expose les dix fonctions de l'étape et
      `test_takalaya.py` exécute `candidates` (T10.3 complet) — le 25 octobre 2026
- [x] `SPECS-A-CADRER.md` : l'ex-D30 et le point §5 #9 de SPECS-GLOBALES n'existent plus dans les specs réécrites (le son est une
      langue de `Symbols`, c'est l'architecture de cette page) ; le tableau d'état de SPECS-GLOBALES §4 marque l'étape codée
- [x] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

L'étape 8 : l'alignement de nuit écrit par `denote` ; la fusion des alias redirige les
étiquettes (`Symbols::redirect`). L'étape 10 expose `candidates` et `name_in` au pont.

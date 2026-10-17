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

**Le contrat, c'est les tests** : `code/tests/languages.rs` (T7.1–T7.6). **Aucune structure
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

- `Symbols::lang_id(&self, lang_name: &str) -> Option<LangId>`, `lang_id_or_create(&mut self, lang_name: &str) -> LangId`
  (existent depuis l'étape 2) ; `lang_of(&self, node_id: NodeId) -> Option<LangId>` (la langue de la première étiquette).
- `Takalaya::lang(&mut self, lang_name: &str) -> LangId` ; **`intern_in(&mut self, lang_name: &str, text: &str) -> Result<NodeId,
  TakalayaError>`** = `notion_in(lang_id, text)` (le tampon : notion neuve si étiquette neuve) ; `name_in(&self, node_id:
  NodeId, lang_name: &str) -> Option<&str>` ; `candidates(&self, lang_name: &str, text: &str) -> &[(NodeId, Count)]` ;
  **`denote(&mut self, lang_name: &str, text: &str, node_id: NodeId, count: Count) -> Result<(), TakalayaError>`** : l'étiquette
  dénote aussi `node_id` (créée si absente : `notion_in` puis `label_of(lang_id, text)`) — puis
  `symbols.denote(lang_id, label_id, node_id, count)` ; c'est ce que l'alignement de nuit écrira.
- `to_text_in(&self, lang_name: &str) -> String` — *À quoi ça sert* : le texte de la base dans une langue ; une notion qui n'y a pas de nom est marquée `[sans nom en L]` (SPEC 3.6.6).
  *Ce qu'elle fait* : traduit la langue (une chaîne vide si elle est inconnue) ; prend les notions nommées, sans les réservés (id au-delà de 55), triées par id ; pour chacune,
  une ligne : son nom dans cette langue, ou la marque.

**Ce que chaque fonction de la façade réalise.** L'exemple : `chat` = 56 interné en fr ; puis `intern_in("en", "cat")` → 57 ; puis `denote("en", "cat", 56, 10)`.

```rust
/// À quoi ça sert : obtenir, ou créer, l'index d'une langue, pour les appels qui prennent un `LangId` (`add_trait`).
///
/// Exemple : dans une base `new("fr")`, « fr » donne 1 et « en », la première fois, 2 (la table 0 est le vocabulaire,
/// D55).
///
/// Ce qu'elle fait : `lang_id_or_create` de `Symbols`.
pub fn lang(&mut self, lang_name: &str) -> LangId {
    todo!()
}

/// À quoi ça sert : interner une chaîne dans une langue donnée : le tampon `notion_in`, langue choisie. Une étiquette
/// neuve fait une notion neuve : « cat » n'est pas « chat » tant que rien ne les a liés.
///
/// Exemple : (« en », « cat ») donne 57, différent de 56 ; le même appel donne 57 encore.
///
/// Ce qu'elle fait : traduit ou crée la langue ; appelle `notion_in` avec cet index.
pub fn intern_in(&mut self, lang_name: &str, text: &str) -> Result<NodeId, TakalayaError> {
    todo!()
}

/// À quoi ça sert : le nom d'une notion dans une langue.
///
/// Exemple : (56, « en ») donne rien avant le `denote`, « cat » après.
///
/// Ce qu'elle fait : traduit la langue sans créer (rien si elle est inconnue) ; `name_in` de `Symbols`.
pub fn name_in(&self, node_id: NodeId, lang_name: &str) -> Option<&str> {
    todo!()
}

/// À quoi ça sert : « à quoi renvoie cette chaîne dans cette langue ? » (§1.2 de l'étape 2).
///
/// Exemple : après le `denote`, (« en », « cat ») donne (56, 10), (57, 1) ; (« ja », « x ») donne une liste vide, sans
/// créer la langue « ja ».
///
/// Ce qu'elle fait : traduit la langue sans créer ; si elle existe, `candidates` de `Symbols` ; sinon la tranche vide.
pub fn candidates(&self, lang_name: &str, text: &str) -> &[(NodeId, Count)] {
    todo!()
}

/// À quoi ça sert : « dans cette langue, cette chaîne désigne aussi cette notion » : l'écriture de l'alignement (une
/// traduction, un dictionnaire, la nuit). Après elle, « cat » et « chat » sont la même notion 56 vue depuis deux
/// langues ; 57 reste, moins comptée.
///
/// Ce qu'elle fait : traduit ou crée la langue ; cherche l'étiquette par `label_of` ; si elle n'existe pas, la crée en
/// internant le texte par `notion_in` (ce qui crée aussi une notion pour elle, c'est accepté), puis la retrouve par
/// `label_of` ; appelle `denote` de `Symbols`.
pub fn denote(&mut self, lang_name: &str, text: &str, node_id: NodeId, count: Count) -> Result<(), TakalayaError> {
    todo!()
}
```

**Vert quand :** `t7_01` (`chat` et `cat` : deux notions ; `name_in(chat, "en") == None` ;
`denote("en","cat", chat, 10)` → `candidates("en","cat")[0] == chat`, `name_in(chat,"en") ==
Some("cat")`), `t7_02` (`(fr, "chat")` ≠ `(en, "chat")` ; une langue inconnue rend vide sans
rien créer), `t7_03` (la polysémie : `souris` dénote deux notions, par compte décroissant).

---

## Pas 2 — `symbols.rs` : `nearest`, le Levenshtein sur l'index par longueur

```rust
pub fn levenshtein(left: &str, right: &str) -> usize   // deux lignes de programmation dynamique, sur les chars (previous_row / current_row)
// Language.by_len: FxHashMap<usize, Vec<LabelId>>    — posé par `bind` depuis l'étape 2 (chars().count()) : rien à ajouter
pub fn nearest(&self, lang_id: LangId, text: &str, max_distance: usize) -> Vec<(LabelId, usize)>   // longueurs n−d..=n+d, trié par (distance, label_id)
```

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
/// 12 ne peut pas être à distance 2 d'une chaîne de longueur 7. Façade : `nearest(&self, lang_name: &str, text: &str,
/// max_distance: usize) -> Vec<(&str, usize)>` — la même chose, les numéros d'étiquette traduits en textes par
/// `label_text`.
pub fn nearest(&self, lang_id: LangId, text: &str, max_distance: usize) -> Vec<(LabelId, usize)> {
    todo!()
}
```

**Vert quand :** `t7_04` (`chat, chats, chien, chatte, chapeau` ; `nearest("fr", "chattes", 2)` :
`("chatte", 1)` en premier, `chats` à 2, pas `chien` ; en `en` → vide).

---

## Pas 3 — `symbols.rs` : les formes fléchies

```rust
pub struct Form { pub lemma_label_id: LabelId, pub traits: Vec<(u8, u8)> }   // déclarée à l'étape 2 ; le lemme est une étiquette de LA MÊME langue
// Language.forms: FxHashMap<Box<str>, Vec<Form>>   — une chaîne peut avoir PLUSIEURS analyses (« court »)
pub fn add_form(&mut self, lang_id: LangId, text: &str, lemma_label_id: LabelId, traits: Vec<(u8, u8)>)
pub fn lemma_of(&self, lang_id: LangId, text: &str) -> Vec<&Form>
pub fn form_of(&self, lang_id: LangId, lemma_label_id: LabelId, traits: &[(u8, u8)]) -> Option<&str>   // la génération (3.6.5)
```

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
/// Exemple : (0, l'étiquette de « chat », (1, 1)) donne « chats ».
///
/// Ce qu'elle fait : parcourt toutes les entrées de `forms` de la langue et rend la première chaîne dont une analyse a
/// exactement ce lemme et ces traits. Un parcours linéaire de toutes les formes de la langue : accepté, la génération
/// est rare. Façade : `add_form(&mut self, lang_name: &str, text: &str, lemma_text: &str, traits: &[(u8, u8)]) ->
/// Result<(), TakalayaError>` (interne le lemme s'il manque, par `notion_in`, puis `label_of(lang_id, lemma_text)`),
/// `lemma_of(&self, lang_name: &str, text: &str) -> Vec<(&str, Vec<(u8, u8)>)>` (chaque `Form` rendue sous la forme :
/// le texte de son lemme par `label_text`, et ses traits copiés), `form_of(&self, lang_name: &str, lemma_text: &str,
/// traits: &[(u8, u8)]) -> Option<&str>`. La morphologie est par langue et dans `Symbols` — jamais dans `Memory` (D33).
pub fn form_of(&self, lang_id: LangId, lemma_label_id: LabelId, traits: &[(u8, u8)]) -> Option<&str> {
    todo!()
}
```

**Vert quand :** `t7_05` (`chats` → `chat` + `[(Number, plural)]` ; `form_of` l'inverse ;
`court` a deux analyses).

---

## Pas 4 — Le son

Rien à coder : `denote("phon", "/vɛʁ/", ver, 3)` etc. `sounds_like(&self, node_id: NodeId) -> Vec<NodeId>` =
les autres notions dénotées par les étiquettes `phon` de ce nœud : `labels_of(node_id)` filtré sur `lang_id == lang_id("phon")`, puis
`denotes_of(lang_id, label_id)` sans `node_id` lui-même, **gardées seulement si elles ont un nom dans la langue des textes** (`name_in(…, self.lang)`
rend quelque chose) ; triées par id, dédoublonnées.
**Piège (D55)** : la notion fantôme que `denote` crée pour l'étiquette « /vɛʁ/ » n'a d'étiquette qu'en « phon » ; sans le filtre, elle entrerait
dans la liste.

**Vert quand :** `t7_06` (`sounds_like_s("ver") == ["verre", "vert"]` ; `closests_s("ver")` vide :
rien à polluer). **L'étape 7 est finie.**

---

## Fin d'étape

- [ ] `languages` 6/6 · étapes 1–5 vertes
- [ ] `SPECS-A-CADRER.md` : ex-D30 rayé — le son est une langue de `Symbols` ; SPECS-GLOBALES §5 #9 tranché de même
- [ ] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

L'étape 8 : l'alignement de nuit écrit par `denote` ; la fusion des alias redirige les
étiquettes (`Symbols::redirect`). L'étape 10 expose `candidates` et `name_in` au pont.

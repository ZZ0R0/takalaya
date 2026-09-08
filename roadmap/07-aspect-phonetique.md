# ÉTAPE 7 — Les langues (dont le son)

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
symbols.langs[0] = Language "fr"   : by_string {"chat" → 0, "chats" → 1}     labels [ L0 { "chat", denotes [(4711, 12 400)] }, L1 { "chats", … } ]
                                     by_len {4 → [0], 5 → [1]}              ← l'index par longueur (mots inconnus, pas 2)
                                     forms {"chats" → [Form { lemma_label_id: 0, traits: [(Number, plural)] }]}   ← pas 3
symbols.langs[1] = Language "en"   : by_string {"cat" → 0, "chat" → 1}      labels [ L0 { "cat",  denotes [(4711, 9 800)] },   ← la MÊME notion : traduction = partage
                                                                                     L1 { "chat", denotes [(9034, 7 200)] } ]  ← homonymie inter-langues : autre langue, autre étiquette
symbols.langs[2] = Language "phon" : by_string {"/vɛʁ/" → 0}               labels [ L0 { "/vɛʁ/", denotes [(verre, 5), (vert, 4), (ver, 3)] } ]   ← homophones
symbols.of_notion : 4711 → [(0, 0), (1, 0)]                                ← (langue, étiquette) : chat et cat
```
`LangId` 0, 1, 2 : créés à la demande par `lang_id_or_create`. Un `LabelId` ne vaut que dans sa langue.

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
- `to_text_in(&self, lang_name: &str) -> String` : `lang_id = self.symbols.lang_id(lang_name)` sinon `String::new()` ;
  `node_ids` = `self.symbols.notions()` hors réservés (`node_id > RESERVED_COUNT`), triés ; une ligne par notion :
  `self.symbols.name_in(node_id, lang_id)` ou `format!("[sans nom en {lang_name}]")` (SPEC 3.6.6).

**Ce que chaque fonction de la façade réalise.** L'exemple : `chat` = 56 interné en fr ; puis `intern_in("en", "cat")` → 57 ; puis `denote("en", "cat", 56, 10)`.

- **`lang`** — *sert à* : obtenir (ou créer) l'index d'une langue, pour les appels qui prennent un `LangId` (`add_trait`). *Exemple* : `lang("en") == 1`.
  *Étapes* : `self.symbols.lang_id_or_create(lang_name)`.
- **`intern_in`** — *sert à* : interner une chaîne **dans une langue** : c'est le tampon `notion_in`, langue choisie. Une étiquette neuve fait une notion neuve —
  `cat` n'est pas `chat` tant que rien ne les a liés. *Exemple* : `intern_in("en", "cat")` → 57 (≠ 56) ; `intern_in("en", "cat")` encore → 57.
  *Étapes* : `lang_id = self.symbols.lang_id_or_create(lang_name)` ; `self.notion_in(lang_id, text)`.
- **`name_in`** — *sert à* : le nom d'une notion dans une langue. *Exemple* : avant le `denote` : `name_in(56, "en") == None` ; après : `Some("cat")`.
  *Étapes* : `self.symbols.name_in(node_id, self.symbols.lang_id(lang_name)?)`.
- **`candidates`** — *sert à* : « à quoi renvoie cette chaîne dans cette langue ? » (§1.2 de l'étape 2). *Exemple* : après le `denote` : `candidates("en", "cat") == [(56, 10), (57, 1)]` ;
  `candidates("ja", "x") == []` sans créer la langue.
  *Étapes* : `self.symbols.lang_id(lang_name)` : `Some(lang_id)` → `self.symbols.candidates(lang_id, text)` ; `None` → `&[]`.
- **`denote`** — *sert à* : « dans cette langue, cette chaîne désigne aussi cette notion » — l'écriture de l'alignement (une traduction, un dictionnaire, la nuit).
  Après elle, `cat` et `chat` sont **la même notion 56** vue depuis deux langues ; 57 reste, moins comptée.
  *Étapes* : `lang_id = lang_id_or_create(lang_name)` ; `label_id = self.symbols.label_of(lang_id, text)`, sinon `self.notion_in(lang_id, text)?` puis `label_of(…).unwrap()`
  (l'étiquette est créée si absente) ; `self.symbols.denote(lang_id, label_id, node_id, count)`.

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

**`levenshtein`** — *sert à* : la distance d'édition entre deux chaînes : le nombre minimal de lettres à insérer, supprimer ou remplacer. *Exemple* : `levenshtein("chattes", "chatte") == 1`,
`levenshtein("chattes", "chats") == 2`, `levenshtein("chattes", "chien") == 4`. *Étapes* : deux lignes de programmation dynamique sur `chars()` : `previous_row = 0..=right_len` ;
pour chaque `left_char` : `current_row = [left_index + 1]`, puis pour chaque `right_char` : `min(previous_row[j] + coût de substitution (0 si égaux, 1 sinon), previous_row[j + 1] + 1, current_row[j] + 1)` ; rendre `previous_row[right_len]`.

**`nearest`** — *sert à* : un mot inconnu ou mal orthographié → les étiquettes proches de la même langue (Cortex choisit ensuite). *Exemple* : `nearest(0, "chattes", 2)` sur
`chat, chats, chien, chatte, chapeau` → `[(id de "chatte", 1), (id de "chats", 2)]` — `chien` (4) et `chapeau` (4) sont écartés, et seules les longueurs 5 à 9 ont été regardées.
*Étapes* : `let Some(language) = self.langs.get(lang_id as usize) else { return Vec::new() }` ;
pour `candidate_len` dans `text_len.saturating_sub(max_distance)..=text_len + max_distance`,
chaque `label_id` de `language.by_len[candidate_len]` dont `levenshtein(text, &language.labels[label_id].text) <= max_distance`.
Façade : `nearest(&self, lang_name: &str, text: &str, max_distance: usize) -> Vec<(&str, usize)>` — les
`label_id` deviennent des textes par `label_text(lang_id, label_id)`.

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

**`add_form`** — *sert à* : enregistrer « `chats` est la forme de `chat` avec le trait (Number, plural) » — la morphologie, par langue, dans `Symbols` et pas dans le graphe.
*Exemple* : `add_form(0, "chats", label de "chat", vec![(1, 1)])` ; `add_form(0, "court", label de "courir", …)` puis `add_form(0, "court", label de "court", …)` : deux analyses pour une chaîne.
*Étapes* : `self.langs[lang_id as usize].forms.entry(Box::from(text)).or_default().push(Form { lemma_label_id, traits })`.
**`lemma_of`** — *sert à* : « de quel lemme cette forme vient-elle, avec quels traits ? » (la lecture). *Exemple* : `lemma_of(0, "chats")` → `[&Form { lemma_label_id: chat, traits: [(1, 1)] }]` ; `lemma_of(0, "court")` → deux `Form`.
**`form_of`** — *sert à* : l'inverse, la génération (SPEC 3.6.5) : « le lemme `chat` au pluriel ? » → `"chats"`. *Exemple* : `form_of(0, label de "chat", &[(1, 1)]) == Some("chats")`.
`lemma_of` : `self.langs.get(lang_id as usize).and_then(|language| language.forms.get(text))` → `forms.iter().collect()`, ou vide.
`form_of` : `self.langs[lang_id as usize].forms.iter().find(|(_, forms)| forms.iter().any(|form| form.lemma_label_id == lemma_label_id && form.traits == traits)).map(|(text, _)| &**text)`
— un parcours linéaire des formes de la langue (accepté : la génération est rare).
Façade : `add_form(&mut self, lang_name: &str, text: &str, lemma_text: &str, traits: &[(u8, u8)]) -> Result<(), TakalayaError>`
(interne le lemme s'il manque, par `notion_in`, puis `label_of(lang_id, lemma_text)`),
`lemma_of(&self, lang_name: &str, text: &str) -> Vec<(&str, Vec<(u8, u8)>)>` (chaque `Form` → `(label_text(lang_id, form.lemma_label_id), form.traits)`),
`form_of(&self, lang_name: &str, lemma_text: &str, traits: &[(u8, u8)]) -> Option<&str>`. La morphologie est **par
langue et dans `Symbols`** — jamais dans `Memory` (D33).

**Vert quand :** `t7_05` (`chats` → `chat` + `[(Number, plural)]` ; `form_of` l'inverse ;
`court` a deux analyses).

---

## Pas 4 — Le son

Rien à coder : `denote("phon", "/vɛʁ/", ver, 3)` etc. `sounds_like(&self, symbol: &str) -> Vec<&str>` =
les autres notions dénotées par les étiquettes `phon` de cette notion : `labels_of(node_id)`
filtré sur `lang_id == lang_id("phon")`, puis `denotes_of(lang_id, label_id)` sans `node_id`
lui-même ; triées, dédoublonnées.

**Vert quand :** `t7_06` (`sounds_like("ver") == ["verre", "vert"]` ; `closests("ver")` vide :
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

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
ne change** : `Symbols` est indexé par `(LangId, chaîne)` depuis l'étape 2 ; `traits` et
`surface` par langue depuis l'étape 4.

---

## L'architecture — une langue est une table de plus, pas un type de plus

```
symbols.langs     : ["fr", "en", "phon"]                       ← LangId 0, 1, 2 — créés à la demande (lang_id_or_create)
symbols.by_string : (0,"chat") → L1   (1,"cat") → L2   (1,"chat") → L3   (2,"/vɛʁ/") → L9
symbols.labels    : L1 { fr, "chat", denotes [(4711, 12 400)] }
                    L2 { en, "cat",  denotes [(4711, 9 800)] }      ← la MÊME notion : traduction = partage
                    L3 { en, "chat", denotes [(9034, 7 200)] }      ← homonymie inter-langues : autre clé
                    L9 { phon, "/vɛʁ/", denotes [(verre, 5), (vert, 4), (ver, 3)] }   ← homophones
symbols.of_notion : 4711 → [L1, L2]
symbols.by_len    : (0, 4) → [L1, …]                                ← l'index par longueur (mots inconnus)
symbols.forms     : (0,"chats") → [Form { lemma: L1, traits: [(Number, plural)] }]
```

- **Traduire = partager une notion** : pas d'arête `traduit`. Le partage vient de l'ingestion
  (un dictionnaire, un lien interlangue) ou de la nuit (l'alignement, D49) — par `denote`.
- **Le son est une langue** : les homophones sont une étiquette `phon` à plusieurs `denotes`.
  Aucun nœud « son » dans `Memory` : `closests` n'est jamais pollué, par construction.
- **Une notion neuve par étiquette neuve** (1 : 1 à la création) : `intern_in("en", "cat")` fait
  une notion distincte de `chat` **jusqu'à** ce qu'un `denote` les lie.

---

## Pas 1 — `symbols.rs` + `lib.rs` : les langues, `intern_in`, `name_in`, `denote`

- `Symbols::lang_id(&self, name: &str) -> Option<LangId>`, `lang_id_or_create(&mut self, name: &str) -> LangId` (existent
  depuis l'étape 4 pour `surface`) ; `lang_of(&self, node_id: NodeId) -> Option<LangId>`.
- `Takalaya::lang(&mut self, name: &str) -> LangId` ; **`intern_in(&mut self, lang: &str, text: &str) -> Result<NodeId,
  TakalayaError>`** = `notion_in(lang_id, text)` (le tampon : notion neuve si étiquette neuve) ; `name_in(&self, node_id:
  NodeId, lang: &str) -> Option<&str>` ; `candidates(&self, lang: &str, text: &str) -> &[(NodeId, Count)]` ;
  **`denote(&mut self, lang: &str, text: &str, node_id: NodeId, count: Count) -> Result<(), TakalayaError>`** : l'étiquette
  dénote aussi `node_id` (créée si absente) — c'est ce que l'alignement de nuit écrira.
- `to_text_in(&self, lang: &str) -> String` : les notions rendues dans la langue, `[sans nom en L]` quand l'étiquette
  manque (SPEC 3.6.6).

**Vert quand :** `t7_01` (`chat` et `cat` : deux notions ; `name_in(chat, "en") == None` ;
`denote("en","cat", chat, 10)` → `candidates("en","cat")[0] == chat`, `name_in(chat,"en") ==
Some("cat")`), `t7_02` (`(fr, "chat")` ≠ `(en, "chat")` ; une langue inconnue rend vide sans
rien créer), `t7_03` (la polysémie : `souris` dénote deux notions, par compte décroissant).

---

## Pas 2 — `symbols.rs` : `nearest`, le Levenshtein sur l'index par longueur

```rust
pub fn levenshtein(a: &str, b: &str) -> usize        // deux lignes de programmation dynamique, sur les chars
by_len: FxHashMap<(LangId, usize), Vec<LabelId>>     // posé à l'internement (chars().count())
pub fn nearest(&self, lang_id: LangId, text: &str, max_distance: usize) -> Vec<(LabelId, usize)>   // longueurs n−d..=n+d, trié par (distance, id)
```

Façade : `nearest(&self, lang: &str, text: &str, max_distance: usize) -> Vec<(&str, usize)>`.

**Vert quand :** `t7_04` (`chat, chats, chien, chatte, chapeau` ; `nearest("fr", "chattes", 2)` :
`("chatte", 1)` en premier, `chats` à 2, pas `chien` ; en `en` → vide).

---

## Pas 3 — `symbols.rs` : les formes fléchies

```rust
pub struct Form { pub lemma: LabelId, pub traits: Vec<(u8, u8)> }
forms: FxHashMap<(LangId, Box<str>), Vec<Form>>      // une chaîne peut avoir PLUSIEURS analyses (« court »)
pub fn add_form(&mut self, lang_id: LangId, text: &str, lemma_label_id: LabelId, traits: Vec<(u8, u8)>)
pub fn lemma_of(&self, lang_id: LangId, text: &str) -> Vec<&Form>
pub fn form_of(&self, lemma_label_id: LabelId, traits: &[(u8, u8)]) -> Option<&str>   // la génération (3.6.5)
```

Façade : `add_form(&mut self, lang: &str, text: &str, lemma: &str, traits: &[(u8, u8)]) -> Result<(), TakalayaError>` (interne
le lemme s'il manque), `lemma_of(&self, lang: &str, text: &str) -> Vec<(&str, Vec<(u8, u8)>)>`, `form_of(&self, lang: &str,
lemma: &str, traits: &[(u8, u8)]) -> Option<&str>`. La morphologie est **par
langue et dans `Symbols`** — jamais dans `Memory` (D33).

**Vert quand :** `t7_05` (`chats` → `chat` + `[(Number, plural)]` ; `form_of` l'inverse ;
`court` a deux analyses).

---

## Pas 4 — Le son

Rien à coder : `denote("phon", "/vɛʁ/", ver, 3)` etc. `sounds_like(&self, symbol: &str) -> Vec<&str>` =
les autres notions dénotées par les étiquettes `phon` de cette notion (`labels_of`,
`label_lang`, `denotes_of` dans `Symbols`).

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

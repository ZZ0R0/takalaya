# ÉTAPE 7 — Les langues et les calques lexicaux (dont le son)

> **Restructurée le 4 septembre 2026** (D48 amendée : les étiquettes vivent dans
> `Symbols`, par langue ; SPEC 2.6.6). L'ancienne « colonne `aspect` » et le « calque
> phonétique » sont deux cas de la même chose : **une langue de plus dans `Symbols`**.

**Objectif :** plusieurs langues sur les mêmes notions — le français, l'anglais, le
japonais, le rust, et **le son** (`/vɛʁ/` est une « langue » comme les autres : une
chaîne qui dénote des notions). La thèse en miniature : *une phrase lue en anglais est
interrogeable en français sans traduction pivot ; `ver`, `verre`, `vert` se retrouvent
par leur son.*

**Le contrat, c'est les tests** : `code/tests/languages.rs` (T7.1–T7.6). Étapes 1–5
vertes, inchangées. **Aucune structure ne change** : `Symbols` est déjà indexé par
`(LangId, chaîne)` depuis l'étape 2 ; `traits` et `surface` par langue depuis l'étape 4.

---

## L'architecture — une langue est une table de plus, pas un type de plus

```
symbols.langs     : ["fr", "en", "ja", "rust", "phon"]           ← LangId 0..4
symbols.by_string : (0,"chat") → L1     (1,"cat") → L2     (4,"/ʃa/") → L9
symbols.labels    : L1 { fr, "chat", denotes [(4711, 12 400)] }
                    L2 { en, "cat",  denotes [(4711, 9 800)] }         ← la MÊME notion : traduction = partage
                    L3 { en, "chat", denotes [(9034, 7 200)] }         ← homonymie inter-langues : autre clé
                    L9 { phon, "/vɛʁ/", denotes [(ver, 3), (verre, 5), (vert, 4)] }   ← homophones : plusieurs notions
symbols.of_notion : 4711 → [L1, L2]
```

- **Traduire = partager une notion.** Il n'y a pas d'arête `traduit` : deux étiquettes de
  langues différentes qui dénotent le même id *sont* une traduction. Ce partage vient de
  l'ingestion (un lien interlangue, un dictionnaire) ou de la nuit (l'alignement, D49).
- **Le son est une langue** : `phon` (`LangId 4`). Les homophones sont une étiquette
  phonétique à plusieurs `denotes`. Aucun nœud `son` dans `Memory`, aucune colonne
  `aspect` : `closests("cat")` n'est jamais pollué, par construction.
- **D'où vient la forme phonétique** (règles, dictionnaire, modèle graphème → phonème)
  est un détail d'ingestion Cortex (SPEC 2.7.4). takalaya stocke ce qu'on lui donne.

---

## Pas 1 — `symbols.rs` : les langues

- `lang_id(&mut self, name: &str) -> LangId` (crée si inconnue ; garde `< 65 536`) ;
  `lang_id_if_known(name) -> Option<LangId>` ; `lang_name(id) -> &str`.
- `Takalaya::intern_in(lang: &str, text: &str)` ; `accumulate_role_in(lang, s, r, t, n)`
  et `compound_in(lang, …)` : les mêmes que l'étape 2, avec la langue des chaînes.
- `Takalaya::name_in(id, lang) -> Option<&str>` ; `to_text_in(lang)` : les notions
  rendues dans la langue demandée, **`[sans nom en en]`** quand l'étiquette manque
  (SPEC 3.6.6, chaîne de replis : l'étape 10 y met la paraphrase).

**Vert quand :** `t7_01` (`intern_in("en", "cat")` et `intern_in("fr", "chat")` sont deux
notions tant que rien ne les lie ; `denote(L_en, id_fr, 1)` les fait partager ;
`name_in(id_fr, "en") == Some("cat")`), `t7_02` (`(en, "chat")` ≠ `(fr, "chat")`).

---

## Pas 2 — `symbols.rs` : `denote`, `candidates`, et la lecture d'une chaîne

- `denote(label, notion, count)` (écrit à l'étape 2, utilisé ici) ; `undenote` pour la
  scission de la nuit.
- `candidates(lang, text) -> &[(NodeId, Count)]` — trié par compte décroissant ; c'est ce
  que Cortex désambiguïse par le contexte (étape 5, `closests`).
- Un mot **inconnu** : `nearest(lang, text, max_dist = 2) -> Vec<(LabelId, usize)>` —
  Levenshtein de chaînes sur `by_string` de la même langue, restreint aux chaînes de
  longueur `± 2` (un index `by_len: FxHashMap<(LangId, usize), Vec<LabelId>>` posé à
  l'internement). Cours : la distance d'édition se code en 15 lignes (deux lignes de DP).

**Vert quand :** `t7_03` (`(fr, "souris")` dénote deux notions après deux `denote` →
`candidates` les rend dans l'ordre des comptes), `t7_04` (`nearest("fr", "chattes")`
contient `chats` à distance 1, pas `chien`).

---

## Pas 3 — `symbols.rs` : les formes fléchies

```rust
forms: FxHashMap<(LangId, Box<str>), Form>,     // Form { lemma: LabelId, traits: Vec<(TraitId, u8)> }
pub fn add_form(&mut self, lang, text, lemma: LabelId, traits: Vec<(TraitId, u8)>)
pub fn lemma_of(&self, lang, text) -> Option<(LabelId, &[(TraitId, u8)])>
pub fn form_of(&self, lemma: LabelId, traits: &[(TraitId, u8)]) -> Option<&str>   // la génération (3.6.5)
```

Lire `"chats"` : `lemma_of` → `chat` + `[(Number, plural)]` → `candidates`. Écrire `chat`
au pluriel : `form_of`. La morphologie est **par langue et dans `Symbols`** — jamais
dans `Memory` (D33 : les chaînes d'un côté, les ids de l'autre).

**Vert quand :** `t7_05` (`add_form("fr", "chats", chat, [(Number, plural)])` →
`lemma_of` et `form_of` se répondent ; `"court"` peut avoir **deux** lemmes (`courir`,
`court` adjectif) — `forms` garde une entrée par `(lang, chaîne)` avec `Vec<Form>` si tu
préfères : décide en codant, note-le).

---

## Pas 4 — Le son

Rien à coder : `lang_id("phon")`, puis `intern_in("phon", "/vɛʁ/")` et `denote` vers
`ver`, `verre`, `vert`. `sounds_like(notion) -> Vec<&str>` dans la façade = les autres
notions dénotées par les étiquettes `phon` de cette notion.

**Vert quand :** `t7_06` (`sounds_like("ver") == {verre, vert}` ; `closests("cat")` ne
contient aucune notion atteinte seulement par `phon`). **L'étape 7 est finie.**

---

## Fin d'étape

- [ ] `languages` 6/6 · étapes 1–5 vertes · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : ex-D30 (phonétique = calque séparé) rayé — c'est une langue
      de `Symbols` ; SPECS-GLOBALES §5 #9 tranché de même
- [ ] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

L'étape 8 mappe `Symbols` **par langue** (un fichier par `LangId` : charger le japonais
ou non) et fait tourner l'alignement de nuit (D49) qui remplit `denote` entre langues.
L'étape 10 expose `candidates` et `name_in` au pont. Le vocabulaire : *étiquette* = une
chaîne dans une langue, avec la liste des notions qu'elle dénote ; *forme* = une chaîne
fléchie qui pointe vers son lemme avec des traits ; *langue* = un `LangId`, y compris
`phon` et `rust`.

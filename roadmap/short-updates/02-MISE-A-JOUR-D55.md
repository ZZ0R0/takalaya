# Mise à jour D55 — deux tables : ce que tu modifies dans tes fichiers, et où reprendre

> Décision : `SPECS-A-CADRER.md` D55. Le détail, avec exemples et rôle de chaque fonction : roadmap 02 §3.4.1 à 3.4.4.
> **⚠️ La partie `lib.rs` de cette note est remplacée par `02-MISE-A-JOUR-D56.md`** (D56 : `word`, `value`, `value_id` n'existent plus).
>
> **Fait dans ton code (5 octobre)** : tout ce qui précède le §3.4 — le point 1 entier (`symbols.rs`, avec ses 10 tests unitaires,
> verts) et, dans `lib.rs`, le champ `lang`, `new(lang_name)`, `notion` sur `self.lang`, `id_in(self.lang, …)` dans les lectures de
> l'étape 1, `to_text` sur `notions()`. Il te reste le point 2, et le point 3 à partir de `NotInVocabulary`.

## La règle, en une phrase

`Takalaya::new("fr")` crée deux tables dans `Symbols` : la table 0, « vocabulaire » (les 55 réservés et les noms de rôles
comme « agent »), puis la table 1, la langue des textes (« fr »), gardée dans un champ `lang`. Un mot est cherché dans `lang`,
un nom de rôle ou de nature dans le vocabulaire, la valeur des rôles polarité, modalité, temps, aspect, quant, cmp aussi
(et jamais créée).

## Ce que tu modifies

1. **`symbols.rs`**
   - Supprime ton `impl Default for Symbols` ; ajoute `Default` au `#[derive(…)]` de `Symbols`. `new()` ne crée plus « fr ».
   - Supprime `id(text)`.
   - `name(node_id)` : la première étiquette du nœud, toutes tables (`of_notion.get(&node_id)?.first()?`, puis `label_text`).
   - Tests : `fresh()` fait `lang_id_or_create("fr")` avant de rendre ; chaque `symbols.id(x)` devient `symbols.id_in(0, x)` ;
     ajoute `new_creates_no_language` et `name_is_the_first_label_any_language` (code au §3.4.3).
2. **`reserved.rs`** : `use crate::symbols::LangId;`, `VOCABULARY: LangId = 0`, `VOCABULARY_NAME = "vocabulaire"`,
   `takes_vocabulary_value(role_node_id)` (vrai pour POLARITE, MODALITE, TEMPS, ASPECT, QUANT, CMP).
3. **`lib.rs`**
   - `TakalayaError::NotInVocabulary(String)` (« absent du vocabulaire : {0} »).
   - `Takalaya` gagne `lang: LangId`. Pas d'`impl Default`.
   - `new(lang_name: &str)` : `assert_ne!` contre `VOCABULARY_NAME` ; `Symbols::new()` en variable locale ;
     `lang_id_or_create(VOCABULARY_NAME)` (→ 0) puis `lang_id_or_create(lang_name)` (→ 1) ; puis la struct.
   - Les sept fonctions privées : `notion` (= `notion_in(self.lang, …)`), `word`, `role` (= `notion_in(VOCABULARY, …)` ; la
     déclaration `rôle` au pas 4), `vocabulary`, `value`, `value_id`, `name` ; `role_name` passe par `name`.
   - **Ta fonction `role` vide (ligne 68)** : `self.notion_in(VOCABULARY, text)`.
   - Retire `Skeleton` de `use memory::{…}` jusqu'au pas 5.
   - Les fonctions publiques du §3.4.5 : chaque `self.symbols.id(x)` devient `word`, `vocabulary` ou `value_id` selon la place
     du paramètre ; chaque `self.symbols.name(x)` devient `self.name(x)` ; ajoute `vocabulary_id` et `text_lang`.
4. **Tests** : déjà à jour dans `code/tests/` (`Takalaya::new("fr")`, `vocabulary_id` pour les rôles). Rien à faire.

## Où reprendre

Roadmap 02 §3.4.3, puis 3.4.4, puis 3.4.5. Vert quand `cargo test --test takalaya` → 20/20 et `cargo test --lib` passe.
Ensuite le pas 4 : `roles` → 9/9 (T2.8 et T2.9 vérifient D55).

## Vérifier à la main

`new("fr")` puis `accumulate_role("temps", "attribut", "beau", 1)` : `find_id("temps") != Some(13)`, `vocabulary_id("temps") == Some(13)`.
`accumulate_role("x", "polarité", "nn", 1) == Err(NotInVocabulary("nn"))` et `find_id("nn") == None`.

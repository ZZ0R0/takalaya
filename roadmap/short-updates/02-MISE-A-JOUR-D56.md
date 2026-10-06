# Mise à jour D56 — l'API par ids : ce qui a été fait dans ton code, et où reprendre

> Décision : `SPECS-A-CADRER.md` D56. Le détail : roadmap 02 §3.4.4 (résoudre) et §3.4.5 (écrire et lire par ids).
> Cette note **remplace** la partie « lib.rs » de `02-MISE-A-JOUR-D55.md` (les fonctions `word`, `value`, `value_id` n'existent plus).

## La règle, en une phrase

Une chaîne n'entre dans takalaya que par la couche **résoudre** (`intern`, `id`, `role`, `vocabulary_id`) ; tout le reste prend et rend des
**ids**, et le rôle est **toujours un argument** — plus d'`accumulate` qui écrit dans `assoc` sans le dire.

## Ce qui a été fait dans ton `lib.rs` (tout ce qui précède le §3.4.5)

- `notion` → **`intern`**, public (Cortex l'appelle) ; `word` → **`id`**, public ; `vocabulary` → **`vocabulary_id`**, public ; `role` et `name`
  deviennent publics ; `text_lang` ajouté.
- `value` et `value_id` **supprimées** : Cortex résout lui-même la valeur d'un rôle fermé (`vocabulary_id("passé")`). takalaya garde la règle par
  **`check_value(rôle, valeur)`** (privée), que `accumulate`, `replace` et `compound` appellent : une valeur de portée qui n'est pas un mot du vocabulaire
  est refusée par `NotInVocabulary`.
- `notion_in` redevient privée (`fn`, pas `pub fn`).
- Les appels `self.notion(…)` restants sont devenus `self.intern(…)`.

## Où reprendre : le §3.4.5

1. **Supprime** de ton `lib.rs` les versions par chaînes : `accumulate(s, t, n)`, `replace`, `weight`, `pmi`, `links`, `closests`, et tout ce que
   tu as commencé en `*_role`. `accumulate` revient au point 2 avec le rôle en argument : `accumulate(source, rôle, cible, n)`, par ids.
2. **Écris** `accumulate` (la seule écriture du profil, rôle en argument), `replace`, `weight`, `weight_all`, `pmi`, `links`, `links_all`, `closests`, `notion_count`, `global_links_count`, `allocated`,
   `memory`, `sleep`, et la fonction libre `sorted_by_count` — signatures et étapes au §3.4.5.
3. `to_text`, `save`, `load` restent.

Vert quand `cargo test --test takalaya` → 20/20. Les tests passent par `tests/common/profile.rs` (le trait `Profil`, qui joue Cortex pour le
profil) : tu n'as rien à y écrire.

## Vérifier à la main

`new("en")` ; `army = intern("army")`, `build = intern("build")`, `agent = role("agent")`, `patient = role("patient")` ;
`accumulate(army, agent, build, 3)`, `accumulate(army, patient, build, 2)` → `weight(army, agent, build) == Some(3)`, `weight_all(army, build) == Some(5)`,
`links_all(army) == [(build, 5)]`, `pmi(army, ASSOC, build) == None`, `id("agent") == None`.

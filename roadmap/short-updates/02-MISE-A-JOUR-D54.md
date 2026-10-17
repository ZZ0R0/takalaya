# Mise à jour D54 — `memory/` agnostique : ce qui a été fait dans tes fichiers, et où reprendre

> ⚠️ **Dépassée en partie par D58 (17 octobre 2026).** Les constantes de famille citées ici (`PROFIL`, `STRUCTURE`, `NATURE`,
> `DERIVE`, `LAYOUT`) et le champ `projection` n'existent plus : les familles sont rangées dans la base et relues par le code. Ce qui
> change dans ton code : `02-MISE-A-JOUR-D58.md`.

> Décision : `SPECS-A-CADRER.md` D54. La roadmap 02 (pas 2 à 8), 00, 03, 08 sont réécrites. Cette note dit ce qui a changé
> **dans `code/src/`** — je l'ai appliqué moi-même, à ta demande — et ce qu'il te reste à faire. Les deux notes D53 et D53.2 sont
> incluses dedans (marge, `z_alpha`) : elles ne sont plus à appliquer séparément.

## La règle, en une phrase

`memory/` ne connaît aucune famille : pas de constante `PROFIL`, pas de `if family == …`, pas de propriété réservée à une famille.
Une famille est un numéro (`u8`) que l'appelant donne à chaque appel ; les marges et `z_alpha` existent pour toutes ; la disposition
d'un composé (quelle famille porte le squelette, quel rôle est la tête, où la projection écrit) est un `Layout` que la façade fixe
à `Memory::new(LAYOUT)`. Le vocabulaire est dans `src/reserved.rs`, à la racine.

## Ce qui a été fait dans tes fichiers

- **`src/memory/reserved.rs` → `src/reserved.rs`** (déplacé à la racine). Il gagne un en-tête, `LAYOUT`, et les constantes 36 à 55
  (`NON`…`AXE`) que la roadmap ne listait qu'en commentaire : `is_reserved_role` en avait besoin et ne compilait pas.
- **`src/memory/profile.rs` et `src/memory/nature.rs` : supprimés.** Leurs lectures sont dans `reads.rs` avec un paramètre `family` ;
  `declare` / `is` / `members` deviennent `declare` / `has_nature` / `nature_members` dans la façade (`lib.rs`, pas 4).
- **`src/memory/nodes.rs`** : `margin: u64` devient `margins: [u64; FAMILIES]` (une par famille) ; `use super::FAMILIES;`.
- **`src/memory/reads.rs`** (nouveau) : `weight`, `weight_all`, `pmi`, `has`, `links`, `links_all`, `links_typed`, `sources`, `out_count`,
  `global_links_count` — toutes avec la famille en argument. C'est le §3.2.
- **`src/memory/mod.rs`** : réécrit. `Layout`, `FAMILIES = 4`, `MemoryError::BadFamily`, `Memory { nodes, layout, skeletons, collisions,
  total_count, update_count, z_alpha: [f64; 4], live_pmi }`, `new(layout)`, `sparse(layout)`, `layout()`, `link` et `set` qui entretiennent
  `margins[family]` et `z_alpha[family]` pour toute famille, `validate_source_target` (ton nom, avec la famille en plus), `after_write`,
  `z_alpha(family)`, `z_alpha_recount(family)`, `pow_alpha`. Trois choses que tu avais : `out`/`in` faisaient `unwrap` sur un nœud absent
  (une lecture ne panique jamais : `map`) ; `link` écrivait le miroir dans `.out` de la cible au lieu de `.r#in` ; `set_count` calculait
  `total_count` avec `entry` (qui crée). Les modules `columns` et `tests` sont commentés jusqu'à ce que les fichiers existent.
- **`src/memory/pmi.rs`** : `margin(node_id, family)` (une lecture de champ), `update_pmi(source, family, rôle, cible)` (ta forme en trois
  temps, gardée), `global_pmi_update(family)` (le `Vec<Key>` copié d'abord — l'emprunt que tu n'arrivais pas à corriger), et **`closests`
  laissé en `todo!()` : c'est là que tu reprends.** `recompute_margin` a disparu : `link` entretient les marges, il n'y a plus rien à recalculer.
- **`src/lib.rs`** : `pub mod reserved;` + `pub use reserved::*;` ; `Takalaya::new()` construit `Memory::new(LAYOUT)` (plus de `Default` dérivé).
  Le reste de `lib.rs` est à toi (pas 3.4) : ses appels sont encore ceux de l'étape 1, c'est normal, c'est le pas suivant.
- **`src/memory/adj.rs`** : rien. **`compound.rs`** : vide chez toi, c'est le pas 5 ; la roadmap est à jour (`self.layout`).

`cargo build` : `memory/` compile ; les erreurs restantes sont toutes dans `lib.rs` (le pas 3.4) et le `todo!()` de `closests`.

## Où reprendre

1. **`pmi.rs`, `closests`** — roadmap 02 §3.3, la dernière puce. Elle prend `families: &[u8]` : tu parcours `s_node.out.family(family)` pour
   chaque famille demandée, puis la tranche entrante de même clé de chaque cible. Aucune constante.
2. **`memory/tests.rs`** — crée-le, décommente `#[cfg(test)] mod tests;` dans `mod.rs`. Les tests définissent leurs propres numéros
   (`const PROFIL: u8 = 1;`, `const LAYOUT: Layout = …`) : la référence `cours/reference/memory/tests.rs.txt` en a huit, dont
   `margins_and_z_alpha_follow_every_family`.
3. **`lib.rs`, §3.4** — chaque appel à `Memory` écrit `PROFIL` : `self.memory.link(source_node_id, PROFIL, role_node_id, target_node_id, count)`,
   `self.memory.weight(…, PROFIL, …)`, `links(…, PROFIL, …)`, `links_all(…, PROFIL)`, `global_links_count(PROFIL)`, `closests(id, &[PROFIL])`,
   `global_pmi_update(PROFIL)`. Puis le pas 4 (les natures dans la façade), 5, 6…

## Vérifier

Sur une base où les nœuds 31 à 35 existent : `link(35, 1, 31, 34, 1)`, `link(35, 1, 32, 34, 2)` → `margin(35, 1) == 3`, `margin(34, 1) == 3`,
`margin(31, 1) == 0` ; `set(35, 1, 31, 34, 5)` → `margin(35, 1) == 7` ; `link(35, 2, 4, 22, 1)` → `margin(35, 2) == 1`, `margin(35, 1)` inchangée ;
pour chaque famille f, `(z_alpha(f) − z_alpha_recount(f)).abs() < 1e-9` ; `set(35, 9, 31, 34, 1) == Err(BadFamily)`.

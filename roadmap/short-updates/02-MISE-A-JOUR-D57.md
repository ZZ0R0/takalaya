# Mise à jour D57 — la famille statistique déclarée, le miroir sans PMI : ce qui a été fait dans ton code, et où reprendre

> ⚠️ **Dépassée en partie par D58 (17 octobre 2026).** Les constantes de famille citées ici (`PROFIL`, `STRUCTURE`, `NATURE`,
> `DERIVE`, `LAYOUT`) et le champ `projection` n'existent plus : les familles sont rangées dans la base et relues par le code. Ce qui
> change dans ton code : `02-MISE-A-JOUR-D58.md`.

> Décision : `SPECS-A-CADRER.md` D57 (15 octobre 2026). Le détail : roadmap 02 pas 2 (§2.1 à §2.4) et pas 3 (§3.1 à §3.3), §3.4.4 (`sleep`,
> `pmi`, `closests`) ; roadmaps 05, 08, 10 ; `REALISATION-FINALE.md` §1.2.

## La règle, en deux phrases

**1.** Le `Layout` — la disposition que la façade donne à `Memory::new` — déclare une quatrième chose, `stats`, la famille statistique.
`memory/` tient UNE marge par nœud (`Node.margin: u64`) et UN `z_alpha` (`Memory.z_alpha: f64`), entretenus par `link` et `set` seulement
quand la famille écrite est `self.layout.stats`. C'est une comparaison avec un champ lu dans la base, pas avec une constante : `grep PROFIL
src/memory` rend toujours zéro ligne (D54 tient). Les fonctions statistiques n'ont plus de paramètre famille : `margin(node)`, `pmi(s, rôle, c)`,
`update_pmi(s, rôle, c)`, `global_pmi_update()`, `z_alpha()`, `z_alpha_recount()`, `closests(s)`.

**2.** `Adj` devient `Adj<V>`, générique sur sa valeur. La table sortante d'un nœud est une `Adj<Edge>` (compte + PMI, 16 octets l'entrée) ;
sa table entrante, le miroir, une `Adj<Count>` (le compte seul, 12 octets) : personne ne lisait le PMI d'un miroir.

## Ce qui a été fait dans ton code

- **`src/memory/adj.rs`** : `pub enum Adj<V> { Small(Vec<(Key, V)>), Large(BTreeMap<Key, V>) }`, `impl<V> Default for Adj<V>`,
  `impl<V: Copy + Default> Adj<V>` ; dans chaque méthode, `Edge` est devenu `V` (`get` rend `Option<&V>`, `entry` crée `V::default()`…).
  Rien d'autre n'a changé : ton `entry` en trois temps, tes `partition_point`, ton `freeze` sont les mêmes.
- **`src/memory/nodes.rs`** : `out: Adj<Edge>`, `r#in: Adj<Count>`, `margin: u64` (à la place de `margins: [u64; FAMILIES]`) ; `use super::adj::{Adj, Edge};
  use crate::{Count, NodeId};`.
- **`src/memory/mod.rs`** : `FAMILIES` et `MemoryError::BadFamily` retirés ; `Layout { structure, kind, projection, stats }` (défaut `stats: 1`) ;
  `z_alpha: f64` ; `out` rend `Option<&Adj<Edge>>`, `r#in` rend `Option<&Adj<Count>>` ; dans `link` et `set`, le miroir s'écrit
  `*….r#in.entry(key) += delta` / `= count` (un `Count`, pas un `Edge`), puis `if family == self.layout.stats { marges ; after_stats_write }` ;
  `validate_source_target(source, rôle, cible)` sans famille ; `after_write` devient `after_stats_write(source, rôle, cible, m_source_old,
  m_target_old)` et construit la clé avec `self.layout.stats` ; `z_alpha()` et `z_alpha_recount()` sans argument.
- **`src/memory/pmi.rs`** : `margin(node_id)` ; `update_pmi(source, rôle, cible)` construit `Key::new(self.layout.stats, rôle, cible)` et lit
  `self.z_alpha` ; `global_pmi_update()` parcourt `out.family(self.layout.stats)` ; `closests(source)` lit `self.layout.stats` et, dans la tranche
  entrante, des `(inbound_key, &inbound_count)` — un compte, pas un `Edge`.
- **`src/memory/reads.rs`** : `pmi(source, rôle, cible)` : la clé est construite avec `self.layout.stats`.
- **`src/reserved.rs`** : `LAYOUT = Layout { …, stats: PROFIL }`, et le tableau du SENS du compte par famille en commentaire (STRUCTURE :
  occurrences du composé sur la tête, 1 sur une partie ; PROFIL : occurrences ; NATURE : 1 ; DERIVE : millièmes de confiance).
- **`src/lib.rs`** : la seule ligne du §3.4.5 que tu avais déjà écrite et que D57 touche : `sleep` appelle `self.memory.global_pmi_update()`
  sans argument. Le reste de `lib.rs` n'a pas bougé.

`cargo build` : `memory/` et `reserved.rs` compilent ; les 7 erreurs restantes sont toutes dans `lib.rs`, dans les fonctions de l'étape 1
(`weight`, `pmi`, `links`, `closests`, `global_links_count`, `to_text`) — ce sont celles que le §3.4.5 te fait remplacer.

## Où reprendre : le §3.4.5, exactement là où tu t'étais arrêté

Rien de nouveau à faire pour D57. Les blocs à copier du §3.4.5 sont déjà à jour : `pmi` appelle `self.memory.pmi(source_node_id, role_node_id,
target_node_id)` et `closests` appelle `self.memory.closests(source_node_id)`, sans `PROFIL`.

Quand tu écriras `memory/tests.rs` (le « Vert quand » du §3.3), le test des marges s'appelle `margin_and_z_alpha_follow_the_stats_family_only` :
une arête NATURE ne bouge ni `margin` ni `z_alpha`.

## Chiffres (référence, même machine, même session)

Par nœud avec 20 arêtes sortantes dont 10 de profil, et 20 miroirs : 672 → 568 octets ; à 10⁸ nœuds : 67 → 57 Go. T2.19 : 388 ms → 360 ms pour
100 000 événements (identique au bruit près). 126 tests + 9 perfs + pont Python verts, clippy 0.

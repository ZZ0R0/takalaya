# Implémentation de référence (l'assistant) — étapes 2 à 10, vérifiée le 5 septembre 2026 ; découpée en modules, `Symbols::bind`, **une `Language` par langue** et **la convention de nommage de `memory.rs`** (`source_node_id`, `role_node_id`, `target_node_id`, `edge_sv`, `w_cv`, `m_source`…) le 6 — redéroulée de 02 à 10 ; **D54 le 23** (memory/ agnostique, `Layout`, marges et `z_alpha` par famille) ; **D55 le 5 octobre** (deux tables : le vocabulaire en table 0, la langue des textes fixée par `new`) ; **D56 le 5 octobre** (l'API par ids : résoudre, puis écrire et lire par ids ; les tests jouent Cortex par `tests/common`) ; **D57 le 15 octobre** (`Layout.stats` : une seule marge, un seul `z_alpha`, sur la famille déclarée ; `Adj<V>` : le miroir entrant ne porte que le compte) ; **D58 le 17 octobre** (les familles appartiennent à la base : `Families` dans le `Layout`, choisies par le remplisseur à la création, relues par tout le code ; aucune constante de famille ; les familles libres de l'étape 10) : 129 tests + 9 perfs + pont Python 4/4 verts, `cargo clippy` sans avertissement

Copies **textuelles** (`.rs.txt`, non compilées ici) de l'implémentation qui a validé les
tests de chaque étape, dans une copie du crate. Elles servent à vérifier une roadmap ou
un test, **pas à être copiées** : l'utilisateur code lui-même (CLAUDE.md).

| fichier | étapes | tests validés |
|---|---|---|
| `ids.rs.txt`, `symbols.rs.txt` (`Language`, `Symbols`, `bind`, `denote`) | 2, 7 | 8 unitaires ; `languages` 6/6 |
| `reserved.rs.txt` (le vocabulaire de la façade, D54 : les 55 réservés, aucune famille, D58) ; `memory/` (`mod`, `adj`, `nodes`, `reads`, `pmi`, `compound`, `columns`, `tests`) — agnostique, `Families` et `Layout` | 2, 3, 4, 10 | 8 unitaires ; `takalaya` 20/20 + 4 perfs ; `roles` 10/10 ; `compounds` 12/12 + T2.19 ; `compounds` 11/11 + T2.19 ; `reification` 7/7 ; `scope` 14/14 ; `pmi` 2/2 + T10.9 |
| `lib.rs.txt` | la façade, le tampon d'unification (`notion_in`) | — |
| `walk.rs.txt` | 5 | `walk` 15/15 + T5.7 |
| `layer.rs.txt`, `night.rs.txt`, `archive.rs.txt` | 8 | `layers` 11/11 + T8.7 ; `night` 4/4 + T8.19 ; `archived` 2/2 |
| `export.rs.txt` | 9 | `export` 5/5 (déterminisme entre processus vérifié) |
| `lib.rs.txt` (les familles libres, D58) | 10 | `families` 3/3 (T10.10–T10.12) |
| `python.rs.txt` + `Cargo.toml.txt` | 10 | `tests/python/test_takalaya.py` T10.1–T10.3 et T10.10 |

Mesures (release, un seul thread sauf la nuit) : ingestion 100 000 événements 0,21 s ;
`matching` 350 µs ; `step` 20 µs ; pli à 3 étages 2,6× la lecture simple ; nuit complète
sur 100 000 événements 2,2 s (16 cœurs) ; ouverture archivée < 1 ms ; PMI vivant :
400 000 liens en 0,46 s.

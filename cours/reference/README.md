# Implémentation de référence (l'assistant) — étapes 2 à 10, vérifiée le 5 septembre 2026

Copies **textuelles** (`.rs.txt`, non compilées ici) de l'implémentation qui a validé les
tests de chaque étape, dans une copie du crate. Elles servent à vérifier une roadmap ou
un test, **pas à être copiées** : l'utilisateur code lui-même (CLAUDE.md).

| fichier | étapes | tests validés |
|---|---|---|
| `etape-symbols.rs.txt` | 2, 7 | 8 unitaires ; `languages` 6/6 |
| `etape-memory.rs.txt` | 2, 3, 4, 10 | 6 unitaires ; `takalaya` 20/20 + 4 perfs ; `roles` 7/7 ; `compounds` 11/11 + T2.19 ; `reification` 7/7 ; `scope` 13/13 ; `pmi` 2/2 + T10.9 |
| `etape-walk.rs.txt` | 5 | `walk` 15/15 + T5.7 |
| `etape-layer.rs.txt`, `etape-night.rs.txt`, `etape-store.rs.txt` | 8 | `layers` 11/11 + T8.7 ; `night` 4/4 + T8.19 ; `archived` 2/2 |
| `etape-export.rs.txt` | 9 | `export` 5/5 (déterminisme entre processus vérifié) |
| `etape-python.rs.txt` + `Cargo.toml.txt` | 10 | `tests/python/test_takalaya.py` T10.1–T10.3 |

Mesures (release, un seul thread sauf la nuit) : ingestion 100 000 événements 0,21 s ;
`matching` 350 µs ; `step` 20 µs ; pli à 3 étages 2,6× la lecture simple ; nuit complète
sur 100 000 événements 2,2 s (16 cœurs) ; ouverture archivée < 1 ms ; PMI vivant :
400 000 liens en 0,46 s.

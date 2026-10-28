# Étape 12 — Le plan 1 d'optimisation (28 octobre 2026)

Source : `../../docs/PLAN-REFLEXION.md` §4 et l'audit `../../docs/recherche/audit-optimisation.md`. Les décisions : D92 et suivantes
(`SPECS-A-CADRER.md` partie 15). Le rapport complet, avec toutes les mesures : `../../docs/rapports-agents/2026-10-28-plan1-optimisation-takalaya.md`.

## La règle de mesure

1. **Une base à moyeux**, pas les bases synthétiques uniformes des étapes 1 à 10 (20 liens par notion, aucun moyeu : elles ne voyaient
   aucun des défauts de l'audit). `code/tests/moyeux.rs` la génère, déterministe, à la forme de la canonique de Cortex : un verbe
   `direct` à 9 % des événements, un lieu `united states` à ~15 000 événements, un rôle rare `origine` (1 arête derrière 152 727 dans la
   table entrante de `direct`), 20 jumeaux que la nuit doit trouver comme alias. `TAKALAYA_MOYEUX_EVENTS` (600 000 par défaut).
2. **En alternance** : le binaire d'avant (le commit de départ, compilé dans un second arbre `git worktree add --detach … <commit>` avec
   les MÊMES fichiers de test) et celui d'après, lancés A, B, A, B ; la charge (`uptime`) notée à chaque passage.
3. **L'identité** : MOY.2 (deux constructions, un rechargement resauvé : trois fichiers identiques) ; MOY.4 (l'empreinte des lectures de
   3 003 nœuds, égale entre la base chargée et l'archive, et entre avant et après) ; MOY.3 (l'empreinte de toutes les arêtes, comptes,
   PMI et motifs après la nuit, égale entre avant et après).
4. **La nuit sous garde de mémoire** : `systemd-run --user --scope -p MemoryMax=20G -p MemorySwapMax=0 <binaire> moyeux_nuit --ignored
   --nocapture` (l'audit a vu 48 Go sur la canonique).
5. **`TMPDIR` à soi** : T9.4 compare avec une référence écrite dans `$TMPDIR/takalaya_t9_04/` par le premier processus qui le lance ; deux
   versions de takalaya testées sur la même machine s'y marchent dessus.

```
cargo test --release --test moyeux -- --ignored --nocapture --test-threads=1      # MOY.1, MOY.2, MOY.4 (+ MOY.3 si la mémoire le permet)
```

## Les pas

- [x] **Pas 1 — les tests de performance sur une base à moyeux** (MOY.1 à MOY.4). Avant tout changement, ils montrent : tranche
      `origine` 0,2 µs chargée contre 1,1 ms en archive ; la table entrante de `direct` 0,77 ms sur la base contre 61 ms à travers une
      vue ; la nuit à 600 000 événements au-delà de 20 Go (puis de 36 Go).
- [x] **Pas 2 — le gel des tables à la sauvegarde (D92)** : `#[rkyv(with = Frozen)]` sur `out` et `in`. Tranche `origine` en archive
      1,0 à 2,4 ms → 0,11 à 0,15 µs ; fichier −14 % ; `load` ÷ 2 ; T1.21 relecture 0,50 → 0,21 s ; MOY.4 égal.
- [x] **Pas 3 — la nuit aux k meilleurs (D93) et sans copie (D94)** : à 200 000 événements, `night()` 15,0 à 17,4 s → 7,9 s, pic 7,6 →
      0,84 Go ; à 600 000, 44 s et 2,38 Go (avant : tuée) ; T8.19 2,1 à 2,6 → 1,4 à 1,5 s ; T8.24 et MOY.3 égaux.
- [x] **Pas 4 — `closests_top(k)`, `sources_all_top(limite)` (D95)** : `closests` d'une notion riche 22 ms → 7 à 8 ms pour 5 ;
      `sources_all(direct)` 4,7 ms → 0,9 ms pour 200 ; T8.25 et le test Python : le début exact des listes entières.
- [x] **Pas 5 — le pli par plage et fusion de deux suites triées (D96)** : à travers une vue, tranche `origine` 41 ms → 0,15 µs ;
      `occurrences(direct, kind)` 43 ms → 0,3 ms ; table entrante de `direct` 44 ms → 0,9 ms ; T8.26 : égal à l'ancien pli.
- [x] **Pas 6 — les profils (D97)** : la LTO et `target-cpu=native` dans le bruit de la machine partagée ; `release` laissé rapide,
      `[profile.dist]` (LTO, une unité de code) pour le module installé : `cargo build --profile dist --features python`.
- [x] **Pas 7 — `save` dans le fichier, `load` sans copie (D98) ; le GIL relâché (D99)** : pic de `save` +232 → +25 Mo, octets
      identiques (`cmp`) ; pic de `load` +666 → +462 Mo ; un fil Python avance pendant `save` / `load` (4–19 % → 72–104 %).
      `closests(k)` au pont : D95. Les lectures par lots : voir le pas 8.
- [x] **Pas 8 — les trouvailles mesurées** : `occurrence_in` vérifie une fois (D100, −5 à −12 %) ; `event_batch` et
      `accumulate_batch` au pont (D101, −13 à −32 % sur l'appel, bases identiques) ; `matching` ne liste que la contrainte la plus petite
      (D102 : 2,5 → 0,28 ms sur un moyeu, archive 3,1 → 0,09 ms ; la nuit 7,9 → 6,6 s).

- [x] **Pas 9 — l'allocateur (D103)** : features `jemalloc` / `mimalloc` ; mêmes octets ; par le module Python, `load` −23 % ;
      proposé : `cargo build --profile dist --features python,jemalloc` pour le module installé (mimalloc : deux fois la mémoire).

- [x] **Pas 10 — l'écriture (D124, D127 à D129, 28 octobre ; D130 essayé et retiré)** : le flux réel de l'écrivain de Cortex (4 136 058
      appels pendant l'ingestion de `2wiki-contextes`) rejoué en Rust sans Python, base identique (`cmp`). Les tranches sans allocation
      (D124 : 6 des 11,1 M allocations en moins) ; l'ordre d'une clé en une comparaison de 128 bits (D127) ; les grandes tables (plus de
      512 entrées) en morceaux triés, les autres en un seul tableau (D128). Ensemble : le rejeu 3,02 → 2,53 s (médianes, charge 8),
      `event` 3,1–3,3 → 2,5–2,7 µs, `accumulate` 0,58–0,63 → 0,48–0,54 µs ; la pointe de mémoire 672 → 612 Mo. `write_batch`, l'écriture
      par lots nommés (D129) : un document ou mille en un appel, mots neufs compris, mêmes octets que un à un ; l'écrivain principal de
      Cortex 7,0 → 5,4 s si les ouvriers construisent les lots. Tests T12.1 à T12.3, `test_ecriture_par_lots_nommes`. Le rapport :
      `../../docs/rapports-agents/2026-10-28-plan1-takalaya-ecriture.md`.
- [x] **Pas 11 — MOY.2, le déterminisme du fichier (D132, 28 octobre)** : MOY.2 échouait depuis `b27fd17` au moins (« chargé puis resauvé :
      un autre fichier »). La cause : rkyv écrit une table de hachage dans son ordre d'itération, qui dépend de l'histoire de la table
      (construite ou rechargée). Chaque table de hachage sauvée s'écrit désormais triée par (empreinte, clé) (`src/sorted.rs`) ; le format
      ne change pas. MOY.2 vert ; T12.4 (une base qui remplit chaque table) et T12.5 (un fichier réel, ignoré) ; `save` +10 à +15 %.
- [x] **Pas 12 — `save` après D132 (D136, 28 octobre)** : un fil écrit le fichier par tampons de 4 Mio (`src/file_writer.rs`) ; les
      grandes tables de hachage se trient par seaux, sur un fil, et d'avance, dans un second fil, dans l'ordre où rkyv les écrit
      (`sorted::Plan`) ; mêmes octets que D132. Machine calme : la vitesse d'avant D132 (2wiki-contextes 360–365 ms contre 355–365,
      D132 445–459) ; 2wiki-tout 2,12–2,33 s (avant 2,05–2,71, D132 2,51–2,69) ; pic de `save` +211 Mo sur 2wiki-tout (D132 +66). Tests
      FW.1, FW.2, SO.1, MOY.5.

## Ce qui reste

- `save` à charge 20 : une base rechargée 10 à 20 % plus lente qu'avant D132 (D136, les deux fils partagent la machine) ; le pic de
  mémoire de `save` +211 Mo sur 2wiki-tout. Ni l'un ni l'autre ne sont réglés.

- Le choix de l'allocateur du module installé (D103, proposé : jemalloc).
- `export_snapshot` passe encore par `to_bytes` (tout en mémoire avant l'écriture) ; à faire comme `save` si une copie de Wikipédia est
  demandée.
- La nuit, à 200 000 événements (6,6 s) : la construction du calque des similaires (3,58 M `link` dans une mémoire creuse, un fil, ~2 s)
  et son versement ; reste quadratique dans les moyeux (1,08 × 10⁹ visites), mais en mémoire bornée.
- Le pli : `Fold::matching` lit encore toutes les listes (la forme d'avant D102) ; `Fold::closests` hache ses candidats.
- Mesurer sur la canonique réelle une fois la bascule faite (`2wiki-contextes` reconstruite en V3) : MOY.1 à MOY.4 sur une base générée
  ne remplacent pas cette mesure.

- L'écrivain de Cortex sur `write_batch` (D129) : les ouvriers construisent les lots (les mots par leur nom, les dates par
  `("cache", texte, ("quantity", …))`), l'écrivain principal appelle `write_batch` par tâche ; à faire dans `poc/` (pas fait ici).

## Ce que ça change pour Cortex

D92 change le format des tables : toute base V3 écrite avant est à refaire. La bascule V3 de Cortex (PLAN-REFLEXION §4.3) n'est pas faite :
les bases à reconstruire sont celles de la bascule elle-même (`2wiki-contextes`, `2wiki-tout`) et les bases du code Python
(`poc/data/code_python/v3/`, 4,8 s). À la bascule : `closests(n)[:5]` → `closests(n, 5)`, `sources_all(n)[:200]` → `sources_all(n, 200)`
(D95) ; l'écrivain de l'ingestion en `event_batch` / `accumulate_batch` (D101) ; les programmes qui lisent en `Archive.open` (le gel D92
rend les tranches de l'archive aussi rapides que la base chargée) ; le module en `--profile dist` (D97), avec l'allocateur choisi (D103).

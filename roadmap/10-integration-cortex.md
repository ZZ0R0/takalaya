# ÉTAPE 10 — L'intégration à Cortex

**Objectif :** takalaya remplace le stockage actuel de Cortex ; l'ingestion écrit dedans,
le raisonneur lit dedans.

**Exercice de l'étape :** rejouer les quatre démonstrations de
`penser.py` sur takalaya — lire une notion, modifier et voir la sortie changer, afficher un
chemin de raisonnement, comparer les formes d'intelligence — enrichies des rôles et de la
portée.

## B10.1 — Le pont PyO3

**Ce que c'est :** exposer l'API Rust à Python (cours `08-interconnexion-pyo3`,
`libraries/00`+`04`). Une classe Python `Takalaya` qui appelle le Rust.

**Dépend de :** tout ce qui précède, stable et vert en Rust.

**Validation :** depuis Python, ingérer, lire, éditer, parcourir — les mêmes résultats
qu'en Rust pur.

**Piège (rappel de B8/PLAN-CONSTRUCTION) :** ne câble PyO3 **qu'à la fin** d'une étape,
jamais pendant. Débugger à travers la frontière Python/Rust est pénible ; en Rust pur,
simple.

**Specs & cours :** cours `08-interconnexion-pyo3`, `libraries/00-pyo3`.

## B10.2 — La bascule du stockage Cortex

**Ce que c'est :** brancher l'ingestion (`ingerer.py`) et le raisonneur (`penser.py`) sur
takalaya au lieu du stockage actuel.

**Validation (l'exercice de l'étape 7) :** les quatre démonstrations passent, enrichies des
rôles et de la portée que l'ancien stockage n'avait pas.

**Specs & cours :** SPEC-ARCHITECTURE partie 3.5 (ce que le raisonneur attend) ;
SPECS-GLOBALES §4.

---


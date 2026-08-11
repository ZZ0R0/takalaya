# ÉTAPE 7 — Les calques d'aspect

**Objectif :** porter, en parallèle du sens, d'autres décompositions de la même entrée —
le son d'abord (SPEC-ARCHITECTURE 2.7, 2.8.5). Même machinerie, une étiquette d'aspect en
plus.

## B7.1 — L'étiquette d'aspect

**Ce que c'est :** une étiquette `aspect` sur les nœuds/liens — `sens` (défaut), `son`,
plus tard `quantité` (SPEC-ARCHITECTURE 2.8.5).

**Pourquoi :** séparer les décompositions parallèles pour que le raisonnement de sens ne
soit pas pollué par le son, tout en partageant le même graphe.

**Dépend de :** B6.1 (encore une étiquette, comme hauteur et portée).

**Ce qu'elle stocke :** une colonne `aspect` (`u8`). Orthogonale à la hauteur : un nœud a
(hauteur, aspect).

**Validation :** filtrer par aspect → ne remonter que le calque demandé ; le défaut `sens`
n'a pas besoin d'être stocké explicitement (comme les colonnes creuses).

**Piège :** aspect et hauteur sont **orthogonaux** (2.8.5) — ne les empile pas dans un seul
champ ; ce sont deux axes indépendants.

**Specs & cours :** SPEC-ARCHITECTURE 2.8.5 ; SPECS-GLOBALES §2.6.

## B7.2 — La décomposition phonétique

**Ce que c'est :** stocker, en parallèle du chemin de sens, la **décomposition sonore**
d'une phrase (SPEC-ARCHITECTURE 2.7) : lier le vocabulaire par le son, garder l'accord/
l'orthographe que le sens jette.

**Pourquoi :** l'accord grammatical est un fait de surface, perdu par le chemin de sens
(indépendant de la langue). Le calque phonétique le retient, et lie `night`/`knight`.

**Dépend de :** B7.1.

**Ce qu'elle stocke :** des nœuds/liens d'aspect `son`. `⬜` **À trancher (SPECS-GLOBALES
§5 #9)** : calque d'aspect **séparé**, ou **fusionné** avec les traits de surface (B4.2,
famille H) — les deux touchent à la surface.

**Ce qu'elle expose :** « quelles notions sonnent comme X » (voisinage dans le calque son).

**Validation :** `ver`, `verre`, `vert` (formes sonores proches) remontent comme voisins
phonétiques ; l'accord d'une phrase pluriel est retrouvable via ce calque.

**Piège :** d'où vient la forme phonétique (règles / dictionnaire / graphème→phonème) est
un détail **d'ingestion Cortex** (2.7.4), pas takalaya. takalaya stocke ce qu'on lui donne.

**Specs & cours :** SPEC-ARCHITECTURE 2.7, 2.8.5 ; SPECS-GLOBALES §2.6, §5 #9.

---


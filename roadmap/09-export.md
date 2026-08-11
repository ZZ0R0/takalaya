# ÉTAPE 9 — L'export (pour le visualiseur)

**Objectif :** sortir un sous-graphe lisible par un visualiseur (SPEC-ARCHITECTURE 8.2,
reporté). Le visualiseur lui-même est un **outil séparé**, pas takalaya.

## B9.1 — Le voisinage à k sauts

**Ce que c'est :** `voisinage(nœud, k, portée)` → le sous-graphe à k sauts (BFS borné),
avec nœuds + arêtes + poids + rôles + portée + hauteur.

**Pourquoi :** auditer/éditer le savoir en naviguant autour d'une notion. On ne dispose
jamais des millions de nœuds — toujours un voisinage.

**Dépend de :** B5 (parcours borné).

**Validation :** `voisinage(guitar, 2)` → un sous-graphe fini, sérialisable, contenant les
poids et rôles.

**Piège :** borne **stricte** (k et un plafond de nœuds) — sinon un nœud très connecté fait
exploser l'export.

**Specs & cours :** SPEC-ARCHITECTURE 8.2 ; SPECS-GLOBALES §4.4.

## B9.2 — L'export d'un chemin/trace

**Ce que c'est :** `export_chemin(chemin)` → une trace de raisonnement avec l'**ordre de
parcours marqué** (nœud n°1, 2, 3…).

**Pourquoi :** visualiser un raisonnement = lire la trace (3.5.6.2). L'ordre est
l'information clé, contrairement à un graphe statique.

**Dépend de :** B5.3.

**Validation :** exporter un chemin parcouru → le visualiseur peut afficher les nœuds dans
l'ordre du raisonnement.

**Piège :** format d'export = JSON (nœuds+arêtes+poids+rôles+portée+ordre), pas du markdown
Obsidian (qui perd poids/rôles/ordre) — décision de cadrage. Le visualiseur est séparé.

**Specs & cours :** SPEC-ARCHITECTURE 3.5.6.2, 8.2.

---


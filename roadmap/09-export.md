# ÉTAPE 9 — L'export (pour le visualiseur)

**Objectif :** sortir un sous-graphe lisible par un visualiseur externe
(SPEC-ARCHITECTURE 8.2). Le visualiseur est un **outil séparé**, pas takalaya.

**Prérequis :** étape 5 (parcours borné).

**Format :** JSON, écrit à la main (pas de serde : `format!` suffit pour deux listes) —
`{"nodes": [{"id", "name", "aspect", "scope"}], "edges": [{"source", "role", "target",
"weight", "scope", "quantity"?}]}`.

---

## B9.1 — Le voisinage à k sauts

**Ce que ça change dans le code** (`src/export.rs`) : l'export parle en **noms** — il
prend la façade : `neighborhood(t: &Takalaya, notion: &str, k, max_nodes) -> Subgraph`
— BFS borné par `k` **et** par `max_nodes` (arrêt strict, sinon un nœud très connecté
fait exploser l'export) ; `to_json(&Subgraph) -> String`.

**Validation — `tests/export.rs` :**
- **T9.1** `neighborhood("guitar", 2, 500)` sur le graphe de perf : ≤ 500 nœuds, chaque arête relie deux nœuds présents, le JSON est parsable (vérifier avec un mini-parseur de test ou compter les accolades).
- **T9.2** `k = 0` → le seul nœud de départ, aucune arête.

---

## B9.2 — L'export d'une trace

**Ce que ça change dans le code.** `trace_to_json(m, frontier, node) -> String` (la
`trace_roles` de B5.2) avec l'**ordre** marqué (`"order": n` sur chaque nœud), le
**motif** et le **score** du chemin — c'est le raisonnement, pas un sous-graphe.

**Validation :**
- **T9.3** le déroulé lynx (T5.6) → `lynx` order 1, `cat` 2, `hunt#7` 3, `"motif": ["≈","agent"]`, `"score"` présent.

**Piège.** Pas de markdown Obsidian (il perd poids, rôles, ordre).

---

## Fin d'étape

- [ ] tests verts ; commit + push.

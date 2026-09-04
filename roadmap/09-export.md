# ÉTAPE 9 — L'export (le visualiseur, le diff)

> **Restructurée le 4 septembre 2026.** Le visualiseur est un outil **séparé** ; takalaya
> lui donne du JSON. S'y ajoute l'export **canonique** (la `Snapshot` plate de l'ancienne
> D18), devenu un format de diff — D18 bis A.

**Objectif :** sortir un sous-graphe et une trace lisibles par un outil externe ; sortir
une forme **déterministe** de la base pour la comparer d'une nuit à l'autre. La thèse en
miniature : *deux `export_snapshot` de la même base sont identiques octet à octet ; deux
bases différentes ont un diff lisible.*

**Le contrat, c'est les tests** : `code/tests/export.rs` (T9.1–T9.5).
**Prérequis :** étape 5 (`trace_roles`).

---

## L'architecture — trois sorties, aucune entrée

```
Takalaya ──► export.rs ──► neighborhood(notion, k, max) → JSON  { nodes, edges }
                       ──► trace_to_json(frontier, node)  → JSON  { steps ordonnés, motif, score }
                       ──► export_snapshot(path)          → Snapshot plate triée (rkyv) — déterministe
```

Le JSON est écrit à la main (`format!`, pas de serde : deux listes). L'export parle en
**noms** (il prend la façade) ; un composé est rendu par son squelette (`render`).

---

## Pas 1 — `export.rs` : le voisinage à k sauts

`neighborhood(t: &Takalaya, notion: &str, k: usize, max_nodes: usize) -> Subgraph` —
BFS sur le profil, borné par `k` **et** par `max_nodes` (arrêt strict : un hub ferait
exploser l'export) ; `to_json(&Subgraph) -> String` avec
`{"nodes": [{"id", "name", "kind"?}], "edges": [{"source", "role", "target", "count", "pmi"?}]}`.

**Vert quand :** `t9_01` (`neighborhood("guitar", 2, 500)` sur la base de perf : ≤ 500
nœuds, chaque arête relie deux nœuds présents, accolades équilibrées), `t9_02`
(`k = 0` → le seul nœud, aucune arête).

---

## Pas 2 — `export.rs` : la trace

`trace_to_json(t, frontier, node) -> String` : la `trace_roles` de l'étape 5 avec
`"order": n` sur chaque pas, le `"motif"` et le `"score"`. C'est le raisonnement, pas un
sous-graphe.

**Vert quand :** `t9_03` (le déroulé lynx : `lynx` order 1, `cat` 2, `hunt{…}` 3,
`"motif": ["≈","agent"]`, `"score"` présent). **Piège :** pas de markdown Obsidian — il
perd poids, rôles, ordre.

---

## Pas 3 — `export.rs` : la `Snapshot` canonique, déterministe

```rust
#[derive(Archive, Serialize, Deserialize)]
struct Snapshot { langs: Vec<String>, labels: Vec<(u16, String, Vec<(u32, u32)>)>,
                  heads: Vec<(u32, u32)>, parts: Vec<(u32, u32, u32)>,       // (composé, rôle, partie)
                  profile: Vec<(u32, u32, u32, u32)> }                        // (source, rôle, cible, compte)
```

Tout **trié** (ids croissants, parties par `(rôle, id)`), sans `pmi`, sans `confidence`,
sans `occurrences` (dérivées). `export_snapshot(path)` ; `import_snapshot(path)` rejoue
par `intern`/`compound`/`accumulate_role` — les couches revalident. Le fichier de
travail reste `save` (D18 bis A) ; la `Snapshot` sert au **diff** et à l'archivage.

**Vert quand :** `t9_04` (deux `export_snapshot` de la même base, **dans deux processus**,
sont identiques octet à octet — le banc `cours/libraries/rkyv-bench` l'a montré),
`t9_05` (`import_snapshot(export_snapshot(base))` ≡ `base` sur 1 000 lectures).
**L'étape 9 est finie.**

---

## Fin d'étape

- [ ] `export` 5/5 · étapes précédentes vertes · **commit + push, deux dépôts.**

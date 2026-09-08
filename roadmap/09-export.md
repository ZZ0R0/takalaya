# ÉTAPE 9 — L'export (le visualiseur, le diff)

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`cours/reference/
> export.rs.txt`, `code/tests/export.rs` 5/5 — le déterminisme entre processus a été
> vérifié en relançant T9.4 trois fois).

**Objectif :** sortir un sous-graphe et une trace lisibles par un outil externe ; sortir une
forme **déterministe** de la base pour la comparer d'une nuit à l'autre. La thèse en
miniature : *deux `export_snapshot` de la même base, dans deux processus, sont identiques
octet à octet ; `import(export(base))` répond comme `base`.*

**Le contrat, c'est les tests** : `code/tests/export.rs` (T9.1–T9.5). Prérequis : étape 5.

---

## L'architecture — trois sorties, une entrée

```
Takalaya ──► neighborhood(symbol, hops, max_nodes) → Subgraph → to_json  { nodes, edges }
         ──► trace_to_json(frontier, node_id)                           { steps ordonnés, edges, motif, score }
         ──► export_snapshot(path)  ──► Snapshot plate, triée (rkyv)     déterministe
Takalaya ◄── import_snapshot(path)     rejoue par l'API : les ids sont RECRÉÉS, les couches revalident
```

Le JSON est écrit à la main (`format!`, une fonction `json_string(text: &str) -> String` pour échapper). L'export
parle en **noms** : un composé est rendu par `render(id)`.

---

## Pas 1 — `export.rs` : le voisinage et son JSON

`neighborhood(&self, symbol: &str, hops: usize, max_nodes: usize) -> Subgraph { nodes: Vec<(NodeId, String)>, edges:
Vec<(NodeId, String, NodeId, Count)> }` — *sert à* : « ce qu'il y a autour de cette notion », à `hops` sauts, pour un visualiseur (Gephi, d3).
*Exemple* : `neighborhood("n42", 2, 500)` sur 5 000 notions × 20 liens → au plus 500 nœuds, chaque arête relie deux nœuds présents ; `neighborhood("n42", 0, 500)` → un nœud, zéro arête.
*Étapes* — un BFS : `start_node_id = self.find_id(symbol)` sinon un `Subgraph` vide ;
`visited: FxHashSet<NodeId>`, `frontier = vec![start_node_id]`, `nodes.push((start_node_id, self.render(start_node_id)))` ; `hops` fois :
pour chaque `node_id` de `frontier`, pour chaque `(role_node_id, target_node_id, count)` de `self.memory.links_typed(node_id)` : si la cible est neuve
et `nodes.len() < max_nodes` → l'ajouter à `visited`, `nodes`, `next_frontier` ; si elle est visitée → `edges.push((node_id, self.render(role_node_id), target_node_id, count))` ;
arrêt **strict** dès que `nodes.len() >= max_nodes` (un hub ferait exploser l'export).
`json_string(text: &str) -> String` (privée) : entre guillemets, avec `\`, `"` et le saut de ligne échappés.
`to_json(&self, subgraph: &Subgraph) -> String` — *sert à* : le sous-graphe en JSON, sans dépendance (pas de `serde` : `format!` à la main) —
`{"nodes":[{"id":…,"name":"…"}],"edges":[{"source":…,"role":"…","target":…,"count":…}]}`.

**Vert quand :** `t9_01` (5 000 notions × 20 liens : `neighborhood("n42", 2, 500)` ≤ 500
nœuds, chaque arête relie deux nœuds présents, accolades équilibrées), `t9_02` (`hops = 0` → un
nœud, aucune arête ; notion inconnue → vide).

---

## Pas 2 — `export.rs` : la trace

`trace_to_json(&self, frontier: &Frontier, node_id: NodeId) -> String` — *sert à* : sortir un **raisonnement** (le chemin, ses rôles, son motif, son score), pas un sous-graphe.
*Exemple* : le déroulé lynx → `{"steps":[{"order":1,"id":…,"name":"lynx"},{"order":2,…,"cat"},{"order":3,…,"hunt"}],"edges":[…],"motif":["≈","agent"],"score":2.3}`.
*Étapes* : `steps = walk::trace_roles(&self.memory, frontier, node_id)`,
`path = walk::trace(frontier, node_id)`, `partial = frontier.partials.iter().find(|partial| partial.node == node_id)` ; puis trois listes :
`"steps"` = chaque nœud de `path` avec `"order": index + 1`, `"id"`, `"name": render` ; `"edges"` = chaque `(from_node_id, role_node_id, to_node_id)` de `steps`
en `{from, role: render(role), to}` ; `"motif"` = les rôles du partiel rendus ; `"score"` = `partial.score` (0 s'il n'y a pas de partiel).

**Vert quand :** `t9_03` (le déroulé lynx : `order 1` lynx, cat, hunt ; `"motif":["≈","agent"]` ;
`"score"` présent).

---

## Pas 3 — `export.rs` : la Snapshot déterministe, et son import

```rust
/// Une étiquette exportée : (langue, chaîne, ce qu'elle dénote : (id, compte)…).
pub type SnapshotLabel = (u16, String, Vec<(u32, u32)>);

#[derive(Archive, Serialize, Deserialize)]
pub struct Snapshot {
    pub langs: Vec<String>,                                // les noms : langs[lang_index].name
    pub labels: Vec<SnapshotLabel>,                        // construites en parcourant chaque Language — triées
    pub heads: Vec<(u32, u32, u32)>,                       // (composé, tête, compte) — par composé
    pub parts: Vec<(u32, u32, u32)>,                       // (composé, rôle, partie) — triées
    pub edges: Vec<(u8, u32, u32, u32, u32)>,              // (famille, source, rôle, cible, compte) — hors structure, triées
    pub numbers: Vec<(u32, f64)>,
}
```

Tout **trié** ; ni `pmi`, ni `confidence`, ni miroirs.

- `snapshot(&self) -> Snapshot` — *sert à* : la base **à plat et triée**, sans rien de dérivé (ni `pmi`, ni `confidence`, ni miroirs, ni ids d'allocation) : deux bases de même
  contenu donnent les mêmes octets, même produites par deux processus (le `HashMap` de `by_string` a un ordre aléatoire par processus ; ici tout est trié). C'est ce qu'on `diff` d'une nuit à l'autre.
  *Étapes* : `labels` = pour chaque `(lang_index, language)` de `self.symbols.langs.iter().enumerate()`, pour chaque `label` :
  `(lang_index as u16, label.text.to_string(), label.denotes.clone())`, puis `labels.sort()` ; pour chaque `node_id` de `self.memory.ids()`, pour chaque
  `(key, edge)` de `out(node_id).iter()` : `(STRUCTURE, KIND)` → `heads.push((node_id, key.node, edge.count))` ; `(STRUCTURE, role_node_id)` →
  `parts.push((node_id, role_node_id, key.node))` ; famille `PROFIL`/`NATURE`/`DERIVE` → `edges.push((family, node_id, role_node_id, key.node, edge.count))` ;
  `heads.sort(); parts.sort(); edges.sort()` ; `numbers` = les `(node_id, numeric)` présents, triés par id ; `langs` = les `language.name`.
- `export_snapshot(&self, path: &Path) -> Result<(), TakalayaError>` — *sert à* : écrire la Snapshot. *Étapes* : `rkyv::to_bytes(&self.snapshot())` puis `std::fs::write`.
- `import_snapshot(path: &Path) -> Result<Takalaya, TakalayaError>` — *sert à* : reconstruire une base **par l'API** depuis une Snapshot : les ids sont recréés (pas conservés),
  toutes les vérifications des couches rejouent. *Exemple* : `import_snapshot(export_snapshot(base))` répond comme `base` (`weight`, `weight_role`, compte des composés, `mean_quantity`, `notion_count`) avec d'autres ids.
  *Étapes* : lire, désérialiser (`AlignedVec`, comme `load`), puis **rejouer par l'API**
(le tampon `ids.next()` + `touch` + `bind`, `compound_ids`, `link`, `declare`) : les ids sont
recréés dans l'ordre des étiquettes puis des composés (une table `id_map : ancien → nouveau`) ;
une étiquette qui dénote un id déjà recréé passe par `denote(lang_id, label_id, new_node_id, count)`
(ou `bind` si la chaîne est neuve dans cette langue) ; le profil déjà écrit par la projection n'est
complété que de ce qui manque.

**PIÈGE :** avec `nodes: Vec<Node>` (D52.1) et des tranches triées, `save` **est déjà**
déterministe dans un processus ; la Snapshot ajoute le déterminisme **entre** processus
(l'ordre des étiquettes dans `by_string` est celui d'une `HashMap`) et l'indépendance aux ids.

**Vert quand :** `t9_04` (deux exports dans le même processus identiques ; et contre un
fichier de référence laissé par un **autre** processus — relance le test), `t9_05`
(`import(export(base))` : mêmes `weight`, `weight_role`, compte du composé, nature `verbe`
de la tête, `mean_quantity`, `notion_count`). **L'étape 9 est finie.**

---

## Fin d'étape

- [ ] `export` 5/5 · étapes précédentes vertes · **commit + push, deux dépôts.**

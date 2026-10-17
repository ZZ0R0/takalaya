# ÉTAPE 9 — L'export (le visualiseur, le diff)

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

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
Takalaya ──► neighborhood(start_node_id, hops, max_nodes) → Subgraph → to_json  { nodes, edges }
         ──► trace_to_json(frontier, node_id)                           { steps ordonnés, edges, motif, score }
         ──► export_snapshot(path)  ──► Snapshot plate, triée (rkyv)     déterministe
Takalaya ◄── import_snapshot(path)     rejoue par l'API : les ids sont RECRÉÉS, les couches revalident
```

Le JSON est écrit à la main (`format!`, une fonction `json_string(text: &str) -> String` pour échapper). L'export
parle en **noms** : un composé est rendu par `render(id)`.

---

## Pas 1 — `export.rs` : le voisinage et son JSON

`neighborhood(&self, start_node_id: NodeId, hops: usize, max_nodes: usize) -> Subgraph { nodes: Vec<(NodeId, String)>, edges:
Vec<(NodeId, String, NodeId, Count)> }` — *sert à* : « ce qu'il y a autour de cette notion », à `hops` sauts, pour un visualiseur (Gephi, d3).
*Exemple* : `neighborhood_s("n42", 2, 500)` sur 5 000 notions × 20 liens → au plus 500 nœuds, chaque arête relie deux nœuds présents ; `neighborhood_s("n42", 0, 500)` → un nœud, zéro arête.
*Ce qu'elle fait* : un parcours en largeur, depuis un id (D56 : l'appelant a résolu le nom). Un id inexistant donne un sous-graphe vide (`memory.exists`). Un ensemble `visited` des nœuds déjà pris, une frontière qui contient le
nœud de départ, et le nœud de départ dans la liste des nœuds avec son rendu. Puis `hops` fois : pour chaque nœud de la frontière, pour chaque (rôle, cible, compte) de ses liens
de profil : si la cible n'a pas encore été prise et que la liste des nœuds n'a pas atteint `max_nodes`, la prendre (dans `visited`, dans la liste des nœuds avec son rendu, dans
la frontière suivante) ; si la cible est prise (maintenant ou avant), ajouter l'arête (source, nom du rôle, cible, compte). Dès que la liste des nœuds atteint `max_nodes`, on
s'arrête, au milieu d'un nœud s'il le faut : sans cet arrêt strict, un hub ferait exploser l'export.
`json_string(text: &str) -> String` (privée) — *Ce qu'elle fait* : met le texte entre guillemets, après avoir échappé la barre oblique inverse, le guillemet et le saut de ligne.
`to_json(&self, subgraph: &Subgraph) -> String` — *sert à* : le sous-graphe en JSON, sans dépendance (pas de `serde` : `format!` à la main) —
`{"nodes":[{"id":…,"name":"…"}],"edges":[{"source":…,"role":"…","target":…,"count":…}]}`.

**Vert quand :** `t9_01` (5 000 notions × 20 liens : `neighborhood_s("n42", 2, 500)` ≤ 500
nœuds, chaque arête relie deux nœuds présents, accolades équilibrées), `t9_02` (`hops = 0` → un
nœud, aucune arête ; notion inconnue → vide).

---

## Pas 2 — `export.rs` : la trace

`trace_to_json(&self, frontier: &Frontier, node_id: NodeId) -> String` — *sert à* : sortir un **raisonnement** (le chemin, ses rôles, son motif, son score), pas un sous-graphe.
*Exemple* : le déroulé lynx → `{"steps":[{"order":1,"id":…,"name":"lynx"},{"order":2,…,"cat"},{"order":3,…,"hunt"}],"edges":[…],"motif":["≈","agent"],"score":2.3}`.
*Ce qu'elle fait* : prend la trace avec les rôles (`trace_roles`), la trace simple (`trace`), et le partiel de ce nœud dans la frontière, s'il y en a un. Puis fabrique trois listes :
`steps`, un objet par nœud de la trace, avec son ordre (à partir de 1), son id et son rendu ; `edges`, un objet par pas, avec le nœud de départ, le nom du rôle et le nœud d'arrivée ;
`motif`, les rôles du partiel rendus en noms. Le `score` est celui du partiel, 0 s'il n'y en a pas.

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
    pub text_lang: String,                                 // la langue des textes (D55) : l'import reconstruit la base avec elle
    pub families: Families,                                // les familles de la base (D58) : l'import la reconstruit rangée pareil
    pub labels: Vec<SnapshotLabel>,                        // construites en parcourant chaque Language — triées
    pub heads: Vec<(u32, u32, u32)>,                       // (composé, tête, compte) — par composé
    pub parts: Vec<(u32, u32, u32)>,                       // (composé, rôle, partie) — triées
    pub edges: Vec<(u8, u32, u32, u32, u32)>,              // (famille, source, rôle, cible, compte) — toutes sauf la structure, libres comprises, triées
    pub numbers: Vec<(u32, f64)>,
}
```

Tout **trié** ; ni `pmi`, ni `confidence`, ni miroirs.

- `snapshot(&self) -> Snapshot` — *sert à* : la base **à plat et triée**, sans rien de dérivé (ni `pmi`, ni `confidence`, ni miroirs, ni ids d'allocation) : deux bases de même
  contenu donnent les mêmes octets, même produites par deux processus (le `HashMap` de `by_string` a un ordre aléatoire par processus ; ici tout est trié). C'est ce qu'on `diff` d'une nuit à l'autre.
  *Ce qu'elle fait* : les étiquettes : pour chaque langue (avec son index) et chaque étiquette de la langue, un triplet (index de la langue, la chaîne copiée, la liste `denotes`
  copiée) ; la liste triée. Les tables du graphe, avec `let families = self.families();` lu une fois : pour chaque nœud, pour chaque arête de sa table
  sortante : si sa famille est `families.structure` et son rôle `KIND`, un triplet dans `heads` (composé, tête, compte) ; si c'est une autre arête de
  `families.structure`, un triplet dans `parts` (composé, rôle, partie) ; toute autre arête (comptée, nature, dérivée, ou d'une famille libre), un
  quintuplet dans `edges` (famille, source, rôle, cible, compte) ; les tables entrantes ne sont jamais lues (ce sont des miroirs). Les trois listes triées. `numbers` : chaque nœud qui a une valeur numérique, avec elle, trié par id.
  `langs` : les noms des langues, dans l'ordre (« vocabulaire » d'abord). `text_lang` : `text_lang()`, le nom de la langue des textes. `families` :
  `self.families()`, les quatre numéros de la base (D58).
- `export_snapshot(&self, path: &Path) -> Result<(), TakalayaError>` — *À quoi ça sert* : écrire la Snapshot. *Ce qu'elle fait* : sérialise `snapshot()` avec rkyv et écrit les octets.
- `import_snapshot(path: &Path) -> Result<Takalaya, TakalayaError>` — *sert à* : reconstruire une base **par l'API** depuis une Snapshot : les ids sont recréés (pas conservés),
  toutes les vérifications des couches rejouent. *Exemple* : `import_snapshot(export_snapshot(base))` répond comme `base` (`weight_all`, `weight`, compte des composés, `mean_quantity`, `notion_count`) avec d'autres ids.
  *Ce qu'elle fait* : lit le fichier et désérialise une `Snapshot` (dans un tampon aligné, comme `load`). Part d'un `Takalaya::new(&snapshot.text_lang, snapshot.families)` — la même langue des textes (D55) et les mêmes familles (D58) que la base exportée —, et d'une table `id_map` d'ancien id vers nouvel id,
  où les 55 réservés sont déjà associés à eux-mêmes. Puis rejoue, dans cet ordre :
  1. Les étiquettes, dans l'ordre trié. Pour chaque étiquette et chaque notion qu'elle désigne : si l'ancien id a déjà un nouvel id (une notion vue sous une autre étiquette), on ne crée
     rien : l'étiquette existe dans cette langue → `denote` avec le nouvel id et le compte ; sinon `bind`. Si l'ancien id est nouveau : si la chaîne existe déjà dans cette langue, le
     nouvel id est celui qu'elle désigne ; sinon le tampon crée une notion (un id neuf, `touch`, `bind`, `declare` notion) ; dans les deux cas, l'association est inscrite dans `id_map`.
  2. Les valeurs numériques, recopiées sur les nouveaux ids.
  3. Les composés, par ancien id croissant (les parties ont été créées avant leurs contenants) : les parties du composé prises dans `parts`, traduites par `id_map` ; `compound` (par ids) avec
     la tête traduite et le compte ; le nouvel id inscrit dans `id_map`.
  4. Les autres arêtes, traduites. Une arête de la famille `snapshot.families.nature` : `declare`, si la nature n'est pas déjà posée. Toute autre
     (comptée, dérivée, libre) : on n'ajoute que la différence entre le compte de la Snapshot et le compte présent, lu par `self.memory.weight` dans
     sa famille — la projection des composés a déjà écrit une partie des comptes de la famille comptée.

**PIÈGE :** avec `nodes: Vec<Node>` (D52.1) et des tranches triées, `save` **est déjà**
déterministe dans un processus ; la Snapshot ajoute le déterminisme **entre** processus
(l'ordre des étiquettes dans `by_string` est celui d'une `HashMap`) et l'indépendance aux ids.

**Vert quand :** `t9_04` (deux exports dans le même processus identiques ; et contre un
fichier de référence laissé par un **autre** processus — relance le test), `t9_05`
(`import(export(base))` : mêmes `weight_all`, `weight`, compte du composé, nature `verbe`
de la tête, `mean_quantity`, `notion_count`). **L'étape 9 est finie.**

---

## Fin d'étape

- [ ] `export` 5/5 · étapes précédentes vertes · **commit + push, deux dépôts.**

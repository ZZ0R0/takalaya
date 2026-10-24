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

> **Codée et verte le 25 octobre 2026** (`cargo test --test export` 5/5, `cargo clippy` 0).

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

Un nouveau fichier `src/export.rs` (`pub mod export;` dans `lib.rs`). Il ajoute des fonctions à `Takalaya` dans son propre `impl Takalaya`.
Le type du sous-graphe, en tête du fichier :

```rust
/// Un sous-graphe exporté : les nœuds avec leur rendu, les arêtes avec le nom de leur rôle.
pub struct Subgraph { pub nodes: Vec<(NodeId, String)>, pub edges: Vec<(NodeId, String, NodeId, Count)> }
```

L'exemple : la base de T9.1, 5 000 notions `n0` à `n4999`, chacune avec 20 liens `assoc` vers d'autres.

```rust
// fonction libre, privée
/// json_string — À quoi ça sert : une chaîne JSON valide, sans dépendance (pas de `serde`).
/// Exemple : `json_string("dit \"oui\"")` rend `"dit \"oui\""`, guillemets compris ; `json_string("a\nb")` rend `"a\nb"` avec
/// la barre oblique écrite.
/// Ce qu'elle fait : remplace, dans cet ordre, la barre oblique inverse par deux, le guillemet par `\"`, le saut de ligne par
/// `\n` ; puis met le tout entre guillemets (`format!`).
fn json_string(text: &str) -> String {
    todo!()
}

impl Takalaya {
    /// neighborhood — À quoi ça sert : « ce qu'il y a autour de cette notion », à `hops` sauts, pour un visualiseur (Gephi, d3).
    /// Exemple : `neighborhood(n42, 2, 500)` rend au plus 500 nœuds, et chaque arête relie deux nœuds présents ;
    /// `neighborhood(n42, 0, 500)` rend un nœud et aucune arête ; un id qui n'existe pas rend un sous-graphe vide.
    /// Ce qu'elle fait : un parcours en largeur, depuis un id (D56 : l'appelant a résolu le nom).
    ///   1. si `self.memory.exists(start_node_id)` est faux, rend un sous-graphe vide ;
    ///   2. un ensemble `visited`, une frontière `[départ]`, et le départ dans la liste des nœuds avec son `render` ;
    ///   3. `hops` fois : pour chaque nœud de la frontière, pour chaque (rôle, cible, compte) de
    ///      `self.memory.links_typed(nœud, self.families().stats)` : si la cible n'est pas visitée et que la liste n'a pas atteint
    ///      `max_nodes`, la prendre (dans `visited`, dans la liste avec son rendu, dans la frontière suivante) ; si la cible est
    ///      visitée (maintenant ou avant), ajouter l'arête (source, `render(rôle)`, cible, compte) ;
    ///   4. dès que la liste atteint `max_nodes`, s'arrêter, au milieu d'un nœud s'il le faut : sans cet arrêt strict, un hub ferait
    ///      exploser l'export ; rend `Subgraph { nodes, edges }`.
    pub fn neighborhood(&self, start_node_id: NodeId, hops: usize, max_nodes: usize) -> Subgraph {
        todo!()
    }

    /// to_json — À quoi ça sert : le sous-graphe en JSON, écrit à la main par `format!`.
    /// Exemple : un nœud et une arête rendent `{"nodes":[{"id":42,"name":"n42"}],"edges":[{"source":42,"role":"assoc","target":7,"count":1}]}`.
    /// Ce qu'elle fait : une chaîne `{"id":…,"name":…}` par nœud (le nom par `json_string`), une chaîne
    /// `{"source":…,"role":…,"target":…,"count":…}` par arête ; les deux listes jointes par des virgules dans
    /// `{"nodes":[…],"edges":[…]}`.
    pub fn to_json(&self, subgraph: &Subgraph) -> String {
        todo!()
    }
}
```

**Vert quand :** `t9_01` (5 000 notions × 20 liens : `neighborhood_s("n42", 2, 500)` ≤ 500
nœuds, chaque arête relie deux nœuds présents, accolades équilibrées), `t9_02` (`hops = 0` → un
nœud, aucune arête ; notion inconnue → vide).

---

## Pas 2 — `export.rs` : la trace

L'exemple : la base de T9.3, lynx (fur 4, claw 2), cat (fur 5, claw 3), et `hunt{agent: cat, patient: mouse}` lu 6 fois ; la frontière de
`Closest(2)` puis `Follow(Some(agent))` depuis lynx.

```rust
impl Takalaya {
    /// trace_to_json — À quoi ça sert : sortir un raisonnement (le chemin, ses rôles, son motif, son score), pas un sous-graphe.
    /// Exemple : `trace_to_json(&frontier, hunt)` rend `{"steps":[{"order":1,"id":…,"name":"lynx"},{"order":2,…,"name":"cat"},
    /// {"order":3,…,"name":"hunt"}],"edges":[{"from":…,"role":"≈","to":…},{"from":…,"role":"agent","to":…}],"motif":["≈","agent"],
    /// "score":2.18…}` : 2,18 = `series(3.42, 6)`.
    /// Ce qu'elle fait : 1. prend `walk::trace_roles(&self.memory, frontier, node_id)`, `walk::trace(frontier, node_id)`, et le
    ///    partiel de ce nœud dans `frontier.partials`, s'il y en a un ; 2. `steps` : un objet par nœud de la trace, avec son ordre (à
    ///    partir de 1), son id et son rendu ; 3. `edges` : un objet par pas, avec le départ, le rendu du rôle et l'arrivée ;
    ///    4. `motif` : les rôles du partiel, rendus ; 5. le `score` du partiel, 0 s'il n'y en a pas ; rend l'objet JSON.
    pub fn trace_to_json(&self, frontier: &Frontier, node_id: NodeId) -> String {
        todo!()
    }
}
```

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

```rust
impl Takalaya {
    /// snapshot — À quoi ça sert : la base à plat et triée, sans rien de dérivé (ni `pmi`, ni `confidence`, ni miroirs, ni ids
    /// d'allocation) : deux bases de même contenu donnent les mêmes octets, même produites par deux processus (le `HashMap` de
    /// `by_string` a un ordre aléatoire par processus ; ici tout est trié). C'est ce qu'on `diff` d'une nuit à l'autre.
    /// Exemple : deux appels sur la même base rendent des Snapshots égales ; T9.4 compare les octets avec un fichier écrit par un
    /// autre processus.
    /// Ce qu'elle fait :
    ///   1. les étiquettes : pour chaque langue (avec son index) et chaque étiquette, un triplet (index, chaîne copiée, `denotes`
    ///      copié) ; la liste triée ;
    ///   2. `let families = self.families();` puis, pour chaque nœud et chaque arête de sa table sortante : famille
    ///      `families.structure` et rôle `KIND` → un triplet dans `heads` (composé, tête, compte) ; autre arête de
    ///      `families.structure` → un triplet dans `parts` (composé, rôle, partie) ; toute autre arête (comptée, nature, dérivée,
    ///      ou d'une famille libre) → un quintuplet dans `edges` (famille, source, rôle, cible, compte) ; les tables entrantes ne
    ///      sont jamais lues (ce sont des miroirs) ; les trois listes triées ;
    ///   3. `numbers` : chaque nœud qui a une valeur numérique, avec elle, trié par id ;
    ///   4. `langs` : les noms des langues, dans l'ordre (« vocabulaire » d'abord) ; `text_lang` : `self.text_lang()` ;
    ///      `families` : celles de la base (D58) ; rend la `Snapshot`.
    pub fn snapshot(&self) -> Snapshot {
        todo!()
    }

    /// export_snapshot — À quoi ça sert : écrire la Snapshot dans un fichier.
    /// Exemple : `export_snapshot(&chemin)` puis `import_snapshot(&chemin)` reconstruit la base (T9.5).
    /// Ce qu'elle fait : sérialise `self.snapshot()` par `rkyv::to_bytes` (erreur → `Corrupt`) et écrit les octets par
    /// `std::fs::write` (erreur → `Io`).
    pub fn export_snapshot(&self, path: &Path) -> Result<(), TakalayaError> {
        todo!()
    }

    /// import_snapshot — À quoi ça sert : reconstruire une base par l'API depuis une Snapshot : les ids sont recréés (pas
    /// conservés), toutes les vérifications des couches rejouent.
    /// Exemple : `import_snapshot(export_snapshot(base))` répond comme `base` (`weight_all`, `weight`, compte des composés,
    /// `mean_quantity`, `notion_count`, `families`) avec d'autres ids.
    /// Ce qu'elle fait : lit le fichier et désérialise une `Snapshot` (dans un tampon aligné, comme `load`). Part de
    /// `Takalaya::new(&snapshot.text_lang, snapshot.families)` (la même langue des textes, D55, et les mêmes familles, D58), et
    /// d'une table `id_map` d'ancien id vers nouvel id, où les 55 réservés sont associés à eux-mêmes. Puis rejoue, dans cet ordre :
    ///   1. les étiquettes, dans l'ordre trié. Pour chaque étiquette et chaque notion qu'elle désigne : si l'ancien id a déjà un
    ///      nouvel id (une notion vue sous une autre étiquette), on ne crée rien : l'étiquette existe dans cette langue → `denote`
    ///      avec le nouvel id et le compte ; sinon `bind`. Si l'ancien id est nouveau : si la chaîne existe déjà dans cette langue,
    ///      le nouvel id est celui qu'elle désigne ; sinon le tampon crée une notion (un id neuf, `touch`, `bind`, `declare`
    ///      notion) ; dans les deux cas, l'association est inscrite dans `id_map` ;
    ///   2. les valeurs numériques, recopiées sur les nouveaux ids ;
    ///   3. les composés, par ancien id croissant (les parties ont été créées avant leurs contenants) : les parties prises dans
    ///      `parts`, traduites par `id_map` ; `compound` avec la tête traduite et le compte ; le nouvel id inscrit dans `id_map` ;
    ///   4. les autres arêtes, traduites. Une arête de la famille `snapshot.families.nature` : `declare`, si la nature n'est pas
    ///      déjà posée. Toute autre (comptée, dérivée, libre) : on n'ajoute que la différence entre le compte de la Snapshot et le
    ///      compte présent, lu par `self.memory.weight` dans sa famille — la projection des composés a déjà écrit une partie des
    ///      comptes de la famille comptée ; rend la base.
    pub fn import_snapshot(path: &Path) -> Result<Takalaya, TakalayaError> {
        todo!()
    }
}
```

**PIÈGE :** avec `nodes: Vec<Node>` (D52.1) et des tranches triées, `save` **est déjà**
déterministe dans un processus ; la Snapshot ajoute le déterminisme **entre** processus
(l'ordre des étiquettes dans `by_string` est celui d'une `HashMap`) et l'indépendance aux ids.

**Vert quand :** `t9_04` (deux exports dans le même processus identiques ; et contre un
fichier de référence laissé par un **autre** processus — relance le test), `t9_05`
(`import(export(base))` : mêmes `weight_all`, `weight`, compte du composé, nature `verbe`
de la tête, `mean_quantity`, `notion_count`). **L'étape 9 est finie.**

---

## Fin d'étape

- [x] `export` 5/5 (T9.4 relancé dans un second processus : mêmes octets) · étapes précédentes vertes · `cargo clippy` 0 · le pont
      Python expose `neighborhood_json`, `trace_json`, `export_snapshot`, `import_snapshot` · **commit + push, deux dépôts** — le 25 octobre 2026.

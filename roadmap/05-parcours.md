# ÉTAPE 5 — Le parcours : les primitives du raisonneur

> **Restructurée le 4 septembre 2026** (amendements D47, D50 intégrés ; référence :
> `../REALISATION-FINALE.md` §5 et `../../docs/SPEC-ARCHITECTURE.md` 3.5.11).

**Objectif :** les **primitives** du raisonnement — le chemin partiel, les opérations, un
pas de recherche, la trace, la table des motifs, la comparaison, le plan en arbre — et
le **calque de question**. takalaya fournit les primitives ; la **politique** (quelle
opération ensuite, quand s'arrêter, les six formes) est Cortex. La thèse en miniature :
*« que chasse un lynx ? » sans rien de stocké sur `lynx` → `mouse`, par `Closest` puis
`Follow`, avec une trace qu'un humain lit.*

**Le contrat, c'est les tests** : `code/tests/walk.rs` (T5.1–T5.15), écrits par
l'assistant au démarrage. B5.1 et B5.2 se codent dès l'étape 2 ; `Compare` attend
l'étape 4 ; le calque de question attend l'étape 8 (un `Layer`) — d'ici là, un
`Vec<(NodeId, RoleId, NodeId)>` d'hypothèses passé en paramètre fait le même travail.

| Commande | Quoi |
|---|---|
| `cargo test --test walk` | les 15 tests de l'étape |
| `cargo test --release --test walk -- --ignored` | T5.7, la performance |

---

## L'architecture — un fichier qui ne fait que lire

```
        Cortex (la politique : formes, arrêt, région cible)
                 │  step(m, frontier, op, cursors) → frontier
                 ▼
┌─ walk.rs ────────────────────────────────────────────────────────────────┐
│  Partial, Frontier, Operation, Cursors, step, trace, compare, plan       │
│  LIT Memory par son API publique — jamais un champ                        │
│  matching / occurrences / links / closests / parts / numeric / motifs     │
└─────────────────────────────────┬────────────────────────────────────────┘
                                  ▼
                       Memory (étapes 1–4, inchangée)
```

Trois règles :

- **`step` ne décide rien** (3.5.11.4) : pas d'arrêt, pas de choix d'opération, pas de
  région cible — tout est paramètre. Un `if` sur le *sens* d'un nœud dans `walk.rs`,
  c'est Cortex qui déborde.
- **Le score est un `f32` calculé, ici et seulement ici.** `Edge.count` reste un `u32`
  stocké ; `Partial.score` est l'harmonique des comptes traversés (D21). Ne réutilise
  pas `Edge`.
- **Tout lit en `&self`** : une frontière s'étendra en parallèle (rayon, étape 8) sans
  qu'une signature change. Écris tes fonctions sur ce qu'elles *lisent* (un
  `&impl Read`-like trait viendra à l'étape 8 pour `View` et la forme archivée), pas sur
  qui le stocke.

## L'objet en mémoire, avec des valeurs

```rust
pub type Score = f32;
pub struct Partial  { pub node: NodeId, pub depth: Depth, pub score: Score, pub motif: Vec<RoleId> }
pub struct Frontier { pub partials: Vec<Partial>, pub parent: FxHashMap<NodeId, NodeId> }
pub enum Operation  { Follow(Option<RoleId>), Closest(usize), Diffuse, Compare(RoleId) }
pub struct Cursors  { pub width: usize, pub max_depth: Depth, pub threshold: Score }
```

Sur `lynx` (3.5.11.5), largeur 2, après `Follow(None)` + `Closest(2)` :

```
partials : [ {node: forest, depth 1, score 3.0, motif [assoc]},
             {node: cat,    depth 1, score 2.6, motif [≈]} ]
parent   : { forest → lynx, cat → lynx }
```

`parent` (nœud → d'où on y est arrivé) est tenu **à part** des partiels pour ne pas
copier les chemins ; c'est la table qui permet de remonter la trace.

---

## Pas 1 — `walk.rs` : `step`

1. Pour chaque `p` de `f.partials` avec `p.depth < c.max_depth` :
   - `Follow(role)` : pour chaque `(t, c_pt)` de `links(p.node, r)` (tous les rôles si
     `None`), `c_pt > 0` → `{t, depth+1, série(p.score, c_pt), motif + [r]}` ;
   - `Closest(k)` : les `k` premiers de `closests(p.node, familles)` trié — **c'est ici qu'on
     tronque** (D20) → `{u, depth+1, série(p.score, s), motif + [≈]}` ;
   - `Diffuse` : comme `Follow(None)`, le score divisé par `outbound_count` de `p.node`
     (l'activation se partage, `marche.py::diffuser`) ;
   - `Compare(dim)` : pas 4.
2. **Série** : `1 / (1/score_parent + 1/w)` ; au départ `score = f32::INFINITY` (donc le
   premier pas rend `w`). C'est 5.6.9.2.
3. **Parallèle** : deux partiels sur le **même** nœud → scores **additionnés**, motif du
   meilleur.
4. **Motif** : multiplier par `m.motif_confidence(&motif)` (pas 3 ; 1,0 si inconnu).
5. Écarter sous `c.threshold` ; trier décroissant ; garder `c.width`.
6. `parent` : ne **jamais** écraser un parent existant (le premier chemin est le plus court).

**Piège :** l'infini initial — si tu pars de `0.0`, `1/0` donne `inf` et tout s'effondre
à `0`. Et l'ordre des pas 3–5 : le motif **avant** le seuil.

**Vert quand :** `t5_01` (`math → {science 0.8, physique 0.3}`, seuil 0,5 → `science`
seul), `t5_02` (série : `a →2→ b →4→ c` → `c` à 1,333), `t5_03` (parallèle : `d` à
**2,083** — T1.8 rejoué en deux pas), `t5_04` (curseurs), `t5_05` (`Closest(2)` depuis
`lynx` → `cat`, `wolf`, motif `[≈]`), `t5_06` (le déroulé complet : un partiel sur
`hunt{…}` de motif `[≈, agent]`), `t5_07` en release (un `step` `Follow(None)` largeur 8
< 5 ms sur la base T1.18).

---

## Pas 2 — `walk.rs` : `trace` et la région cible

- `trace(f, node) -> Vec<NodeId>` : suivre `parent` jusqu'au départ, inverser ;
  `trace_roles(m, f, node) -> Vec<(NodeId, RoleId, NodeId)>` relit chaque pas dans le profil.
- `proximity(m, a, region: &[NodeId]) -> Score` = somme des scores `closests` de `a`
  vers chaque nœud de la région (régime dirigé, 3.5.4.1). Cortex multiplie ; takalaya
  calcule.

**Vert quand :** `t5_08` (`trace(hunt) == [lynx, cat, hunt]` ; `trace_roles` donne
`(lynx, ≈, cat), (cat, agent, hunt)`), `t5_09` (`proximity(paris, [capital, france]) >
proximity(paris, [guitar])`).

---

## Pas 3 — `memory.rs` + `lib.rs` : la table des motifs (D24, D50)

> **Motif** : la forme d'un chemin, en rôles — `[≈, agent]` = « passer à un voisin
> similaire, puis suivre agent ». Sa **confiance** est un flottant **dérivé** : il vit
> dans la colonne `confidence` (D45), pas dans un compte.

Un motif est **un composé** (`motif{tête: v, forme: …}`) : rien de neuf à stocker. À
l'étape 5, la forme la plus simple suffit et ne sera pas refaite :

```rust
// Memory
motifs: FxHashMap<Vec<RoleId>, f32>                          // défaut 1,0 — jamais stocké
pub fn set_motif(&mut self, roles: Vec<RoleId>, confidence: f32)   // 1,0 = remove
pub fn motif_confidence(&self, roles: &[RoleId]) -> f32
// Takalaya
pub fn set_motif(&mut self, roles: &[&str], confidence: f32) -> Result<(), TakalayaError>
pub fn motifs(&self) -> Vec<(Vec<&str>, f32)>                // pour to_text et l'export
```

`to_text` gagne une section finale `motifs:` — `≈ agent 0.8`. **La nuit** (étape 8,
B8.4) remplit cette table par prédiction masquée, par (motif, tête) : la clé s'élargit
alors à `(Vec<RoleId>, Option<NodeId>)` — prévois-la **dès maintenant** avec `None`
pour « toute tête », et tu n'y reviendras pas.

**Piège :** `step` **lit** la table (facteur multiplicatif), ne la **modifie** jamais.

**Vert quand :** `t5_10` (`[≈, agent]` à 0,8 et `[assoc, assoc, agent]` à 0,15 : le
chemin aux poids bruts meilleurs passe **sous** l'autre), `t5_11` (inconnu = 1,0, pas
dans la colonne ; `set_motif(…, 1.0)` retire), `t5_12` (`save`/`load`, `to_text`).

---

## Pas 4 — `walk.rs` : `compare` et `plan`

- `compare(m, a, b, dim: RoleId, max_depth) -> Ordering3` (`Greater | Less | Equal | Unknown`) :
  1. `a` et `b` ont une quantité sur `dim` (étape 4, `quantities_of`) → comparer les
     `numeric` (même unité, sinon `Unknown` — la conversion est Cortex) ;
  2. sinon un **chemin d'ordre** borné (≤ 3) : un composé `compare{greater, lesser, axis = dim}`
     atteignable depuis `a` et `b` via `is_a` ;
  3. sinon `Unknown`.
- `plan(m, goal, roles: &[RoleId], max_depth) -> Tree` : depuis `goal`, suivre
  `requires`/`sequence` en profondeur, ordre de `sequence` par compte décroissant
  (`🔸` une partie `rang` si l'ordre doit être exact), feuille = composé sans sous-étape,
  visités dans un `FxHashSet` (le profil, lui, peut avoir des cycles).

**Vert quand :** `t5_13` (`lynx` 20 kg, `cheetah` 50 kg → `Less`), `t5_14` (`gun`/`claw`
sans quantité, avec `compare{greater gun, lesser knife, axis lethality}` et `claw is_a
blade`, `blade ≈ knife` → `Greater` ; sans le composé → `Unknown`), `t5_15` (le plan
« moyenne CSV » de 3.6.1, 8 composés → l'arbre attendu ; un cycle `a requires b requires
a` ne boucle pas).

---

## Pas 5 — `walk.rs` : combler un trou (REALISATION §5)

La procédure n'est **pas** une primitive de plus : c'est une composition de `matching`,
`Closest`, `Follow` et des calques de nuit, écrite **une fois** dans `walk.rs` comme
`fill(m, question: &Skeleton, hypotheses: &mut Vec<(NodeId, RoleId, NodeId)>, c: &Cursors) -> Answer`
avec `Answer { verdict: Yes | No | Unknown, paths: Vec<(Vec<(NodeId, RoleId, NodeId)>, Score)> }` :

1. `matching(head, parts, forbidden = [(polarité, non)])` → hit → `Yes`, fin ;
2. **latéral** : pour chaque partie `p`, `links(p, ≈)` (le calque `similaires` — ou
   `closests(p)` tronqué si la nuit n'a pas tourné), `matching` avec `p := q` ;
3. **montée** : `parents(p)` = `links(p, is_a)` de PMI ≥ 1,0, 3 max, chaîne ≤ 3 ;
   `find` du squelette généralisé (le calque `schémas`, ou la base : une phrase générique
   lue est le même nœud) ;
4. **coupures** : `links(x, exception)` pour `x` = partie ou ancêtre plus proche ;
   `matching` avec `(polarité, non)` **requis** ;
5. agréger : série dans un chemin, parallèle entre chemins, × `motif_confidence` ; verdict
   par rapport et seuil ; les chemins triés = la trace.

Les hypothèses (`renard ≈ chat`) sont poussées dans `hypotheses` — à l'étape 8 c'est
un `Layer` ouvert (D40), et `fill` prend une `View` : **la signature ne change pas**, le
paramètre change de type par un trait de lecture.

**Vert quand :** le test de REALISATION §5 rejoué (`manger{chat, souris}` 340,
`is_a` et `manger{carnivore, rongeur}` 25) → `fill(manger{renard, souris})` = `Yes` avec
**deux** chemins (latéral et montée) ; avec `manger{renard, souris, polarité: non}`
ajouté → `No`. **L'étape 5 est finie.**

---

## Fin d'étape

- [ ] `walk` 15/15 + `fill` · étapes 1–4 vertes · `walk.rs` ne touche aucun champ privé
- [ ] `SPECS-A-CADRER.md` : D24 « codée » ; le `🔸` de `plan` (ordre exact) tranché
- [ ] **commit + push, deux dépôts.** Côté Cortex : `marche.py` devient la politique
      sur ces primitives (étape 10).

---

## Ce que la découpe prépare

| Étape | Ce qu'elle apporte à `walk.rs` |
|---|---|
| **8 — calques** | `View` derrière le trait de lecture ; `similaires`, `schémas`, `exceptions`, `motifs` remplis par la nuit ; rayon sur la frontière |
| **9 — export** | `trace_to_json` |
| **10 — Cortex** | `marche.py` appelle `step`/`fill`/`compare`/`plan` |

Le vocabulaire : *partiel* = un nœud atteint, sa profondeur, son score, son motif ;
*frontière* = les partiels vivants + la table des parents ; *opération* = une lecture
qui allonge des partiels sans rien choisir ; *motif* = la forme d'un chemin en rôles,
avec une confiance dérivée ; *trou* = la partie absente d'un squelette-question.

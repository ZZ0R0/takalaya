# ÉTAPE 5 — Le parcours : les primitives du raisonneur

> **Amendement du 4 septembre 2026 (D47, D50 ; `REALISATION-FINALE.md` §5).** Ce qui
> s'ajoute à cette étape, sans changer ses primitives :
> - la **lecture exacte** d'une question est `matching(head, parts, forbidden)` (D47),
>   avec `(polarité, non)` interdite par défaut ; la forme « lecture » de 3.5.11.7
>   commence par là ;
> - le **calque de question** : `step` ouvre un `Layer` (D40) où les hypothèses
>   (`renard →≈→ chat`, compte 1) sont des arêtes ordinaires ; la confiance voyage dans
>   `Partial.score` — jamais un flottant dans `Memory` ; le calque est jeté à la fin ;
> - les **chemins de comblement** (latéral par `outbound[≈]` du calque `similaires`,
>   montée par `parents` + `find` dans `schémas`, coupure par `exception` et par le
>   négatif direct) sont des opérations `Closest`/`Follow` sur les calques de nuit — pas
>   de nouvelle primitive ; l'agrégation reste série harmonique / parallèle somme (D21) ;
> - la **table des motifs** (B5.3) n'est plus seulement posée à la main : sa confiance
>   par (motif, tête) est **apprise** chaque nuit par prédiction masquée (D50, §4.4) —
>   l'étape 5 écrit la table et son lecteur, l'étape 8 le travail de nuit qui la remplit ;
> - `⬜` un index ordonné sur `numeric` pour `Compare` par intervalle.


**Objectif :** les **primitives** de `SPEC-ARCHITECTURE.md` 3.5.11 — chemins partiels,
opérations, un pas de recherche, la trace, le plan en arbre, la comparaison. takalaya
fournit les primitives et **stocke la table des motifs** (D24) ; la **politique** — quelle
opération ensuite, quand s'arrêter, les six formes de raisonnement — est Cortex
(`poc/cortex/marche.py` devient cette couche).

**Prérequis :** étape 2 verte (rôles, événements) pour `Follow` ; étape 4 (quantités,
comparatifs) pour `Compare` ; B3.3 (détours) pour `trace`. B5.1 et B5.2 peuvent se coder
dès l'étape 2.

**Exercice de l'étape :** *« What does a lynx hunt ? »* sans fait stocké sur `lynx` →
`mouse`, par `Closest` puis `Follow`, trace lisible (3.5.11.5) ; *« lynx contre guépard »*
→ le guépard sur le poids et la vitesse, force inconnue (3.5.11.7).

**Parallélisme (D39/D40)** : toutes les primitives de cette étape lisent en `&self` —
une frontière de chemins partiels s'étend donc en parallèle avec rayon (`par_iter` sur
les partiels, fusion des scores à la fin), sur une base partagée par `Arc<Memory>`,
sans verrou. À l'étape 8, `walk.rs` lira au travers du **trait de lecture** commun
(`Memory` / `View` / forme archivée) au lieu de `&Memory` directement — prévois tes
signatures sur ce qu'elles *lisent*, pas sur qui le stocke. C'est le « fan-out GPU »
version CPU ; ne l'introduis qu'après les tests séquentiels verts.

**Où ça s'écrit :** un nouveau fichier `src/walk.rs` (`pub mod walk;` dans `lib.rs`), qui
ne fait que **lire** `Memory` via son API publique — jamais ses champs. Si `walk.rs` a
besoin d'un accès que l'API ne donne pas, c'est l'API qu'on étend (`memory.rs`).

---

## Ce qu'on construit — l'état de la recherche, avec des valeurs

> **Chemin partiel** : un nœud atteint depuis le départ, avec la profondeur (nombre de
> pas), le **score** (`f32` — l'harmonique des comptes traversés) et la suite des rôles
> traversés (le **motif**). C'est une struct à part — elle ne réutilise **pas** `Edge`
> (amendement D22 du 01/09) : `Edge.count` est un `u32` stocké, le score d'un chemin
> est un `f32` calculé, et mélanger les deux dans un champ était le piège.

```rust
pub type Score = f32;                                 // ici, et seulement ici : du calculé
pub struct Partial { pub node: NodeId, pub depth: Depth, pub score: Score, pub motif: Vec<RoleId> }
pub struct Frontier { pub partials: Vec<Partial>, pub parent: HashMap<NodeId, NodeId> }
```

`parent` (nœud → d'où on y est arrivé) est la **table de parents** qui permet de
remonter la trace ; on la tient à part plutôt que dans chaque `Partial` pour ne pas
copier les chemins.

Sur `lynx` (3.5.11.5), largeur 2, après un pas de `Follow(*)` + `Closest(2)` :

```
partials : [ {node: forest, depth 1, score 3.0, motif [assoc]},
             {node: cat,    depth 1, score 2.6, motif [≈]} ]
parent   : { forest → lynx, cat → lynx }
```

---

## B5.1 — Les opérations et le pas de recherche

**Ce que c'est.** Une **opération** est une lecture qui, appliquée à un chemin partiel,
produit des chemins partiels plus longs. Elle ne **choisit** rien (3.5.11.4).

```rust
pub enum Operation { Follow(Option<RoleId>), Closest(usize), Diffuse, Compare(NodeId) }
pub struct Cursors { pub width: usize, pub max_depth: Depth, pub threshold: Score }
pub fn step(m: &Memory, f: &Frontier, op: &Operation, c: &Cursors) -> Frontier
```

**L'algorithme de `step`.**
1. Pour chaque `p` de `f.partials` dont `p.depth < c.max_depth` :
   - `Follow(role)` : pour chaque lien sortant `(t, r, c)` de `p.node` (tous rôles
     si `None`), avec `c > 0` : nouveau partiel `{node t, depth+1, score sérielle,
     motif + [r]}` ;
   - `Closest(k)` : pour chaque `(u, s)` des `k` premiers de `closests(p.node)`
     (la lecture rend tout, trié — c'est ICI qu'on tronque, D20 amendée) : nouveau partiel
     `{node u, depth+1, score sérielle avec s, motif + [≈]}` (`≈` est un `RoleId`
     réservé, interné dans `new()` avec `assoc`) ;
   - `Diffuse` : comme `Follow(None)` mais le score est **divisé** par la somme des
     poids sortants (l'activation se partage, `marche.py::diffuser`) ;
   - `Compare(dim)` : voir B5.4.
2. **Score sérielle** : `1 / (1/score_parent + 1/w)` — au départ le parent a score ∞
   (`f32::INFINITY` : `1/∞ = 0`, donc le premier pas rend `w`). C'est 5.6.9.2.
3. **Parallèle** : si deux partiels atteignent le **même** nœud, on **additionne** leurs
   scores et on garde le motif du meilleur.
4. **Motif** : multiplier le score par `m.motif_confidence(&motif)` (B5.3 ; 1,0 si le
   motif est inconnu).
5. Écarter ce qui est sous `c.threshold` ; trier décroissant ; garder `c.width`.
6. Mettre `parent` à jour pour chaque nouveau nœud (**ne pas** écraser un parent
   existant : le premier chemin qui atteint un nœud est le plus court).

**Validation — `tests/walk.rs` :**
- **T5.1** `math → {science 0.8, physique 0.3}`, départ `[math]`, `Follow(None)`, seuil 0,5
  → `science` présent à 0,8, `physique` absent (le cas chiffré de 3.5.3.2).
- **T5.2** score sérielle : `a →2,0→ b →4,0→ c` ; deux pas → `c` à `1/(1/2+1/4) = 1,333`.
- **T5.3** parallèle : `a → b → d` (1,333) et `a → c → d` (0,75) → `d` à **2,083** (le
  cas T1.8 rejoué en deux pas de `Follow`).
- **T5.4** `max_depth = 1` : un seul pas, rien au-delà ; `width = 1` : un seul partiel.
- **T5.5** `Closest(2)` depuis `lynx` (base de 3.5.11.5) → `cat` et `wolf`, motif `[≈]`.
- **T5.6** le déroulé complet de 3.5.11.5 : deux `step` (`Follow(None)` + `Closest(2)`,
  puis `Follow(agent)`), largeur 2 → un partiel sur `hunt#7` de motif `[≈, agent]`.
- **T5.7** perf : sur la base T1.18, un `step` `Follow(None)` largeur 8 < 5 ms.

**Piège.** `step` ne décide **rien** : pas d'arrêt, pas de choix d'opération, pas de
région cible. Tout ça est passé en paramètre ou fait par l'appelant. Si tu te surprends
à écrire un `if` sur le sens d'un nœud, c'est Cortex qui déborde dans takalaya.

---

## B5.2 — La trace (remonter les parents) et la région cible

**`trace`.** `pub fn trace(f: &Frontier, node: NodeId) -> Vec<NodeId>` : suivre `parent`
depuis `node` jusqu'au départ, inverser. Avec les rôles : `trace_roles(m, f, node) ->
Vec<(NodeId, RoleId, NodeId)>` (chaque pas relu dans `outbound`).

**La région cible** (régime dirigé, 3.5.4.1). `pub fn proximity(m: &Memory, a: NodeId,
region: &[NodeId]) -> Score` = somme des `closest`-scores de `a` vers chaque nœud de la
région (le même calcul que `closest`, pour une paire). Cortex multiplie le score d'un
partiel par cette proximité ; takalaya ne fait que la calculer.

**Validation :**
- **T5.8** après T5.6, `trace(hunt#7)` = `[lynx, cat, hunt#7]` ; `trace_roles` donne
  `(lynx, ≈, cat), (cat, agent, hunt#7)`.
- **T5.9** `proximity(paris, [capital, france])` > `proximity(paris, [guitar])` sur une
  petite base construite à la main.

---

## B5.3 — La table des motifs (stockée, lisible, éditable — D24)

**Ce que c'est.** `motif → confiance`, la politique de parcours écrite en clair
(3.5.11.6). Stockée dans takalaya, avec le graphe, parce qu'un humain l'édite comme lui.

```rust
// Memory (entiers) :
motifs: HashMap<Vec<RoleId>, f32>                            // défaut 1,0, jamais stocké
pub fn set_motif_ids(&mut self, roles: Vec<RoleId>, confidence: f32)   // 1,0 = remove
pub fn motif_confidence(&self, roles: &[RoleId]) -> f32                // lue par step

// Takalaya (chaînes) :
pub fn set_motif(&mut self, roles: &[&str], confidence: f32)           // interne les rôles, délègue
pub fn motifs(&self) -> Vec<(Vec<&str>, f32)>                          // pour to_text et l'export
```

`Snapshot` : deux `Vec` parallèles (motifs aplatis + longueurs, confiances). `to_text`
gagne une section finale `motifs:` — une ligne par motif, `≈ agent 0.8`.

**Validation :**
- **T5.10** `set_motif(["≈","agent"], 0.8)`, `set_motif(["assoc","assoc","agent"], 0.15)` ;
  le déroulé de 3.5.11.6 (`lynx →assoc→ forest →assoc→ hunter →agent→ hunt#9`) passe
  **sous** `lynx ≈ cat →agent→ hunt#7` alors que ses poids bruts sont meilleurs.
- **T5.11** un motif inconnu vaut 1,0 et n'est **pas** dans la colonne ; `set_motif(…, 1.0)`
  retire l'entrée.
- **T5.12** `save`/`load` conservent la table ; `to_text` la montre.

**Piège.** La table est **lue** par `step` (facteur multiplicatif), jamais **modifiée**
par lui. L'ajustement à l'usage (renforcer/affaiblir, 3.5.11.6 `🔸`) est une écriture
que Cortex demande explicitement — `set_motif` — après qu'un humain a validé.

---

## B5.4 — `Compare` et le plan en arbre

**`Compare(dimension)`** (3.5.11.7). `pub fn compare(m: &Memory, a: NodeId, b: NodeId,
dim: RoleId, max_depth: Depth) -> Ordering3` avec
`enum Ordering3 { Greater, Less, Equal, Unknown }` :
1. si `a` et `b` ont tous deux une **quantité** sur `dim` (B4.5) : comparer les valeurs
   (même unité — sinon `Unknown`, la conversion est Cortex) ;
2. sinon chercher un **chemin d'ordre** borné (`max_depth` ≤ 3) : les événements
   comparatifs (B4.5, `greater`/`lesser`/`axis = dim`) atteignables depuis `a` et `b`,
   en passant par `is_a` (`claw →is_a→ blade`) ;
3. sinon `Unknown`.

**Le plan en arbre** (forme « procédure », 3.6.1). `pub fn plan(m: &Memory, goal: NodeId,
roles: &[RoleId], max_depth: Depth) -> Tree` : depuis `goal`, suivre les rôles donnés
(`requires`, `sequence`) en profondeur, en gardant l'**ordre** de `sequence` (par poids
décroissant à défaut d'ordre stocké — `🔸` à confirmer : si l'ordre doit être exact, une
colonne `rank` sur l'arête). Feuille = événement sans sous-étape. Détection de cycle
(`HashSet` des visités).

**Validation :**
- **T5.13** `lynx →weight→ kg (20)`, `cheetah →weight→ kg (50)` → `compare(lynx, cheetah,
  weight)` = `Less`.
- **T5.14** `gun`/`claw` sans quantité, avec `compare#1 { greater gun, lesser knife, axis
  lethality }` et `claw →is_a→ blade`, `blade ≈ knife` → `Greater` ; sans `compare#1` →
  `Unknown`.
- **T5.15** le plan « moyenne CSV » de 3.6.1 (construit à la main, 8 événements) → l'arbre attendu,
  feuilles dans l'ordre ; un cycle `a →requires→ b →requires→ a` ne boucle pas.

---

## Fin d'étape

- [ ] `tests/walk.rs` vert ; étapes 1–4 toujours vertes ; `walk.rs` ne touche aucun champ
      privé de `Memory` ; commit + push.
- [ ] Côté Cortex : `marche.py` réécrit comme politique sur ces primitives (étape 10).

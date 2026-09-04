# ÉTAPE 2 — Les liens typés (rôles) et le nœud-événement

**Objectif :** un lien porte un **rôle** (agent, patient, lieu…), et un **événement est
un nœud** (D1, sémantique néo-davidsonienne). C'est la forme qui débloque le catalogue
(familles A, B, E, F1 de `SPECS-GLOBALES.md` §3).

**Prérequis :** étape 1 verte (24/24).

> **⚠️ À réviser avant de coder (04/09/2026, `MODELE.md` §7.1) :** B2.2 s'écrit **générique** —
> `compound(tête, participants)` dans `Memory`, dédupliqué par squelette, appelé par `event()`
> **et** par `group()` (groupe nominal `chat bleu#1`). Les schémas (SPEC 2.8.5) sont le même mécanisme.

**Exercice de l'étape :** ingérer *« The United States Army built the dam in the
valley »* → un événement `build` avec `united states army →agent→`, `dam →patient→`,
`valley →lieu→` ; et la somme des rôles entre `army` et `build` redonne l'association
non typée. **Une source, deux lectures.**

**Où ça s'écrit (règle des couches, D33) :** la table des rôles (des chaînes) et les
enveloppes publiques dans **`Takalaya`** (`lib.rs`) ; la clé d'arête élargie et l'index
des squelettes (des entiers) dans **`Memory`** (`memory.rs`). Si un fichier dépasse
~600 lignes, découper — mais pas avant.

---

## Rappel : ce qui change dans l'arête (`MODELE.md` §2.2)

```
étape 1  :  nodes[math].outbound = { science → Edge{score 2.0} }              clé = cible
étape 2  :  nodes[cat].outbound  = { (eat, agent) → Edge{score 1.0} }          clé = (cible, rôle)
            nodes[mouse].outbound= { (eat, patient) → Edge{score 1.0} }
            nodes[eat].inbound   = { (cat, agent), (mouse, patient) }
```

Une arête `(source, rôle, cible, compte)` est **une entrée de plus dans la même
table** : la clé s'élargit, rien d'autre ne bouge.

---

## B2.1 — Le rôle sur le lien

**Ce que c'est.** Un rôle est un petit entier (`u8`, ~25 rôles PropBank), interné dans
une table `Roles` exactement comme les notions le sont dans `Symbols`. Le rôle **0 est
réservé** : `assoc`, l'association nue de l'étape 1.

**Ce que ça change dans le code.**

Côté **`Memory`** (entiers) :
- `pub type RoleId = u8;`
- la clé de `Node.outbound` passe de `NodeId` à `(NodeId, RoleId)` (cible, rôle) ;
  `Node.inbound` passe de `HashSet<NodeId>` à `HashSet<(NodeId, RoleId)>` (source, rôle).
- `set(source, role, target, count)` et `accumulate(...)` — un paramètre de plus,
  même logique ; `weight(source, role, target) -> Option<Count>` ;
  `links_by_role(source, role) -> Vec<(NodeId, Count)>` — la **tranche**.
- `closest` : les voisins communs se comptent **toutes clés confondues** (le rôle suit
  l'arête, la proximité reste sur l'association sommée — voir B2.3).

Côté **`Takalaya`** (chaînes) :
- `roles: Symbols` — une **seconde instance** de `Symbols` pour les rôles, avec
  `"assoc"` interné dans `new()` (id 0) ; un `as u8` avec garde `< 256`
  (`TakalayaError::TooManyRoles`, variante à ajouter).
- `accumulate_role(&mut self, source: &str, role: &str, target: &str, count: u32) -> Result<(), TakalayaError>`
  — interner (notions **et** rôle ; les refus montent des couches par `?`), déléguer. Idem `replace_role`,
  `weight_role`, `links_role` (traduits + triés, D19).
- L'étape 1 reste : `accumulate(s, t, w)` = `accumulate_role(s, "assoc", t, w)`.
  **Les 24 tests de l'étape 1 doivent rester verts sans être modifiés.**
- `Snapshot` (dans `lib.rs`) gagne `roles: Vec<u8>` parallèle à
  `sources/targets/weights`, et `role_names: Vec<String>`.

**Validation — tests à écrire dans `tests/roles.rs` :**

- **T2.1** `accumulate_role("army", "agent", "build", 1)` → `links_role("army", "agent")`
  = `[("build", 1)]` ; `weight_role("army", "agent", "build")` = `Some(1)`.
- **T2.2** deux rôles vers la même cible sont **deux** arêtes :
  `accumulate_role("build", "agent", "cat", 1)` et `accumulate_role("build", "patient", "mouse", 1)`
  → `link_count()` = 2 ; `links_role("build", "agent")` ne contient pas `mouse`.
- **T2.3** un rôle inconnu à la lecture : `links_role("army", "zzz")` → vide, pas d'erreur,
  **et n'a pas créé le rôle** (compter les rôles avant/après).
- **T2.4** l'étape 1 rejouée : `cargo test --test takalaya` toujours 20/20.
- **T2.5** persistance : `save` puis `load` conservent les rôles (`links_role` identiques).

**Piège.** Pas de seconde structure pour les rôles : c'est **la clé** de la même
table. Une `HashMap` séparée `(source, cible) → rôle` obligerait à maintenir deux
tables cohérentes — bug garanti.

---

## B2.2 — Le nœud-événement (néo-davidsonien)

**Ce que c'est.** Chaque verbe rencontré devient un **nœud** — un id de plus dans
`symbols` — et les rôles pointent vers lui. *« The cat eats the mouse »* :

```
e = "eat#1"   (un nom synthétique dans symbols, id 7 par exemple)
e     →is_a→    eat        1     ← ce que l'événement est
cat   →agent→   e          1
mouse →patient→ e          1
```

**Pourquoi un nom synthétique.** D8 dit : un nœud est un entier, jamais couplé à son
texte. Mais `to_text` doit pouvoir l'afficher. `"eat#1"` (verbe + `#` + compteur) est
lisible et impossible à confondre avec une notion normale (une notion ne contient pas
`#` : à faire refuser par `Symbols::intern` — variante `SymbolError::ForbiddenChar` à
ajouter, avec une porte `pub(crate) fn intern_synthetic` pour les noms `verbe#N` que la
façade fabrique elle-même — **T2.6**).

**Ce que ça change dans le code.**

Côté **`Memory`** : la table des squelettes, en entiers —
`skeletons: HashMap<Skeleton, NodeId>` où `Skeleton = (NodeId, Vec<(RoleId, NodeId)>)`
**trié** ; `find_skeleton(&self, &Skeleton) -> Option<NodeId>` et
`add_event(&mut self, Skeleton, event: NodeId)` (qui pose aussi l'arête `is_a`).

Côté **`Takalaya`** — elle orchestre, parce qu'elle seule peut nommer :
- `pub fn event(&mut self, verb: &str, participants: &[(&str, &str)]) -> Result<u32, TakalayaError>`
  où chaque participant est `(rôle, notion)`. Rend l'id de l'événement.
- Un compteur d'événements par verbe (pour le nom synthétique `eat#1`).
- **La déduplication (D1bis), dès maintenant :** deux appels à `event` avec le même
  squelette rendent **le même id**, et chaque arête de rôle prend +1 (accumulate,
  pas replace).

**L'algorithme de `event`.**

1. (`Takalaya`) interner le verbe, chaque rôle, chaque notion — les noms invalides
   (vide, `#`) sont refusés par `Symbols` lui-même (T2.6), le `?` remonte.
2. (`Takalaya`) construire le squelette : `(verbe_id, participants triés par (rôle_id, notion_id))`.
3. `memory.find_skeleton(...)` : trouvé → `e`. Sinon (`Takalaya`) `e = symbols.intern("verbe#N")`,
   puis `memory.add_event(squelette, e)` — qui pose `e →is_a→ verbe_id` à 1.
4. (`Memory`) pour chaque `(rôle_id, notion_id)` : accumuler `+1` sur `(notion_id, rôle_id, e)`.
5. Rendre `e`.

**Validation — `tests/events.rs` :**

- **T2.7** *« He gave her a book »* → `event("give", &[("agent","he"), ("patient","book"), ("beneficiary","her")])`
  ; `incoming_of(e)` (ou `participants(e)`) rend les **trois** rôles ensemble.
- **T2.8** passif = actif : `event("eat", &[("agent","cat"),("patient","mouse")])` appelé
  deux fois avec les participants **dans l'ordre inverse** → **même id**, et
  `weight_role("cat", "agent", "eat#1")` = `Some(2)`.
- **T2.9** deux squelettes différents → deux ids : `cat eat mouse` ≠ `mouse eat cat`.
- **T2.10** `to_text` montre `eat#1` avec sa ligne `is_a eat` (lisibilité de l'événement).

**Piège.** Le squelette doit être **trié** avant la recherche dans `skeletons`. Sans
tri, `[(agent, cat), (patient, mouse)]` et `[(patient, mouse), (agent, cat)]` sont deux
clés différentes, et T2.8 échoue — c'est exactement la fuite « l'ordre des mots
contamine la structure » que l'étape veut fermer.

---

## B2.3 — Les deux lectures d'origine unique

**Ce que c'est.** Depuis les mêmes arêtes typées, deux vues :

- **somme sur les rôles** → l'**association** non typée (ce qu'une notion *est*) ;
- **tranche par rôle** → le lien de **chemin** typé (ce qui *se passe*).

**Ce que ça change dans le code.** Une décision de sens sur `weight(s, t)` et
`links(s)` de l'étape 1 : `🔸` **ils sommentent tous les rôles**. Concrètement,
`weight("cat", "eat#1")` = agent 1 + (autres rôles éventuels). Et `links("cat")`
regroupe par cible en sommant.

> Les tests T1.x restent verts parce qu'à l'étape 1 il n'y a qu'un rôle (`assoc`) :
> la somme sur un seul rôle est la valeur elle-même.

**Validation :**
- **T2.11** après `accumulate_role("army","agent","build",1)` et
  `accumulate_role("army","patient","build",2)` : `weight("army","build")` = `Some(3)`,
  `weight_role("army","agent","build")` = `Some(1)`.
- **T2.12** `links("army")` = `[("build", 3)]` (une ligne, sommée), `links_role("army","agent")` = `[("build", 1)]`.

**Piège.** Ne matérialise **pas** l'association dans une table à part : c'est une
lecture. Si tu la stockes, tu dois la maintenir à chaque écriture.

---

## B2.4 — L'index inversé, par rôle

**Ce que c'est.** « Tous les événements où `mouse` joue un rôle » ; « tous les
participants de `eat#1` ». C'est `incoming` (D11) — **il existe déjà**. Cette brique
l'expose.

**Ce que ça change dans le code.**
- `Memory` : `incoming(&self, target: NodeId) -> Vec<(NodeId, RoleId, Count)>` — lit
  `inbound`, relit chaque poids dans `outbound` de la source. Non trié.
- `Takalaya` : `incoming_of(&self, target: &str) -> Vec<(&str, &str, u32)>` (traduit,
  tri D19) et `participants(&self, event: u32) -> Vec<(&str, &str, u32)>` — la même
  chose par id (un événement se désigne par l'id que `event` a rendu).

**Validation :**
- **T2.13** après la phrase du barrage, `incoming_of("build#1")` rend
  `army/agent`, `dam/patient`, `valley/lieu`.
- **T2.14** à l'échelle : 100 000 événements à 3 rôles, `incoming_of` < 1 ms (`#[ignore]`, release).

**Piège.** Rien à construire : si tu te surprends à écrire une seconde passe qui
« construit l'index », c'est que `set` n'écrit pas `incoming` correctement — retourne
au pas 3 de l'étape 1 (`set`).

---

## Fin d'étape

- [ ] `cargo test` complet vert : `takalaya` 20/20 + `roles` + `events`, perf en release.
- [ ] `SPECS-A-CADRER.md` : noter la décision B2.3 (somme sur les rôles) en **D34** — `✅` ou corrigée.
- [ ] commit + push.

# ÉTAPE 2 — Le profil par rôle, le composé, les occurrences

> **Réécrite le 4 septembre 2026** contre `REALISATION-FINALE.md` (D42–D48). L'ancienne
> version (clé `(cible, rôle)`, `chat →agent→ e`, noms synthétiques `eat#1`, table des
> squelettes) est remplacée. **⚠️ La direction est inversée** : le composé contient ses
> parties (D43).

**Objectif :** un lien de profil porte un **rôle** ; un **composé** (événement, groupe
nominal) est un nœud hash-consé qui contient ses parties ; chaque partie sait dans quels
composés elle apparaît. C'est la forme qui débloque le catalogue (familles A, B, E) et
tout le reste (3, 4, schémas) sans nouvelle structure.

**Prérequis :** étape 1 verte (24/24). **Les 24 tests de l'étape 1 restent verts sans être
modifiés** à chaque brique.

**Exercice de l'étape :** *« The United States Army built the dam in the valley »* →
`build{agent: army{attribut: united_states}, patient: dam, lieu: valley}` ; `weight_role
("army", "agent", "build")` = 1 (projection sur la tête) ; `matching(build, [(patient,
dam)])` trouve l'événement ; la somme des rôles entre `army` et `build` redonne
l'association non typée. **Une source, deux lectures.**

**Où ça s'écrit (D33) :** les entiers dans `Memory` (`memory.rs` — profil par rôle,
squelette, empreinte, occurrences, table des rôles) ; les chaînes et l'allocation d'ids
dans `Symbols`/`IdSpace` (`symbols.rs`) ; l'orchestration (`compound`, `event`, `group`)
dans `Takalaya` (`lib.rs`). Découper `memory.rs` en `memory/{profile,compound}.rs` s'il
dépasse ~600 lignes — pas avant.

---

## Rappel : la forme cible (MODELE §2.2)

```
étape 1 :  nodes[math].outbound = { science → Edge{count 2, pmi} }                      un rôle implicite
étape 2 :  nodes[math].outbound = { assoc: { science → Edge{2} }, identité: { science → Edge{1} } }
           nodes[e1] = { head: Some(build), parts: [(agent, g1), (lieu, valley), (patient, dam)], count: 1,
                         outbound: {}, occurrences: {} }
           nodes[dam].occurrences = { patient: {e1} }        nodes[build].occurrences = { kind: {e1} }
           nodes[army].outbound  = { agent: { build → Edge{1} } }                     ← projection (D44)
           nodes[g1].outbound    = { agent: { build → Edge{1} } }
```

---

## B2.1 — Le profil par rôle et la table des rôles

**Ce que c'est.** Un rôle est un `u16` (`RoleId`), index dans `Memory.roles: Vec<NodeId>` :
chaque rôle est **une notion** (elle a ses étiquettes par langue). Réservés, posés dans
`Memory::new()` dans cet ordre : `0 kind`, `1 assoc`, `2 is_a`, `3 dénote`, `4 de`,
`5 traduit`, `6 ≈`, `7 instance`, `8 exception`, `9 polarité`, `10 modalité`, `11 temps`,
`12 aspect`, `13 quant`, `14 nombre`, `15 cmp`, `16 contexte`, `17 tête`. Mais `Memory`
ne connaît pas les chaînes : c'est la façade qui, dans `Takalaya::new()`, interne ces 18
noms comme notions et appelle `memory.register_role(notion_id)` dans l'ordre — **T2.1
vérifie l'ordre**.

**Ce que ça change dans le code.**

`Memory` :
- `pub type RoleId = u16;` ; `Edge { count: Count, pmi: PMI }` — **`node` et `depth`
  retirés** (la cible est la clé) ;
- `Node.outbound: FxHashMap<RoleId, FxHashMap<NodeId, Edge>>` ;
  `Node.inbound: FxHashMap<RoleId, Occurrences>` avec
  `enum Occurrences { Open(FxHashSet<NodeId>), Frozen(Box<[NodeId]>) }` — à l'étape 2 on
  n'écrit que `Open` ; `Frozen` arrive avec le gel (étape 8) ; écrire dès maintenant
  `fn contains(&self, id) -> bool` et `fn iter(&self)` sur l'enum pour ne pas y revenir ;
- `set(s, r, t, count)`, `accumulate(s, r, t, count)`, `weight(s, r, t)`,
  `links(s, r) -> Vec<(NodeId, Count)>` (la tranche), `links_all(s) -> Vec<(RoleId, NodeId,
  Count)>` ; `register_role(notion) -> RoleId` (garde `< 65 536`, `MemoryError::TooManyRoles`) ;
- `closests(s)` : les voisins communs se comptent **par rôle** — `chat →agent→ courir` et
  `renard →agent→ courir` sont un voisin commun ; `agent` contre `patient` non (D50, §4.1).
  L'harmonique est inchangée ; la boucle externe itère `outbound` rôle par rôle et
  `inbound[r]` du voisin ;
- `update_pmi` / `global_pmi_update` : les marges somment **tous les rôles** du profil
  (m(x) = Σ_r sortant + entrant) ; le PMI est par arête `(s, r, t)`.

`Takalaya` :
- `accumulate_role(&mut self, source: &str, role: &str, target: &str, count) -> Result<(), TakalayaError>`
  — interner la source et la cible comme notions (étape 1), **résoudre le rôle** :
  `role_id(role)` = la notion du rôle si elle existe et est enregistrée, sinon l'interner et
  l'enregistrer ; idem `replace_role`, `weight_role`, `links_role` (traduits, tri D19) ;
- l'étape 1 reste : `accumulate(s, t, w)` = `accumulate_role(s, "assoc", t, w)` ; `weight(s, t)`
  et `links(s)` **somment tous les rôles** (B2.3).

**Validation — `tests/roles.rs` :**
- **T2.1** `Takalaya::new()` : `role_id("kind") == 0`, `role_id("assoc") == 1`, … `role_id("tête") == 17`.
- **T2.2** `accumulate_role("army", "agent", "build", 1)` → `links_role("army", "agent")` =
  `[("build", 1)]` ; `weight_role("army", "agent", "build")` = `Some(1)` ; `weight_role("army",
  "patient", "build")` = `None`.
- **T2.3** deux rôles vers la même cible sont deux arêtes : `global_links_count()` = 2 ;
  `links_role("build", "agent")` ne contient pas `mouse` ; `weight("army", "build")` = la somme.
- **T2.4** un rôle inconnu à la lecture (`links_role("army", "zzz")`) → vide, et **n'a pas
  créé** de notion ni de rôle (compter avant/après).
- **T2.5** `closests` par rôle : `chat →agent→ courir`, `renard →agent→ courir`, `souris
  →patient→ courir` → `closests("chat")` contient `renard`, **pas** `souris`.
- **T2.6** persistance : `save`/`load` conservent rôles, table des rôles, profils.
- **T2.7** l'étape 1 rejouée : `cargo test --test takalaya` 20/20 + perfs.

**Piège.** Ne stocke pas le rôle dans une seconde table `(source, cible) → rôle` : deux
tables à tenir cohérentes, bug garanti. Le rôle est la **première clé** du profil.

---

## B2.2 — Le composé : squelette, empreinte, hash-consing (D42)

**Ce que c'est.** Un composé est un nœud avec `head: Some(tête)` et `parts` triées ;
son identité est l'empreinte de `(head, parts)`. `courir{agent: g1, après: g2}` et
`chat{attribut: bleu}` sont le même objet ; « il pleut » = `pleuvoir{}`.

**Ce que ça change dans le code.**

`Memory` :
- `Node` gagne `head: Option<NodeId>`, `parts: Box<[(RoleId, NodeId)]>`, `count: Count`,
  `occurrences: FxHashMap<RoleId, Occurrences>` ;
- `pub struct Skeleton { head: NodeId, parts: Vec<(RoleId, NodeId)> }` avec
  `Skeleton::canonical(head, parts)` (trie par `(rôle, id)`, garde les doublons — « chat et
  chien » = deux `(agent, ·)`) et `fingerprint(&self) -> u128` — sérialiser `head` puis chaque
  `(rôle, id)` en octets little-endian, hacher en 128 bits (`xxhash-rust` `xxh3_128`, ou deux
  `FxHasher` à graines distinctes concaténés — le second suffit à l'étape 2) ;
- `skeletons: FxHashMap<u128, SmallVec<[NodeId; 1]>>` (ou `Vec<NodeId>` si tu ne veux pas
  de crate : un `Vec` de longueur 1 presque toujours) ;
- `find(&self, sk: &Skeleton) -> Option<NodeId>` : empreinte, puis pour chaque candidat
  **comparer** `nodes[id].head == Some(sk.head) && nodes[id].parts[..] == sk.parts[..]` ;
- `insert_compound(&mut self, id: NodeId, sk: Skeleton, count: Count) -> Result<(), MemoryError>`
  : chaque partie doit exister (`MemoryError::NENode`) ; poser `head`, `parts`, `count` ;
  `nodes[p].occurrences[r].insert(id)` pour chaque partie ; `nodes[head].occurrences[kind]
  .insert(id)` ; `skeletons[fp].push(id)` ; puis la **projection** (B2.3) ;
- `bump(&mut self, id, count)` : `count += count` et la projection ;
- `skeleton_of(&self, id) -> Option<Skeleton>` ; `is_compound(id) = head.is_some()`.

`Takalaya` (elle seule alloue) :
- `pub fn compound(&mut self, head: &str, parts: &[(&str, &str)], count: Count) -> Result<(NodeId, bool), TakalayaError>`
  — chaque partie est `(rôle, notion)` ; interner tête, rôles, notions ; `Skeleton::canonical` ;
  `memory.find` → `bump` ; sinon `id = ids.next()` puis `insert_compound`. Rend `(id, créé)`.
- `pub fn compound_ids(&mut self, head: &str, parts: &[(&str, NodeId)], count) -> …` — les
  parties sont des ids (un composé n'a pas de nom) ; `compound` passe par lui.
- `event(verbe, participants)` et `group(nom, modificateurs)` sont deux **alias** de
  `compound` — même code, deux noms lisibles.
- `IdSpace { next: AtomicU32 }` dans `symbols.rs` ; `Symbols::intern` l'utilise ; la façade
  aussi. **⚠️ C'est la refonte de `Symbols`, faite UNE fois, dans sa forme finale (D48)** :
  `langs: Vec<String>` (une seule langue à l'étape 2, `"fr"` = `LangId 0`, posée dans
  `new()`), `by_string: FxHashMap<(LangId, Box<str>), NodeId>`, `text: FxHashMap<NodeId,
  (LangId, Box<str>)>` (creux : un composé n'a pas de texte). `intern(name)` = `intern_in(0,
  name)` ; `name(id)` rend `None` pour un composé. **L'étape 7 n'ajoute que des langues** —
  elle ne retouche ni la clé ni les tables. Règle de toute la roadmap : **on ne retouche
  jamais deux fois la même structure** ; si une brique t'y oblige, c'est la roadmap qui
  est fausse — signale-le avant de coder.
- `to_text` : un composé s'affiche par son squelette, récursivement, avec ses parties
  triées : `courir{agent: chat{attribut: bleu}, après: souris{attribut: vert}}`, et sa
  ligne de profil dessous comme pour toute notion.

**L'algorithme de `compound`** — 1) interner (les noms invalides remontent par `?`) ;
2) `Skeleton::canonical` ; 3) `find` → trouvé : `bump(id, count)`, rendre `(id, false)` ;
4) sinon `id = ids.next()` ; `insert_compound(id, sk, count)?` ; rendre `(id, true)`.

**Validation — `tests/compounds.rs` :**
- **T2.8** `compound("eat", [("agent","cat"), ("patient","mouse")], 1)` deux fois, la seconde
  avec les participants **dans l'ordre inverse** → même id, `créé` = `true` puis `false`,
  `count(id)` = 2 (lecture `compound_count(id) -> Option<Count>`).
- **T2.9** `cat eat mouse` ≠ `mouse eat cat` (deux ids) ; `chat{attribut: bleu}` ≠ notion
  `chat` ; `pleuvoir{}` ≠ notion `pleuvoir` (`is_compound` vrai / faux).
- **T2.10** `skeleton_of(find(sk)) == sk` ; une partie inexistante → `Err(Memory(NENode))`
  et **rien n'a été créé** (`notion_count`, `skeletons.len()` inchangés).
- **T2.11** `to_text` montre `eat{agent: cat, patient: mouse}` ; un composé n'a pas de nom
  (`name(id)` = `None`) et `notion_count` ne le compte pas.
- **T2.12** `save`/`load` : squelettes, empreintes, occurrences, comptes conservés ;
  `find` fonctionne après `load` (l'index est reconstruit **ou** sérialisé — au choix, mais
  T2.12 le prouve).

**Piège.** Trier **avant** d'empreindre, et comparer **après** avoir trouvé l'empreinte :
sans le tri, T2.8 échoue ; sans la comparaison, une collision fusionne deux événements en
silence — invisible en test, catastrophique en production.

---

## B2.3 — La projection sur les têtes et les deux lectures (D44)

**Ce que c'est.** Chaque occurrence d'un composé nourrit le **profil** de ses parties :
`x →r→ head` pour chaque `x` de la chaîne des têtes de la partie. Et depuis le même
profil, deux vues : la **somme sur les rôles** (l'association, ce qu'une notion *est*) et
la **tranche par rôle** (ce qui *se passe*).

**Ce que ça change dans le code.** Dans `insert_compound` et `bump` :

```
pour chaque (r, p) de parts :
    x = p
    boucle :
        set/accumulate profil : x →r→ head  (+count)      ← outbound[r] de x, inbound[r] de head, marges
        si nodes[x].head est None : sortir
        x = nodes[x].head                                  ← le groupe → son nom ; l'événement → son verbe
```

Décision de sens (ex-D34, **✅**) : `weight(s, t)` et `links(s)` de l'étape 1 **somment
tous les rôles** ; à l'étape 1 il n'y a que `assoc`, donc rien ne change pour T1.x.
L'association entre co-participants (`chat →assoc→ souris`) n'est **pas** écrite par
`compound` : c'est l'extracteur qui la pose s'il la veut (`accumulate`).

**Validation :**
- **T2.13** `g = group("army", [("attribut","united_states")])` puis `event("build",
  [(agent, g), (patient, dam)])` → `weight_role("army", "agent", "build")` = `Some(1)` **et**
  `weight_role_id(g, agent, "build")` = `Some(1)` ; `weight_role("united_states", "agent",
  "build")` = `None` (le modificateur n'est pas une tête).
- **T2.14** `weight("army", "build")` = agent 1 + patient 2 après un second événement ;
  `links("army")` = `[("build", 3)]` ; `links_role("army", "agent")` = `[("build", 1)]`.
- **T2.15** les marges : après T2.13, `m(build)` entrant = 2 (`g` et `army`) — lu via
  `global_pmi_update` puis `pmi` non nul sur les deux arêtes.

**Piège.** Ne matérialise pas l'association dans une table à part ; et n'oublie pas la
chaîne des têtes — sans elle, le profil de `army` reste vide (T2.13 échoue).

---

## B2.4 — Les occurrences et la subsomption (D47)

**Ce que c'est.** « Tous les événements où `dam` est patient » = `occurrences[patient]`
de `dam` — **écrit par `insert_compound`, rien à construire**. « Un chat court-il après
une souris ? » = `matching`.

**Ce que ça change dans le code.**
- `Memory::occurrences(&self, id, role) -> Vec<NodeId>` ; `Memory::participants(&self,
  compound) -> &[(RoleId, NodeId)]` (= `parts`) ;
- `Memory::matching(&self, head: Option<NodeId>, parts: &[(RoleId, NodeId)], forbidden: &[(RoleId, NodeId)]) -> Vec<NodeId>`
  — l'algorithme de `REALISATION-FINALE.md` §2.2 : pour chaque contrainte, l'ensemble
  `occurrences[r]` de `p` ∪ ceux des composés de `occurrences[kind]` de `p` (un niveau à
  l'étape 2, deux à l'étape 3) ; trier par taille ; intersecter par `contains` sur le plus
  petit ; filtrer par `head` et par absence des `forbidden` dans `parts` ;
- `Takalaya::matching(&self, head: Option<&str>, parts: &[(&str, &str)], forbidden: &[(&str, &str)]) -> Vec<NodeId>`
  traduit ; `Takalaya::occurrences_of(&self, notion: &str, role: &str) -> Vec<NodeId>` ;
  `participants(&self, compound: NodeId) -> Vec<(&str, String)>` (le nom de la partie, ou
  son squelette rendu si c'est un composé).

**Validation :**
- **T2.16** après la phrase du barrage, `occurrences_of("dam", "patient")` = `[e]` ;
  `participants(e)` rend les trois rôles.
- **T2.17** `matching(Some("build"), [("patient","dam")], [])` = `[e]` ; avec
  `[("patient","dam"), ("lieu","valley")]` = `[e]` ; avec `("lieu","river")` = `[]`.
- **T2.18** `matching(None, [("agent","army")], [])` trouve l'événement dont l'agent est le
  **groupe** `army{united_states}` (via `occurrences[kind]` de `army`).
- **T2.19** à l'échelle (`#[ignore]`, release) : 100 000 événements à 3 rôles,
  `matching` à 2 contraintes < 1 ms ; `occurrences_of` < 1 ms.

**Piège.** Si tu te surprends à écrire une passe qui « construit l'index des
occurrences », c'est que `insert_compound` ne les écrit pas — retourne à B2.2.

---

## Fin d'étape

- [ ] `cargo test` complet vert : `takalaya` 20/20 + perfs, `roles`, `compounds` ; T2.19 en release.
- [ ] `SPECS-A-CADRER.md` : D42–D44, D47, D48 marqués « codés » ; la table des rôles
      réservés confirmée dans son ordre.
- [ ] commit + push.

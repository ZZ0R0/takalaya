# ÉTAPE 3 — La réification (une partie est un composé) et les détours

> **Réécrite le 4 septembre 2026** contre `REALISATION-FINALE.md` (D42, D43, D47). Presque
> tout est **gratuit** après l'étape 2 : une partie est un id, un composé est un id.

**Objectif :** une partie d'un composé peut être un composé. Les propositions enchâssées
cessent de s'échapper comme des faits ; la récursion n'a pas de borne ; les cycles sont
**impossibles par construction**.

**Prérequis :** étape 2 verte. **Couvre :** famille D entière (croyance, rapport,
complétive, relative, récursion) ; B2 (épithète) et D4 (relative) comme parties de groupes.

**Exercice de l'étape :** *« Scientists believe that the earth is warming »* →
`believe{agent: scientists, patient: warm{agent: earth, aspect: en_cours}}`, et
`warm{earth}` **n'est pas** de premier plan. Puis *« I think that she knows that he
lied »* → trois niveaux.

---

## B3.1 — Une partie est un composé

**Ce que c'est.** `compound_ids("believe", [("agent", scientists_id), ("patient", w)], 1)`
où `w` est l'id de `warm{…}`. Sur la machine : **rien de neuf** — `insert_compound`
exige seulement que `w` existe (I2).

**Ce que ça change dans le code.** Deux lectures :
- `Memory::is_top_level(&self, id) -> bool` : vrai si `is_compound(id)` et
  `occurrences` de `id` est vide **pour tout rôle sauf `kind`** (un composé de premier
  plan n'est la partie de personne) ;
- `Memory::depth(&self, id) -> usize` : 0 si premier plan ; sinon 1 + le **minimum** des
  `depth` de ses contenants (un événement cité par deux phrases prend la plus courte).
  Termine toujours : les contenants ont été créés **après** lui (I2), donc l'id d'un
  contenant est plus grand — pas de cycle possible ;
- `Takalaya::top_level(&self, verb: &str) -> Vec<NodeId>` : `occurrences[kind]` du verbe
  filtré par `is_top_level` — c'est l'aide de test de T3.3.

**Validation — `tests/reification.rs` :**
- **T3.1** `w = compound("warm", [("agent","earth")])`, `b = compound_ids("believe",
  [("agent", sci), ("patient", w)])` → `is_top_level(w)` faux, `is_top_level(b)` vrai.
- **T3.2** `participants(b)` contient `(patient, warm{agent: earth})` rendu ; en suivant `w`
  on lit `(agent, earth)`.
- **T3.3** « la terre se réchauffe-t-elle ? » = `top_level("warm")` filtré `matching(Some
  ("warm"), [("agent","earth")], [])` → **vide**. Teste l'absence, pas seulement la présence.
- **T3.4** trois niveaux : `depth(lie)` = 2, `depth(know)` = 1, `depth(think)` = 0.
- **T3.5** cycles impossibles : il n'existe **aucune** séquence d'appels de l'API qui
  crée `a` contenant `b` contenant `a` — le test montre qu'une partie doit avoir un id
  **avant** l'appel (`compound_ids` avec un id non alloué → `Err(NENode)`), et qu'un
  composé ne se modifie pas après coup (pas de `add_part`). `depth` ne boucle donc jamais.
  `MemoryError::Cycle` **n'existe pas** (ex-D35 : sans objet).

**Piège.** Ne pas ajouter une méthode « modifier un composé » pour faire plaisir à un cas
d'usage : c'est l'invariant I1 qui rend T3.5 gratuit. Modifier = créer un autre composé.

---

## B3.2 — Les détours sont des parties du groupe

**Ce que c'est.** *« The cat eats the blue mouse »* : `eat{agent: cat, patient:
mouse{attribut: blue}}`. Le détour (`attribut: blue`) est une partie du **groupe**
`mouse{blue}` — **pas** une arête de la classe `mouse` (⚠️ corrige l'ancienne B3.3,
MODELE §7.1 : sinon la phrase apprend « les souris sont bleues » et perd *quelle* souris).
La classe `mouse` reçoit, elle, la projection D44 : `mouse →patient→ eat +1`.

**Ce que ça change dans le code.** Rien à stocker. Lectures :
- `Memory::detours(&self, id) -> Vec<(RoleId, NodeId)>` = les parties d'un groupe dont
  le rôle n'est pas un rôle de participant (la façade fournit l'ensemble des rôles « de
  qualification » : `attribut`, `quant`, `nombre`, `cmp`, `contexte`… — construit à
  l'internement des réservés, extensible) ;
- la relative (D4) : *« the cat that sleeps »* = `cat{attribut: sleep{agent: cat}}` — un
  groupe dont une partie est un événement dont une partie est la classe : aucun cycle (la
  classe `cat` n'est pas le groupe `cat{…}`).

**Validation :**
- **T3.6** `g = group("mouse", [("attribut","blue")])` + `event("eat", [(agent, cat),
  (patient, g)])` → `detours(g)` = `[(attribut, blue)]` ; `participants(eat…)` contient `g`
  et **pas** `blue` ; `weight_role("mouse", "patient", "eat")` = `Some(1)` (projection) ;
  `weight_role("blue", "patient", "eat")` = `None`.
- **T3.7** la relative : `matching(Some("eat"), [("agent","cat")], [])` ne confond pas le
  groupe `cat{attribut: sleep{…}}` avec la classe ; `matching` via `occurrences[kind]` de
  `cat` le trouve quand même (deux niveaux de descente, D47).

**Piège.** Un détour n'est pas un autre type d'objet (SPEC 2.4.4) : une partie, un rôle.

---

## Fin d'étape

- [ ] tests 1, 2, 3 verts ; commit + push.
- [ ] `SPECS-A-CADRER.md` : ex-D35 (cycles) rayé — impossible par construction ; ex-D36
      (`HashSet` d'événements) rayé — `is_compound = head.is_some()`.

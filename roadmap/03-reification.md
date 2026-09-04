# ÉTAPE 3 — La réification (arguments structurés) et les détours

**Objectif :** une arête peut pointer vers **une assertion** (un événement), pas
seulement vers une notion. Les propositions enchâssées cessent de s'échapper comme des
faits. Presque gratuit après B2.2 : un événement est déjà un id.

**Prérequis :** étape 2 verte.

> **⚠️ À réviser avant de coder (04/09/2026, `MODELE.md` §7.1) :** B3.3 — le détour
> (`attribut`) pend au **groupe nominal** (`souris verte#1`), pas à la classe `souris`.

**Couvre :** famille D entière (croyance, rapport, complétive, relative, récursion) ;
B2 (adjectif épithète), D4 (relative) pour les détours.

**Exercice de l'étape :** *« Scientists believe that the earth is warming »* →
`scientists →believe→ [earth → warm]`, et `earth → warm` **n'est pas** un fait de
premier plan. Puis *« I think that she knows that he lied »* → trois niveaux.

---

## B3.1 — Une cible peut être un événement

**Ce que c'est.** Sur la machine, rien de neuf : `event("believe", &[("agent",
"scientists"), ("patient", ???)])` — le patient est **l'id** de `warm#1`, pas un nom.

**Ce que ça change dans le code.**

- Une variante de `event` (façade) qui accepte des **ids d'événements** comme
  participants : `pub fn event_ids(&mut self, verb: &str, participants: &[(&str, u32)]) -> Result<u32, TakalayaError>`
  — le verbe et les rôles restent des chaînes (c'est la façade qui nomme), seuls les
  participants sont des ids. `event(&str…)` (étape 2) interne ses notions puis passe
  par le même chemin.
- Savoir si un id est un événement : `pub fn is_event(&self, id: u32) -> bool`. Deux
  mondes : un `HashSet<u32>` des événements (une colonne creuse, comme à l'étape 4),
  ou tester `outgoing[id]` pour une arête `is_a`. **Le `HashSet`** : lecture O(1), et
  c'est la première colonne creuse — la machinerie de l'étape 4 commence ici.
- `pub fn is_top_level(&self, event: u32) -> bool` : vrai si **aucune** arête de rôle
  n'a cet événement pour cible **depuis un autre événement**. Se lit dans `incoming[event]` :
  pour chaque `(source, rôle)`, si `is_event(source)` → pas de premier plan.

**Validation — `tests/reification.rs` :**

- **T3.1** la phrase `believe` : `w = event("warm", [("agent","earth")])`,
  `b = event_ids(believe, [(agent, scientists), (patient, w)])` →
  `is_top_level(w)` = **faux**, `is_top_level(b)` = **vrai**.
- **T3.2** `participants(b)` contient `(scientists, agent)` et `(warm#1, patient)` ; en
  suivant `warm#1` on lit `(earth, agent)`.
- **T3.3** « la terre se réchauffe-t-elle ? » = « existe-t-il un événement `warm` de
  premier plan avec `earth` agent ? » → **non**. Écrire une aide de test
  `top_level_events(verb) -> Vec<u32>` (filtre `is_top_level` sur les événements dont
  `is_a` = verbe) et vérifier qu'elle est vide.

**Piège.** C'est **le** test qui sépare un graphe de savoir sérieux d'un tas de
faits. Si `earth → warm` fuit au premier plan, le graphe affirme une croyance comme
une vérité. **Teste explicitement l'absence** (T3.3), pas seulement la présence.

---

## B3.2 — La récursion sans limite

**Ce que c'est.** Un événement-argument contient un événement-argument, sans
profondeur fixée : `think → [she → know → [he → lie]]`.

**Ce que ça change dans le code.** Rien de structurel — l'id pointe vers l'id. Une
lecture en plus : `pub fn depth(&self, event: u32) -> usize` (0 = premier plan) —
remonter `incoming` d'événement en événement jusqu'au premier plan.

**Validation :**
- **T3.4** trois niveaux : `depth(lie#1)` = 2, `depth(know#1)` = 1, `depth(think#1)` = 0 ;
  seul `think#1` est `is_top_level`.
- **T3.5** cycles : construire `a` dont le patient est `b` dont le patient est `a`.
  **Décision à prendre et tester :** `🔸` **`Memory` refuse** (`MemoryError::Cycle`,
  variante à ajouter) quand l'arête de rôle demandée fermerait un cycle d'événements
  (le participant-événement atteint déjà l'événement visé en remontant `incoming`).
  C'est un invariant du graphe, donc il vit dans `Memory` (D33) — la façade ne fait
  que remonter l'erreur. `depth` ne boucle donc jamais.

**Piège.** `depth` sur un graphe cyclique boucle à l'infini. D'où T3.5 **avant**
d'écrire `depth`.

---

## B3.3 — Les détours (ramifications)

**Ce que c'est.** *« The cat eats the blue mouse »* : ligne principale `cat → eat →
mouse`, détour `mouse →attribut→ blue`. Sur la machine, un détour est **une arête de
rôle comme une autre** (`attribut`, `qualifie`), dont la cible n'est pas un événement.

**Ce que ça change dans le code.** Rien à stocker. Une lecture :
`Memory::detours(&self, notion: NodeId, detour_roles: &HashSet<RoleId>) -> Vec<(NodeId, RoleId, Count)>`
— les arêtes sortantes dont le rôle est dans l'ensemble passé ; et côté `Takalaya`,
l'ensemble des rôles « de qualification » (`attribut`, `qualifie`, `possession`),
construit à l'internement, plus l'enveloppe `detours(&str)` traduite.

**Validation :**
- **T3.6** `accumulate_role("mouse", "attribut", "blue", 1)` + l'événement `eat` →
  `detours(mouse)` = `[("blue", "attribut", 1)]`, et `participants(eat#1)` **ne contient pas** `blue`.

**Piège.** Un détour n'est pas un autre type d'objet (SPEC-ARCHITECTURE 2.4.4). Pas
de structure spéciale — une arête, lue différemment.

---

## Fin d'étape

- [ ] tous les tests verts (1, 2, 3) ; commit + push.
- [ ] `SPECS-A-CADRER.md` : **D35** (cycles refusés à la construction), **D36** (le `HashSet` d'événements = première colonne creuse).

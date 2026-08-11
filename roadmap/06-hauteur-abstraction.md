# ÉTAPE 6 — Les calques de hauteur (abstraction)

**Objectif :** rendre le savoir **intelligent** sans le rendre opaque — les schémas
d'abstraction (SPEC-ARCHITECTURE 2.8). **Un seul graphe poreux** : chaque nœud a une
hauteur, les liens traversent les hauteurs, un nœud peut vivre à plusieurs hauteurs.

> **Rappel du partage des rôles.** takalaya **stocke et parcourt** les schémas.
> **Comment les induire** (quels schémas, intelligemment) est un problème **Cortex**
> (SPEC-ARCHITECTURE 2.8.7, `⬜`), pas takalaya. Cette étape ne construit pas l'induction ;
> elle construit la **capacité à porter** ce que l'induction produira.

## B6.1 — La hauteur d'abstraction

**Ce que c'est :** une étiquette `hauteur` sur chaque nœud — un entier : 0 = instance
concrète, plus haut = plus abstrait (SPEC-ARCHITECTURE 2.8.3).

**Pourquoi :** distinguer une instance (`cat`) d'un type (`animal`, h1) d'un schéma
(`[animal] mange [food]`, h2), dans le même graphe.

**Dépend de :** B1 (c'est une étiquette sur le nœud, comme le sera la portée).

**Ce qu'elle stocke :** une colonne `hauteur` (`u8`) par nœud. C'est **la même machinerie
qu'une étiquette de portée** — rien de neuf dans la forme (SPECS-GLOBALES §2.5).

**Ce qu'elle expose :** lire/écrire la hauteur d'un nœud ; filtrer les nœuds par hauteur.

**Validation :** `cat` a hauteur 0, `animal` hauteur 1, un schéma hauteur 2 ; une requête
« tous les nœuds de hauteur ≥ 1 » les remonte.

**Piège :** un nœud **partagé** (comme `eat`, présent en concret et en schéma) n'a pas deux
hauteurs — c'est **un** nœud, référencé aux deux niveaux (le « sauf si », 2.8.4). La
hauteur d'un nœud est celle de son niveau de définition ; ce sont les **liens** qui
traversent, pas le nœud qui se duplique.

**Specs & cours :** SPEC-ARCHITECTURE 2.8.3–2.8.4 ; SPECS-GLOBALES §2.5.

## B6.2 — Les liens inter-hauteur et les nœuds-schémas

**Ce que c'est :** deux types de lien qui traversent les hauteurs :
- `is-a` : `cat` (h0) →is-a→ `animal` (h1) — la hiérarchie de types.
- `couvre` : un schéma (h2) → les instances qu'il résume (h0).

Un **schéma** est un nœud de hauteur > 0 dont les arêtes portent des **variables typées**
(`[animal] →eat→ [food]`) et qui `couvre` ses instances (SPEC-ARCHITECTURE 2.8.2).

**Pourquoi :** le schéma **garde l'idée** derrière la donnée, **assemble** les triplets en
une unité réutilisable, **généralise** (via `is-a` : `lynx` étant un animal, le schéma
s'applique), et **reste auditable** (via `couvre` : on liste les instances et on juge).

**Dépend de :** B6.1, B2.1 (ce sont des arêtes typées).

**Ce qu'elle stocke :** des arêtes `is-a` et `couvre` — des liens typés comme les autres,
juste entre nœuds de hauteurs différentes. Un schéma référence des **types** (nœuds h1)
dans ses rôles au lieu d'instances.

**Ce qu'elle expose :** créer un schéma ; le lier à ses instances (`couvre`) ; lire les
instances d'un schéma ; lire les types d'une notion (`is-a`).

**Validation :**
- créer `S1 = [animal] →eat→ [food]` (h2), le lier par `couvre` à `cat→eat→mouse`,
  `dog→eat→bone` (h0) ; lire `S1` → remonte ses instances.
- `lynx →is-a→ animal` ; une requête « `S1` s'applique-t-il à `lynx` ? » → oui, via `is-a`,
  **même si `lynx→eat→…` n'a jamais été vu** (la généralisation, vérifiable par la règle).
- mesure d'auditabilité (5.6.6) : tirer 100 instances d'un schéma, un humain lit, ≥ 80 %
  de « oui la règle tient ».

**Piège :** ne duplique pas `eat` en `eat_concret` et `eat_abstrait` — c'est **le même
nœud** (2.8.4). Seuls les **arguments** s'abstraient (`cat` → `animal`), via `is-a`.

**Specs & cours :** SPEC-ARCHITECTURE 2.8.2, 2.8.4, 5.6.6 ; SPECS-GLOBALES §2.5.

## B6.3 — La navigation entre hauteurs

**Ce que c'est :** les primitives de parcours vertical pour le raisonneur — **monter**
(instance → schéma via `couvre⁻¹`), **appliquer** un schéma, **descendre** (schéma →
instances via `couvre`), suivre `is-a` (SPEC-ARCHITECTURE 2.8.6).

**Pourquoi :** le raisonnement devient une navigation entre niveaux (généraliser →
appliquer une règle lisible → spécialiser), ni marche gloutonne ni boîte noire.

**Dépend de :** B6.2, B5 (le parcours horizontal).

**Ce qu'elle expose :** `monter(nœud)` → ses schémas ; `descendre(schéma)` → ses instances ;
`types(nœud)`, `instances(type)` via `is-a`.

**Validation :** depuis `cat→eat→mouse`, monter → `S1` ; depuis `S1`, descendre → toutes
ses instances ; de `S1` + `lynx is-a animal`, produire l'inférence `lynx eat [food]`.

**Piège :** le **sélecteur de calques** (quelle hauteur lire selon le sujet) est une
**forme d'intelligence Cortex** (3.5.5), pas une règle takalaya. takalaya expose les
mouvements ; Cortex décide lesquels faire.

**Specs & cours :** SPEC-ARCHITECTURE 2.8.6, 3.5.5 ; SPECS-GLOBALES §4.9.

---


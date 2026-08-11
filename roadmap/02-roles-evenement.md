# ÉTAPE 2 — Les liens typés (rôles) et le nœud-événement

**Objectif :** un lien porte un **rôle** (agent, patient, lieu…), et un **événement est
un nœud** (sémantique néo-davidsonienne, D1). C'est la forme qui débloque tout le
catalogue des familles A, B, E, F.

**Couvre du catalogue :** familles A (prédicat-argument), B (composition), E
(coordination), F1 (apposition).

**Exercice de l'étape :** ingérer *« The United States Army built
the dam in the valley. »* → le graphe contient `(united states army, agent, build)`,
`(dam, patient, build)`, `(valley, lieu, build)` ; et la somme des rôles entre `army` et
`build` redonne l'association non typée. **Une source, deux lectures.**

## B2.1 — Le rôle sur le lien

**Ce que c'est :** ajouter à chaque arête une étiquette de rôle. Un rôle est un petit
entier (`u8` suffit : ~25 rôles PropBank, SPEC-ARCHITECTURE 2.4.5), interné dans une
table de rôles comme les symboles le sont pour les notions.

**Pourquoi :** sans rôle, `cat eats mouse` et `mouse eats cat` sont indistinguables une
fois l'ordre des mots jeté. Le rôle porte « qui fait quoi » indépendamment de l'ordre
(SPEC-ARCHITECTURE 2.4.2).

**Dépend de :** B4 (le CSR de l'étape 1).

**Ce qu'elle stocke :** une colonne `roles` **parallèle** à `targets` et `weights` dans
le CSR. Pour l'arête n° i : `targets[i]`, `weights[i]`, `roles[i]`. Même longueur, même
tri. (C'est l'extension notée dans PLAN-CONSTRUCTION, tableau « étape 2 ».)

**Ce qu'elle expose :** lire les voisins d'une notion **avec** leur rôle ; accumuler un
lien en précisant le rôle.

**Validation :**
- accumuler `(army, agent, build, 1.0)` puis lire les voisins de `army` → contient
  `(build, agent, 1.0)`.
- deux rôles distincts vers la même cible sont **deux arêtes** : `(build, agent, cat)` et
  `(build, patient, mouse)` coexistent, ne fusionnent pas.
- le tri du CSR reste par poids ; le rôle suit son arête.

**Piège :** ne crée pas une seconde structure pour les rôles. C'est **une colonne de
plus dans le même CSR**, sinon tu paies un accès mémoire séparé à chaque lecture.

**Specs & cours :** SPECS-GLOBALES §2.2, catalogue A1–A6 ; cours `05-triplets-et-reification`.

## B2.2 — Le nœud-événement (néo-davidsonien)

**Ce que c'est :** chaque verbe rencontré devient un **nœud** (un id, comme une notion),
et les rôles **pointent vers lui**. `cat eats mouse` n'est pas une arête `cat→mouse`
étiquetée `eat` ; c'est un nœud-événement `e1 = eat`, avec `cat →agent→ e1` et
`mouse →patient→ e1` (D1, SPEC-ARCHITECTURE 2.4.1).

**Pourquoi :** un événement à N rôles (ditransitif A3, circonstanciels A6 : lieu +
instrument + temps sur le même `build`) ne rentre pas dans une arête binaire. Le
nœud-événement regroupe tous les rôles d'un même fait — « qui a mangé la souris » se
retrouve d'un coup. Et il rend la réification (étape 3) **native** : un événement étant
un nœud, il peut déjà être l'argument d'un autre.

**Dépend de :** B2.1, B1 (l'événement est un id dans le **même** espace que les notions —
D8, la graine).

**Ce qu'elle stocke :** rien de neuf structurellement — un événement est un nœud comme un
autre. Ce qui le distingue : il est la **cible** de plusieurs arêtes de rôle. Un
lien `est_un` le relie à sa notion-verbe (`e1 →est_un→ eat`), pour le lire.

**Ce qu'elle expose :** créer un nœud-événement ; y rattacher des rôles ; lire tous les
rôles d'un événement (ses arêtes entrantes).

**Validation :**
- ingérer *« He gave her a book »* (A3) → un événement `give` avec **trois** arêtes :
  `he →agent→`, `book →patient→`, `her →bénéficiaire→`.
- lire l'événement → les trois rôles remontent ensemble.
- *« The mouse is eaten by the cat »* (A2, passif) produit **le même** événement que
  l'actif : `cat →agent→`, `mouse →patient→`. L'ordre de surface a disparu.

**Piège :** la déduplication (D1bis) dépend de la capacité à dire « deux événements ont
le même squelette ». Prépare-la ici : le squelette = le verbe + l'ensemble
{rôle → notion}. Deux événements de même squelette fusionnent, poids +1 (c'est ce qui
évite des milliards de nœuds — un par chemin distinct).

**Specs & cours :** SPECS-A-CADRER **D1 + D1bis + D3** ; SPECS-GLOBALES catalogue
famille A ; SPEC-ARCHITECTURE 2.4.1–2.4.2.

## B2.3 — Les deux lectures d'origine unique

**Ce que c'est :** depuis les mêmes arêtes typées, produire **deux** vues (SPECS-GLOBALES
§4.2, D1 point 4) :
- **somme sur les rôles** → le lien d'**association** non typé (ce qu'une notion *est*) ;
- **tranche par rôle** → le lien de **chemin** typé (ce qui *se passe*).

**Pourquoi :** c'est la thèse « une seule chose stockée, deux lectures ». On ne stocke pas
l'association séparément — elle se **calcule** en sommant les poids de toutes les arêtes
entre deux notions, tous rôles confondus.

**Dépend de :** B2.1.

**Ce qu'elle expose :**
- `association(a, b)` → somme des poids de toutes les arêtes a↔b, tous rôles.
- `chemin(a, rôle)` → les arêtes de a qui portent ce rôle précis.

**Validation (l'exercice de l'étape) :** après avoir ingéré la phrase du dam, la somme
des rôles entre `army` et `build` = le poids d'association `army—build` ; la tranche
`agent` donne l'arête de chemin. Aucune structure d'association matérialisée : c'est une
lecture, pas un stockage.

**Piège :** ne matérialise **pas** l'association dans une table à part. Si tu la stockes,
tu dois la maintenir cohérente à chaque écriture — bug garanti. C'est une **vue
calculée**.

**Specs & cours :** SPECS-GLOBALES §4.2 ; SPEC-ARCHITECTURE 2.4.3 ; SPECS-A-CADRER D1
point 4.

## B2.4 — L'index inversé (notion → événements)

**Ce que c'est :** pour une notion, retrouver **tous les événements où elle joue un
rôle**. `mouse` → tous les `eat`, `chase`, `catch`… où elle est patient/agent.

**Pourquoi :** le parcours (étape 5) et les requêtes « qu'est-ce qui mange des souris ? »
ont besoin d'aller de la notion vers ses événements. Le CSR sortant va notion→cible ;
il faut aussi l'entrant.

**Dépend de :** B2.2. Indépendante de B2.3 (peut se faire en parallèle).

**Ce qu'elle stocke :** un **second CSR**, inversé : pour chaque nœud, la liste des arêtes
**entrantes** (source, rôle). Construit à la compaction, comme le CSR sortant.

**Ce qu'elle expose :** `entrants(nœud)` → les arêtes qui pointent vers lui, avec rôle.

**Validation :**
- après l'ingestion du dam, `entrants(build)` rend `army/agent`, `dam/patient`,
  `valley/lieu`.
- à l'échelle : construire l'index inversé sur 100 000 événements reste en quelques
  secondes (c'est une seconde passe de compaction).

**Piège :** l'index inversé **double** le stockage des arêtes. Décide s'il est matérialisé
(rapide, +mémoire) ou reconstruit à la demande. Pour l'étape 2, matérialise (la base
tient en RAM, 5.6.7) ; note-le pour l'étape 8 (échelle).

**Specs & cours :** cours `02-vecteurs-creux-et-index-inverse` ; SPECS-GLOBALES §4.4.

---


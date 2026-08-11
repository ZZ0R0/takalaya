# ÉTAPE 5 — Le parcours (l'interface du raisonneur)

**Objectif :** diffusion, marche dirigée, parcours de chemin ordonné. C'est ce que le
raisonneur de Cortex consomme (SPEC-ARCHITECTURE 3.5). takalaya fournit les **primitives**,
pas la politique (celle-ci est Cortex).

**Exercice de l'étape :** partir de `guitar`, diffuser → un voisinage
sensé (string, play, vocal…) ; marche dirigée de `paris` vers la région `capital + country`
→ un chemin cohérent ; reconstituer une phrase ingérée depuis ses arêtes.

## B5.1 — La diffusion (propagation d'activation)

**Ce que c'est :** activer des nœuds d'entrée, propager l'activation par les liens
d'association, lire ce qui **s'allume** au-dessus d'un seuil (SPEC-ARCHITECTURE 3.5.3.2 ;
Collins & Loftus 1975 ; forme moderne : Personalized PageRank).

**Pourquoi :** c'est « ce qui vient à l'esprit » — l'association libre, sans cible.

**Dépend de :** B4 (le CSR de lecture rapide).

**Ce qu'elle expose :** `diffuser(nœuds_départ, seuil, n_pas)` → l'ensemble des nœuds
actifs avec leur activation.

**Validation :** `math` activé à 1,0 ; `science` lié 0,8 reçoit 0,8, `physique` lié 0,3
reçoit 0,3 ; seuil 0,5 → `science` s'active, `physique` non. À l'échelle : diffuser depuis
`guitar` sur la vraie base → un voisinage lisible et pertinent.

**Piège :** sans amortissement, l'activation explose (tout s'allume). Prévois une
décroissance par pas (comme PageRank). Et borne le nombre de pas.

**Specs & cours :** SPEC-ARCHITECTURE 3.5.3.2 ; cours `04-parcours-et-restitution` ;
SPECS-GLOBALES §4.4.

## B5.2 — La marche dirigée (best-first vers une région)

**Ce que c'est :** à chaque pas, choisir le voisin qui **rapproche d'une région cible**
exprimée géométriquement (SPEC-ARCHITECTURE 3.5.4.3 famille 2 ; A*/best-first, heuristique
= distance vectorielle).

**Pourquoi :** répondre à une question dont la cible est une région (« la capitale de la
France » = intersection `capitale` ∩ `France`), vérifier une relation, trouver un chemin
entre deux nœuds. **Sans entraînement** (arithmétique vectorielle, TransE).

**Dépend de :** B5 (proximité, étape 1) + B4.

**Ce qu'elle expose :** `marche(départ, région_cible)` → un chemin qui converge.

**Validation :** de `paris` vers la région `capital + country` → un chemin cohérent
(`paris → capital-of → france`). La distance à la cible décroît à chaque pas.

**Piège :** takalaya fournit la primitive « voisin le plus proche de la cible » ; **la
politique** (quand s'arrêter, quel régime) est Cortex (3.5.4, 3.5.7.1), pas ici. Ne code
pas l'intelligence du choix dans takalaya.

**Specs & cours :** SPEC-ARCHITECTURE 3.5.4.3 (familles 1 et 2), 2.2.5 ; SPECS-GLOBALES §4.4.

## B5.3 — Le parcours de chemin ordonné

**Ce que c'est :** suivre un chemin en **gardant l'ordre** et les **ramifications**
(détours), pour restituer une pensée (SPEC-ARCHITECTURE 2.4, 3.5.6.2 « la trace est le
raisonnement »).

**Pourquoi :** l'ordre porte le mouvement de la réflexion ; c'est ce qui distingue takalaya
d'un graphe statique (AMR). Sert aussi la reconstitution de phrase (critère de validation).

**Dépend de :** B2.2, B3.3 (détours).

**Ce qu'elle expose :** parcourir un événement → sa ligne principale + ses détours, dans
l'ordre.

**Validation (reconstitution) :** ingérer *« The cat eats the blue mouse »*, puis
reconstituer depuis les arêtes → retrouver la ligne `cat → eat → mouse` et le détour
`mouse : blue`, dans le bon ordre. C'est le critère de reconstitution de la roadmap.

**Piège :** l'ordre n'est pas une numérotation de positions figée — c'est la succession des
nœuds parcourus (2.4). Ne stocke pas des « positions absolues » qui casseraient à la
fusion.

**Specs & cours :** SPEC-ARCHITECTURE 2.4, 2.4.4, 3.5.6.2 ; cours `04-parcours-et-restitution`.

---


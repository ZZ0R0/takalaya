# TAKALAYA — spécification de la base de données de Cortex

> Le centre mémoriel du système : à la fois **graphe**, **espace vectoriel** et
> **base de chemins**. C'est la structure de données que le wild informatique ne
> fournit pas prête à l'emploi (voir la revue des candidats en fin de document),
> et qu'on conçoit ici.

**État :** ce document recense **ce qu'il faut pouvoir stocker**. Il ne fixe pas
encore *comment*. La conception vient après, une fois le catalogue validé.

**Format du catalogue :** pour chaque cas — la **phrase**, ce que l'extraction
**capture aujourd'hui**, l'information qu'on **doit pouvoir stocker**.

---

# 1. Ce qu'est takalaya

| | |
|---|---|
| **Rôle** | la mémoire longue durée de Cortex — le savoir, consultable et éditable |
| **Trois vues du même objet** | un **graphe** (nœuds reliés), un **espace vectoriel** (chaque nœud = un vecteur creux à dimensions nommées), une **base de chemins** (les parcours de pensée) |
| **Ce qu'elle reçoit** | des chemins produits par la lecture d'un texte |
| **Ce qu'elle rend** | des liens lisibles, des voisinages, des parcours |
| **Contrainte fondatrice** | **lisible et éditable par un humain.** On modifie un poids, la sortie change. C'est la thèse du projet |

## 1.1 — Deux structures liées, pas une

C'est la clarification qui organise tout le reste.

| | Le **chemin** | Le **graphe** |
|---|---|---|
| Nature | transitoire — une phrase, une pensée | permanent — la mémoire |
| Exigence | **zéro perte** : tout ce que la phrase contient | agrégat pondéré de milliers de chemins |
| Modèle | complet, réifié, récursif | vecteur creux à dimensions nommées |
| Analogie | une représentation complète du sens d'une phrase | ce qu'on accumule et édite |

**La perte est interdite dans le chemin. Le graphe, lui, est un résumé par
accumulation** — c'est ce que « compter » veut dire. La question centrale de ce
document : *quelles informations du chemin doivent remonter dans le graphe, et
sous quelle forme.*

## 1.2 — Le principe qui force une structure nouvelle

> **Le langage est récursif et hiérarchique. Un graphe de triplets est plat et
> binaire.** Une arête relie deux atomes ; mais un argument peut être une
> structure entière, et un opérateur peut agir sur une structure entière.
> Aplatir le récursif dans le binaire rattache l'information à un seul atome —
> et là, elle se **dilue** ou elle **ment**.

Takalaya existe pour ne pas aplatir.

---

# 2. Les objets fondamentaux

`✅` = décidé dans les specs · `🔸` = proposé · `⬜` = à concevoir

> **Révision du 4 septembre 2026 (D42–D50).** La forme finale des objets — composé
> `(tête, parties)` hash-consé, profil, occurrences, parties de portée, étiquettes,
> calques de nuit — est fixée dans `REALISATION-FINALE.md` et `MODELE.md` §2. Ce qui
> suit reste vrai comme intention ; en cas d'écart, la réalisation prime.

## 2.1 — La notion (nœud)

`✅` Une **idée** : un mot, ou un groupe de mots. `mémoire` en est une,
`mémoire longue durée` en est **une autre**, distincte.

`✅` Son vecteur **est** sa liste de liens pondérés vers d'autres notions — un
**vecteur creux à dimensions nommées**. `math = [(0,8 science), (0,6 calcul)]`.
Lisible, éditable, et comparable géométriquement. *(Les `0,8` illustrent la **lecture
pondérée** — le PMI, D38 ; ce qui est stocké est un **compte** entier.)*

`✅` **Un mot polysémique reste un seul nœud.** Les sens sont séparés par les
chemins, pas par duplication du nœud (2.5).

## 2.2 — Le lien (arête)

`✅` **Deux sortes, une origine unique** (2.4.3) :
- **association** — pondérée, non typée, permanente. Dit ce qu'une notion *est*.
- **chemin** — typée par un **rôle**, transitoire. Dit ce qui *se passe*.

`✅` Le **rôle est porté par le lien**, pas un nœud (2.4.6). C'est de la
structure, pas du contenu.

`⬜` **Le lien doit pouvoir porter des annotations de portée** : négation,
modalité, temps, quantification (voir catalogue famille C). La négation est déjà
admise (`non_agent`) ; il faut généraliser.

`⬜` **Le lien doit pouvoir pointer vers une assertion, pas seulement une
notion** (réification, famille D).

## 2.3 — Le chemin

`✅` Une phrase n'est pas un ensemble de notions, c'est un **parcours** entre
elles, avec un **mouvement** (2.4).

`✅` Le chemin peut se **ramifier** — les détours (2.4.4) :
`bleue ◀── souris ──▶ court`.

`⬜` Un chemin doit pouvoir **contenir un chemin** (récursion). C'est ce qui
était noté « un chemin qui se répète devient un nœud » (2.4.7), reporté à tort :
c'est la clé des propositions enchâssées.

## 2.4 — La portée de stockage

`✅` Trois magasins, **un seul espace géométrique** : savoir (modèle) · archive
(projet) · contexte (chat). *(Réécrit le 01/09/2026, D39/D40 :)* la distinction n'est
plus une étiquette posée sur chaque nœud/lien — chaque portée est un **calque**
(SPEC 5.11) : une paire de deltas (`adds` + `sets`) posée sur la base. Appartenir à
la portée = être dans le calque ; jeter la portée = jeter le calque. La contamination
est impossible par construction : le savoir (la base) n'est jamais écrit le jour.

## 2.5 — La hauteur d'abstraction

> `⚠️` **Caduc depuis le 30 août 2026.** L'hypothèse des hauteurs d'abstraction a été
> abandonnée côté Cortex (`SPEC-ARCHITECTURE.md` 2.8 : les schémas sont **lus** dans le
> corpus, l'abstraction est un curseur `k` + une table de motifs). Cette section et §4.9
> sont conservées pour l'historique ; la mise à jour côté takalaya est la prochaine
> discussion (roadmap 04/05/06).

`🔸` Issu du cadrage Cortex (SPEC 2.8). **Un seul graphe poreux**, pas des couches
empilées.

- Chaque nœud porte une **hauteur** : 0 = instance concrète, plus haut = plus
  abstrait (un **schéma** comme `[animal] →eat→ [food]`).
- Un nœud de hauteur > 0 **pointe vers les instances qu'il résume** (lien
  inter-hauteur `couvre`).
- **Les liens traversent les hauteurs librement** — `cat` (h0) `is-a` `animal` (h1).
- **Un nœud peut être référencé à plusieurs hauteurs** sans duplication : `eat` est le
  même nœud dans un chemin concret et dans un schéma.

Côté stockage : **la même machinerie** — nœuds + liens typés + une **étiquette de
hauteur**, exactement comme la portée (2.4). Rien de neuf dans la forme ; deux types de
lien (`is-a`, `couvre`) et une étiquette en plus.

`⬜` **Comment les schémas sont induits** est un problème Cortex (SPEC 2.8.7), pas
takalaya. takalaya doit seulement **savoir les stocker et les parcourir**.

## 2.6 — Les calques d'aspect

`🔸` Issu du cadrage Cortex (SPEC 2.7, 2.8.5). En parallèle du chemin de sens, une même
phrase peut porter d'autres **décompositions** : le **son** (phonétique — lier le
vocabulaire par la sonorité, gérer les accords), plus tard la **quantité** (nombres,
unités, dates).

Côté stockage : encore la même machinerie — un calque d'aspect est un jeu de
nœuds/liens avec une **étiquette d'aspect**. La phonétique est le premier ; le patron
est général.

---

# 3. LE CATALOGUE DES CAS

Ce que takalaya doit pouvoir stocker, cas par cas. Les exemples sont en anglais
(langue du corpus), avec la glose entre parenthèses.

## Famille A — Structure prédicat-argument (qui fait quoi à quoi)

### A1 — Transitif simple
- **Phrase** : *The cat eats the mouse.*
- **Capturé** : `(cat, agent, eat)` · `(mouse, patient, eat)` ✅
- **À stocker** : identique. C'est le socle, il fonctionne.

### A2 — Actif / passif
- **Phrase** : *The mouse is eaten by the cat.*
- **Capturé** : `(cat, agent, eat)` · `(mouse, patient, eat)` ✅
- **À stocker** : le **même couple** que l'actif. Le rôle doit être indépendant de
  l'ordre des mots. **Acquis.**

### A3 — Ditransitif (deux objets)
- **Phrase** : *He gave her a book.*
- **Capturé** : `(he→agent, give)` · `(book, patient, give)` · bénéficiaire partiel
- **À stocker** : agent, **patient** (book), **bénéficiaire** (her). Les trois rôles
  distincts autour du même événement.

### A4 — Copule / définition
- **Phrase** : *Machine learning is a field of computer science.*
- **Capturé** : `(machine learning, identite, field)` ✅
- **À stocker** : identique. La relation de **définition** — la plus importante
  d'un graphe de savoir. Acquis après correction.

### A5 — Attribut
- **Phrase** : *The sky is blue.*
- **Capturé** : `(sky, attribut, blue)` ou via copule
- **À stocker** : `sky --attribut--> blue`, une propriété stable.

### A6 — Compléments circonstanciels
- **Phrase** : *The army built the dam in the valley with dynamite in 1930.*
- **Capturé** : `(dam, patient, build)` · `(valley, lieu, build)` · instrument,
  temps via prépositions ✅
- **À stocker** : autant de liens que de circonstances, chacun avec son rôle —
  **lieu, instrument, temps**, tous rattachés à l'événement `build`.

## Famille B — Composition (structures nominales)

### B1 — Groupe nominal — **le cas fondateur de la discussion**
- **Phrase** : *The United States Army built the dam.*
- **Capturé** : `(army, agent, build)` — le lien part de la **tête** `army`
- **À stocker** : `(united states army, agent, build)`. **L'information externe
  est relative au groupe entier.** La rattacher à `army` la dilue dans « roman
  army », « the army »… Le groupe doit être un nœud **et** conserver le lien vers
  ses composants (`united`, `states`).

### B2 — Adjectif épithète (détour)
- **Phrase** : *The cat eats the blue mouse.*
- **Capturé** : `(blue, attribut, mouse)` ✅ — ramification
- **À stocker** : le détour `mouse ──attribut──> blue`, sans interrompre la ligne
  principale `cat → eat → mouse`.

### B3 — Adverbe
- **Phrase** : *The cat eats quickly.*
- **Capturé** : `(quickly, maniere, eat)` ✅
- **À stocker** : identique.

### B4 — Possession / génitif
- **Phrase** : *The capital of France* / *the cat's eye.*
- **Capturé** : `(france, possession, capital)` ✅
- **À stocker** : identique. Le rôle **possession**.

### B5 — Groupe long, sans limite
- **Phrase** : *United States Army Corps of Engineers.*
- **Capturé** : découpé, `Corps` séparé de `Engineers` par la préposition
- **À stocker** : le bloc entier comme **une** notion si récurrent, avec ses
  composants chaînés. La récurrence décide jusqu'où, pas un paramètre de longueur.

## Famille C — Portée (opérateurs qui changent la valeur de vérité)

> **La perte y est une inversion, pas une imprécision.** C'est la plus grave.

### C1 — Négation
- **Phrase** : *Cats do not eat vegetables.*
- **Capturé** : `(cat, agent, eat)` + drapeau négation ✅
- **À stocker** : que la relation est **niée**. Sans ça, le graphe apprend le
  contraire. Admis via `non_agent`.

### C2 — Négation quantifiée (portée large)
- **Phrase** : *No dog can fly.*
- **Capturé** : `(dog, agent, fly)` — **le graphe apprend que les chiens volent**
- **À stocker** : que **aucun** chien ne vole. Le « no » porte sur toute la
  proposition. Combine négation + quantification + modalité. **Rien n'est capté.**

### C3 — Modalité
- **Phrase** : *Robert can swim.*
- **Capturé** : `(robert, agent, swim)` — **le graphe dit qu'il nage**
- **À stocker** : que c'est une **possibilité** (`can`), pas un fait. Idem `must`
  (obligation), `may` (permission), `should`.

### C4 — Quantification
- **Phrase** : *All cats hunt mice.* vs *Some cats hunt mice.*
- **Capturé** : identiques — le déterminant est écarté
- **À stocker** : la **quantité** (`tous` / `certains` / `aucun` / `la plupart`).
  Un fait universel et un fait particulier ne doivent pas être identiques.

### C5 — Temps
- **Phrase** : *Rome was the capital of the empire.*
- **Capturé** : `(rome, identite, capital)` — indistinct de « is »
- **À stocker** : que c'était vrai au **passé**, ne l'est plus. Un fait
  historique ≠ un fait actuel.

### C6 — Aspect
- **Phrase** : *The earth is warming.* (en cours) vs *water boils at 100°.*
- **Capturé** : le verbe, sans l'aspect
- **À stocker** : **en cours** vs **général/permanent**.

### C7 — Comparatif
- **Phrase** : *Dogs are faster than cats.*
- **Capturé** : `(dog, identite, fast)` · `(cat, lie, fast)` — relation perdue
- **À stocker** : une **relation d'ordre** dogs > cats sur l'axe vitesse.

### C8 — Superlatif
- **Phrase** : *Everest is the highest mountain.*
- **Capturé** : `(high, attribut, mountain)` — `highest` réduit à `high`
- **À stocker** : que c'est **le maximum** d'un ensemble de référence.

### C9 — Condition
- **Phrase** : *If it rains, the match is cancelled.*
- **Capturé** : marqueur `condition` capté ✅ (correction récente)
- **À stocker** : que l'annulation est **sous condition** de pluie, pas un fait.

## Famille D — Récursion (l'argument est une structure)

> **Une arête doit pouvoir pointer vers une assertion.** C'est la réification.

### D1 — Proposition enchâssée : croyance
- **Phrase** : *Scientists believe that the earth is warming.*
- **Capturé** : `(earth, agent, warm)` émis **comme un fait autonome**
- **À stocker** : `scientists --believe--> [earth → warm]`. L'assertion
  « earth warms » est l'**argument** de `believe`, sous sa portée — pas un fait du
  graphe. Sans ça, le graphe affirme une croyance comme une vérité.

### D2 — Proposition enchâssée : rapport
- **Phrase** : *He said that he came.*
- **À stocker** : `he --say--> [he → come]`. Ce qui est dit n'est pas ce qui est.

### D3 — Complétive
- **Phrase** : *Robert wants to eat.*
- **Capturé** : `(eat, complement, want)` partiel
- **À stocker** : que l'argument de `want` est l'action **manger**, avec Robert
  comme agent des deux.

### D4 — Relative
- **Phrase** : *The man who came was tall.*
- **Capturé** : `qualifie` partiel
- **À stocker** : que `come` **qualifie** `man`, comme un détour sur le nœud.

### D5 — Récursion générale
- **Phrase** : *I think that she knows that he lied.*
- **À stocker** : trois niveaux emboîtés. `think → [she → know → [he → lie]]`.
  **Un chemin peut contenir un chemin, sans profondeur limite.**

## Famille E — Coordination et partage

### E1 — Sujets coordonnés
- **Phrase** : *Cats and dogs eat fish.*
- **Capturé** : `(cat, agent, eat)` · `(dog, agent, eat)` ✅ (correction récente)
- **À stocker** : les deux, plus l'arête de coordination `cat — dog`.

### E2 — Verbes coordonnés (sujet partagé)
- **Phrase** : *Robert runs and sings.*
- **Capturé** : `(robert, agent, run)` · `(robert, agent, sing)` ✅
- **À stocker** : le sujet propagé aux deux verbes, plus le lien `run — sing`.

### E3 — Portée de coordination (ambiguë)
- **Phrase** : *old men and women.*
- **Capturé** : `old` sur `men` seul
- **À stocker** : `⬜` l'ambiguïté — `old` porte-t-il sur `women` aussi ? Non
  résolu, à décider.

### E4 — Marqueurs de liaison
- **Phrase** : *He eats then sleeps* / *runs while singing* / *left because tired.*
- **Capturé** : `sequence` / `simultane` / `cause` ✅ (table MARQUEURS)
- **À stocker** : le **type de lien** entre les deux actions — c'est le mouvement
  du chemin. Séquence, simultanéité, cause, condition, concession, opposition.

## Famille F — Référence et identité

### F1 — Apposition
- **Phrase** : *Paris, the capital of France, is large.*
- **Capturé** : `(capital, identite, paris)` ✅ (correction récente)
- **À stocker** : l'**identité** Paris = la capitale.

### F2 — Anaphore intra-phrase
- **Phrase** : *Robert runs while he sings.*
- **Capturé** : `he` reprend `robert` dans la coordination ✅ (partiel)
- **À stocker** : que `he` **désigne** Robert.

### F3 — Anaphore inter-phrases
- **Phrase** : *Robert enters. He sits down.*
- **Capturé** : **rien** — `he` n'est pas relié à Robert
- **À stocker** : `⬜` la coréférence entre phrases. Demande un modèle dédié.
  Sans elle, la moitié des actions d'un récit perdent leur agent.

### F4 — Polysémie
- **Phrase** : *computer **memory*** vs *human **memory**.*
- **Capturé** : un seul nœud `memory`
- **À stocker** : **un nœud**, les deux sens séparés par leurs **chemins**
  (voisinages différents). Décidé (2.5).

### F5 — Synonymie
- **Phrase** : *car* / *automobile.*
- **Capturé** : deux nœuds sans lien si le corpus n'emploie qu'un seul
- **À stocker** : `⬜` un lien de proximité ? Le corpus mince ne le donne pas.
  Limite assumée (2.2.4), mais à noter.

## Famille G — Indépendance de la langue *(reporté V3, mais à prévoir)*

### G1 — Correspondance non 1:1
- **Phrase** : *pomme de terre* (FR) / *potato* (EN)
- **À stocker** : **un seul nœud**, deux étiquettes. L'abstraction en notion rend
  le rapport 1:1 là où le mot est 3:1 (2.6).

### G2 — Structure inversée entre langues
- **Phrase** : *swam across* (EN) / *traversé à la nage* (FR)
- **À stocker** : le **même graphe de rôles**, indépendamment de quel mot porte la
  direction et lequel porte la manière.

## Famille H — Traits à conserver dans le chemin

Pour la **reconstitution** de la phrase (critère : retrouver le texte depuis les
arêtes) et le futur décodeur verbal. **Dans le chemin, pas le graphe** (3bis.3).

| Trait | Exemple | Pourquoi |
|---|---|---|
| Nombre | *cat* / *cats* | singulier vs pluriel |
| Défini | *a cat* / *the cat* | référence |
| Flexion verbale | *ate* / *eats* / *eating* | temps, pour décoder |
| Degré | *big* / *bigger* / *biggest* | comparaison |

## Famille I — Ambiguïtés structurelles

### I1 — Attachement prépositionnel
- **Phrase** : *I saw the man with the telescope.*
- **À stocker** : `⬜` qui a le télescope — moi ou l'homme ? Deux graphes
  possibles. L'analyseur tranche parfois mal ; faut-il garder l'ambiguïté ?

### I2 — Préposition polysémique
- **Phrase** : *with a knife* (instrument) / *with a friend* (accompagnement)
- **Capturé** : même rôle pour les deux
- **À stocker** : `⬜` le bon rôle. Même préposition, deux sens. Limite connue.

---

# 4. Les opérations que takalaya doit supporter

Une structure de données se définit autant par ses opérations que par sa forme.

## 4.1 — Lecture et écriture
- `lire(notion)` → ses liens pondérés, **en clair** (démonstration de lisibilité)
- `modifier(notion, cible, poids)` → **la sortie change** (démonstration d'édition)
- créer / supprimer un nœud, un lien

## 4.2 — Les deux lectures d'origine unique
- **somme sur les rôles** → le lien d'association non typé
- **tranche par rôle** → le lien de chemin typé
- une source, deux vues, aucun alignement (2.4.3)

## 4.3 — Vectoriel
- `proximite(a, b)` → deux notions proches si elles pointent vers les mêmes
  voisins. Calculé **sur le format de stockage**, sans conversion.
  `✅` **Score harmonique** (SPEC 5.6.9.2, D21) : chaque voisin commun `v` compte
  `1/(1/w(a→v) + 1/w(b→v))` (série), les voisins communs s'additionnent (parallèle).
- recherche des plus proches voisins (`closest(a, k)`)

## 4.4 — Parcours (pour le raisonneur)
`✅` Reformulé le 30 août 2026 (SPEC 3.5.11, roadmap étape 5) : takalaya fournit des
**primitives**, Cortex la politique.
- **chemin partiel** — `{ node, depth, score, motif }` : un nœud atteint, en combien de
  pas, avec quel score harmonique, par quelle suite de rôles ;
- **`step`** — appliquer une **opération** (`Follow(rôle)`, `Closest(k)`, `Diffuse`,
  `Compare(dimension)`) à une frontière de chemins partiels, avec des curseurs
  (largeur, profondeur, seuil) ; met à jour les scores (série / parallèle) et applique
  la table des motifs ;
- **`trace`** — remonter les parents jusqu'au départ, avec les rôles ;
- **`proximity(a, région)`** — pour le régime dirigé ;
- **`plan(but, [requires, sequence])`** — le parcours en arbre de la forme « procédure » ;
- **`compare(a, b, dimension)`** — `Greater / Less / Equal / Unknown`, par quantité ou par
  chemin d'ordre.

## 4.5 — Réification et agrégation
- **promouvoir un chemin en nœud** (réification) — pour les arguments structurés
- **agréger** un chemin dans le graphe — incrémenter les poids
- décider quels traits/annotations remontent du chemin au graphe

## 4.6 — Portée et calques

`✅` Réécrit le 01/09/2026 (D40) :
- **ouvrir** un calque (document, chat) → le seul endroit inscriptible de son contexte
- **geler** le calque courant (nouvelle version par-dessus) ; **jeter** l'ouvert (rembobiner)
- **lire à travers une vue** : base + calques gelés choisis + son calque ouvert (le pli, SPEC 5.11.3)
- **consolider** une liste de calques en un seul — tasser une chaîne, matérialiser un
  agrégat, ou verser dans la base (la nuit)

## 4.7 — Sérialisation
- forme **lisible** (texte, éditable à la main)
- forme **compacte** (chargement rapide, échelle mémoire)
- mutable **en ligne** (auto-modification)
- `✅` **forme concrète retenue : rkyv** — la base tient en RAM (SPEC 5.6.7), relue en
  entier ; on retient une sérialisation qui **se désérialise en structures modifiables**
  (requise pour la fusion court→long, 4.8). mmap reporté à l'échelle (D10).

## 4.8 — Consolidation court → long

`🔸` Issu du cadrage Cortex (SPEC 5.7, passe nocturne).

- **charger** le savoir, **rejouer** les calques promus (dédup par structure + somme
  des comptes + mise à jour des colonnes), dans une base **neuve**, puis **basculer le
  pointeur** — les lecteurs ne sont jamais bloqués (D40.6) ;
- **promouvoir la portée** : re-étiqueter les chemins retenus de `projet`/`chat` vers
  `modèle`, en les fusionnant aux chemins `modèle` de même structure ;
- **dater** l'incrément (timecode, SPEC 5.8) et **tracer sa source** (provenance, 5.9).

## 4.9 — Navigation entre hauteurs et aspects

> `⚠️` **Caduc depuis le 30 août 2026** pour la partie « hauteurs » (SPEC 2.8, D26). Reste
> valable : le filtre par **aspect** (§2.6, roadmap étape 7).

`🔸` Pour le raisonneur (SPEC 2.8.6) : **monter** vers un schéma, **descendre** vers ses
instances, **suivre** un lien `is-a`. Plus le **sélecteur de calques** : ne lire que la
hauteur et l'aspect utiles au sujet.

## 4.10 — Quantités, surface, table des motifs

`✅` Ajoutés le 30 août 2026 (D23, D24, D25 ; SPEC 3.5.11.6, 3.5.11.7, 3.6.1).

- **quantité** — une valeur numérique sur une arête vers un nœud-unité :
  `lynx →weight→ kg`, valeur 20,0. Lecture `quantity(source, rôle) → (valeur, unité)`.
  Sert à `compare`.
- **surface** — le texte ou le fragment de code d'un événement, opaque, avec sa
  provenance. Sert à la génération.
- **table des motifs** — `suite de rôles → confiance` (`(≈, agent) → 0,80`), stockée
  avec le graphe, visible dans la forme texte, éditable ; lue par `step`, écrite par
  `set_motif` sur demande explicite.

---

# 5. Ce qui reste à trancher avant de concevoir

| # | Question | Enjeu |
|---|---|---|
| 1 | **Ampleur de la réification** : jusqu'aux propositions enchâssées, ou annotations d'arête seulement en V1 ? | décide de la complexité de base |
| 2 | Comment le lien porte ses **annotations de portée** (négation, modalité, temps, quantité) : rôles dérivés (`non_x`) ou champ d'attributs séparé ? | forme du lien |
| 3 | Un **événement à N rôles** est-il N liens binaires partageant le verbe, ou un vrai nœud-événement (sémantique néo-davidsonienne) ? | forme du nœud |
| 4 | Quels traits du chemin **remontent au graphe** et lesquels restent transitoires ? | frontière chemin/graphe |
| 5 | Garde-t-on les **ambiguïtés** (attachement, portée) ou force-t-on une lecture ? | fidélité vs simplicité |
| 6 | La **coréférence inter-phrases** entre-t-elle dans le périmètre, ou reste-t-elle hors V1 ? | couverture |
| 7 | Méthode d'induction des schémas, et lesquels **matérialiser** vs calculer à la demande | intelligence du savoir |
| 8 | Forme du **timecode** et de la **provenance** sur un lien / un incrément | vérité dans le temps, audit |
| 9 | La décomposition phonétique : calque d'aspect à part, ou fusionnée aux traits de surface (famille H) ? | forme du son |

---

# 6. Pourquoi aucune bibliothèque existante ne convient

Revue faite en conversation. Chaque candidat couvre une partie, aucun le tout.

| Structure | Donne | Rate |
|---|---|---|
| **Graphe de propriétés** (Neo4j) | liens typés, propriétés d'arête | réification (manuelle), pas de nature vectorielle ni de proximité |
| **RDF + RDF-star** | typage, réification native, magasins | purement symbolique — ni proximité, ni diffusion ; lourd |
| **Hypergraphe** (HypergraphDB) | événement multi-rôles naturel | outils immatures, ne résout pas le vectoriel |
| **AMR** | représentation complète d'une phrase, sans perte | c'est le modèle du **chemin**, pas de la **mémoire** — ni poids, ni échelle |
| **Plongements de graphes** (TransE) | vecteurs, proximité | denses, **illisibles** — tue la thèse |

**Le trou du marché :** symbolique-lisible-réifiable **ou** vectoriel-proximité,
jamais les deux. Représentation complète d'une phrase **ou** mémoire agrégée à
l'échelle, jamais les deux. **Takalaya doit tenir les deux à la fois** — c'est ce
qui n'existe pas, et ce qu'on va concevoir.

Le cœur est déjà original et posé : le **vecteur creux à dimensions nommées**,
qui est simultanément un graphe et un espace vectoriel. Ce qui manque et qu'on
ajoute : la **réification** (idée empruntée à RDF-star), l'**événement à rôles**
(idée empruntée à la sémantique néo-davidsonienne), et les **annotations de
portée** (déjà amorcées avec la négation).

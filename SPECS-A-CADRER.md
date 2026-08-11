# TAKALAYA — ce qui reste à cadrer

> Les décisions de conception non tranchées. Chacune bloque une partie de la
> mise en œuvre. À décider **avant** d'écrire le code, pas pendant.
>
> Les specs déjà arrêtées sont dans `SPECS-GLOBALES.md`. Ce fichier ne contient
> que l'ouvert.

**Ordre de lecture :** les décisions sont classées de la plus structurante à la
plus locale. Les trois premières décident de la **forme des objets** ; les
suivantes de leur **contenu** et de leur **périmètre**.

---

# 1. La forme des objets — décide de tout le reste

## D1 + D3 — La forme du nœud `✅ DÉCIDÉ`

Ces deux décisions n'en font qu'une (les cours l'ont montré). Tranchée : **le
monde B, chaque événement est un nœud**, avec les améliorations consolidées.

### Ce qui est acté

**1. Un nœud est une notion OU un événement.**
Chaque verbe rencontré devient un **nœud-événement** ; les rôles pointent vers
lui (sémantique néo-davidsonienne). Les rôles d'un même événement restent donc
**groupés** — « qui a mangé la souris » se retrouve, alors que le triplet plat les
mélangeait.

```
e1  est_un manger    cat →agent→ e1    mouse →patient→ e1    kitchen →lieu→ e1
```

**2. Réification native.**
Un événement étant déjà un nœud, il est déjà l'objet possible d'un autre
événement. « croire que la terre se réchauffe » est gratuit :

```
e3  est_un réchauffer    earth →agent→ e3
scientists →croient→ e3
```

Récursion **sans profondeur limite** (résout la famille D, y compris D5 :
« je pense qu'elle sait qu'il a menti »).

**3. Déduplication + pondération.**
Les chemins **identiques** fusionnent en un seul nœud-événement, dont le **poids
est la fréquence**. `cat ate mouse` vu 100 000 fois = **un** nœud, poids 100 000.
**C'est ce qui règle le « prix » du monde B** — pas de milliards de nœuds, un par
chemin distinct.

**4. L'association est une vue dérivée.**
Le « vecteur creux à dimensions nommées » (lien d'association non typé) n'est
**pas stocké à part**. Il se lit sur la masse des chemins : deux notions présentes
dans les mêmes chemins sont associées, pondérées par la fréquence de ces chemins.
C'est l'origine unique (2.4.3) poussée à son terme : **une seule chose stockée,
les chemins ; l'association en est une lecture.**

### Ce que ça ouvre — traité juste après (D1bis)

La déduplication (point 3) suppose de savoir **quand deux chemins sont
identiques**. C'est la décision suivante, `D1bis`.

---

## D1bis — Qu'est-ce qui rend deux chemins identiques `⬜`

Nécessaire pour la déduplication de D1 point 3. **Deux chemins fusionnent (même
nœud, poids +1) si… quoi ?**

`🔸` Proposition à valider :

- **Le squelette définit l'identité** : l'événement + ses notions + leurs rôles.
  `cat →agent→ eat ←patient← mouse`. Deux chemins de même squelette fusionnent.
- **Les détours s'accumulent sans changer l'identité** : `black cat ate mouse` et
  `white cat ate mouse` sont **le même** chemin `cat→eat→mouse`, avec deux détours
  de couleur accumulés dessus (black, white), chacun pondéré.
- **Les traits de vérité font partie de l'identité** : `cats eat fish` et
  `cats do NOT eat fish` sont **deux** chemins distincts — sinon la négation se
  noie dans le poids du fait positif. Idem modalité, temps s'il change la vérité.
- **Les traits de surface s'accumulent** : nombre, défini/indéfini, temps neutre
  → annotations, pas identité.

`✅` **Validé.**

## D2 — Où vivent les annotations de portée `✅ DÉCIDÉ`

Les opérateurs de la famille C changent la valeur de vérité. Le monde B leur donne
un endroit naturel — mais pas le même pour toutes :

- **négation, modalité, temps, aspect** portent sur **l'événement** → sur le
  nœud-événement ;
- **quantification** (`all`, `no`) porte sur un **argument** → sur l'arête de rôle.

### La forme : colonnes creuses, le défaut jamais stocké

**Pas un bloc fixe par nœud** (la quasi-totalité des événements sont neutres, on
paierait des octets pour dire « rien »). À la place, **une colonne creuse par
attribut** — l'approche columnar :

```
négation : { e3, e17, e204 }           ← juste les événements niés
temps    : { e3→passé, e88→futur }      ← juste les non-présents
modalité : { e3→possible }             ← juste les modaux
```

Un événement neutre **n'apparaît dans aucune colonne. Coût : zéro octet.**

### Optimisation par type

| Attribut | Structure | Note |
|---|---|---|
| négation | **bitmap** (1 bit/nœud) ou roaring | 100 M nœuds = 12,5 Mo |
| temps, modalité, aspect | colonne creuse `(id, u8)` triée | seulement les non-défaut |
| plusieurs petits attributs | **empaquetés dans un u8** (bitfield) | une seule colonne pour toute la portée |
| quantification | colonne creuse sur les **arêtes** | seulement `all`/`no`/`some` |

### Deux gains gratuits

- **Chaque colonne est un index** : « quels événements sont niés ? » se lit
  directement, sans scanner les nœuds.
- **Extensible** : ajouter un attribut = ajouter une colonne, sans toucher aux
  nœuds existants.

Ingestion : chaque colonne est une `HashMap`. Lecture : deux tableaux triés
parallèles + recherche binaire, ou un bitmap. Chiffré : ~15 % de nœuds annotés →
~60–90 Mo au lieu de 400 Mo pour un bloc dense.

## D3 — L'événement `✅ FUSIONNÉ DANS D1`

Comme pressenti, D3 était la même décision que D1, vue sous l'angle de
l'événement. Tranchée avec D1 ci-dessus : **le nœud-événement néo-davidsonien**,
avec déduplication par squelette (D1bis).

---

# 2. Le contenu — la frontière chemin / graphe

## D4 — Les traits de surface `✅ DÉCIDÉ`

Le monde B a déjà tranché les **traits de vérité** (négation, modalité, temps-
qui-change-le-sens) via D1bis : ils font partie de l'identité, distinguent les
chemins, sont stockés (colonnes D2).

Restaient les **traits de surface** : nombre, défini, temps narratif, flexion.
Tranché : **monde 2 — ils s'accumulent en distributions sur le chemin dédupliqué.**

### Ce qui est acté

Un chemin `cat →eat→ mouse` porte, pour chaque trait de surface, un **petit
histogramme** :

```
cat →eat→ mouse   (poids 1000)
   nombre_agent : { sing: 300, plur: 700 }
   temps        : { passé: 400, présent: 600 }
```

- **Même mécanique que D2** : ce sont des colonnes creuses, avec un histogramme
  comme valeur au lieu d'une valeur unique. Le défaut n'est pas stocké : un chemin
  toujours au singulier-présent (le cas neutre) ne porte **aucun** histogramme.
- **Réutilise l'infrastructure de D2**, rien de neuf à concevoir.

### La limite assumée

On **perd la corrélation** entre traits : les histogrammes sont des marges. On
sait que le chemin est 70 % pluriel et 60 % présent, mais pas si le pluriel allait
avec le présent. Reconstitution possible en une forme plausible (la majoritaire),
pas l'occurrence exacte.

`✅` Accepté : le savoir général n'a pas besoin de la corrélation exacte d'une
occurrence. Si l'occurrence exacte est requise (archive projet, contexte chat),
c'est le rôle de la mémoire courte, pas du savoir permanent.

## D5 — Les ambiguïtés `✅ DÉCIDÉ`

**Trancher par phrase, le monde B accumule.** L'analyseur produit une lecture par
phrase ; sur le corpus, les lectures alternatives s'accumulent avec leur poids via
la déduplication. Le doute devient une distribution de fréquence entre chemins,
sans mécanisme spécial.

```
see →instrument→ telescope   (poids 8200)   ← lecture majoritaire
see →...man...telescope       (poids 1400)   ← lecture minoritaire
```

**Bénéfice direct du monde B** : ce qui aurait demandé un « type d'ambiguïté »
explicite devient une simple distribution de poids. Aucun code en plus.

Limite : une phrase isolée peut être mal analysée sans qu'on le sache. Noyé dans
la statistique à l'échelle du corpus, acceptable pour un savoir général.

---

# 3. Le périmètre — jusqu'où va la V1

## D6 — La coréférence inter-phrases `✅ DÉCIDÉ (côté takalaya)`

**Côté takalaya : rien à prévoir.** La coréférence se résout **avant** le stockage
— le pronom devient la notion, et takalaya ne reçoit que des chemins propres. Si
un jour on veut distinguer une entité de ses mentions, ce sera des nœuds
supplémentaires, ajoutables sans refonte.

La décision d'**inclure ou non le composant** de coréférence est une décision
d'ingestion → notée côté Cortex (hors V1).

## D7 — La synonymie sans co-occurrence `✅ DÉCIDÉ (côté takalaya)`

**Côté takalaya : rien à prévoir.** Un synonyme serait simplement un lien de rôle
`alias` entre deux notions existantes — la structure le permet déjà. Rien de
spécial à concevoir.

La décision d'**ajouter une source externe de synonymes** (au risque de casser
l'origine unique) est une décision d'ingestion → notée côté Cortex (hors V1,
perte assumée).

## D8 — Le multilingue `✅ DÉCIDÉ`

**Reporté V3, et déjà permis par la structure.** Un nœud est désigné par un
**entier**, jamais par son texte (cours 1, table de symboles). Ajouter le
multilingue = étendre la table pour qu'un id ait plusieurs étiquettes par langue.
**Aucun couplage à défaire.**

`✅` Seule contrainte à tenir dès maintenant : **ne jamais coupler un nœud à son
texte.** Déjà acquis par l'indexation par entiers.

---

# 4. Le langage et l'exécution

## D9 — Langage d'implémentation

`✅` **Rust.** Codé par l'utilisateur lui-même, relu par l'assistant.

Raisons : parcours de graphe performant sans ramasse-miettes (pas de pause pendant
le raisonnement), sécurité mémoire vérifiée à la compilation (pas de corruption
silencieuse), binding Python trivial via PyO3 pour s'interfacer avec Cortex. C'est
le choix éprouvé des bases vectorielles modernes (Qdrant, LanceDB).

Cursus d'apprentissage écrit dans `cours/`. L'utilisateur code, l'assistant relit.

## D10 — Persistance `✅ DÉCIDÉ`

**Par étapes (cf. cours 3).**

- **V1** : un fichier binaire (CSR + colonnes creuses) relu en entier, plus une
  forme texte lisible pour la thèse.
- **Puis** : mmap quand le graphe devient gros (démarrage instantané).
- **Pas de LSM** tant que la ré-ingestion suffit à reconstruire.

C'est la roadmap étape 6 (« Wikipédia rechargé en secondes »).

---

# 5. Dépendances entre décisions

```
D1 (réification) ──┬──▶ D3 (événement) ── même décision, deux angles
                   └──▶ D4 (frontière chemin/graphe)

D2 (portée du lien) ──▶ D4

D9 (langage) ──▶ tout le code
D10 (persistance) ──▶ D9
```

**Ordre de résolution conseillé :** D1+D3 ensemble (la forme du nœud), puis D2
(la forme du lien), puis D4 (ce qu'on stocke), puis D9 (le langage), puis le
reste au fil de l'eau.

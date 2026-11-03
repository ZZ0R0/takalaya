# TAKALAYA — ce qui reste à cadrer

> Les décisions de conception non tranchées. Chacune bloque une partie de la
> mise en œuvre. À décider **avant** d'écrire le code, pas pendant.
>
> Les specs déjà arrêtées sont dans `SPECS-GLOBALES.md`. Ce fichier ne contient
> que l'ouvert.

## 0. Glossaire — un mot, un objet

> Ajouté le 01/09 après un malentendu de vocabulaire (poids/PMI/score). Toute
> discussion et tout document emploient CES mots, et aucun autre, pour ces objets.

| Mot | Type | C'est quoi | Où ça vit |
|---|---|---|---|
| **compte** (`count`) | `u32` | le nombre de fois où un lien a été vu — LE poids stocké (D38) | `Edge.count`, un par arête |
| **marge** `m(a)` / **`Z_α`** | `u64` / `f64` | les cumuls du PMI — monde A : une marge par nœud, tous bouts confondus (cours 09 §6) | `Node.occurrences` / `Memory.z_alpha`, tenus par `set`, étape 10 |
| **PMI** | `f32` | le poids dérivé `ln c + ln Z − ln m(a) − α·ln m(b)` | **cache** : `Edge.pmi`, recalculé par sommeil (D38.5) ; jamais dans le fichier canonique |
| **score** | `f32` | l'harmonique le long d'un **chemin**, relatif à une recherche (D21) | résultat de `closest` / `Partial.score` — jamais stocké |
| **calque** (`Layer`) | 2 × `Memory` | un delta `adds` + `sets` sur une base gelée (D40) | étape 8 |
| **vue** (`View`) | liste | des calques gelés à plier + au plus un ouvert | étape 8 |
| **gelé / ouvert** | position | gelé = `Arc`, plus jamais écrit ; ouvert = le seul `&mut` | D40 |

---

**Ordre de lecture :** les décisions sont classées de la plus structurante à la
plus locale. Les trois premières décident de la **forme des objets** ; les
suivantes de leur **contenu** et de leur **périmètre** ; la partie 6 fixe les
**règles basiques du noyau** (D11–D20) que le code de l'étape 1 applique.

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

---

# 6. Les règles basiques du noyau (étape 1) — `✅ DÉCIDÉES`

> Cadrage du 29 août 2026, à la reprise après la perte du disque. Ce sont les
> décisions **petites mais bloquantes** que le code de `memory.rs` doit appliquer
> dès la première ligne. Chacune est vérifiée par un test de `code/tests/takalaya.rs`.
>
> Rappel : à l'étape 1, un **lien** est un duet `(source, cible, poids)` sans rôle
> (`MODELE.md` §2.1). Une **notion** est une chaîne côté API, un entier `u32` en interne.

## D11 — Le lien est dirigé, et l'index inversé est tenu à jour à l'écriture `✅`

**Les deux mondes.** Soit on stocke `math → science 2.0` **une fois**, dans la liste
de `math` (monde « un sens ») ; soit on le stocke **deux fois**, dans la liste sortante
de `math` et dans une liste entrante de `science` (monde « deux sens »).

- Monde « un sens » : la mémoire prend moitié moins de place, mais « qui pointe vers
  `science` ? » oblige à parcourir **toutes** les notions. La proximité (T1.8) devient
  un parcours complet du graphe à chaque appel.
- Monde « deux sens » : chaque écriture touche deux tables, mais « qui pointe vers
  `science` ? » se lit en un accès. La proximité reste locale.

**Décision : deux sens.** Concrètement, sur la machine : deux tableaux de même
longueur, `outgoing[id]` (les cibles d'une notion) et `incoming[id]` (les sources
qui pointent vers elle), tous deux `HashMap<u32, f32>`. Un seul point d'écriture les
met à jour ensemble — jamais l'un sans l'autre. Le sens reste **dirigé** :
`weight("math","science")` et `weight("science","math")` sont deux liens distincts
(T1.5). C'est ce qui prépare les rôles de l'étape 2 (`cat →agent→ eat` a un sens).

## D12 — Une notion vide est rejetée `✅`

`accumulate("", "science", 1)` rend `Err(TakalayaError::Symbol(SymbolError::EmptyName))`
et ne crée aucun lien. *(Amendé le 31/08, D33/D37 : le refus est porté par
**`Symbols::intern`** lui-même — la couche qui possède les noms — pas par une
vérification de la façade.)*

## D13 — Un lien réflexif est rejeté `✅`

`accumulate("math", "math", 1)` rend `Err(TakalayaError::Memory(MemoryError::Reflexive))`
et ne crée aucun **lien** (T1.14 ; le nom `math` peut rester interné — D37). Le refus
est porté par **`Memory`**, en ids (deux chaînes égales donnent le même id). Mesuré dans le POC Cortex : 39 683 liens réflexifs de pur bruit. Ils
n'apportent aucune information (« math va avec math ») et faussent la proximité (une
notion deviendrait sa propre voisine commune).

## D14 — Remplacer un lien inexistant le crée `✅`

`replace("math", "science", 5)` sur une base vide crée les deux notions et le lien
à 5 (T1.15). Raison : `replace` est **l'édition humaine** (la thèse). Un humain qui
écrit « math → science 5 » dans sa base veut que ça existe, qu'il y ait eu un lien
avant ou non. L'autre monde (échouer si absent) forcerait l'éditeur à distinguer
« corriger » et « ajouter » — une friction sans bénéfice.

## D15 — Le poids stocké est un compte `u32` ; zéro valide ; négatif impossible `✅` (réécrit le 01/09)

Voir **D38** pour la décision complète (compte brut stocké, PMI en lecture). Ce qui
reste de l'ancien D15 :

- **zéro est un compte valide et distinct de « n'existe pas »** : `replace(math,
  science, 0)` laisse le lien présent à 0 — l'humain « coupe » un lien sans le
  supprimer, et le voit encore dans le texte (T1.16) ;
- **le négatif et NaN n'existent plus par le type** (`u32`). L'historique de la
  discussion (checks `!(w >= 0.0)`, incrément négatif non couvert par `set` qui ne
  voit que la somme) est réglé par construction : il n'y a plus rien à vérifier, donc
  plus rien à oublier.
## D16 — takalaya ne normalise aucun texte `✅`

`"Math"` et `"math"` sont **deux notions**. `"mémoire"` ≠ `"memoire"`. Pas de
minuscule, pas de suppression d'accents, pas de `trim` (T1.17). La normalisation
(casse, lemmatisation, filtrage des mots outils) est faite **avant**, par
l'ingestion Cortex (`SPEC-ARCHITECTURE.md` 5.10). takalaya stocke exactement ce
qu'on lui donne — sinon deux couches normalisent différemment et on ne sait plus
laquelle a raison.

## D17 — Le CSR est abandonné ; l'échelle passe par la forme archivée `✅` (réécrit le 01/09)

**Décision utilisateur** : pas de CSR, ni maintenant ni plus tard — deux
représentations à maintenir cohérentes et une forme figée peu pratique d'accès.

**Ce qui le remplace à l'échelle** (étape 8, B8.3) : la **forme archivée de rkyv**.
Sérialiser la `Memory`, c'est déjà reconstruire ses tables de hachage en une forme
contiguë ; `rkyv::access` + mmap la lisent **en place**, sans reconstruction — vérifié
par sonde le 01/09 (`archived_probe`, scratchpad) sur nos types exacts
(`HashMap<u32, Node{HashMap, HashSet}>`). Deux fichiers : le canonique plat (D18,
déterministe) et un cache archivé jetable, reconstruit à chaque consolidation.

La mesure de l'étape 1 qui avait motivé le report reste vraie : `links` à 1,4 µs,
`closest` à 0,06 ms — 700× sous les seuils, sans aucune compaction.
## D18 — Persistance : un instantané plat sérialisé par rkyv `✅`

Ce qu'il y a **sur le disque** : un fichier `.rkyv` qui contient exactement quatre
tableaux —

```
names   : ["math", "science", "calcul", …]      ← names[id] = le nom de la notion id
sources : [0, 0, 3, …]                           ← un lien par indice i
targets : [1, 2, 1, …]
weights : [2, 3, 4, …]           ← des comptes u32 (D38)
```

- La table de symboles voyage **avec** les liens (piège B6 : un id sans son nom est
  un entier muet).
- L'index inversé (`incoming`, D11) **n'est pas écrit** : il se reconstruit au
  chargement en rejouant les liens. Une seule vérité sur le disque, pas deux à garder
  cohérentes.
- Les liens sont écrits **triés** (par source, puis cible) : deux `save` de la même
  base donnent le **même fichier octet pour octet** — comparable, versionnable.
- La forme **texte lisible** (`to_text`, T1.12) est une **sortie** pour l'humain, pas
  un format de rechargement. Le rechargement, c'est le `.rkyv`.

## D19 — Ordre de tri : poids décroissant, puis nom croissant `✅`

`links()` et `closest()` rendent leurs résultats triés par poids décroissant ; à
poids égal, par **nom** croissant (T1.6 bis). Sans ce second critère, deux appels
peuvent rendre deux ordres différents (un `HashMap` n'a pas d'ordre) et le texte
lisible change d'une exécution à l'autre.

## D20 — Les noms de l'API `✅`

Code en **anglais** (comme `symbols.rs`), commentaires en français. Les noms sont
fixés parce que les tests les appellent. *(Amendé le 31/08, D33 : cette API est portée
par la façade `Takalaya`, pas par `Memory` — `load` rend un `Takalaya`.)*

| Opération (SPECS-GLOBALES §4.1) | Fonction |
|---|---|
| accumuler (ingestion) | `accumulate(source, target, count: u32) -> Result<(), TakalayaError>` |
| remplacer (édition) | `replace(source, target, count: u32) -> Result<(), TakalayaError>` |
| lire un compte | `weight(source, target) -> Option<u32>` |
| lister les liens | `links(source) -> Vec<(&str, u32)>` |
| proximité | `closests(notion) -> Vec<(&str, f32)>` — **tous** les candidats, triés ; *amendé le 04/09 (choix utilisateur)* : pas de `k`, la troncature appartient à l'appelant (le curseur `largeur` de l'étape 5) |
| compter | `notion_count() -> usize`, `global_links_count() -> usize` — *renommé le 04/09 (choix utilisateur : « global » dit par opposition aux liens d'une notion)* |
| texte lisible | `to_text() -> String` |
| écrire / relire | `save(&Path) -> Result<(), TakalayaError>`, `load(&Path) -> Result<Takalaya, TakalayaError>` |

Les erreurs (amendé le 31/08, D33) :
`SymbolError { EmptyName }` (dans `symbols.rs`) · `MemoryError { Reflexive }` (dans
`memory.rs` — `NegativeWeight` a disparu avec D38, le type `u32` l'interdit) ·
`TakalayaError { Symbol(#[from]…), Memory(#[from]…), Io(String), Corrupt(String) }`
(dans `lib.rs`) — la fusion par `#[from]`.


---

# 7. Décisions du 30 août 2026 — après le cadrage Cortex de la réflexion

> Issues de `../docs/SPEC-ARCHITECTURE.md` 2.8 (abstraction lue, pas construite), 3.5.11
> (le raisonneur), 3.6 (génération), 5.6.9 (poids et score de chemin). Cinq décisions
> prises ensemble, une conséquence.

## D21 — La proximité est un score harmonique, dès l'étape 1 `✅`

**Les deux mondes.** *Produit* : `closest` scorait chaque voisin commun par
`w(a→v) × w(b→v)` — `math`/`physique` = 2×4 + 3×1 = 11,0 ; l'unité change à chaque
saut de profondeur. *Harmonique* : chaque voisin commun est un chemin `a → v ← b`
combiné en série, `1/(1/w(a→v) + 1/w(b→v))`, et les voisins communs s'additionnent
(parallèle) — `math`/`physique` = 1,33 + 0,75 = **2,08** ; l'unité reste celle du poids
à toute profondeur, et c'est la même formule que les chemins partiels de l'étape 5.

**Décision : harmonique, tout de suite** — T1.8/T1.9 réécrits, `closest` codée une
fois. Un lien à poids 0 ne contribue rien (on le saute, `1/0` n'a pas de sens). Un
candidat de score 0 n'est pas rendu.

## D22 — Les types de l'utilisateur sont conservés `✅` (amendée le 01/09)

État courant (après D33, D38 et l'amendement ci-dessous) :

`type NodeId = u32; type Depth = u32; type Count = u32;`
`Edge { node, depth, count, pmi: f32 }` (le `pmi` est le **cache** D38.5 — recalculé
par sommeil, jamais dans le fichier canonique ; 0.0 tant que les marges n'existent
pas), `Node { outbound: HashMap<NodeId, Edge>, inbound: HashSet<NodeId> }`,
`Memory { nodes: HashMap<NodeId, Node> }` — sans `symbols` : les noms vivent dans la
façade `Takalaya` (D33). *(La forme d'origine disait `Score = f32` et `Edge.score` —
remplacés par l'amendement.)*

*(Amendée le 01/09, avec D38 :)* le champ stocké s'appelle **`count`** (`Count = u32`,
le compte) — le mot **« score »** est réservé au **calculé** (`f32` : l'harmonique de
`closest`, les chemins partiels, le PMI), qui n'est la propriété d'aucune arête (il
appartient à un chemin, relatif à une recherche) et n'est **jamais stocké**. L'étape 5
a donc sa **propre** struct `Partial { node, depth, score: f32, motif }` — `Edge` ne
sert que le stockage ; son champ `depth` reste réservé (toujours 1). `inbound` sans
poids : le compte se relit dans `outbound` de la source (une seule vérité).

## D23 — Une quantité est une valeur sur l'arête vers le nœud-unité `✅`

**Les deux mondes.** *Nœud par valeur* : `lynx →weight→ "20 kg"` crée un nœud `20 kg`,
puis `21 kg`, `20.5 kg`… — des millions de nœuds sans voisins, incomparables entre eux
sans parser leur nom. *Arête vers l'unité* : `lynx →weight→ kg` avec, dans une colonne
creuse `(lynx, weight, kg) → 20.0`, la valeur. Un seul nœud `kg`, la valeur est un
nombre, `to_text` montre `--weight--> kg 20`.

**Décision : l'arête.** `🔸` Une valeur vue plusieurs fois → moyenne pondérée par le
poids du lien (à confirmer contre un histogramme, roadmap B4.5).

**Amendée le 25 octobre 2026 (étape 4 codée, D45, D56).** Ce qui est réellement sur le disque : une quantité est un **composé**
`kg{valeur: 20}` dont la tête est l'unité `kg` et dont la partie `valeur` est la notion « 20 » ; la valeur 20.0 de cette notion
est dans la colonne `numbers` (`Memory::numeric`). `lynx →weight→ kg{valeur: 20}` est un lien ordinaire, compté comme les autres.
Exemple : trois lectures à 20 kg et une à 25 kg donnent deux liens, de comptes 3 et 1, vers deux composés distincts. La moyenne
(20 × 3 + 25 × 1) / 4 = 21,25 kg est **une lecture**, `mean_quantity`, calculée à la demande sur la première unité rencontrée :
rien n'est stocké. `quantities` rend la liste complète (valeur, unité, comparateur, compte) — c'est l'histogramme. Le `🔸` est levé.

## D24 — La table des motifs est stockée dans takalaya `✅`

**Les deux mondes.** *Cortex* : la table `(≈, agent) → 0,80` vit dans un fichier Python à
côté de la politique — simple, mais le savoir « quels enchaînements sont fiables »
n'est pas dans la base qu'un humain ouvre. *takalaya* : la table est une colonne de
plus dans le `.rkyv`, apparaît dans `to_text`, s'édite comme un poids ; `step` la lit
(facteur multiplicatif), ne la modifie jamais ; `set_motif` est la seule écriture, sur
demande explicite de Cortex.

**Décision : takalaya.** Défaut 1,0, jamais stocké.

**Codée le 25 octobre 2026 (étape 5, pas 3).** Sur le disque : `motifs: FxHashMap<(Vec<NodeId>, Option<NodeId>), f32>` dans `Memory`,
sauvée dans le `.rkyv` avec le reste. La clé est la suite des rôles et une tête optionnelle : `([≈, agent], None) → 0,8` s'applique à
toute tête ; `([is_a, kind], Some(manger)) → 0,9` s'applique à `manger` seulement, et `motif_confidence` retombe sur l'entrée sans tête
si l'entrée avec tête manque. `set_motif(…, 1.0)` retire l'entrée. `step` multiplie le score de chaque pas par la confiance du motif
**courant** (donc `[assoc]` et `[assoc, assoc]` valent 1,0 même si `[assoc, assoc, agent]` vaut 0,15 : seul le dernier pas est pénalisé).
`to_text` finit par une section `motifs:` quand la table n'est pas vide : `  ≈ agent 0.8`, `  is_a kind [manger] 0.9`.

**Les seuils de `fill` (étape 5, pas 5) sont des premières valeurs**, à calibrer à l'étape 8 par prédiction masquée : le verdict est
`Yes` si la masse des « oui » vaut au moins 1,5 fois celle des « non », `No` dans l'autre sens, `Unknown` entre les deux ou si tout est
nul ; le latéral garde `cursors.width` semblables par partie ; la montée suit au plus 3 niveaux d'`is_a`, les 3 parents les plus comptés
à chaque niveau, et au plus 256 combinaisons de niveaux. Exemple (T5.16) : « le renard mange-t-il la souris ? » rend `Yes` par deux
chemins — renard ≈ chat puis `manger{chat, souris}` ×340, et renard is_a canidé is_a carnivore, souris is_a rongeur, puis
`manger{carnivore, rongeur}` ×25 — et bascule à `No` après 800 lectures de `manger{renard, souris, polarité: non}`.

## D25 — La surface d'un événement est une colonne creuse de chaînes `✅`

`surface_text: HashMap<u32, String>` — le texte ou le fragment de code qui accompagnait
l'événement. Opaque pour takalaya (ni parsée, ni découpée). `🔸` Une seule surface par
événement (la première) — la provenance garde les autres documents.

**Amendée le 25 octobre 2026 (étape 4 codée).** La clé est **(composé, langue)** : `surface: FxHashMap<(NodeId, LangId), Box<str>>`.
La façade prend la langue par son nom (`set_surface(e, "rust", "let f = File::open(path)?;")`) et la crée si elle manque ;
`surface(e, "python")` sur une langue inconnue rend rien sans rien créer. La première surface gagne : un second `set_surface` sur la
même clé est ignoré. Le `🔸` est confirmé. Dans le même pas, les deux colonnes de trace sont **par composé** et non par arête :
`seen: (premier jour, dernier jour)` — le jour est un numéro fourni par Cortex, jamais une horloge, pour qu'une base rejouée donne
les mêmes jours (REALISATION-FINALE l'appelle D28) ; `provenance: Vec<NodeId>`, huit documents au plus, sans doublon, un document
étant une notion dont l'étiquette est son chemin (D29). `weight_recent(composé, jour, demi-vie)` = compte × 2^(−jours écoulés /
demi-vie) est une lecture : 200 lectures au jour 9000 pèsent ≈ 165 au jour 9100 avec une demi-vie de 365, et 50 000 lectures au
jour 1000 pèsent ≈ 0,01. La quantification (ex-D27) est tranchée par D45 : une partie `quant` du groupe, pas une colonne.

## D26 — L'étape 6 (hauteurs d'abstraction) est supprimée `✅`

Fichier-tombe `roadmap/06-hauteur-abstraction.md` conservé pour la numérotation.
`is_a` est un rôle ordinaire (copule A4) ; aucune colonne `hauteur`, aucun lien `couvre`,
aucune induction. Une généralisation validée par un humain se matérialise avec
`event()` + `accumulate_role`, comme n'importe quel fait.


## D33 — L'architecture en couches : `Takalaya` est une fusion MINCE `✅` (31 août 2026, amendée le même jour)

```
Takalaya (lib.rs)   — l'API publique en CHAÎNES. Elle TRADUIT (Symbols), DÉLÈGUE
                      (Memory) et PRÉSENTE (tri D19, to_text, save/load D18). Elle ne
                      valide RIEN elle-même : ses seules erreurs en propre sont celles
                      de son seul travail en propre, le disque (Io, Corrupt).
Memory  (memory.rs) — le graphe en ENTIERS, gardien de SES invariants : lien réflexif
                      et poids négatif refusés par `validate`, appelée par `set` — la
                      seule fonction qui écrit. Porte MemoryError.
Symbols (symbols.rs)— chaîne ↔ entier, gardienne de SON invariant : le nom vide,
                      refusé par `intern`. Porte SymbolError.
```

- **`TakalayaError` est la fusion** : `Symbol(#[from] SymbolError)`,
  `Memory(#[from] MemoryError)`, plus `Io`/`Corrupt`. Dans la façade, un `?` suffit —
  aucune conversion à écrire, aucun `if`.
- **Pourquoi les invariants vivent en bas** : une couche « infaillible qui fait
  confiance » n'est protégée que par une convention ; le jour où un autre appelant
  arrive (`walk.rs`, la consolidation, le pont PyO3), rien ne l'empêche d'écrire un
  lien réflexif. Ici, **aucune écriture ne peut contourner `validate`** — c'est `set`
  qui l'appelle.
- Les tests visent la façade et comparent les erreurs **enveloppées** :
  `Err(TakalayaError::Memory(MemoryError::Reflexive))`.
- Règle pour les étapes 2+ : une table en ids et son invariant → `Memory` ; un nom →
  `Symbols` ; la traduction et le disque →
  `Takalaya`.

## D37 — Un appel refusé ne crée jamais de LIEN ; il peut laisser des noms `✅` (31 août 2026)

Conséquence directe de D33 : la façade traduit **avant** que `Memory` ne valide. Donc
`accumulate("math", "math", 1)` → `Err(Reflexive)`, et la notion `math` reste
internée — **un nom sans lien**, réutilisé tel quel au prochain appel valide. C'est
bénin : la création d'un nom est idempotente, ne pèse rien, et n'affirme rien (aucun
lien). Le contrat testé (T1.13/T1.14/T1.16) : après un refus, `link_count()` n'a pas
bougé et `weight` rend `None` — on ne teste plus `notion_count() == 0` après
traduction. Seul un nom **invalide** (vide) n'entre jamais : `Symbols` le refuse à la
porte.


## D38 — Le poids stocké est le compte brut (`u32`) ; le PMI est une lecture `✅` (1ᵉʳ septembre 2026)

**Les deux mondes.** *Stocker le PMI (`f32`)* : Cortex compte, calcule le PMI, envoie
des poids finaux — mais le PMI dépend de `Z` (total global) et des marges `m(·)`, donc
**chaque nouveau document invalide tous les poids stockés**, y compris ceux des arêtes
non touchées ; il faut tout recalculer avant d'écrire. *Stocker le compte (`u32`)* :
`accumulate` = +n, exact, incrémental ; le PMI se calcule à la lecture.

**Décision : le compte.** Conséquences :

- **le négatif et NaN disparaissent par le type** — plus de `validate_score`, plus de
  `MemoryError::NegativeWeight`, aucun check à l'exécution (la réponse définitive à
  « trop de checks ralentissent ») ;
- `u32` plafonne à ~4,3 milliards par lien — hors d'atteinte, même Wikipédia entier ;
- le `f32` n'existe que dans les **scores calculés** : l'harmonique de `closest` (D21,
  `score as f32` au moment du calcul — mesuré : 0,06 ms, 13× plus rapide que la
  version flottante) et, plus tard, la lecture `pmi(a, b) -> f32` ;
- la lecture PMI exigera les **marges** (un total sortant `u64` par nœud + un `Z: u64`
  global, deux additions par écriture) — ajoutées **avec** `pmi()`, à l'étape 10, pas
  avant (rien ne les lit d'ici là) ;
- **le cache PMI vit DANS l'arête — amendé le 01/09 (3ᵉ passe, demande utilisateur)** :
  `Edge.pmi: f32`, à côté du compte — même ligne de cache, **un seul accès** pour lire
  le couple (compte, PMI), aucune colonne parallèle à maintenir. **Recalculé à chaque
  sommeil/passe d'ingestion** (jamais entretenu au fil de l'eau) ; à l'écriture d'une
  arête **nouvelle du jour**, rempli immédiatement depuis les marges vivantes (trois
  logarithmes) dès que celles-ci existent (étape 10) — avant, le champ vaut 0.0 et
  rien ne le lit. Pourquoi la fraîcheur tient : une journée d'ingestion déplace
  `ln Z` de ~10⁻⁴ et `ln m(a)` de ~10⁻³ — la dérive entre deux sommeils est
  imperceptible. **Sérialisation** : `Edge.pmi` n'entre **jamais** dans le fichier
  canonique (`base.rkyv` = comptes purs, déterministe, diffable) ; il voyage
  naturellement dans le fichier cache (B8.3, la `Memory` archivée, jetable) et se
  recalcule au `load` du canonique ;
- **la marge est NON directionnelle — « monde A », confirmé le 01/09** : une seule
  marge par nœud, `m(x) = Σ c(x→·) + Σ c(·→x)` (les deux bouts, comme `comptage.py`).
  Le « monde B » (deux marges par sens, `m_out`/`m_in`, hasard de référence par
  position) est noté `🔸` **en réserve pour l'étape 2+**, quand les nœuds-événements
  créeront des carrefours orientés — cours `09-pmi.md` §7 pour la formule et les
  valeurs comparées ;
- tranche le point ouvert **#20** de `../docs/SPEC-ARCHITECTURE.md` (5.10.2) : la
  transformation compte → PMI vit côté takalaya, en lecture.

## D39 — La mémoire courte est un calque au-dessus de la longue `✅` (1ᵉʳ septembre 2026)

**Le besoin (cas d'usage d'abord)** : écrire le document/chat courant **pendant** que
le raisonneur lit ; plusieurs contextes isolés (un calque par document) ; oublier un
document instantanément (rembobinage, SPEC 4.4) ; la nuit, verser dans le long terme.

**Le mécanisme** : un calque = une **petite `Memory` de deltas** (la même struct — la
machinerie unique) posée sur une base **immuable pendant le jour**. Lecture = vue
fusionnée (somme des comptes) ; écriture = le delta seul ; oubli = `drop` du calque ;
consolidation = rejouer les deltas dans une **nouvelle** base puis **bascule atomique**
du pointeur (`Arc`), lecteurs jamais bloqués. C'est le motif journal/memtable du cours
3 §5 et le calque-par-chat de SPEC 4.6, réunis.

**Ce que ça remplace** : la colonne `scope` (`u8` par nœud/arête) prévue en B8.1.
L'étiquette de portée (5.2) devient **l'identité du calque**, pas une colonne. Le prix
accepté : une lecture de vue paie N accès (base + N calques, N petit) ; en échange, la
concurrence tombe **par construction** — la grosse structure partagée n'est jamais
écrite le jour, chaque calque a un seul écrivain naturel, et le verrou éventuel ne
couvre qu'un petit delta.

**Ce que ça impose dès maintenant** (déjà tenu) : lectures `&self`, écritures
`&mut self`, pas de mutabilité intérieure, pas d'état global.

*(Précisé et étendu le 01/09 par **D40** : la forme exacte du calque — deux tables —,
le gel par consommation de type, les chaînes de versions, les vues d'agrégation.)*


## D40 — Le système multi-calques : positions, gel, vues `✅` (1ᵉʳ septembre 2026)

> Réalise `../docs/SPEC-ARCHITECTURE.md` **5.11**. Étape 8 (B8.1/B8.2).

**1. L'inscriptibilité est une position structurelle, tenue par les types.**
Au plus **un calque ouvert par contexte** (le sommet de sa pile) ; tout le reste est
gelé, définitivement. En Rust :

```rust
pub struct Layer { pub adds: Memory, pub sets: Memory }   // deux Memory ordinaires

pub struct View {
    frozen: Vec<Arc<Layer>>,    // gelés — Arc : le &mut est INOBTENABLE par le type
    open:   Option<Layer>,      // le seul endroit où &mut existe — possédé
}

pub fn freeze(layer: Layer) -> Arc<Layer>   // CONSOMME : après l'appel, plus d'écriture possible
```

Pas de drapeau `read_only` vérifié à l'exécution : geler déplace la valeur dans un
`Arc`, et le compilateur fait le reste.

**2. Un calque = `adds` + `sets`.** Un delta additif seul ne peut pas **baisser** une
valeur du dessous (les comptes sont `u32`, D38 — pas de −12 400 possible). `adds` se
somme, `sets` masque. `replace` à travers une vue écrit dans `sets` ; `accumulate`
dans `adds`.

**3. La lecture est un pli, du haut vers le bas** : sommer les `adds` en descendant ;
au premier `sets` rencontré, s'arrêter — sa valeur + les `adds` accumulés au-dessus ;
sinon base + tous les `adds`. (Exemple chiffré : SPEC 5.11.3.)

**4. Chaînes de versions** : version = calque gelé sur la précédente ; nouvelle
version = `freeze` + ouvrir ; rembobiner = `drop` de l'ouvert ; auditer = vue arrêtée
à vN ; tasser = consolidation de la chaîne.

**5. Les agrégats (projet, vue centrale) sont des `View`** — des listes ordonnées de
gelés, rien de stocké. Synergie : chaque raisonneur/fil tient sa vue ; le gelé est
partagé par `Arc`, zéro copie, zéro verrou. Matérialiser un agrégat = consolider la
liste en un calque gelé unique quand le pli devient trop profond.

**6. Une seule mécanique de consolidation, à tous les étages** : ouvert → gelé →
fusionné par étage → base (la nuit, construite à côté puis bascule atomique du
pointeur — lecteurs jamais bloqués). Le motif LSM du cours 3 §5.

**7. Le point d'écriture partagée restant : `Symbols`.** Les ids doivent être communs
à tous les calques → la table est partagée, en ajout seul, sous `RwLock` (pris à
l'apparition d'un mot nouveau seulement). À poser à l'étape 8, pas avant.

**8. Ouvert** `🔸` : conflit de `sets` entre calques frères d'une vue — l'ordre de la
liste décide (le dernier gagne), la consolidation le signale ; profondeur au POC —
deux niveaux (base + document + chat).

---

## D18 bis — Le fichier de `save` actuel : Takalaya entière archivée `🔸` (4 septembre 2026, à trancher)

Le pas 9 a été codé en sérialisant `Takalaya` entière (derives rkyv jusqu'à `Edge`), sans
la `Snapshot` plate de D18. Mesuré (`cours/libraries/01-rkyv.md` §8, banc
`cours/libraries/rkyv-bench/`) : rechargement modifiable **4× plus rapide** que le rejeu
de la Snapshot (0,45 s contre 1,87 s) ; fichier **directement ouvrable en place** par
mmap + `access_unchecked` en 26 µs, sans RAM, avec index (`nodes.get(id)`) — c'est déjà
la forme archivée de D17/B8.3, pas besoin d'un second format. Coût : 2,8× plus d'octets
(69 Mo contre 25 Mo pour 2 M de liens) et **perte du déterminisme octet à octet** entre
processus (ordre interne des HashMap — vérifié : deux exécutions, deux fichiers
différents ; la Snapshot triée, elle, est identique). Le pmi (cache), `depth`, `inbound`
et les compteurs partent dans le fichier — D38.5 (« le pmi n'entre jamais dans le
canonique ») ne tient plus au sens strict.

**⚠️ À trancher par l'utilisateur** — deux mondes :
- **(A)** garder le fichier entier comme fichier de travail ET d'échelle ; la Snapshot
  devient un format d'**export/diff** optionnel (étape 9) ; D18 et D38.5 sont amendés
  en ce sens. Avis de l'assistant : A.
- **(B)** revenir à la Snapshot canonique (déterministe, comptes purs) + ce fichier
  comme cache jetable — deux fichiers, comme D17/D18 le prévoyaient.

**Codée le 25 octobre 2026 (étape 8, `code/src/layer.rs`).** Le point 8 (les conflits de `sets` entre calques frères) est tranché
comme prévu : à la consolidation, **le dernier calque de la liste gagne**, et `set_conflicts(&calques)` rend la liste des arêtes
remplacées par plus d'un calque, pour que l'appelant le sache. Exemple (T8.11) : le calque A pose `guitare →assoc→ luthier = 5`, le
calque B pose `= 9` ; `consolidate(layout, &[A, B])` lit 9, et `set_conflicts` rend une entrée, `(guitare, Key{1‖assoc, luthier})`.
Mesure : le pli à 3 étages lit en 3,5 ms ce que la base seule lit en 1,3 ms (20 000 lectures, release) ; la référence disait 2,6×.

## D41 — `FxHashMap` pour les clés entières de `Memory` `✅` (4 septembre 2026 — appliqué, contrat 24/24)

Mesuré (cours rkyv §8) : std `HashMap` hache en SipHash-1-3 — 87 ns par `get` sur 2 M
d'entiers ; `FxHashMap` (crate `rustc-hash`) — 23 ns. Appliqué à `memory.rs` dans la
copie : lecture par id 328 → **95 ns**, `closests` 65–98 → **39 µs**, ingestion
1,4–2,2 → **1,13 s** ; les derives rkyv passent, contrat 20/20. Deux lignes changent :
`use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};` et `HashMap::default()`
à la place de `HashMap::new()` (trois occurrences). Fx n'est pas résistant aux clés
hostiles — sans objet, les clés sont nos ids. `Symbols` reste en std (clés `String`,
gain marginal, 766 → 650 ns par nom).

---

# 8. La forme finale (4 septembre 2026) — D42 à D50

> Consignées sur délégation (« si tu estimes le système abouti, consigne »). La référence
> technique est `REALISATION-FINALE.md` (§ cités). Les **⚠️** inversent une décision
> antérieure : à contester explicitement si désaccord.

## D42 — Le composé : squelette + empreinte (hash-consing) `✅` · codé (étape 2, 21 octobre 2026)

Un composé (événement, groupe nominal, quantité, schéma, forme lexicale) est un nœud
ordinaire avec `head: Option<NodeId>` et `parts: Box<[(RoleId, NodeId)]>` trié. Son
identité est l'empreinte 128 bits de `(head, parts)` ; `Memory.skeletons: empreinte →
ids`, vérifié par comparaison. Un composé ne change jamais ; ses parties existent avant
lui → aucun cycle. Pas de nom synthétique : `to_text` relit le squelette. **Un seul
mécanisme** pour `event()`, `group()`, les schémas (REALISATION §1.4, MODELE §7.1).
Remplace la « table des squelettes `HashMap<Skeleton, NodeId>` » de roadmap 02 et
`Edge.depth` (retiré, toujours 1).

## D43 — ⚠️ Structure, profil, occurrences : trois tables par nœud, direction inversée `✅`

`Node = { head, parts, count ; outbound, inbound, marges (le PROFIL : agrégats à comptes,
`FxHashMap<RoleId, FxHashMap<NodeId, Edge>>`) ; occurrences (`FxHashMap<RoleId,
Occurrences>` : les composés dont je suis une partie) }`. **⚠️ Inverse MODELE §2.3 /
roadmap 02** (`chat →agent→ e`) : contenir n'est plus une arête de profil ; le composé
contient (`parts`), la partie est contenue (`occurrences`). `RoleId = NodeId`
(D51 : un rôle est un nœud quelconque, pas de table). `Occurrences =
Open(FxHashSet) | Frozen(Box<[NodeId]> trié)` — le gel (D40) trie, l'intersection lit.
(REALISATION §1.2)

## D44 — Le profil se projette sur la chaîne des têtes `✅` · codé (étape 2, 21 octobre 2026)

À chaque occurrence d'un composé, chaque partie `(r, p)` incrémente `x →r→ head` pour
tout `x` de la chaîne des têtes de `p` (le groupe, puis son nom ; l'événement, puis son
verbe). `chat{bleu}` agent de `courir` nourrit `chat →agent→ courir`. Sans ça le profil
des notions nues mourrait de faim. L'association entre co-participants (`assoc`) reste
une écriture de l'extracteur. PMI et marges : sur le profil seul, par construction.
(REALISATION §1.3)

## D45 — ⚠️ Polarité, modalité, temps, aspect, quantification : des parties `✅`

**⚠️ Remplace les colonnes de roadmap 04 B4.1.** Ce sont des parties vers des notions
réservées (`polarité: non`, `modalité: possible`, `temps: passé`, `aspect: en_cours`,
`quant: tous` sur le groupe-argument) — obligatoire avec le hash-consing (sinon « mange »
et « ne mange pas » fusionnent). Le défaut est l'absence. Restent en colonnes creuses ce
qui n'est pas l'identité : `provenance` et `seen` **par composé** (plus par arête),
`surface` et `traits` **par (composé, langue)**, `numeric` (les nombres sont des nœuds :
`heure{nombre: 1, cmp: >}`), `confidence` (dérivés, calques de nuit seulement). D23 :
la moyenne devient une lecture. D2 respecté dans l'esprit. (REALISATION §1.5–1.6, §2.3)

## D46 — Description contre individu : l'ancrage `✅`

`chat{attribut: bleu}` compte tous les chats bleus (statistique). Un individu est un
composé avec une partie `contexte: <document | tour>`. L'ingestion de corpus n'ancre pas ;
la mémoire de dialogue ancre. Un mécanisme, deux régimes. (REALISATION §1.7)

## D47 — La subsomption : `matching(head, parts, forbidden)` `✅` · codé (étape 2, 21 octobre 2026)

Intersection des `occurrences[r]` des parties demandées (et de leurs groupes de tête,
2 niveaux), plus petit ensemble d'abord, filtrée par tête et par parties **interdites**
(`(polarité, non)` par défaut à l'étape 5). C'est la lecture « un chat court-il après une
souris ? » sur un événement à cinq parties. (REALISATION §2)

## D48 — Les symboles : dédup par la chaîne, `IdSpace` unique, rôles = notions `✅` · codé (étape 2, 21 octobre 2026)

> **Précisée le 6 septembre** : **`Symbols` n'attribue jamais de numéro** — elle `bind` une
> chaîne à un id que le **tampon d'unification** (`Takalaya::notion_in` + `IdSpace`) a créé et
> injecté dans `Memory` (`touch`). Un composé passe par le même tampon sans toucher `Symbols`.
> **Structure par langue** (proposée par l'utilisateur, adoptée le même jour) :
> `Symbols { langs: Vec<Language>, of_notion: NodeId → [(LangId, LabelId)] }` où
> `Language { name, labels: Vec<Label { text, denotes }>, by_string: chaîne → LabelId, by_len, forms }` —
> un `LabelId` est un index **dans sa langue** ; `denote(lang_id, label_id, node_id, count)`.
> Vérifié sur la référence (118 tests, `cours/reference/symbols.rs.txt`).
>
> **⚠️ Amendée le 4 septembre au soir** (en écrivant la roadmap 02 en pas) : **une
> étiquette n'est pas un nœud de `Memory`**. Des arêtes `dénote` dans le graphe auraient
> compté dans `global_links_count`/`links` (les 24 tests de l'étape 1 cassaient — une
> refonte déguisée) et mis la morphologie dans le graphe sémantique. `Symbols` porte
> `labels: Vec<Label { lang, text, denotes: Vec<(NodeId, Count)> }>`, `by_string`,
> `of_notion`, et à l'étape 7 `forms`. La traduction = le partage d'une notion (pas
> d'arête `traduit`). Le « calque lexical par langue » = un fichier de `Symbols` par
> langue. `Memory` reste purement sémantique (D33). Détail : `REALISATION-FINALE.md` §3.


`Symbols = { langs, by_string: (LangId, chaîne) → étiquette, text: étiquette → (LangId,
chaîne) }` ; les relations lexicales (`dénote`, `de`, `traduit`) sont des arêtes de profil
de `Memory` ; une étiquette n'a pas de squelette, un composé n'a pas de chaîne. `IdSpace
{ next: AtomicU32 }` alloue tous les ids (notions, composés, étiquettes, tous calques) —
avec `Symbols` le seul point d'écriture partagé (D40). ~~`Memory.roles: Vec<NodeId>`~~ (retirée par D51 : `RoleId = NodeId`) :
un rôle est une notion (étiquetée par langue). Réservés : `0 = kind`, `1 = assoc`, puis
`is_a`, `dénote`, `de`, `traduit`, `≈`, `instance`, `exception`, `polarité`, `modalité`,
`temps`, `aspect`, `quant`, `nombre`, `cmp`, `contexte`, `tête`. API : `candidates(lang,
texte)`. L'étape 1 = une langue par défaut, une étiquette ↔ une notion à la création.
*(Amendé le 5 octobre 2026 par D55 : pas de langue par défaut cachée — la table 0 est le vocabulaire,
la langue des textes est nommée par `Takalaya::new(lang_name)`.)*
Étend SPEC 2.6.5 (monde B de 2.6.6). (REALISATION §3)

## D49 — L'alias : fusion et scission `✅`

`alias: id → id` dans un calque de nuit ; le jour, `resolve(id)` à l'entrée des lectures ;
la nuit suivante fusionne physiquement et **réempreinte** les composés touchés. Fusion :
`s ≥ 0,9` dans les deux sens et (même langue, ou une ancre commune entre langues).
Scission : une autre langue partitionne le profil en amas de `s ≤ 0,1` (SPEC 2.5 amendé).
(REALISATION §3.4, §4.1)

**Codée le 25 octobre 2026 (étape 8, `code/src/night.rs`).** Une **garde** s'ajoute à la règle : `ALIAS_MIN_PROFILE = 10` — deux
notions ne sont candidates à la fusion que si chacune a **au moins 10 arêtes de profil**. Sans elle, le test T8.16 (quatre oiseaux à
trois voisins identiques) fusionnait les quatre oiseaux en un seul : trois voisins communs ne distinguent rien. La scission n'est pas
codée (aucun test ne la demande encore). La fusion physique (`merge_aliases`) rend aussi la table étendue aux composés réempreints,
que `Symbols::redirect` applique : l'étiquette « voiture » dénote ensuite `auto`.

## D50 — ⚠️ La nuit : calques dérivés dans l'ordre, schémas automatiques `✅`

`consolidation` (hash-consing compris : deux composés égaux nés dans deux calques →
alias + somme) → `alias` → `pmi` → `similaires` (harmonique sur PMI, par rôle, 50) →
`schémas` (parents = `is_a` de PMI ≥ 1,0, 3 max, chaîne ≤ 3 ; support ≥ 3 ; couverture =
num / min denom ; instances bornées à 8) → `exceptions` → `motifs` (confiance par
(motif, tête) par prédiction masquée : 1 000 composés, seuil 60 %). **⚠️ Amende SPEC
2.8.4** (validation humaine préalable) : dérivés automatiquement, dans des calques
jetables, tracés par leurs instances ; un schéma de niveau 0 et une phrase générique lue
sont le même nœud. Mesures M1 (règle plantée), M2 (100 schémas lus ≥ 80 %), M3 (masquage).
(REALISATION §4, §5)

**Codée le 25 octobre 2026 (étape 8).** Deux précisions fixées par le code : **les parents** d'une notion sont ses `is_a` de PMI ≥ 1,0
triés par PMI, 3 au plus ; si aucun n'atteint le seuil, **le plus fort reste** (sur une petite base, aucun PMI ne dépasse 1,0 et il
faut quand même pouvoir monter) ; sans PMI posé, l'ordre est celui des comptes. **Le masquage est « à la classe près »** : une
prédiction masquée réussit si le nœud deviné est le nœud caché OU un nœud qui partage avec lui un parent `is_a` — parce que deux
composés qui partagent toutes leurs autres parties ET la partie masquée seraient le même composé, la prédiction exacte est impossible
par construction. Mesures : M1 (T8.15) le schéma `manger{carnivore, rongeur}` ressort avec support 12, couverture 1,0, niveau 2, et
aucun schéma de support ≥ 3 sur 1 000 phrases de bruit ; M3 (T8.17) précision ≥ 0,6 sur ≥ 12 tentatives pour `manger` ; la nuit
entière sur 100 000 événements prend 1,8 s en release (T8.19).

## D51 — Une arête, deux tables, des tranches `✅` (5 septembre 2026, validé point par point) · codé (étape 2, 21 octobre 2026)

**⚠️ Remplace D43 (trois tables typées) et amende D42/D48.** Tout ce qu'on sait d'un nœud
est **une arête** `(famille, rôle, cible) → Edge { count, pmi }`. Un nœud, c'est **deux
tables** : `out` (ce qui part de lui) et `in` (le miroir). Une **famille** est un régime
d'écriture — le sens du compte, l'invariant, qui écrit, si le PMI la mélange — codée sur
8 bits dans la clé ; un **rôle** est un nœud quelconque (24 bits) ; la cible un nœud.
Trié par `(famille ‖ rôle, cible)`, **une famille est une plage contiguë** du tableau, un
(famille, rôle) une sous-plage, les cibles y sont triées → intersection linéaire.

```rust
pub struct Key  { famrole: u32 /* famille << 24 | rôle */, node: NodeId }
pub struct Edge { count: Count, pmi: PMI }
pub enum   Adj  { Small(Box<[(Key, Edge)]>) /* trié */, Large(BTreeMap<Key, Edge>) /* ordonné : plages */ }
pub struct Node { out: Adj, r#in: Adj }
```

**Les quatre familles de départ** (une cinquième = une constante, jamais un champ) :

| famille | l'arête dit | `count` | invariant (tenu par l'API) | écrit par |
|---|---|---|---|---|
| `STRUCTURE = 0` | « je contiens X en rôle r » ; `kind` = ma tête | les occurrences du composé | immuable ; miroir exact | `compound()` seul |
| `PROFIL = 1` | « X a été r de moi n fois » | co-occurrences | miroir (D11) ; PMI | `accumulate`/`set`, projection D44 |
| `NATURE = 2` | « je suis un X » (rôle `est`) | déclarations | monotone | `new()`, `number()`, l'extracteur (`verbe`, `nom`…) — **jamais sur un composé** (D52.3) |
| `DERIVE = 3` | « la nuit a établi X » : `≈`, `instance`, `exception`, `alias` ; les hypothèses d'une question | ⌊1000·confiance⌋ | jetable (calque) | la nuit, le raisonneur |

⚠️ *D58 : ces quatre numéros ne sont plus des constantes du code. Ce sont les valeurs que les tests (et Cortex, s'il les
garde) donnent à `Families { structure, stats, nature, derived }` à la création d'une base ; la colonne « famille » se lit
désormais comme une fonction (`families.structure`, `families.stats`, `families.nature`, `families.derived`).*

**Ce qui disparaît** : `head`, `parts`, `count`, `occurrences`, `outbound`, `inbound`, les
marges stockées, `natures`/`members`, `RoleId` u16 et sa table, les flags, `kinds[]`, le
rôle `nature`, `Occurrences`, tout enum de type — et **le Levenshtein des squelettes**
(SPEC 2.8.5) : c'est `closests` sur la tranche `STRUCTURE`. Une seule écriture bas niveau,
`link(src, famille, rôle, dst, +n)` ; une seule lecture, la tranche ; `matching` =
intersection de tranches de `in` (une nature est une contrainte comme une autre) ;
`closests(x, familles)` = l'harmonique D21 sur les voisins communs dans le même
(famille, rôle), sur les tranches choisies ; ~~les marges = la somme d'une tranche, à la~~ (→ D53 : stockée dans le nœud, entretenue par profile.rs)
demande ; PMI **par famille**.

**Hors du graphe, et pourquoi** : `Symbols` (les chaînes, D33), les colonnes de **valeurs**
(`numbers: f64`, `surface`, `seen`, `provenance`, `confidence` — des valeurs, pas des arêtes),
`IdSpace`, `skeletons` (index dérivé de la tranche structure, reconstructible).

**Coût mesurable** : 16 octets par arête quelle que soit la famille ; `courir#1` ≈ 160 octets
+ ses miroirs ; ~18 Go à 100 M d'événements (+20 % sur les tables typées) — le prix d'une
forme unique ; la forme archivée compacte. **Réservés** (vérifiés par la référence du 05/09) : 19 rôles, ids 1..=19 (`kind, assoc,
is_a, est, dénote, de, traduit, ≈, instance, exception, polarité, modalité, temps, aspect,
quant, valeur, cmp, contexte, tête` — `valeur` et non `nombre` : une chaîne = une notion, et
« nombre » est la nature), 15 natures, ids 20..=34 (`réservé, notion, composé, événement,
groupe, quantité, nombre, rôle, individu, schéma, motif, langue, verbe, nom, unité`), posés
dans cet ordre par `Takalaya::new()` ; `réservé` ne se déclare pas lui-même (réflexif). Détail : `REALISATION-FINALE.md` §1.2 ; résumé validé :
`resume-in-out-bounds.md`.

## D52 — La disposition physique du nœud `✅` (5 septembre 2026, validé) · codé (étape 2, 21 octobre 2026)

Six corrections trouvées en descendant D51 au niveau du pas 2 ; aucune ne change la
forme (une arête, deux tables, des tranches), toutes changent des octets et des écritures.

1. **Base dense, calques creux.** Les ids sont denses (`IdSpace` : 1, 2, 3…) → la base
   range ses nœuds dans un **`Vec<Node>`** indexé par id (pas de hachage, pas d'en-tête,
   et **la sauvegarde redevient déterministe** — D18 retrouvée) ; un calque (étape 8), qui
   touche 1 000 nœuds sur 10⁸, garde une `FxHashMap`. `enum NodeStore { Dense(Vec<Node>),
   Sparse(FxHashMap<NodeId, Node>) }`, dès l'étape 2.
2. **`Adj::Small` est un `Vec`**, pas un `Box<[…]>` (qui réalloue à chaque insertion — 8
   allocations par composé, l'ingestion dominée par l'allocateur). Gel = `shrink_to_fit`.
3. **La nature d'un composé n'est jamais déclarée : elle se déduit de sa tête.**
   `is(x, événement)` = `x` a une arête `kind` vers un nœud déclaré `verbe` ; groupe ↔
   tête `nom` ; quantité ↔ tête `unité`. Économie : 2 arêtes + 2 miroirs par composé
   (6,4 Go à 10⁸) et la table `in[événement]` à 10⁸ entrées, que personne ne lit d'un
   bloc (la nuit travaille par tête). `event()` déclare le **verbe** `verbe` (monotone),
   `group()` déclare le nom `nom` ; `composé` reste une nature réservée pour les cas où
   la tête ne dit rien.
4. **Le compte d'un composé vit sur son arête `kind` seule** ; les arêtes de parties
   portent `1` (présence). `bump` = 2 écritures au lieu de 2k. `closests` sur STRUCTURE
   pondère par la présence — ce qu'on veut.
5. **Empreinte 64 bits, vérifiée.** Le squelette est toujours comparé après l'empreinte
   (D42) ; une collision coûte une comparaison, pas une erreur. `skeletons:
   FxHashMap<u64, NodeId>` + `collisions: FxHashMap<u64, Vec<NodeId>>` pour les rares
   doublons : 12 octets par composé au lieu de ~50 (1,5 Go au lieu de 5 à 10⁸).
6. **Le miroir `in` garde son `Edge`** (uniformité, mélange des familles, `closests` lit
   le compte côté `in` sans second accès) — noté : ~30 % des octets d'arêtes ; la forme
   archivée (étape 8) peut le compacter sans changer le modèle.

Résultat pour un événement à 5 parties : ~150 octets + 12 d'index (contre ~220 + 50) ;
~12 Go à 10⁸ événements au lieu de ~18. (REALISATION §1.2, roadmap 02 pas 2/4/6.)


---

## D53 — La marge de profil est stockée dans le nœud `✅` (22 septembre 2026, validé)

**⚠️ Amende D51 (« les marges = la somme d'une tranche, à la demande »)**, sur remarque de
l'utilisateur en écrivant `update_pmi` : une marge recalculée coûte le degré du nœud ; sur un
hub (`build`, 10⁶ arêtes entrantes à 10⁸ événements) le PMI vivant (étape 10) paierait ~1 ms
par écriture au lieu de ~100 ns. Et un compteur entretenu par un `if family == PROFIL` dans
`link` serait un cas particulier dans l'écriture générique — refusé aussi.

**La forme retenue** : `Node { out, in, margin: u64 }`, la marge de profil (Σ des comptes
PROFIL sortants + entrants, non directionnelle, monde A). **Elle est entretenue là où la
famille est écrite** : `accumulate` (`+= count` sur les deux nœuds) et `set` (`+= count −
previous_count`), dans `profile.rs`, qui sont les deux seules écritures de PROFIL. `link`
et `set_count` restent sans famille et sans marge. `margin(node_id)` est une lecture de
champ ; `update_pmi`, `global_pmi_update`, `z_alpha_recount` et le PMI vivant la lisent.
Les rejeux bruts de l'étape 8 (`link_raw`, `set_raw`, `clone_all`) finissent par
`recompute_margins()` (une passe). Coût : 8 octets par nœud (0,8 Go à 10⁸).

Vérifié sur la référence : 118 tests + 9 perfs, inchangés. (Roadmap 02 pas 2.3/3.2/3.3,
08 pas 2, 10 pas 1 ; REALISATION §1.2 ; résumé.)

**D53.2 — `z_alpha` entretenu dès l'étape 2** (22 septembre, sur remarque de l'utilisateur :
« le recalculer à chaque fois n'est ni idéal ni élégant »). `Memory.z_alpha: f64` (la somme,
sur tous les nœuds, de leur marge^α — le terme global du PMI) est entretenu **par
différence** dans `accumulate` et `set`, juste après la marge : `z_alpha += m_new^α −
m_old^α` pour les deux nœuds (`update_z_alpha`, profile.rs). `update_pmi` lit le champ (plus
aucun parcours). `global_pmi_update` et `recompute_margins` le **resynchronisent** par
`z_alpha_recount` : l'entretien flottant dérive de quelques 1e-12 par écriture, la nuit remet
la valeur exacte ; T10.8 vérifie entretenu = recompté à 1e-6 près. L'étape 10 n'a plus
qu'à poser `Edge.pmi` à l'écriture (`live_pmi`). Coût mesuré : aucun ralentissement visible
(T2.19 : 180 ms / 100 000 événements). Le monde « entretenu seulement si `live_pmi` » est
écarté : il laissait `update_pmi` avec une valeur périmée ou un parcours complet. Cours :
`cours/10-z-alpha-entretenu.md`.

---

## D54 — `memory/` est agnostique : les familles sont choisies au run `✅` (23 septembre 2026, validé) · codé (étape 2, 21 octobre 2026)

**⚠️ Amende D51 (les familles comme constantes du graphe), D52.3 (la déduction de nature dans `Memory`)
et D53/D53.2 (une marge et un `z_alpha` pour la seule famille profil).** Sur exigence de l'utilisateur :
« les familles sont choisies au run du projet lors du remplissage de la base, pas ailleurs ; le code
doit être famille-agnostique ». Un `if family == PROFIL`, une constante `PROFIL` dans `memory/`, une
propriété qui n'existe que pour une famille : trois formes du même défaut, toutes retirées.

**La règle.** `memory/` ne contient aucune constante de famille ni de rôle et aucune règle de sens.
Une famille est un `u8` < `FAMILIES` (= 4, une capacité, pas un sens) que l'appelant fournit à chaque
appel. Toute propriété par famille existe pour toutes : `Node.margins: [u64; 4]`, `Memory.z_alpha:
[f64; 4]`, entretenues par `link` et `set` sans condition. Le PMI, `closests`, `global_pmi_update`
prennent la famille en paramètre. `grep PROFIL src/memory` rend zéro ligne : c'est le test.

**La disposition (`Layout`).** Un composé lie deux familles (celle qui porte son identité, celle où sa
projection écrit) et un rôle (la tête). Ces trois numéros sont une donnée de la base, `Layout {
structure, kind, projection }`, fixée par la façade à `Memory::new(layout)`, sauvegardée avec elle, lue
par `compound.rs` (`self.layout.structure`…), jamais une constante. `Skeleton::canonical(&layout, …)`,
`Skeleton::head(&layout)`.

**Le vocabulaire.** ⚠️ *Amendé par D58 : les numéros de famille ne sont plus dans `reserved.rs` ; ils sont dans le
`Layout` de chaque base, choisis par celui qui la remplit, et le code les y relit.* `src/reserved.rs`, à la racine du crate (plus dans `memory/`) : les quatre numéros
de famille, `LAYOUT`, les 55 réservés. `lib.rs`, `walk.rs`, `night.rs`, `layer.rs`, `export.rs`,
`archive.rs` — les modules de politique — l'importent et écrivent `PROFIL`, `STRUCTURE`… dans leurs
appels : c'est un choix d'argument, comme choisir le rôle `agent`. Les natures (« build est un
verbe », « un composé est un événement si sa tête est un verbe ») sont trois fonctions privées de la
façade (`declare`, `has_nature`, `nature_members`) sur des `link`/`has`/`sources` génériques ;
`nature.rs` et `profile.rs` n'existent plus, `reads.rs` porte les lectures d'une famille quelconque.

**Ce qu'un autre projet ferait.** `Memory::new(Layout { … })` avec ses propres numéros, ou une seule
famille et jamais de composé : le même moteur, sans code mort.

**Coût mesuré (référence, 119 tests, clippy 0).** Mémoire : +24 octets par nœud (2,4 Go à 10⁸).
Ingestion : 179 ms pour 100 000 événements — identique — grâce à `pow_alpha` (m^0,75 = √m·√√m, deux
racines au lieu d'un `powf` : avec `powf`, 336 ms). Nuit : 2,4 s. PMI vivant : 400 000 liens en 167 ms.
(Roadmap 00, 02 pas 2–8, 03, 08 ; REALISATION §1.2 ; résumé ; `short-updates/02-MISE-A-JOUR-D54.md`.)

## D55 — Deux tables : le vocabulaire, et la langue des textes fixée à la construction `✅` (5 octobre 2026, validé) · codé (étape 2, 21 octobre 2026)

**⚠️ Amende D48 (« l'étape 1 = une langue par défaut », la langue 0 nommée « fr » par `Symbols::new`).**
Question de l'utilisateur : « comment obtenir l'id sans préciser le langage ? ». `Symbols::id(text)` était
`id_in(0, text)` : la façade travaillait dans la langue 0 sans le dire, et `symbols.rs` décidait que cette
langue s'appelait « fr ».

**Le défaut montré sur un cas.** Une seule table contenait les 55 réservés et les mots des textes. La
phrase « le temps est beau » donnait au mot « temps » l'id 13, qui est le rôle `temps` : rien n'était
créé, `notion_count` ne comptait pas le mot, `to_text` ne l'affichait pas (filtre id > 55), la nuit ne
pouvait pas l'aligner. « de », « est », « non », « nom », « tous » : les mots les plus fréquents du
français tombaient sur des nœuds du schéma.

**La règle.**
1. `Symbols::new()` ne crée aucune table (comme `memory/` ne connaît aucune famille, D54). `Symbols::id`
   disparaît ; `Symbols::name(node)` = la première étiquette du nœud, toutes tables confondues.
2. `Takalaya::new(lang_name)` crée la table 0, `VOCABULARY_NAME` = « vocabulaire » : les 55 réservés et
   les noms de rôles créés au run (« agent », « patient »…). Puis la table 1, `lang_name` : la langue
   des textes. `new("vocabulaire")` panique.
3. La langue des textes est un champ `lang: LangId` de `Takalaya`, sauvé avec la base, sans setter : une
   lecture par chaînes ne dépend d'aucun appel précédent. Une autre langue passe par l'étape 7
   (`intern_in(lang, text)`, `candidates`) et les fonctions par id.
4. La table d'une chaîne est fixée par la place du paramètre : un mot (source, cible, tête, verbe,
   partie) → `lang` ; un nom de rôle ou de nature → `VOCABULARY` ; la valeur des six rôles fermés
   (`polarité`, `modalité`, `temps`, `aspect`, `quant`, `cmp`, prédicat `takes_vocabulary_value` dans
   `reserved.rs`) → `VOCABULARY`, jamais créée : absente = `TakalayaError::NotInVocabulary`.
5. L'affichage d'un nœud : son étiquette dans `lang`, sinon sa première étiquette (un rôle s'affiche
   par son nom du vocabulaire).
6. `find_id(text)` cherche un mot ; `vocabulary_id(text)` un nom du vocabulaire ; `text_lang()` rend le
   nom de la langue des textes.

**Ce qui a été écarté, et pourquoi.** La langue à chaque appel (`accumulate("fr", "math", "science", 2)`) :
un paramètre de plus sur la quarantaine de fonctions par chaînes, répété à l'identique sur chaque appel
d'un document, et une faute de frappe (« Fr ») crée une table vide où toutes les lectures échouent. Une
langue courante modifiable (`set_lang`) : `weight("chat", "souris")` répondrait selon le dernier appel
fait avant lui. Une table unique avec une langue nommée par l'appelant : règle le nom caché, laisse la
collision mot/rôle.

**Ce que `lang` n'est pas.** Une base reste UN graphe pour toutes les langues : les nœuds n'ont pas de langue, chaque
table de `Symbols` étiquette les mêmes nœuds (`of_notion[4711] = [(en, "cat"), (fr, "chat")]`). `lang` dit seulement dans
quelle table chercher une chaîne nue.

**Ouvert, à trancher à l'étape 7.** Les fonctions par chaînes ne lisent que `lang` ; une seconde langue passe aujourd'hui par
`intern_in` puis les fonctions par id. Deux mondes : la langue en argument de chaque fonction par chaînes, ou une vue
`t.in_lang("fr")` qui emprunte la base et offre les mêmes fonctions. Rien ne change au graphe ni à `Symbols` dans les deux.

**Coût.** Aucun sur `Memory`. Les tests appellent `Takalaya::new("fr")` ; les noms de rôles s'y
cherchent par `vocabulary_id`. Référence : 124 tests + 9 perfs + pont Python verts, clippy 0 ; T2.8,
T2.9, T4.14 et deux tests unitaires de `symbols.rs` sont le contrat de D55. (Roadmap 02 §1.2–1.5 notes,
§3.4, pas 4, 7, 8, 9 ; 04, 05, 07, 08, 09, 10 ; REALISATION §3 ; `short-updates/02-MISE-A-JOUR-D55.md`.)


## D56 — L'API pensée depuis Cortex : résoudre, puis écrire et lire par ids, le rôle toujours explicite `✅` (5 octobre 2026, validé) · codé (étape 2, 21 octobre 2026)

**⚠️ Amende l'API publique des étapes 1 à 10 (et D55 : la façade ne traduit plus de chaîne à chaque appel).**
Remarque de l'utilisateur : « si la seule fonction d'accumulation se fait sur un seul rôle codé en dur, ça n'a pas de
sens ». L'API avait grandi depuis le contrat de l'étape 1 (des chaînes, un rôle caché) ; chaque étape ajoutait une variante
à côté. Ce que Cortex fait réellement : il analyse une phrase (verbe, rôles, participants), résout chaque mot en notion
(en désambiguïsant : « souris » animal ou périphérique), écrit le fait par ids, interroge par ids, et ne repasse au texte
que pour afficher.

**Les incohérences relevées (et leur sort).**
1. Deux API pour le profil (`accumulate`/`weight`/`pmi`/`links` au rôle `assoc` caché, et `*_role`), qui ne mesuraient pas
   la même chose : `weight("army", "build")` sommait tous les rôles (5), `pmi("army", "build")` ne lisait que `assoc`
   (rien). → **Supprimées** : `weight(s, rôle, c)` lit un rôle, `weight_all(s, c)` les somme, le nom le dit. Il reste **une** écriture du
   profil, `accumulate(s, rôle, c, n)` : l'ancien `accumulate_role`, par ids, sous le nom court (proposé par l'utilisateur le 6 octobre ;
   un premier jet l'appelait `link`, nom déjà pris par l'écriture de `Memory`).
2. Le même fait entrait par deux portes : `event` projette `army →agent→ build` (D44), `accumulate_role` écrivait la
   même arête → double compte possible. → **Règle** : un fait lu dans une phrase passe par `event`/`group`/`compound` ;
   `accumulate` sert aux relations hors phrase (la co-occurrence `assoc`, un dictionnaire). La règle est une politique de
   Cortex, documentée ; takalaya ne peut pas distinguer les deux.
3. Les écritures par chaînes prenaient en silence la notion la plus comptée (`id_in` = `denotes[0]`), court-circuitant la
   désambiguïsation de Cortex. → **Supprimées** : une chaîne n'entre que par la couche « résoudre ».
4. D55 (la langue) était un symptôme du point 3 : la langue n'intervient plus qu'à la résolution.
5. Sept paires chaîne/id (`weight_role`/`weight_role_id`, `event`/`event_ids`, `compound`/`compound_ids`,
   `link_derived`/`_ids`, `is`/`is_id`, `derived`/`derived_ids`, `pmi_role`/`_id`). → **Une fonction chacune, par ids.**
6. Un rôle se crée par n'importe quelle chaîne (« agnet »). → **Gardé, ouvert** : `role(nom)` est un acte explicite de
   Cortex ; l'inventaire fermé reste une option si l'analyseur de Cortex a une liste fixe.
7. Marges et `z_alpha` entretenus pour les familles où ils n'ont pas de sens ; `DERIVE` range « confiance × 1000 » dans
   `count`. → **Notés le 5 octobre, traités par D57 le 15** : la famille statistique est déclarée dans le `Layout`, une seule marge ;
   le sens du compte par famille est une règle écrite dans `reserved.rs`.
8. Roadmap 10 pas 1 périmée depuis D54 (`profile.rs`, marge sans famille). → **Réécrite.**
9. Le pont Python n'exposait aucune écriture par ids. → **Le pont expose les trois couches.**
10. SPEC Cortex 5.10.3 (« des chaînes en entrée et en sortie, les entiers ne sortent jamais ») contredisait 5.10.5 et
    `candidates`. → **5.10.3 amendé.**

**L'API, en trois couches.**
1. **Résoudre** — le seul endroit où une chaîne entre : `intern(texte) -> id` (un mot, créé), `id(texte) -> Option<id>`
   (un mot, lu), `role(nom) -> id` (vocabulaire, créé et déclaré `rôle`), `vocabulary_id(nom)` (lu), `number(texte)`,
   étape 7 : `intern_in(langue, texte)`, `candidates(langue, texte)`. Sortie : `name(id)`, `render(id)`, `to_text`.
2. **Écrire, par ids, rôle explicite** : `accumulate(s, rôle, c, n)`, `replace(s, rôle, c, n)`, `compound(tête, parties, n)`,
   `event(verbe, parties)`, `group(nom, parties)`, `quantity(unité, nombre, cmp?)`, `link_derived(s, rôle, c, confiance)`,
   `set_motif(rôles, tête?, confiance)`, `add_provenance(composé, doc)`. Une partie est un couple `(rôle, partie)` d'ids.
   La valeur d'un rôle fermé (portée, comparateur) doit être un mot du vocabulaire : sinon `NotInVocabulary` (D55).
3. **Lire, par ids** : `weight`, `weight_all`, `pmi`, `links(s, rôle)`, `links_all(s)`, `closests`, `is(id, nature)`,
   `members(nature)`, `find`, `matching`, `parts`, `head`, `occurrences`, `tense`/`modality`/`aspect`/`quantifier`
   (rendent un id), `quantities`, `mean_quantity`, `derived`, `motifs`, `sounds_like`… Tri D19 : compte décroissant,
   puis **id** croissant (le tri par nom est de la présentation, chez l'appelant).

**Les tests** jouent le rôle de Cortex par des aides (`tests/common/`, un fichier par étape, chacun inclus seulement par les tests de son étape) qui résolvent les
chaînes puis appellent l'API par ids ; ce n'est pas une couche du moteur. Référence : 126 tests + 9 perfs + pont Python
verts, clippy 0 ; T2.8 (D55 par ids), T2.10 et T2.20 (D56) sont le contrat. (Roadmap 02 §3.4.4 et suivants, 03–10 ; SPEC
Cortex 5.10.3 et 5.10.5 ; `short-updates/02-MISE-A-JOUR-D56.md`.)

## D57 — La famille statistique est déclarée dans le `Layout` ; le miroir ne porte que le compte `✅` (15 octobre 2026, validé) · codé (étape 2, 21 octobre 2026)

**⚠️ Amende D54 (« toute propriété par famille existe pour toutes ») et D38 (`Edge { count, pmi }` dans les deux tables).**
Remarque de l'utilisateur : « si seul le profil bénéficie de ces propriétés, pourquoi les avoir définies pour toutes les
familles ? ce n'est pas cohérent ». Et, sur le gaspillage du `pmi` : « il faut peut-être différencier l'entrant du sortant ».

**Le constat, sur le nœud army = 57.** Avant : `margins: [0, 9, 1, 0]` (quatre marges, une seule lue), `Memory.z_alpha:
[f64; 4]` (idem), et chaque entrée des deux tables faisait 16 octets, `(Key, Edge { count, pmi })`, alors que le `pmi` n'est
lu que dans la table SORTANTE de la famille statistique : `closests` lit `count` dans le miroir, `night::similarity`
relit `out[candidate]` pour le PMI. Avec 20 arêtes sortantes (10 de profil) et 20 miroirs : 672 octets par nœud, dont
152 jamais lus.

**La règle, volet 1 — `Layout.stats`.** Le `Layout`, la disposition que la façade donne à `Memory::new`, déclare une
quatrième chose : `stats`, la famille statistique. `memory/` tient UNE marge par nœud (`Node.margin: u64`) et UN
`z_alpha` (`Memory.z_alpha: f64`) ; `link` et `set` les entretiennent **si `family == self.layout.stats`** — une
comparaison avec un champ lu dans la base, pas avec une constante : `grep PROFIL src/memory` rend toujours zéro ligne,
D54 est respectée. Les fonctions statistiques perdent leur paramètre famille : `margin(node)`, `pmi(s, rôle, c)`,
`update_pmi(s, rôle, c)`, `global_pmi_update()`, `z_alpha()`, `z_alpha_recount()`, `closests(s)`. Les lectures
génériques le gardent (`weight`, `weight_all`, `has`, `links`, `links_all`, `links_typed`, `sources`, `out_count`,
`global_links_count`) : là, il varie vraiment (`is` lit NATURE, `parts` lit STRUCTURE, `derived` lit DERIVE).
`FAMILIES` et `MemoryError::BadFamily` disparaissent : une famille est un octet de la clé, ses 256 valeurs sont valides.
`reserved.rs` : `LAYOUT = Layout { structure: STRUCTURE, kind: KIND, projection: PROFIL, stats: PROFIL }`. ⚠️ *Amendé par
D58 : `projection` fusionne dans `stats`, `LAYOUT` disparaît, les familles sont un champ `families` du `Layout` de la base.*

**La règle, volet 2 — `Adj<V>`.** L'adjacence devient générique sur sa valeur : `Node { out: Adj<Edge>, in: Adj<Count>,
margin: u64 }`. Une entrée sortante fait 16 octets (clé 8, compte 4, PMI 4), une entrée entrante 12 (clé 8, compte 4).
Le couple (compte, PMI) d'une arête de profil reste dans la même entrée, un seul accès : D38 tient pour la table
sortante. `link` écrit `out.entry(key).count += delta` d'un côté et `*in.entry(key) += delta` de l'autre.

**Ce qui reste, accepté.** Les arêtes sortantes hors `stats` (STRUCTURE, NATURE, DERIVE) gardent un `pmi` à 0.0 : 40
octets par nœud dans l'exemple. Le retirer demanderait une troisième table par nœud (24 octets d'en-tête de `Vec` et
une allocation) pour un gain net de 16 octets : refusé. Le compte reste dans le miroir : sans lui, `closests` irait le
chercher dans la table sortante de chaque candidat, un accès dispersé par candidat — sur un hub à un million d'arêtes
entrantes, ~100 ms au lieu de ~10.

**Le sens du compte, par famille** (la règle qui rend `DERIVE` cohérent, point 7 de D56 fermé) : `memory/` range un
`u32`, la façade sait ce qu'il vaut, et c'est écrit dans `reserved.rs` : STRUCTURE — sur l'arête de tête (rôle `KIND`),
le nombre d'occurrences du composé ; sur une partie, toujours 1 ; PROFIL — le nombre d'occurrences de « source →rôle→
cible » ; NATURE — toujours 1 ; DERIVE — des millièmes de confiance (0,85 → 850), lus par `derived` en flottant.

**Chiffres.** Par nœud, exemple ci-dessus : 672 → 568 octets ; à 10⁸ nœuds : 67 → 57 Go. Référence : 126 tests + 9
perfs + pont Python verts, clippy 0 ; T2.19 : 388 ms avant, 360 ms après (même machine, même session — identique au
bruit près). `margin_and_z_alpha_follow_the_stats_family_only` (memory/tests.rs) est le test : une arête NATURE ne
bouge ni la marge ni `z_alpha`. (Roadmap 02 pas 2, 3 et §3.4.4 ; 08 ; 10 ; REALISATION §1.2 ; MODELE §4 ;
`cours/10-z-alpha-entretenu.md`.)

## D58 — Les familles appartiennent à la base : celui qui la remplit les choisit à sa création, takalaya les relit `✅` (17 octobre 2026, validé) · codé (étape 2, 21 octobre 2026)

**⚠️ Amende D54 (« Le vocabulaire » : les numéros de famille et `LAYOUT` dans `reserved.rs`, écrits en dur par la façade)
et D57 volet 1 (`projection` et `stats`, deux champs pour une seule famille).** Demande de l'utilisateur : « que les familles
deviennent des FAMILLES au sens de REMPLISSAGE des données dans la base de données et pas au sens programmatique (comme le
fait d'utiliser PROFIL dans le code, ce qui n'a pas de sens) ». Validé le 17 octobre (« ok ça me va »), avec les familles
libres à l'étape 10.

**Le constat, sur l'exemple de D57.** Une base créée par `Takalaya::new("fr")` recevait `LAYOUT = { structure: 0, kind: 1,
projection: 1, stats: 1 }`, sauvé dans le fichier avec les nœuds. La façade, elle, écrivait le même 1 sous le nom `PROFIL`,
compilé dans ses fonctions : `lib.rs` 20 fois, `layer.rs` 24, `export.rs` 16, `night.rs` 14, `archive.rs` 6, `walk.rs` 3.
Deux sources pour un seul nombre. Une base créée avec `stats: 2` aurait vu sa marge et son PMI entretenus sur la famille 2
par `memory/`, pendant que `accumulate` et `weight` écrivaient et lisaient la famille 1 : un PMI faux, sans aucune erreur.
Et `memory/mod.rs` gardait une valeur par défaut cachée, `impl Default for Layout { structure: 0, kind: 1, projection: 1,
stats: 1 }` (nécessaire à `Memory { layout, ..Memory::default() }`) : un choix de familles, et même d'un rôle, dans
`memory/`, contre D54.

**La règle.**

1. **Les familles sont une donnée de la base.** `Families { structure, stats, nature, derived }` : quatre numéros, un par
   FONCTION que les algorithmes de takalaya servent. `structure` : la famille où un composé range sa tête et ses parties ;
   `stats` : la famille comptée (`accumulate`, la projection des composés ; marge, `z_alpha`, PMI, `closests`) ;
   `nature` : les « est un » (`declare`, `is`, `members`) ; `derived` : les déductions de la nuit. Les numéros sont choisis
   par celui qui remplit la base, à sa création, et sauvés avec elle. Toute autre valeur de 0 à 255 est une famille LIBRE.
2. **`kind` n'est pas un choix de remplissage.** C'est le rôle réservé « kind », un nœud que `Takalaya::new` crée avant tout
   remplissage : le remplisseur ne peut pas le connaître au moment de créer la base. D'où `Layout { families: Families,
   kind: NodeId }` : les familles du remplisseur, et le rôle de tête fourni par la façade. Les autres rôles réservés
   (`EST`, `POLARITE`…) restent des constantes : leurs ids sont les mêmes dans toutes les bases, par construction, et aucun
   réglage ne peut les faire diverger d'une base à l'autre.
3. **Aucune valeur par défaut.** Ni `Layout`, ni `Families`, ni `Memory` n'implémentent `Default` ; `Memory::new(layout)` et
   `Memory::sparse(layout)` passent par un constructeur commun, `with_nodes`, qui pose chaque champ. Comme la langue (D55) :
   `Takalaya::new(lang_name, families)`, qui refuse deux fonctions dans une même famille (`assert!(families.are_distinct())`).
   Python : `Takalaya("fr", structure=0, stats=1, nature=2, derived=3)`, arguments nommés obligatoires.
4. **`projection` fusionne dans `stats`.** Les deux valaient 1 et désignaient la même chose ; aucun test ni aucune spec ne les
   séparait, et T2.15 (« les marges suivent la projection ») exige leur égalité. Un champ, un sens : la famille où l'on compte.
5. **Tout le code lit la base.** La façade : `self.families().stats` (`Takalaya::families()`, public, relit `memory.layout()`).
   La nuit : `let families = memory.layout().families;` en tête de chaque travail. Le raisonneur : `Read::layout()`, que
   `Memory` et `View` implémentent. La vue : `View::families()`. L'archive mappée : les familles lues dans le fichier. La
   Snapshot emporte `families` ; l'import refait la base avec elles. `consolidate(layout, layers)` reçoit la disposition
   au lieu de la deviner (une liste vide n'en a pas). `reserved.rs` ne contient plus aucune famille : le sens du compte y est
   décrit par fonction (`families.stats` : des occurrences…). Le test : `grep -rwE "PROFIL|NATURE|DERIVE|STRUCTURE|LAYOUT"
   src` rend zéro ligne.
6. **Les familles libres (étape 10).** `accumulate_in_family(s, famille, rôle, c, n)` et `replace_in_family` écrivent dans
   une famille que la base ne déclare pas, sans marge, sans PMI, sans règle de valeur ; une famille déclarée est refusée,
   `TakalayaError::DeclaredFamily(famille)` : elle s'écrit par sa fonction (`accumulate`, `event`, `declare`, la nuit), qui
   porte sa règle. `weight_in_family`, `links_in_family`, `sources_in_family` lisent n'importe quelle famille : une lecture
   ne casse rien. La Snapshot exporte toutes les familles sauf la structure, libres comprises, et l'import les rejoue.

**Ce qui ne change pas.** L'API de D56 (`accumulate(s, rôle, c, n)`, `weight(s, rôle, c)`…) : Cortex n'écrit aucun numéro
de famille pour les quatre fonctions. Les octets d'une base qui garde les numéros 0, 1, 2, 3. `Adj<V>`, la marge, `z_alpha`.

**Les tests.** Les tests jouent le remplisseur : `FAMILIES = Families { structure: 0, stats: 1, nature: 2, derived: 3 }`
déclaré une fois dans `tests/common/profile.rs`, et chaque `Takalaya::new("fr")` devient `Takalaya::new("fr", FAMILIES)`
(102 créations, 3 en Python). `code/tests/families.rs` : T10.10 (une famille libre, 4 « provenance », se range, se lit,
survit au disque et à la Snapshot ; les quatre familles déclarées sont refusées ; ni la marge ni `z_alpha` ne bougent),
T10.11 (deux bases remplies pareil, l'une en 0, 1, 2, 3, l'autre en 7, 5, 3, 1, rendent les mêmes `weight`, `pmi`,
`closests`, composés, natures, dérivés, `to_text` ; sur le disque, army →agent→ build est sous l'octet 1 dans l'une et 5
dans l'autre), T10.12 (deux fonctions dans un même numéro : `new` refuse). Python : `t10_10`.

**Chiffres (référence, 129 tests + 9 perfs + pont Python 4/4, clippy 0).** Mesuré en alternant la version D57 et la version
D58 sur la même machine : T2.19, 8 passes chacune, médiane 151 ms des deux côtés ; pli à 3 étages (T8.7), 6 passes,
médiane 4,1 ms avant et 3,9 ms après ; T1.18 1,59 s et 1,61 s ; nuit (T8.19) 2,06 à 2,14 s des deux côtés ; PMI vivant
(T10.9) 157 et 158 ms. Lire un octet dans le `Layout` au lieu d'une constante ne se mesure pas.
(Roadmap 00, 02 pas 2 à 8, 03 à 10, 10 pas 2 ; REALISATION §1.2 ; MODELE §4 ; `short-updates/02-MISE-A-JOUR-D58.md`.)

---

# 9. Ce que la référence compilée a corrigé (5 septembre 2026, étapes 2 → 10)

> Toute la roadmap 02–10 a été réalisée dans une copie du crate, chaque étape testée
> (118 tests + 9 perfs, `cours/reference/`). Les décisions amendées par ce que le
> compilateur et les tests ont montré :

- **D51/D52 — les réservés sont 55** : 20 rôles (1..=20, `attribut` compris), 15 natures
  (21..=35), 11 notions de portée (36..=46), 6 comparateurs (47..=52), 3 rôles de
  comparaison (53..=55 : `supérieur`, `inférieur`, `axe`). Complets dès l'étape 2 : les
  étapes 3–5 n'en ajoutent aucun, les ids ne bougent plus. Le rôle de quantité s'appelle
  `valeur` ; `réservé` ne se déclare pas lui-même.
- **D52.1 — l'id 0** : la case 0 du `Vec<Node>` est un trou ; `get(0)` rend `None` (sinon un
  nœud fantôme accepte des composés à partie 0).
- **D49 — la garde de l'alias** : fusion seulement entre profils d'au moins **10 voisins**
  (`ALIAS_MIN_PROFILE`) — sans elle, quatre oiseaux à deux voisins identiques fusionnent.
- **D50 — les parents** : `is_a` de PMI ≥ 1,0, 3 au plus, **et le plus fort reste** si le
  seuil vide la liste ; la chaîne compte le premier parent au niveau 1.
- **D50 — la prédiction masquée est « à la classe près »** : deux composés partageant toutes
  leurs autres parties et la partie masquée seraient le même composé — la prédiction exacte
  est impossible par construction ; réussite = le nœud ou un parent `is_a` commun. M3 sur
  la base M1 : 1,0.
- **D50 — l'ordre de la nuit tient** : alias → pmi → similaires → schémas → exceptions →
  motifs ; un schéma de niveau 0 est le même nœud qu'une phrase générique lue (vérifié :
  « les carnivores mangent des rongeurs » ×25 est retrouvé par `find`).
- **D17/D18 bis — l'archive** : `ArchivedView::open` valide (`access`) jusqu'à 64 Mio et fait
  confiance au-delà ; `access_unchecked` panique sur un tampon court — garde obligatoire.
  Ouverture < 1 ms ; lectures par id **et par nom** (`get_with`) identiques.
- **D18 bis — la Snapshot** est bien déterministe entre processus (T9.4) ; `save` l'est dans
  un processus (`Vec<Node>` + tranches triées).
- **D38.5 — le PMI vivant** : `z_alpha` entretenu par différence à chaque écriture de profil,
  exact à 1e-6 après des `replace` ; 400 000 liens en 0,46 s.
- **D33/D37 tenus** : `link` exige que le **rôle** existe (la façade `touch` + `declare`) ; un
  refus laisse un nom interné (T2.7 le montre) ; `AlreadyCompound` protège la structure.
- **Rust** : `Adj::entry` promeut en trois temps (E0506) ; les tranches rendent
  `Box<dyn Iterator>` ; `Key` archivée doit dériver `Ord` ; `unsafe {…} as T` ne se parse pas ;
  rkyv archive un tuple en `ArchivedTuple2` (`.0`/`.1`) ; `is` est un mot-clé Python.

## D59 — Le pont Python (étape 10, pas 3) se code après l'étape 5, avant les étapes 7, 8 et 9 `✅` (24 octobre 2026, validé)

**Amende l'ordre de `roadmap/00-index.md` §3** (« chaque étape ne dépend que de ce qui est au-dessus »), pour un seul pas.

**Pourquoi.** Le plan d'action de Cortex (`../docs/PLAN-INTELLECT.md` §7, validé le même jour) commence par mesurer, sans
aucun modèle de langage, ce que takalaya contient après l'ingestion de Wikipédia : pour chaque question de 2WikiMultihopQA,
ses triplets de preuve existent-ils dans la base ? Cette mesure demande d'écrire dans takalaya depuis le POC de Cortex, qui est
en Python. Sans le pont, rien ne peut commencer ; et les étapes 7 (langues), 8 (calques, nuit) et 9 (export) ne sont pas
nécessaires à cette mesure ni au premier banc d'essai.

**La règle.**
1. Après `cargo test --test walk` 16/16 (étape 5), l'utilisateur code `python.rs` avec la roadmap 10 pas 3, adaptée par
   l'assistant : le pont n'expose que les fonctions qui existent alors (résoudre, écrire, lire, parcours) ; `night`,
   `accumulate_in_family`, `weight_in_family`… s'y ajoutent à leur étape, et `test_takalaya.py` est découpé de même.
2. Les étapes 7, 8 et 9 se codent ensuite, pendant les phases 6 et 7 du plan (entraînements sur le serveur).
3. Les autres pas de l'étape 10 (1 : PMI vivant ; 2 : familles libres ; 4 : bascule du POC) ne bougent pas.

**Vert quand :** `python test_takalaya.py` passe ses tests des étapes 1 à 5, avec un module construit par `maturin`.

**Fait le 25 octobre 2026.** Le pont est codé par l'assistant (décision du même jour : l'assistant finit takalaya), sans maturin : `cargo
build --release --features python`, puis le `.so` copié en `tests/python/takalaya.so` ; `python3 tests/python/test_takalaya.py` 6/6
(T10.1, T10.2, T10.3 sans `candidates`, T10.4 étape 4, T10.5 étape 5, T10.10 réduit à `families()`). Le point 1 est amendé : c'est
l'assistant qui a codé `python.rs`, pas l'utilisateur.

## D60 — L'archive mmap porte toute la lecture ; plusieurs archives se présentent comme une base `✅` (26 octobre 2026, validé)

**Le fait qui décide.** Wikipédia anglais (6,4 M d'articles) s'ingère en ~16 bases `.rkyv` de 2 à 7 Go (1 Go de mémoire par part de 12 500
articles pendant l'ingestion). Une base chargée par `Takalaya::load` prend ~2× la taille de son fichier en mémoire (mesuré : 687 Mo → 2,8 s de
chargement) : seize bases chargées ne tiennent pas dans les 62 Go du serveur, et Cortex doit poser ses questions sur TOUT Wikipédia à la fois.
L'archive mmap de l'étape 8 (D17, `ArchivedView::open`) s'ouvre en 23 µs et ne rend résident que ce qu'on lit, mais elle n'offrait que six
lectures et n'était pas exposée à Python.

**La règle.**
1. **`ArchivedView` porte toutes les lectures de la façade** (`code/src/archive.rs`, `code/src/memory/archived.rs`), aux mêmes noms, avec
   les mêmes tris (D19) et les mêmes refus que `Takalaya`. Elle ne crée rien : `role(name)` rend l'id d'un rôle existant, ou rien. Elle
   implémente le trait `Read` (`layer.rs`) : `walk.rs` (`step`, `fill`, `compare`, `plan`) lit une archive comme la base. Toute lecture
   ajoutée à la façade s'ajoute à l'archive le même jour, avec sa ligne dans T8.20 (la comparaison exhaustive base chargée / archive).
2. **Plusieurs archives se présentent comme une seule base en lecture** : `Archives::open(&[chemins])`. Un id est un `u64` = `base << 40 | id`
   (`compose`, `decompose`) ; un id de la base 0 est le même nombre qu'en base seule. Chaque lecture s'adresse à la base de l'id ; un lien entre
   deux bases n'existe pas (`weight` rend rien). Le vocabulaire (rôles, natures, valeurs de portée) est **accordé par le nom** : un rôle a l'id
   de la première base qui le connaît, dans toutes les lectures ; un rôle qu'une seule base connaît garde son id composé. Les notions des textes
   ne sont pas réunies : `id(text)` rend la première base, `ids(text)` toutes, `twins(id)` la même notion ailleurs.
3. **Le pont Python** expose `Archive` (une base) et `Archives` (plusieurs), lecture seule ; `Takalaya.save` reste la seule écriture.
4. Ce qui n'est PAS fait, et pourquoi : les lectures de bas niveau sont écrites deux fois (`Memory` en natif, `ArchivedMemory` en archivé),
   parce que les types archivés n'ont pas les méthodes d'`Adj` ; les réunir sous un trait demanderait de réécrire les lectures natives sur des
   itérateurs boîtés et de remesurer T5.7 et T8.7. La fusion des notions de même nom entre bases (un seul « paris ») n'est pas faite : elle
   demanderait de réunir les listes de liens de seize bases à chaque lecture ; `twins` suffit au marcheur pour changer de base.

**Mesures (T8.23, release).** 1 M d'événements, 103,5 Mo : ouverture 22 µs, +0,0 Mo résident ; 2 000 nœuds lus en 4,7 ms, +70 Mo (cache de
pages : ~128 Ko par nœud visité, le noyau mappe 64 Kio autour de chaque défaut de page ; réclamable). 7 M d'événements, 687 Mo : ouverture
23 µs, +0,0 Mo ; 2 000 nœuds en 13 ms, +257 Mo ; `load` : 2,83 s.

**Vert quand :** T8.20, T8.21, T8.22 (`cargo test --test archived`), T8.23 (`--release -- --ignored`), `test_archive`
(`tests/python/test_takalaya.py`). **Fait le 26 octobre 2026** : `archived` 5/5 + T8.23, `python` 7/7, `cargo test` 135 verts et 10 ignorés,
`cargo clippy` 0 avec et sans `--features python`.

---

# 10. La V3 — les calques imbriqués (27 octobre 2026) — D61 à D73

> La conception est `V3.md` (F1 à F12), validée en entier par l'utilisateur le 27 octobre 2026 au soir. V3.md laisse la
> réalisation préciser ses `🔸` ; chaque précision est une décision ci-dessous, avec un exemple à valeurs réelles. La marche à
> suivre est `roadmap/11-calques-imbriques.md`. État de chaque décision : `✅` (précision de V3 validée) puis « codé » à son pas.

## D61 — La clé élargie : `Key { family: u8, role: u32, node: u32 }` `✅` (F6)

**Avant.** `Key { famrole: u32, node: u32 }`, 8 octets ; `famrole = famille << 24 | rôle` : un rôle d'id ≥ 16 777 216 (2²⁴) ne
pouvait pas s'écrire (ses bits hauts écrasaient la famille).

**La règle.**
1. Trois champs, dans cet ordre : `family`, `role`, `node`. `derive(Ord)` compare champ par champ : la table reste triée par
   (famille, rôle, cible), une famille et une tranche (famille, rôle) restent des plages contiguës.
2. Une tranche se désigne par la paire `(u8, NodeId)` (`Key::famrole(famille, rôle)` rend la paire ; `key.family_role()` la lit).
3. L'empreinte d'un squelette hache les trois champs : les empreintes changent, les bases se reconstruisent (une seule fois, au
   pas 1 de l'étape 11).
4. Taille : 12 octets en mémoire comme dans l'archive (un `u8`, trois octets de remplissage, deux `u32`). Une entrée sortante
   `(Key, Edge)` passe de 16 à 20 octets, une entrée entrante `(Key, Count)` de 12 à 16.

**Exemple.** `Key::new(1, 20_000_000, 57)` : famille 1, rôle 20 000 000, cible 57 ; avant, `famrole` valait `1 << 24 | 20 000 000`
= 36 777 216, que `family()` relisait 2 et `role()` 3 222 784 : une autre arête.

**Mesures avant / après** (release, ce serveur, 27 octobre 2026 à 21 h, charge 3 à 7 : un entraînement de Cortex tournait à côté).
Trois binaires mesurés en alternance, trois passes chacun, la médiane : **avant** = le commit 84c14b2 (clé de 8 octets), **F6** = le
commit 41f1097 (la clé élargie seule), **V3** = la fin de l'étape 11 (clé élargie, noyau à 66 réservés, ancrage, `Fold`…). Une passe
isolée varie de ±10 % ; deux valeurs aberrantes (T5.7 à 1,5 ms et 5,9 ms, un fil interrompu) sont écartées.

| Mesure | Avant (8 octets) | F6 (12 octets) | V3 entière |
|---|---|---|---|
| T1.21 fichier (100 000 notions, 2 M liens) | 104,3 Mo | 122,4 Mo (+17 %) | 122,4 Mo |
| T8.23 fichier (1 M événements) | 103,5 Mo | 115,5 Mo (+12 %) | 115,5 Mo |
| T1.18 ingestion de 100 000 notions, 2 M liens | 1,31 s | 1,42 s (+8 %) | 1,46 s (+11 %) |
| T1.21 écriture / relecture | 249 ms / 453 ms | 268 ms / 492 ms | 270 ms / 486 ms |
| T5.7 un pas (`step`) | 41,7 µs | 39,7 µs | 42,2 µs |
| T8.7 lecture simple / pli à 3 étages | 1,43 ms / 3,68 ms (2,6×) | 1,90 ms / 3,79 ms (2,0×) | 1,90 ms / 3,97 ms (2,1×, borne 3×) |
| T8.12 ouverture de l'archive (2 000 nœuds) | 335 à 376 µs | 332 à 396 µs | 310 à 345 µs |
| T8.19 nuit sur 100 000 événements | 1,97 s | 2,15 s (+9 %) | 2,09 s (+6 %) |
| T8.23 ouverture / 2 000 nœuds lus | 22 µs / 5,5 ms | 24 µs / 5,9 ms | 24 µs / 6,1 ms |
| T10.9 400 000 liens, PMI vivant | 170 ms | 189 ms (+11 %) | 191 ms |
| T10.9 1 000 lectures du PMI | 294 µs | 302 µs | 302 µs |

Ce qui coûte : l'insertion dans une petite table déplace des entrées de 20 octets au lieu de 16 (+8 à +11 % sur l'ingestion) ; la
lecture simple d'une table (T8.7) lit 25 % d'octets de plus ; le pli, dominé par ses tables de hachage, ne bouge pas.

**Fait le 27 octobre 2026** (pas 1 de l'étape 11) : T11.1 (rôle 20 000 000 : écrit, relu, composé, retrouvé, sauvé, rouvert par mmap)
et T11.2 (ordre et tranches) verts ; tous les tests verts ; `cargo clippy` 0 avec et sans `--features python` ; Python 7/7.
**Les `.rkyv` écrits avant ce pas ne se relisent plus** (`load` et `ArchivedView::open` rendent `Corrupt`) : ils se reconstruisent
depuis les parts d'analyse.

## D62 — Les noms du noyau V3 sont réservés à la suite des 55 : ids 56 à 66 `✅` (F1, F3, F4, F5) · codé (pas 2, 27 octobre 2026)

**Le choix.** Les 55 réservés gardent leurs ids (V3 §F3). Les noms dont le noyau V3 a besoin et qui n'existaient pas sont créés par
`Takalaya::new`, à la suite, dans cet ordre : `dans` 56, `type` 57, `importe` 58, `rang` 59, `calque` 60, `alias` 61, `contient` 62,
`accepte` 63, `vers` 64, `unique` 65, `ordonné` 66. `RESERVED` a 66 noms ; une base neuve alloue 67 au premier mot ; les rôles
réservés passent de 23 à 33 (`calque` est une nature, les dix autres sont des rôles).

**Pourquoi réservés et pas créés à la demande.** Créés au premier usage, ils auraient un id différent dans chaque base : `memory/`
(le `Layout.anchor`, D64), l'archive et la nuit devraient les chercher par leur nom à chaque lecture. Réservés, ce sont des
constantes (`DANS = 56`…), comme `KIND = 1`.

**Pourquoi cinq rôles de règle en plus des 17 de V3.** takalaya vérifie les règles (F4) : il doit connaître le nom de chaque sorte de
règle (`contient`, `accepte`, `vers`, `unique`, `ordonné`, D68). `alias` est réservé parce que V3 le met au noyau (D49 : l'identité
entre articles) ; Cortex le crée aujourd'hui par `role("alias")`, qui rendra désormais 61.

**Exemple.** Dans une base neuve, `vocabulary_id("dans")` rend 56, `is(57, ROLE)` est vrai, `is(60, ROLE)` est faux, `intern("army")`
rend 67.

**Les noms que Cortex emploie déjà** (mesuré le 27 octobre 2026 sur `2wiki-contextes.rkyv`, 910 955 ids, 498 861 composés, lu par
l'archive sans rien écrire) : trois des 11 noms sont des rôles de Cortex — `dans` (l'englobant d'un lieu, 11 806 liens), `contient`
(5 377 liens), `alias` (41 056 liens) — **tous dans la famille comptée** (des liens `accumulate`), **aucun comme partie d'un
composé**. Après la bascule, `role("dans")` rend 56, `role("contient")` 62, `role("alias")` 61 : les liens comptés ne changent pas de
sens (l'arbre des calques lit les familles nature et structure ; les règles, la famille nature). **Le piège** : un événement de Cortex
qui aurait une partie `dans` serait lu comme ancré dans ce lieu (sa partie ne se projetterait plus, `calque_parent` rendrait le lieu) ;
il n'y en a aucun aujourd'hui ; un lieu englobant doit rester un lien compté, pas une partie.

**Ce que ça change dans les tests des étapes 2 et 8.** T2.1 (`RESERVED.len() == 55`) devient 66 ; T2.6 (`role_count() == 23 + 1`)
devient `33 + 1` ; T8.22 (`roles.len() == 23 + 4`) devient `33 + 4`. Aucun autre test n'écrit un id en dur. T9.4 garde sa référence
dans le dossier temporaire : la Snapshot a changé de forme (le paragraphe suivant), la référence d'avant a été supprimée.

**La copie déterministe (étape 9) porte les calques** (codé au pas 2, T11.6b) : la `Snapshot` gagne la liste `scoped` (langue,
chaîne, calque, nœud) ; l'import crée d'abord un id pour chaque nœud sans nom dans la base qui n'est pas un composé (un calque nommé
dans son parent), puis rejoue les noms de portée ; une arête de la famille nature dont le rôle n'est pas `est` (`dans`, `type`,
`rang`, les règles) se rejoue comme une arête ordinaire, au lieu d'être lue comme une nature.

## D63 — Le calque est un nœud ; ses arêtes sont dans la famille `nature` `✅` (F1) · codé (pas 2, 27 octobre 2026)

**La règle.** Un calque est un nœud neuf avec, dans la famille `nature` (celle des faits posés, compte 1) : `est→ calque` (60),
`type→ T`, et `dans→ parent` sauf pour une racine. Une notion rangée dans un calque (une variable, une personne d'un article) a
`dans→ calque` et, si on la type, `type→ T`. `importe→ C` (58) va d'un calque à un autre. La base n'est pas un nœud : `calque_path`
s'arrête au calque racine. Un `dans→` qui fermerait un cycle est refusé (`TakalayaError::Cycle(nœud)`) et n'écrit rien.

**Le nom d'un calque** est une dénotation écrite dans la portée de son parent (D65) ; une racine est nommée dans la base (`bind`
dans la langue des textes).

**Exemple.** `create_calque(None, projet, "poc")` → #67 ; `create_calque(Some(67), python_fichier, "ingestion/dates.py")` → #68 ;
`calque_path(68) = [68, 67]` ; `resolve_name("ingestion/dates.py", 67)` rend 68 ; `id("ingestion/dates.py")` rend rien.

## D64 — Un composé appartient à un calque par sa partie `dans` : l'ancrage `✅` (F1, V3 §1.3) · codé (pas 2, 27 octobre 2026)

**La règle.** `compound_in(calque, tête, parties)` ajoute la partie `(dans, calque)` au squelette : l'identité du composé dépend de
son calque (D46, l'ancrage : « l'ancre est le calque »). Les membres d'un calque sont les sources `(nature, dans)` (notions,
sous-calques) et `(structure, dans)` (composés ancrés). La partie d'ancrage **ne se projette pas** : `Layout` gagne le champ
`anchor` (le rôle dont la partie n'écrit rien dans la famille comptée) ; `Takalaya::new` y met `DANS`.

**Pourquoi ne pas projeter.** La projection écrit `partie →rôle→ tête` pour chaque partie. Avec l'ancrage projeté, chaque article
de Wikipédia (6,4 M) recevrait une arête comptée vers chaque tête de ses phrases (≈ 40 têtes distinctes par article : ≈ 250 M
arêtes), et la marge de chaque tête monterait d'une unité par phrase lue, ce qui déplace tous les PMI.

**Exemple.** `compound_in(calcul, retour, &[(valeur, n0)], 1)` → #80 ; `compound_in(double, retour, &[(valeur, n0)], 1)` → #81 ;
`compound(retour, &[(valeur, n0)], 1)` → #82 (le composé de la base, sans calque) ; `weight(n0, valeur, retour) = 3`.

## D65 — La portée : une dénotation écrite dans un calque, résolue en remontant `✅` (F2) · codé (pas 3, 27 octobre 2026)

**L'index**, dans `Symbols` (la couche des noms, D33), append-only comme le reste de `Symbols` :
`scoped: (langue, étiquette, calque) → nœud` et `scoped_by_label: (langue, étiquette) → [(calque, nœud)]`. Une dénotation de portée
**n'entre pas** dans la liste `denotes` de l'étiquette (`candidates`, `id` ne la voient pas) et **entre** dans `of_notion` (`name`
la voit). Une seconde dénotation du même nom dans le même calque vers un autre nœud est refusée (`SymbolError::ScopeTaken`) ; la même
vers le même nœud ne change rien.

**La résolution** (`resolve_name(nom, depuis)`) : pour chaque calque du chemin, du calque de départ vers la racine : sa portée
propre, puis la portée propre de chacun de ses importés (`importe→`, par id croissant — un importé n'apporte pas ses parents :
`from dates import est_date` n'apporte pas le projet) ; après la racine, la base (`id_in`). Une recherche par étage : 5 étages pour
une variable de méthode. Le nom de la fonction est `resolve_name` : `resolve(id)` existe (l'alias du jour, D49), Cortex l'appelle.

**Le tampon dans un calque** (codé au pas 3) : `intern_in_calque(calque, nom, type)` rend le nœud que ce nom désigne dans la portée
propre du calque, ou le crée (nature `notion`, `dans→ calque`, `type→ type`) — c'est ainsi qu'on écrit une variable d'une fonction
ou une personne d'un article. `denote_in_calque` donne un second nom à un nœud existant.

**`global` et `nonlocal` de Python** ne demandent rien à takalaya : l'analyseur de Cortex écrit la dénotation dans la portée du
module (ou de la fonction englobante) au lieu de la fonction.

**Exemple.** `denote_in_calque(calcul, "b", 7001)`, `denote_in_calque(double, "b", 7002)` : `resolve_name("b", calcul) = 7001`,
`resolve_name("b", double) = 7002`, `resolve_name("b", module) = rien`, `candidates("en", "b") = []`, `name(7001) = "b"`,
`denotations("b") = [(calcul, 7001), (double, 7002)]`.

## D66 — Le rang dans le rôle `✅` (F5) · codé (pas 3, 27 octobre 2026)

**La règle.** `ranked_role(argument, 2)` crée (une fois) le rôle `argument#2` : un nœud nommé « argument#2 » (dans la portée du
schéma d'`argument` s'il en a un, sinon dans le vocabulaire), `est→ rôle`, `rang→ argument` (famille nature), `dans→ schéma` s'il y
en a un, et la colonne des nombres porte son rang : `numeric(argument#2) = 2.0` (« le rang est un nombre », V3). Le squelette reste
trié ; l'ordre est dans les clés.

**La subsomption.** `matching` et `matching_any` développent un rôle général en lui-même et tous ses rangs (les sources `(nature,
rang)` du rôle) ; un rôle de rang ne vaut que lui. `matching_any` prend des **alternatives** : chaque partie demandée est (rôles,
nœuds), une seule paire doit tenir ; c'est aussi la forme « par étiquettes » (les nœuds = `denotations("b")`).

**Exemple.** `appel{fonction: f, argument#1: a, argument#2: b}` = #90, `appel{fonction: f, argument#1: b, argument#2: a}` = #91 ;
`matching(appel, {argument: a}) = [90, 91]` ; `matching(appel, {argument#1: a}) = [90]`.

## D67 — Le schéma est un calque ; ses types et ses rôles sont des nœuds de sa portée `✅` (F3) · codé (pas 4, 27 octobre 2026)

**La règle.** `declare_schema("schéma:python")` crée un calque racine de type `schéma` (30), nommé dans le vocabulaire.
`declare_type(S, "fonction")` crée un nœud `dans→ S`, `est→ type` (le réservé 57 sert aussi de nature « est un type ») ;
`declare_role(S, "paramètre")` un nœud `dans→ S`, `est→ rôle`. Leurs noms sont des dénotations de portée dans S, table du
vocabulaire : deux schémas peuvent avoir chacun leur `valeur`. Le schéma d'un calque est le calque qui contient le type du calque.

**Le noyau réduit.** Les 66 réservés se partagent : le noyau (kind, est, dénote, de, traduit, ≈, instance, exception, contexte, rôle,
schéma, réservé, notion, et les 11 de D62) et la langue naturelle (assoc, is_a, polarité, modalité, temps, aspect, quant, valeur,
cmp, tête, attribut, composé, événement, groupe, quantité, nombre, individu, motif, langue, verbe, nom, unité, les valeurs de portée,
les comparateurs, supérieur, inférieur, axe). `prose_schema()` crée `schéma:prose` et y **adopte** la seconde liste (`PROSE_RESERVED`, 42 ids ;
le noyau en garde 24) par des arêtes `dans→ schéma:prose` : les ids ne bougent pas, `check_value` ne bouge pas. Un rôle que Cortex
a déjà créé par `role("agent")` entre dans un schéma par `adopt_in_schema(prose, agent)`, avec son id ; un rôle propre à un corpus
se crée par `declare_role(S, nom)`.

**Exemple.** `declare_role(python, "valeur")` → #95 ; `VALEUR` = 16 ; `resolve_name_in("vocabulaire", "valeur", python) = 95` ;
`vocabulary_id("valeur") = 16`.

## D68 — Les règles comme données, vérifiées à l'écriture `✅` (F4) · codé (pas 4, 27 octobre 2026)

**Les cinq sortes de règle**, arêtes de la famille nature : `T →contient→ U`, `H →accepte→ R`, `H →unique→ R` (accepte, une fois au
plus), `H →ordonné→ R` (accepte, avec un rang seulement), `R →vers→ U`. takalaya les stocke et les vérifie ; il n'en écrit aucune.

**La vérification** (`schema.rs`, générique sur le trait `Read` : une règle écrite dans une version ne vaut que dans cette version) :
1. le calque n'a pas de schéma (son type n'est dans aucun schéma) : rien n'est vérifié ;
2. un rôle du noyau (`is_kernel`) passe toujours ;
3. le rôle, ramené à son rôle général, doit être un rôle du schéma : sinon `RoleNotAllowed { calque, role, calque_type }` ;
4. le type de la tête (la tête si c'est un type du schéma, sinon son `type→`) : s'il porte au moins une règle `accepte`, `unique` ou
   `ordonné`, le rôle général doit en être une (`RoleNotAccepted`) ; `unique` : deux parties de ce rôle (rangs compris) →
   `RoleRepeated` ; `ordonné` : le rôle sans rang → `RankRequired` ;
5. `R →vers→ U` : le type de la cible doit être un des U (`WrongTarget`) ;
6. `create_calque` et `put_in` : si le type du calque contenant porte une règle `contient`, le type du membre doit en être une
   (`TypeNotContained`).

`SchemaError` est fusionnée dans `TakalayaError` par `#[from]` (D33, D37) ; un refus n'alloue aucun id et n'écrit rien.

**Ce qui n'est pas fait** : « combien de fois » au-delà de « une fois au plus » (une borne quelconque demanderait un nombre sur
l'arête de règle) ; les règles détectées à l'ingestion et écrites par le modèle (V3 : sources 2 et 3) sont du côté de Cortex.

**Exemple.** `appel →unique→ fonction`, `appel →ordonné→ argument` : `compound_in(f, appel, &[(fonction, g), (fonction, h)])` →
`Schema(RoleRepeated { head_type: appel, role: fonction })`.

## D69 — Les versions posées sur un calque, dans la façade `✅` (F10) · codé (pas 5, 27 octobre 2026)

**La règle.** `open_version(Some(C))` rend un numéro de version ; la version est une pile de `Layer` (le type de l'étape 8,
inchangé) gardée par la façade, avec son point d'attache `C` (ou rien : toute la base). Ses lectures sont le pli (`Fold`, partagé
avec `View`) ; ses écritures vont dans son calque ouvert, et sont refusées hors du sous-arbre de `C` : un composé doit être ancré
dans `C` ou un descendant, un fait doit partir d'un nœud du sous-arbre (`TakalayaError::OutsideVersion { calque, node }`).
`commit_version` gèle l'ouvert ; `rewind_version` le jette ; `fold_into` consolide la version dans la base
(`consolidate_into_base`, colonnes comprises) et la ferme ; `drop_version` la jette entière.

**Deux versions sont deux piles** : ce qu'écrit la version posée sur `dates.py` est invisible depuis la version posée sur
`vers_takalaya.py`, et depuis la base.

**Le pli partagé** (codé au pas 5) : `layer::Fold { base: &Memory, layers }` porte toutes les lectures d'une pile (le code qui était
dans `View`) et implémente `Read` ; `View` le délègue (`View::fold()`), les versions de la façade aussi (`version_reader(v)`) ;
`stack_compound` est l'écriture d'un composé dans une pile, commune aux deux. Un nœud est dans le sous-arbre d'une version s'il y est
rangé, ou s'il a une étendue dans un fichier du sous-arbre (un littéral du texte de `dates.py`, qui est une notion de la base). Les
versions ne sont pas sauvées (`#[rkyv(with = Skip)]`) : une base rechargée n'a aucune version ouverte.

**L'aller-retour mesuré** (T11.17, 27 octobre 2026) : les 22 fichiers de `code/src/` et les 173 fichiers `.py` de `../Cortex/poc/`
(62 567 lignes), un nœud par ligne avec son étendue : `render_source` rend chaque fichier octet pour octet ; remplacer la ligne du
milieu ne change que ses octets ; `rewind_version` rend le fichier d'origine ; `fold_into` (un fichier sur sept) réécrit le texte et
décale l'étendue de la ligne suivante. Le découpage fin (un nœud par idiome Python) est l'analyseur de Cortex (`ast` + `tokenize`).

**Exemple.** L'exemple guitare de l'étape 8 à travers une version posée sur rien : `version_weight(v, guitare, assoc, corde) =
12 403`, luthier 0, micro 1 ; `weight(guitare, assoc, corde)` (la base) reste 12 400.

## D70 — Les étendues, le texte source, le rendu par épissure `✅` (F7) · codé (pas 5, 27 octobre 2026)

**La règle.** Deux colonnes de `Memory` : `span : nœud → (calque fichier, début, fin)` (octets) et `source : calque fichier → texte`.
Une version modifie un nœud par `version_replace(v, ancien, nouveau)` : un remplacement ancien → nouveau gardé avec le calque
ouvert (jeté par `rewind_version`). `render_source(fichier, version)` : le texte source où chaque nœud remplacé est remplacé par le
**texte de son remplaçant** — son nom s'il en a un (un littéral, un identifiant), sinon le texte de son étendue s'il en a une (du
code déplacé), sinon `TakalayaError::NoText(nœud)`. takalaya ne sait pas écrire du Python : un remplaçant sans texte est à nommer par
Cortex. Les remplacements emboîtés : le plus englobant gagne.

`fold_into` réécrit le texte source et décale les étendues : après la fin d'un remplacement, ± la différence de longueur ; une
étendue qui l'englobe, sa fin seulement ; une étendue dedans est retirée ; le remplaçant reçoit l'étendue neuve.

**Exemple** (T11.14). `dates.py` commence par `FORME_DATE = r"d:\d{4}-\d{2}-\d{2}"\n` (36 octets), le littéral #120 a l'étendue
(dates, 13, 35) ; `version_replace(v, 120, 121)` avec `name(121) = r"d:\d{4}"` (10 octets) : `render_source(dates, Some(v))` commence
par `FORME_DATE = r"d:\d{4}"\n` (24 octets), les 13 premiers octets et tout ce qui suit le motif inchangés. Après `fold_into` : le
remplaçant a l'étendue (13, 23), la première ligne (0, 24), la deuxième ligne est décalée de −12.

## D71 — Les références entre calques : `callers` `✅` (F8) · codé (pas 2, 27 octobre 2026)

**La règle.** Les ids sont globaux (un seul `IdSpace`) : une partie peut viser un nœud d'un autre calque. `callers(cible, rôle)`
rend les composés qui ont la cible en partie à ce rôle (rangs compris), chacun avec son calque (`calque_parent`) ; l'étendue se lit
par `span`. Le rôle est un argument (D56) : takalaya ne connaît pas `appelle`.

**Exemple.** `appel{fonction: est_date, argument#1: x, dans: ecrire_operation}` = #130 : `callers(est_date, fonction) =
[(130, Some(ecrire_operation))]`, `span(130) = Some((vers_takalaya, 412, 431))`.

## D72 — Les comptes par sous-arbre, mis en cache par la nuit pour les calques racines `✅` (F9) · codé (pas 6, 27 octobre 2026)

**La règle.** `subtree_weight(C, s, r, t)` = la somme, sur les composés du sous-arbre de C (ancrés dans C ou un descendant), de ce
que leur projection écrit sur `s →r→ t` (la règle de `project` : chaîne des têtes, ancrage sauté). La nuit range ce compte pour
chaque calque **racine** dans la colonne `subtree_counts` (triée, lue par recherche binaire) ; un calque non racine (un article) se
calcule à la lecture. La base reste la somme de tout : `weight` ne change pas.

**Exemple.** `courir{agent: chat, dans: A}` et `courir{agent: chat, dans: B}`, A et B dans le corpus K : `subtree_weight(K, chat,
agent, courir) = 2` (le cache, après `night`), `subtree_weight(A, …) = 1`, `weight(chat, agent, courir) = 2`. Le cache est la valeur de
la dernière nuit (comme le PMI, D38) : un article écrit le jour se lit à la volée sous son propre calque, et n'entre dans le compte du
corpus qu'à la nuit suivante (ou à `compute_subtree_counts()`). `NightReport` gagne `subtree_counts` (le nombre de calques rangés).

## D73 — Le pont Python de la V3 `✅` (F11) · codé (pas 6, 27 octobre 2026)

**Fait le 27 octobre 2026** : `test_calques` (Python) vert ; `test_takalaya.py` 8/8 ; l'archive lit l'arbre, la portée, les rangs,
`callers`, les étendues, le texte, le schéma et les comptes par sous-arbre (T11.19). `Archives` (plusieurs bases) n'a pas encore ces
lectures : un calque vit dans une base.

**La règle.** `Takalaya` (Python) gagne les écritures et lectures de D63 à D72 sous les mêmes noms qu'en Rust ; une version est un
entier rendu par `open_version(calque)` (ou `open_version(None)`), passé aux méthodes `version_*`. `Archive` gagne les lectures
(`calque_parent`, `calque_path`, `calque_members`, `resolve_name`, `denotations`, `span`, `source`, `render_source`,
`subtree_weight`). Une `SchemaError` lève `TakalayaError` avec le message de la règle (« rôle #95 refusé dans le calque #70 de type
#71 »).

# 11. Avant le branchement de l'analyseur Python (27 octobre 2026, au soir) — D74, D75

> Deux défauts trouvés par l'analyseur Python de Cortex (`Cortex/docs/PLAN-AGENT.md` §10.9, points 1 et 2) en préparant la traduction
> de ses opérations vers la V3. Le premier est tranché par l'utilisateur (« si les composés ne suffisent pas, on sépare pour garder
> la granularité ») ; le second suit V3.md F4 (« comment un nom se résout » est une règle du schéma).

## D74 — L'occurrence : une partie d'identité `octet` (réservé 69), qui ne se projette pas `✅` · codé (27 octobre 2026)

**Le défaut, sur un cas réel.** `est_annee` (`poc/ingestion/dates.py`, lignes 55 à 57) :

```python
def est_annee(texte: str) -> bool:
    n = _entier(texte)
    return n is not None and 1000 <= n <= 2100
```

`n` est écrit à l'octet 4150 du fichier et lu aux octets 4180 et 4206. L'analyseur écrit chaque lecture comme un nœud `nom` dont
les attributs sont le nom `n` et le contexte `lecture`. Traduite par `compound_in(est_annee, nom, [(attribut:nom, n),
(attribut:contexte, lecture)], 1)`, la seconde lecture rend le nœud de la première (le hash-consing, D42 : même tête, mêmes parties,
même calque) ; la colonne des étendues garde une étendue par nœud (D70) : la seconde écrase la première. Le rendu et le renommage ne
savent plus qu'un seul des deux `n` existe. Sur `poc/` entier (180 fichiers, mesuré par l'analyseur) : 151 590 nœuds sur 316 920
(47,8 %) ont la forme d'un autre nœud du même calque — 97 302 occurrences de noms, 26 546 littéraux, 3 481 appels.

**La règle.**
1. Un composé **lu dans un texte** s'écrit par `occurrence_in(calque, tête, parties, fichier, début, fin)` : ses parties, plus la
   partie `(octet, N)` où N est le nombre de l'octet de début (`number("4180")`, D45 : un nombre est un nœud). Deux lectures = deux
   squelettes = deux nœuds, chacun avec son étendue, posée par `occurrence_in`.
2. La partie `octet` **ne se projette pas** : `Layout` gagne le champ `occurrence` (= 69), et `Layout::projects(rôle)` est faux pour
   l'ancrage (`dans`, D64) et pour l'occurrence. Les trois projections le lisent : `Memory::project` (l'écriture), `Fold::head_chains`
   (l'écriture dans une version), `calque::projection_of` (les comptes par sous-arbre, D72). Le profil reste un compte **par forme** :
   `subtree_weight(est_annee, lecture, attribut:contexte, nom) = 2` (« `n` lu 2 fois ») ; aucun lien `4180 →octet→ nom`.
3. `matching` sur la forme **sans** `octet` rend toutes les occurrences (la subsomption, D47 : `matching(nom, {attribut:nom: n,
   attribut:contexte: lecture})` rend les deux lectures) ; `find` avec l'octet rend exactement une occurrence.
4. Un nœud qui ne vient pas d'un texte — une variable (le symbole `n` d'`est_annee`), un natif, un type de schéma — s'écrit sans
   octet : il reste un par forme (le hash-consing est intact là où il sert).
5. Relire la même occurrence (même forme, même octet, même étendue) rend le même nœud, compté une fois de plus. La même forme au même
   octet avec une autre étendue est refusée : `OccurrenceTaken { node, start }`, sans rien écrire (voir la limite ci-dessous).

**Le nom et l'emplacement : un réservé, nommé « octet ».**
- *Réservé plutôt que rôle d'un schéma*, pour la raison de D62 : `memory/` (la projection), `layer.rs` (`head_chains`), `calque.rs`
  (`projection_of`), l'archive et la nuit doivent sauter cette partie sans chercher un nom ; un rôle de schéma aurait un id par
  schéma, et `Layout` (fixé à la création de la base) ne pourrait pas le connaître. La prose en a le même besoin : un article qui dit
  deux fois « He was born in Paris. » a deux phrases de même forme, à deux octets.
- *« octet » plutôt que « début »* : `schéma:python` a déjà un rôle `début` (la borne basse d'une tranche, `ast.Slice.lower`,
  `TABLE_AST` de `poc/code_python/schema.py`) : `tranche{début: <expr>, début: 4180}` afficherait deux parties « début » ; la base
  `2wiki-contextes.rkyv` de Cortex a un mot `debut` (id 47 658). « octet » n'est pris ni dans l'un ni dans l'autre, et dit ce que
  vaut la partie : un octet du texte, pas un caractère, pas une ligne.
- Les ids : `octet` = 69, après les deux règles de D75 (67, 68). Le premier mot d'une base neuve reçoit 70 (67 avant) ; les rôles
  réservés passent de 33 à 36 ; T2.1, T2.6, T8.22 suivent ; la référence de T9.4 (dossier temporaire) est supprimée, la copie
  déterministe ayant changé.

**Ce que ça change pour les versions : le texte d'une occurrence neuve.** Renommer `n` en `nombre` crée, dans une version posée sur
`dates.py`, une occurrence neuve par occurrence ancienne : `nom{attribut:nom: nombre, attribut:contexte: lecture, octet: 4180}`. Elle
n'a pas de nom (son nom de variable est une partie) ni d'étendue (elle n'est pas encore dans le texte) : `render_source` la refusait
(`NoText`, D70). `version_set_text(v, nœud, "nombre")` donne ce texte dans la version (jeté par `rewind_version`, gelé par
`commit_version`) ; `render_source` et `fold_into` le recopient ; après `fold_into`, chaque occurrence neuve a sa propre étendue
(4150 → (4150, 4156), 4180 → (4185, 4191), 4206 → (4216, 4222) : décalées de 5 octets par renommage qui les précède), et son texte
se lit par l'étendue. takalaya n'écrit toujours pas de Python : Cortex donne le texte.

**La limite.** L'octet est l'octet de **naissance** : après `fold_into`, l'étendue d'une occurrence bouge, sa partie `octet` non. Une
occurrence neuve de même forme écrite plus tard à l'octet de naissance d'une occurrence déplacée est refusée (`OccurrenceTaken`)
plutôt que fusionnée en silence. Après `fold_into`, l'occurrence remplacée reste dans la base sans étendue, et les composés qui la
contiennent (la comparaison `n is not None`) la visent toujours : D70 réécrit le texte, pas l'arbre. (Corrigé par D78 : takalaya
reconstruit les parents dans la version.)

**Mesuré sur poc/ par le branchement** (27 octobre 2026, `Cortex/poc/code_python/vers_v3.py`, 180 fichiers de `poc/` et
`test_takalaya.py`) : 320 038 nœuds venus du texte écrits par `occurrence_in`, **0 fusionné** ; la même traduction par `compound_in`
seul en fusionne **88 628** (27,7 %) — moins que les 151 590 formes répétées comptées par l'analyseur, parce qu'un parent dont les
parties sont deux occurrences distinctes a deux squelettes. L'aller-retour par les feuilles lues dans la base : 181 / 181 fichiers
identiques octet pour octet. La base : 432 197 ids, 157,7 Mo sur le disque (le jsonl de l'analyseur : 104,2 Mo).

**Test** : T11.20 (le défaut montré par `compound_in`, deux lectures = deux nœuds et deux étendues, compte par forme 2, l'octet non
projeté, `matching` par la forme, `OccurrenceTaken` et `BadSpan` sans rien allouer, le renommage par une version : rendu, `rewind`,
`fold_into` et les trois étendues neuves) ; Python `test_occurrences_et_portee`.

## D75 — La portée réglée par le schéma : `invisible_depuis` (67) et `puis` (68) `✅` · codé (27 octobre 2026)

**Le défaut, sur un cas réel.** `resolve_name` (D65) remontait tout le chemin des calques, avec leurs importés, puis la base. Python
ne fait pas ça, sur deux points :
1. *Une classe n'est pas vue depuis ses méthodes.* `poc/ingestion/lecteur_paragraphe.py` : la classe `Schema` a une méthode `hacher`
   (ligne 170) dont le corps appelle `hacher(jeton)` (ligne 173) — la fonction `hacher` importée en tête du fichier (ligne 50, `from
   ingestion.lecteur import … hacher`). Python lit ce `hacher` dans le fichier : la portée de la classe est sautée. D65 rendait la
   méthode `Schema.hacher` elle-même (la classe est un étage du chemin, et `hacher` y est nommé).
2. *Après le fichier viennent les natifs, puis rien.* `len` lu dans une fonction est le natif de Python ; le dossier, le projet et la
   base ne sont pas des portées de Python. D65 ne trouvait pas `len` (le calque `python:natifs` n'est pas un ancêtre du fichier) et
   rendait, pour un nom absent, un mot de la base de même chaîne.

**La règle : deux sortes de règle de plus, des données du schéma** (V3 F4 : « comment un nom se résout »). Ce sont des arêtes de la
famille nature entre nœuds du schéma, écrites par `add_rule` comme les cinq de D68 (`is_rule_role` couvre 62 à 68) :
- `T →invisible_depuis→ U` : quand la recherche part d'un calque de type U, un calque de type T **au-dessus** du calque de départ est
  sauté (sa portée propre et ses importés). Le calque de départ est le premier calque du chemin du nœud de départ : un composé ancré
  dans une classe part de la classe, qui se voit elle-même. La cible peut être la nature `calque` (60) : « depuis tout calque que T
  contient ». C'est la seule façon d'écrire le cas de la classe dans une classe (`poc/` en a un) : l'arête `classe →invisible_depuis→
  classe` est réflexive, et D13 refuse toute arête réflexive (`add_rule` rend `Memory(Reflexive)`).
- `T →puis→ C` : quand la remontée atteint un calque de type T (après sa portée et ses importés), elle regarde la portée de C (et de
  ses importés), puis **s'arrête** : ni les parents de T, ni la base. `resolve_scoped` rend alors `Closed`, et `resolve_name` rend
  rien au lieu de regarder la base.

Pour Python, le traducteur de Cortex (`poc/code_python/vers_v3.py`) écrit, depuis les règles de l'analyseur
(`invisible_depuis_l_interieur {classe}`, `arret {fichier, puis: python:natifs}`) : `classe →invisible_depuis→ calque` et `fichier
→puis→ python:natifs`. Le calque `python:natifs` est
rangé **dans le calque `schéma:python`** : la règle ne vise que des nœuds du schéma, et les natifs sont ceux du langage, pas d'un
projet (deux projets dans une base partagent les mêmes natifs).

**Ce qui reste du côté de l'analyseur, et pourquoi.** Les autres règles de portée de Python ne demandent rien à `resolve_name` :
`evalue_dans_l_englobant` (décorateurs, défauts, annotations, bases, source de la première clause d'une compréhension) — l'analyseur
ancre ces occurrences dans le calque englobant (`analyseur.py`, `dans = lambda partie: calque if partie in regle else fonction`),
donc la recherche partie de leur calque est juste ; `global` et `nonlocal` — la dénotation est écrite dans le calque qui déclare
(D65) ; `implicite` (`__name__` d'un module) — l'analyseur crée une variable dénotée dans le fichier ; `lie_dans_l_englobant` (le `:=`
dans une compréhension) — la dénotation est écrite dans la fonction englobante.

**Pourquoi des réservés.** takalaya lit ces règles (il ne les écrit jamais) : comme pour D68, il doit connaître le nom de chaque sorte
de règle sans le chercher (D62). La lecture est générique sur le trait `Read` : la base et l'archive lisent les mêmes règles.

**La prose est inchangée.** Un calque sans type, ou dont le type ne porte aucune de ces règles (un article, une section), remonte tout
son chemin puis la base, comme en D65.

**Exemple** (T11.21). `m.py` contient `class C` (où `a` est nommé) et `methode` dedans ; `a` est aussi nommé dans `m.py` ; `len` dans
`python:natifs`. Sans règle : `resolve_name("a", methode) = a de C`, `resolve_name("len", methode) = rien`. Avec `classe
→invisible_depuis→ fonction` et `fichier →puis→ python:natifs` : `resolve_name("a", methode) = a de m.py`, `resolve_name("a", C) =
a de C`, `resolve_name("len", methode) = len`, un nom du projet seul ou de la base vu depuis `methode` = rien ; depuis le projet, la
base reste au bout. Ajouter `classe →invisible_depuis→ compréhension` fait passer `resolve_name("a", <listcomp> de C)` du `a` de C au
`a` de `m.py` : la règle est une donnée. Une classe `Interne` dans C voit le `a` de C tant que seule la règle vers `fonction` existe ;
`classe →invisible_depuis→ calque` la lui cache.

**Mesuré sur poc/ par le branchement** (27 octobre 2026, `vers_v3.py`) : 113 175 occurrences de noms (et 1 164 dans
`takalaya/code/tests/python/test_takalaya.py`) résolues par `resolve_name` depuis le calque de chaque occurrence, comparées aux renvois
`référence` de l'analyseur (eux-mêmes contrôlés par le bytecode, PLAN-AGENT §10.3) : **0 désaccord** (97 446 vers un symbole du dépôt,
15 729 vers un natif). La même comparaison avec la remontée de D65 (sans ces règles) : 15 730 désaccords — les 15 729 natifs et le
`hacher` de `Schema.hacher`.

**Le point ouvert trouvé en chemin (D13 × D68)** : `T →contient→ T` (un dossier contient des dossiers, une fonction des fonctions) est
une arête réflexive, refusée. Or la règle `contient` d'un type, si elle existe, doit lister tous les types permis ; un type qui se
contient lui-même ne peut donc pas avoir de règle `contient` du tout. Le traducteur ne l'écrit pas pour six types de Python (dossier,
fichier, classe, fonction, lambda, compréhension) : rien n'est vérifié sur ce qu'ils contiennent. Deux sorties possibles, non
tranchées : la cible `calque` (comme ci-dessus, mais elle permettrait tout calque), ou une exception à D13 pour les arêtes de règle.

# 12. Après le branchement de l'analyseur Python (27 octobre 2026, dans la nuit) — D76 à D78

> Trois défauts trouvés en branchant l'analyseur Python de Cortex sur la V3 (`Cortex/docs/PLAN-AGENT.md` §10.10, « ce qui reste »,
> points 1 à 3). Le deuxième (une règle `T →contient→ T` refusée par D13) a été codé comme une exception à D13 puis **abandonné** le
> 27 octobre 2026 par l'utilisateur, qui conçoit une autre solution (des règles et des réservés propres à chaque type d'objet) : le
> numéro D77 lui reste réservé, rien n'en est dans le code (commit d'annulation `fa0b9e1`) ; la solution est D79 à D86 (partie 13). Décisions de l'utilisateur (27 octobre 2026) : « il faudra préciser / affiner le code pour gagner en granularité dans
> tous les cas » ; « il faut dans tous les cas qu'on puisse imbriquer des nœuds / calques de différents types les uns dans les autres,
> y compris un nœud de type fonction dans un nœud de type fonction » ; pour D76 : « la nature (type ou rôle) fait partie de l'identité
> d'une entrée du schéma ; il manque seulement cette précision dans le code » (pas de sous-calques `types` / `rôles`).

## D76 — La nature fait partie de l'identité d'une entrée de schéma `✅` · codé (27 octobre 2026)

**Le défaut, sur un cas réel.** L'analyseur de Cortex écrit `paramètre` deux fois dans `schéma:python` : le TYPE `paramètre` (le nœud
d'un paramètre, `ast.arg` : dans `def est_date(base: str)`, le nœud `base`, qui porte l'attribut `nom: base` et l'annotation `str`) et
le RÔLE `paramètre` (la partie de la fonction qui le vise : `est_date →paramètre#1→ base`). `declare_in_schema` cherchait le nom dans la
portée de S — une table (langue, étiquette, calque) → UN nœud — et rendait le nœud trouvé sans regarder sa nature : `declare_role(S,
"paramètre")` après `declare_type(S, "paramètre")` rendait le type. Six noms en souffrent dans `schéma:python` : cas, commentaire,
fonction, gestionnaire, nom, paramètre ; `vers_v3.py` contournait en nommant le rôle `rôle:paramètre`.

**La règle.**
1. Une entrée de schéma est un (nom, nature) : `declare_type(S, nom)` ne rend un nœud existant que s'il a ce nom ET `est→ type` ;
   `declare_role(S, nom)` que s'il a ce nom ET `est→ rôle` (comme `declare_schema` ne rend que ce qui `is_schema`). Sinon un nœud neuf,
   `dans→ S`, nommé dans la portée de S. Le type `paramètre` et le rôle `paramètre` sont deux nœuds, tous deux `dans→ S` (D67 ne
   change pas : pas de sous-calque).
2. **La portée garde les deux** : `Symbols` gagne `scoped_homonyms : (langue, étiquette, calque) → [nœuds]`, la liste complète quand
   un nom désigne plusieurs nœuds dans un calque (le premier, celui de `scoped`, compris). `denote_scoped_homonym` y ajoute un nœud ;
   seule la façade l'appelle, depuis `declare_in_schema` et `ranked_role`, dans la table du vocabulaire. `denote_scoped` (une variable
   d'une fonction, un calque dans son parent) refuse toujours un second nœud (`ScopeTaken`). `scoped_candidates` rend tous les nœuds
   d'un nom dans un calque ; `scoped_get` ne rend un nœud que s'il est seul.
3. **Chaque lecture par nom dit la nature cherchée** : `schema_type(S, nom)`, `schema_role(S, nom)` (la portée propre de S, filtrée
   par la nature) ; `resolve_name_as(langue, nom, depuis, nature)` (la remontée de D65 / D75, chaque étage filtré par la nature, puis
   la base si elle a cette nature) ; `ranked_role` cherche un RÔLE du nom « général#rang » (un rôle écrit à la main sous ce nom prend
   le nom : `ScopeTaken` ; un type de ce nom le partage). La vérification des règles (D68) lit des ids, jamais des noms : une partie est
   un rôle par son arête `est→ rôle`, la tête d'un composé ou la cible d'un `type→` est un type par `est→ type` — rien à préciser là.
4. **Sans nature, deux candidats sont refusés** : `resolve_name_in("vocabulaire", "paramètre", S)` rend `Err(AmbiguousName { text,
   calque, candidates })` (nouvelle variante de `TakalayaError` ; `resolve_name_in` rend désormais `Result<Option<NodeId>, _>`, l'archive
   aussi ; le pont Python lève `TakalayaError`). `resolve_name` (la langue des textes) garde `Option` : un homonyme ne s'écrit que dans
   la table du vocabulaire, la recherche y est sans ambiguïté par construction.
5. La copie déterministe (étape 9) exporte toutes les dénotations de portée (`scoped_by_label`) et rejoue un nom pris deux fois comme
   homonyme ; la fusion d'alias de la nuit (`Symbols::redirect`) redirige les homonymes ; l'archive lit `scoped_homonyms`.

**Pourquoi une liste d'homonymes et pas une clé enrichie de la nature.** `Symbols` ne connaît pas les natures (D33 : chaque couche ses
invariants ; la nature est une arête de `memory/`) ; une clé (langue, étiquette, calque, nature) obligerait chaque recherche de portée
— 113 175 occurrences de noms résolues sur poc/ — à dire une nature, alors que les homonymes n'existent que dans un schéma. La liste
n'est lue que si le nom est pris : le cas courant (un nom, un nœud) ne change pas (le traducteur de Cortex : 5,3 s avant, 5,4 s après,
trois passes chacun ; 432 197 ids dans les deux, les deux sous-calques un moment essayés ayant été retirés).

**Exemple** (T11.22). `declare_type(python, "paramètre")` → #T, `declare_role(python, "paramètre")` → #R ≠ #T, tous deux `dans→
python`, `name` « paramètre » ; `schema_type(python, "paramètre") = T`, `schema_role(…) = R` ; `resolve_name_in("vocabulaire",
"paramètre", python) = Err(AmbiguousName { candidates: [T, R] })`. `def est_date(base: str)` : `base` a `type→ T`, `définition{R#1:
base}` passe ; la règle du rôle `R →vers→ T` refuse `définition{R#1: x}` pour une variable `x` (`WrongTarget`) ; la règle du type
`T →accepte→ nom` refuse `T{annotation: base}` (`RoleNotAccepted`) ; aucune n'apparaît sur l'autre nœud. Avant D76, les deux règles
étaient sur un seul nœud, et `paramètre →vers→ paramètre` une arête réflexive (D13).

**Mesuré par le branchement** : `vers_v3.py` déclare les six noms en commun sous leur nom (`rôle:` retiré) ; les 873 682 opérations
passent, 0 erreur ; aller-retour 181 / 181 ; portée 0 désaccord ; 300 / 300 questions (`poc/tests/test_code_python_v3.py`,
`test_un_type_et_un_role_de_meme_nom`).

## D77 — (abandonné) une règle de schéma réflexive

Réservé. Codé puis retiré le 27 octobre 2026 (voir l'en-tête de la partie 12) ; la conception qui le remplace est D79 à D86
(partie 13) : une règle est un nœud rangé dans le calque qu'il règle, `fonction contient fonction` s'écrit sans arête réflexive.

## D78 — Après un remplacement, l'arbre suit le texte `✅` · codé (27 octobre 2026)

**Le défaut, sur un cas réel.** `est_annee` (`poc/ingestion/dates.py`, lignes 55 à 57) : `return n is not None and 1000 <= n <= 2100`.
La comparaison `1000 <= n <= 2100` est un composé dont la partie `comparé#1` est l'occurrence de `n` à l'octet 4206 ; le `and` contient
cette comparaison, le `return` contient le `and`, et la fonction vise le `return` par le lien compté `corps#2`. Le renommage `n →
nombre` crée une occurrence neuve `nombre` (D74) ; `fold_into` réécrivait le texte et décalait les étendues (D70), mais la comparaison
gardait l'ancien `n` en partie (resté dans la base, sans étendue) : un parcours depuis la fonction (corps → renvoi → `and` →
comparaison → comparé#1) trouvait `n`. Mesuré sur le binaire d'avant D78, par le parcours de l'arbre sans les étendues
(`vers_v3.parcours_de_l_arbre`) : après le renommage, les 3 anciens `n` atteints, 0 des 3 `nombre` ; après le motif de FORME_DATE,
l'ancien littéral atteint, pas le neuf. Le rendu par les feuilles (`rendre_par_les_feuilles`) ne le voyait pas : il saute un enfant
sans étendue et recopie les octets du texte à sa place.

**La règle** (`version_replace`, dans la version ; `fold_into` la consolide) :
1. **Les parents d'un nœud dans le texte** : les composés vivants de la version (compte > 0) qui l'ont en partie (sauf la tête,
   l'ancrage `dans` et l'octet) ET dont l'étendue englobe la sienne dans le même fichier (`enclosing_parents`). Une notion sans étendue
   (le mot `«n»`, partie de milliers de composés) n'a pas de parent dans le texte : rien n'est reconstruit pour elle.
2. **La reconstruction** : pour chaque parent, un composé neuf de même tête, mêmes parties — l'ancrage et l'octet compris, donc le
   même calque et le même octet de naissance —, l'ancien enfant remplacé par le nouveau, de même compte (`stack_compound`, projection
   comprise) ; on remonte ainsi jusqu'à un composé sans parent qui l'entoure (une instruction : elle est visée par la fonction par un
   lien compté). Les règles du schéma sont vérifiées sur le premier parent avant toute écriture (`check_rebuild` : plus haut, même tête,
   même type, rien ne peut changer) ; un refus n'écrit rien.
3. **Le sort des anciens : gardés, retirés de l'arbre vivant** — un composé ne peut pas quitter son calque (l'ancrage est dans son
   squelette, D64, son identité, D42) et rien ne s'efface dans takalaya. Chaque ancien composé (la feuille donnée par Cortex, et chaque
   parent reconstruit) : (a) ce que sa projection avait écrit dans le profil en est retiré (`projection_of`) — le profil suit le texte :
   `weight(«n», attribut:nom, nom)` passe de 3 à 0 et `«nombre»` de 0 à 3 ; (b) son compte est posé à 0 (`set_compound_count` : connu,
   ne pèse plus rien) ; (c) ses liens hors structure et hors nature : les ENTRANTS passent au nouveau (même rôle, même compte : `corps#2`
   de la fonction vise le `return` neuf) ; les SORTANTS passent au parent neuf pour un parent reconstruit (un appel dont un argument
   change appelle toujours la même fonction) et sont retirés pour la feuille (son contenu a changé : Cortex écrit les liens du nœud
   neuf, `référence` d'une occurrence renommée) ; (d) à `fold_into`, il perd son étendue (le parent neuf la reçoit, déjà décalée) et ses
   arêtes à 0 sont effacées des deux côtés (`Memory::erase_zero_edges`) : `sources_in_family(symbole, référence)` ne rend plus l'ancienne
   occurrence. Il reste : son squelette (`parts`, `callers`, `matching`, `calque_members` le voient encore, à compte 0 — D15/D38 :
   « c'est au lecteur d'ignorer les comptes nuls »).
4. **Dans la version**, `version_span(v, nœud)` donne l'étendue d'un parent reconstruit ou d'un remplaçant : celle de l'ancien, dans le
   texte de la base (le texte vu par la version se lit par `render_source`). `rewind_version` jette l'ouvert : les parents neufs, les
   liens re-pointés et la liste `open_rebuilt` avec lui.
5. **La consolidation lit comme le pli** (correction trouvée en chemin) : un calque de version qui a sur une même arête un remplacement
   (`sets`) et un ajout (`adds`) — le cas d'un parent reconstruit deux fois, le `and` de `est_annee` qui contient deux `n` — se lit
   « remplacement + ajouts du même calque » dans le pli (`fold_out`) ; `consolidate_into_base` appliquait les ajouts puis les
   remplacements, et perdait les ajouts. Les remplacements passent désormais avant les ajouts du même calque, dans
   `consolidate_into_base` comme dans `consolidate`.

**Ce que takalaya ne fait pas.** Les dénotations ne sont pas versionnées (`Symbols` est append-only, hors des calques de version) :
Cortex écrit la dénotation neuve (`denote_in_calque(est_annee, "nombre", symbole)`) après `fold_into`, et l'ancienne (`n`) reste ;
aucune occurrence ne lit plus `n`, mais `resolve_name("n", est_annee)` rend encore le symbole. L'historique (« quel nœud a remplacé
celui-ci ») n'est pas écrit comme une arête : il demanderait un réservé, et les réservés sont repensés avec l'utilisateur (D77).

**Exemple** (T11.24, le texte réel d'`est_annee`). Renommer les trois `n` dans une version posée sur `dates.py` : la comparaison
`1000 <= n <= 2100` (compte 1) → un composé neuf avec `nombre` en `comparé#1` ; le `and` reconstruit deux fois (une fois par lecture),
le `return` deux fois, l'affectation `n = _entier(texte)` une fois (l'appel qu'elle contient ne bouge pas et garde son lien) ; dans la
version, le texte refait depuis les feuilles (étendues de `version_span`) est le texte renommé, aucun ancien `n` atteint ;
`rewind_version` : l'arbre et le texte d'origine ; après `fold_into` : texte refait = texte du fichier, `corps#1` et `corps#2` visent
les nœuds neufs, le `return` neuf a l'étendue de « return nombre is not None and 1000 <= nombre <= 2100 », l'ancien `return` compte 0
et sans étendue, `sources_in_family(symbole, référence)` = les trois `nombre`.

**Mesuré par le branchement** (`vers_v3.py`, `poc/` entier : 873 682 opérations). Après le motif de FORME_DATE puis le renommage,
consolidés : texte refait depuis les feuilles = texte du fichier ; parcours de l'arbre sans les étendues : 0 ancien atteint (1 et 3
avant D78), 1 et 3 nœuds neufs atteints (0 et 0 avant) ; sur les 181 fichiers après modification : aller-retour 181 / 181, portée lue
sur l'arbre (`resolve_name` de chaque occurrence atteinte contre son lien `référence`) 0 désaccord sur 114 339 occurrences, les 300
questions 300 / 300 ; `rewind_version` avant `fold_into` rend toujours le fichier identique ; étendues des trois `nombre` (4150, 4156),
(4185, 4191), (4216, 4222) comme en D74.

# 13. Les règles et les réservés propres à chaque type d'objet (27 et 28 octobre 2026, dans la nuit) — D79 à D86

> Décidé par l'utilisateur le 27 octobre 2026 au soir, en remplacement de D77 (abandonné) : (1) un type est un calque qui contient
> ses propres règles et ses propres valeurs, et hérite par `est→` ; idem pour un rôle ; (2) une règle est un nœud — un composé de tête
> `règle` rangé dans le calque du type (ou du rôle) qu'il règle ; (3) `reserved.rs` ne garde que le noyau que le moteur exécute, le
> vocabulaire de la prose passe en données dans `schéma:prose`, et le moteur lit « le rôle qui joue tel office » à travers les schémas.
> Exigences : un corpus nouveau ne demande aucune ligne de Rust ; mêmes opérations → mêmes octets ; chaque règle a son id, se lit, se
> compte, se modifie ou se retire dans une version. La marche à suivre est `roadmap/11-calques-imbriques.md`, pas 9 à 12.

## D79 — Une règle est un nœud : un composé de tête `règle`, rangé dans le calque qu'il règle `✅`

**Le défaut, sur un cas réel.** Avant D79, une règle était une arête de la famille nature : « une fonction peut contenir une
fonction » s'écrivait `fonction →contient→ fonction`, une arête dont la source et la cible sont le même nœud. `Memory` refuse toute
arête réflexive (D13) : la règle ne pouvait pas s'écrire. `vers_v3.py` sautait donc la règle `contient` de six types de Python
(dossier, fichier, classe, fonction, lambda, compréhension), et faute de règle `check_contains_rule` acceptait tout : un dossier rangé
dans une fonction passait. Une arête ne porte non plus qu'un compte : « au plus 3 temps de cuisson » ne s'écrivait pas (D68 : seulement
`unique`, une fois au plus).

**La règle.**
1. Une règle est le composé `règle{sorte: S, cible: X, au_moins: m, au_plus: n, pour: V, dans: A}` : la tête est le réservé `règle` ;
   `sorte` (obligatoire) est une des sortes que le moteur sait vérifier (D82) ; `cible`, `au_moins`, `au_plus`, `pour` sont présentes
   selon la sorte ; `au_moins` et `au_plus` visent des nombres (`number("3")`, D45 : un nombre est un nœud) ; `dans: A` est l'ancrage
   (D64) : A est le calque du type, du rôle ou de la nature réglée.
2. **Aucune arête réflexive.** Exemple visé par l'utilisateur, avec ses ids : 900 = le type `fonction` ; la règle 950 =
   `règle{sorte: contient, cible: 900, dans: 900}`. Les arêtes réellement écrites partent toutes de 950 : `950 →kind→ règle`,
   `950 →sorte→ contient`, `950 →cible→ 900`, `950 →dans→ 900` (famille structure). D13 reste intact.
3. **Une règle ne se projette pas.** `Layout` gagne le champ `rule` (= le réservé `règle`) : un composé de cette tête n'écrit rien dans
   la famille comptée (`Memory::project`, `stack_compound`, `calque::projection_of`). Sans ce champ, chaque règle écrirait
   `contient →sorte→ règle` et `900 →cible→ règle` dans le profil : les marges et tous les PMI bougeraient pour des données de schéma.
4. **Écrite une fois.** `write_rule(A, spec)` cherche le squelette (`find`, le hash-consing D42) : une règle déjà écrite rend le même
   nœud sans changer son compte (compte 1). La même règle écrite deux fois = un seul nœud.
5. **Active ou retirée par son compte.** Une règle de compte 1 vaut ; `retire_rule(r)` pose son compte à 0 (`set_compound_count`) :
   elle reste connue (son id, ses parties), elle ne vaut plus ; la réécrire la réactive (compte 1, même id).
6. **Lue à travers le trait `Read`.** Les règles d'un calque A sont les sources de la tranche (structure, `dans`) de A dont la tête est
   `règle` et le compte est positif, par id croissant. La base, une version (`Fold`) et l'archive lisent les mêmes règles ; une règle
   écrite dans une version n'existe que dans la version.

**Pourquoi un composé et pas une arête avec un nombre.** Un composé a un id (on le cite, on le compte, on le retire, on le remplace
dans une version), ses parties disent autant de paramètres qu'il faut (borne basse, borne haute, valeur), et son identité est
calculée (deux écritures = un nœud). Une arête n'a ni id ni plus d'un compte.

## D80 — Les entrées d'un schéma sont des calques : types, rôles, valeurs propres `✅`

**La règle.**
1. `declare_type(S, nom)`, `declare_role(S, nom)` et `adopt_in_schema(S, nœud)` posent en plus `est→ calque` : un type et un rôle sont
   des calques (leur parent est S). Ils ne portent pas de `type→` : rien n'est vérifié à l'intérieur (une règle rangée dans le type
   `fonction` n'est pas soumise aux règles de `fonction`).
2. **Une entrée peut être déclarée dans une entrée.** `declare_type`, `declare_role` et `declare_value` acceptent pour premier argument
   un schéma OU un type ou un rôle d'un schéma. Exemple : `declare_role(fonction, "asynchrone")` rend un rôle rangé dans le calque du
   type `fonction` (chemin `[asynchrone, fonction, schéma:python]`). **Un rôle propre à un type** ne vaut que dans un composé dont le
   type de tête est ce type ou en hérite (D81) : `fonction{asynchrone: vrai}` passe, `classe{asynchrone: vrai}` est refusé
   (`RoleOfAnotherType { role, owner_type, head_type }`).
3. **Les valeurs propres** : `declare_value(C, nom)` crée une notion rangée dans C (`dans→ C`), nommée dans la portée de C (table du
   vocabulaire). Exemple : `declare_value(asynchrone, "vrai")`, `declare_value(asynchrone, "faux")`. Une valeur déclarée n'est permise
   que si une règle `parmi` la cite (D82) : la déclaration nomme, la règle permet.
4. Le schéma d'un calque est le premier schéma du chemin de son type (`schema_of`) : avec un type rangé dans un type, le chemin passe
   par l'entrée englobante avant d'atteindre S.

## D81 — L'héritage par `est→`, l'ordre de lecture et la résolution des conflits `✅`

**La règle.**
1. `inherit(entrée, parent)` écrit `entrée →est→ parent` (famille nature) entre deux entrées de même nature (deux types, ou deux
   rôles) ; un cycle est refusé (`Cycle(entrée)`), une autre nature aussi (`NotASchemaEntry`). Exemple : `inherit(méthode, fonction)`.
2. **Les ancêtres**, dans un ordre fixé : l'entrée elle-même, puis ses parents (`est→` vers une entrée de schéma), par id croissant,
   puis leurs parents, par id croissant (un parcours en largeur, un nœud vu une fois). Pour un rôle de rang, le rang d'abord, puis son
   rôle général (`rang→`), puis les ancêtres du général. Exemple : `méthode →est→ fonction` (900) et `méthode →est→ appelable` (905) :
   `[méthode, fonction, appelable, …les parents de fonction, puis ceux d'appelable]`.
3. **Une règle se range sous une clé** : (sorte, cible) — pour `contient`, `accepte` et `ordonné`, `vers`, `parmi`, `invisible_depuis`,
   `puis`, `par_tête`, `office` (avec `pour`). `accepte` et `ordonné` partagent la clé (acceptation, rôle).
4. **La résolution d'une clé : le plus proche gagne.** Pour chaque clé, le premier ancêtre (dans l'ordre du point 2) qui a au moins une
   règle active sous cette clé fournit ses paramètres ; s'il en a plusieurs (deux règles de bornes différentes rangées dans le même
   calque), elles se combinent en la plus stricte : la plus petite borne haute, la plus grande borne basse, ordonné si l'une l'est.
   Exemple : `fonction` accepte `décorateur` sans borne ; `lambda →est→ fonction` écrit `accepte{cible: décorateur, au_plus: 0}` :
   un décorateur dans une lambda est refusé, et la fonction garde le sien.
5. **Les listes de permission s'unissent.** L'ensemble des cibles permises d'un type (ce qu'il contient, les rôles qu'il accepte) est
   l'union des clés de tous ses ancêtres : `méthode` accepte ce qu'accepte `fonction` plus ce qu'elle accepte elle-même.
6. **Un membre ou une cible d'un sous-type vaut pour son parent.** `fichier contient fonction` laisse ranger une `méthode` dans un
   fichier ; `fonction →vers→ expression` (la cible d'un rôle) laisse viser un nœud dont le type hérite d'`expression`.

## D82 — Les sortes de règle et ce que takalaya vérifie `✅`

Chaque sorte est un réservé (D84). Où la règle se range, ce qu'elle dit, quand takalaya la vérifie, l'erreur rendue :

- **`contient`** (rangée dans un type T ; `cible`: U ; `au_plus` facultatif) : un calque de type T peut contenir des membres de type U
  (notions rangées, sous-calques : `create_calque`, `put_in`, `intern_in_calque`), au plus n. Si T (ou un ancêtre) a au moins une règle
  `contient`, un membre d'un autre type est refusé (`TypeNotContained`) ; au-delà de n, `TooManyMembers`. `au_moins` ne peut pas se
  vérifier à l'écriture (un calque se remplit membre par membre) : `missing_members(calque)` le lit. Un composé ancré dans le calque
  (`compound_in`) n'est pas un membre rangé : il est réglé par les règles de sa tête (comme D68).
- **`accepte`** (rangée dans un type H, `cible`: R, `au_moins`, `au_plus` facultatifs ; ou rangée dans un rôle R, sans cible : la borne
  du rôle partout) : un composé de type H accepte le rôle R, entre m et n parties (rangs compris). Si H a au moins une règle
  d'acceptation, un autre rôle est refusé (`RoleNotAccepted`) ; trop ou trop peu de parties : `TooMany`, `TooFew`. La borne d'un type et
  celle du rôle se combinent en la plus stricte. `unique` (D68) disparaît : c'est `accepte{au_plus: 1}`.
- **`ordonné`** (rangée dans H avec `cible`: R, ou dans R sans cible) : comme `accepte`, et le rôle ne s'écrit qu'avec un rang
  (`argument#2`) : `RankRequired`.
- **`vers`** (rangée dans un rôle R ; `cible`: U) : la cible d'une partie de rôle R a le type U ou en hérite (`WrongTarget`).
- **`parmi`** (rangée dans un rôle R ; `cible`: V) : les valeurs fermées. Si R a au moins une règle `parmi`, la cible d'une partie ou
  d'un lien compté (`accumulate`, `replace`, un composé, les écritures d'une version) doit être une des valeurs citées
  (`ValueNotAllowed { role, value }` ; remplace `NotInVocabulary` et `takes_vocabulary_value`, qui figeaient six rôles de la prose).
- **`invisible_depuis`**, **`puis`** (rangées dans un type T) : la portée de D75, inchangée dans son sens ; la cible peut être T
  lui-même (`classe` invisible depuis `classe` : une règle, pas une arête réflexive).
- **`par_tête`** (rangée dans une nature N ; `cible`: H) : un composé dont la tête a la nature H a la nature N. C'est ce que
  `has_nature` codait en dur (événement ← verbe, groupe ← nom, quantité ← unité) ; `composé` (n'importe quelle tête) reste du noyau.
  Pour un type d'un schéma, « avoir la nature H » se lit aussi par `type→ H` (un `geste` rangé par `put_in(fouetter, recette,
  Some(geste))`) : un corpus sans API de natures s'en sert comme la prose de `est→ verbe`.
- **`office`** (rangée dans un rôle ; `cible`: un office ; `pour`: une valeur, facultatif) : D83.

Les erreurs sont des variantes de `SchemaError` (fusionnée dans `TakalayaError`, D33) ; un refus n'alloue aucun id et n'écrit rien.

## D83 — Les offices : le moteur lit « le rôle qui joue tel office », pas un id de la prose `✅`

**Le défaut.** La nuit (les exceptions : un composé nié contredit un schéma), `fill` (les niés sont exclus de la lecture et comptés
« non »), `compare` (supérieur / inférieur / axe, les quantités) et la montée par `is_a` lisaient des ids réservés de la prose
(`POLARITE` 11, `NON` 36, `IS_A` 3, `SUPERIEUR` 53…). Un autre corpus ne pouvait pas avoir sa propre négation : une recette « annulée »
ne serait jamais lue comme un « non ».

**La règle.** Un **office** est un réservé qui nomme une fonction que le moteur exécute. Six offices :
`office:négation` (une paire rôle + valeur : la partie qui nie un composé), `office:hyperonyme` (le rôle « est une sorte de », lu par la
montée de `fill`, les schémas et les exceptions de la nuit, les ancêtres de `compare`), `office:supérieur`, `office:inférieur`,
`office:axe` (les trois rôles d'une comparaison lue, `compare`), `office:mesure` (le rôle qui porte le nombre d'une quantité, les
quantités de `compare`). Un schéma déclare qui joue un office par une règle `office` rangée dans le rôle qui le joue :
`règle{sorte: office, cible: office:négation, pour: non, dans: polarité}`. Le moteur lit tous les joueurs d'un office dans la base
(`offices(lecteur, office)` : les sources (structure, `cible`) du nœud de l'office qui sont des règles `office` actives, par id
croissant), à travers le trait `Read`.

Un office lie le rôle exact qui le déclare : un rôle qui hérite de `polarité` n'en reçoit pas la négation (il la déclare s'il la
joue). **Exemple.** `schéma:recette` déclare le rôle `statut`, sa valeur `annulée` et `office{cible: office:négation, pour: annulée}`
dans `statut` : `is_negated(étape{statut: annulée})` est vrai, `fill` exclut cette étape de la lecture et la compte « non », la nuit la lit
comme une contradiction ; `schéma:prose` déclare `office{négation, pour: non}` dans `polarité` : les deux négations coexistent.

## D84 — Le noyau réservé : 38 noms ; la prose devient des données de `schéma:prose` `✅`

**Lu fonction par fonction** (27 octobre 2026). Un nom reste réservé si une fonction de takalaya l'écrit ou le lit par son id :
- le squelette : `kind` (la tête, `Layout.kind`), `est` (les natures), `réservé`, `notion`, `composé` (`is(x, composé)` : a une tête),
  `rôle`, `nombre` (`number`, l'octet de D74, le rang de D66) ;
- les calques : `calque`, `type`, `schéma`, `dans` (`Layout.anchor`), `importe`, `rang`, `octet` (`Layout.occurrence`) ;
- ce que la nuit écrit (famille dérivée) : `≈` (les similaires, lus par `step`, `fill`, `compare`), `instance`, `exception` ;
- les règles : `règle` (`Layout.rule`), ses parties `sorte`, `cible`, `au_moins`, `au_plus`, `pour`, et les neuf sortes `contient`,
  `accepte`, `ordonné`, `vers`, `parmi`, `invisible_depuis`, `puis`, `par_tête`, `office` ;
- les six offices de D83.

Les ids, dans cet ordre : `kind` 1, `est` 2, `réservé` 3, `notion` 4, `composé` 5, `rôle` 6, `nombre` 7, `calque` 8, `type` 9,
`schéma` 10, `dans` 11, `importe` 12, `rang` 13, `octet` 14, `≈` 15, `instance` 16, `exception` 17, `règle` 18, `sorte` 19,
`cible` 20, `au_moins` 21, `au_plus` 22, `pour` 23, `contient` 24, `accepte` 25, `ordonné` 26, `vers` 27, `parmi` 28,
`invisible_depuis` 29, `puis` 30, `par_tête` 31, `office` 32, `office:négation` 33, `office:hyperonyme` 34, `office:supérieur` 35,
`office:inférieur` 36, `office:axe` 37, `office:mesure` 38. Le premier mot d'une base neuve reçoit 39 (70 avant). Les rôles réservés
sont `kind`, `est`, `type`, `dans`, `importe`, `rang`, `octet`, `≈`, `instance`, `exception`, `sorte`, `cible`, `au_moins`, `au_plus`,
`pour` : 15 (36 avant).

**Proposés par l'utilisateur, retirés parce qu'aucune fonction ne les lit ni ne les écrit** : `dénote` (la dénotation vit dans
`Symbols`, D48, pas dans une arête), `langue` (aucune nature `langue` n'est posée), `alias` (la nuit fusionne par une table interne,
D49, et n'écrit aucune arête `alias` ; Cortex crée son rôle `alias` par `role("alias")`). Retirés aussi : `de`, `traduit`, `assoc`, `unique`
(remplacé par `au_plus: 1`).

**La prose en données.** `prose_schema()` (ou `prose()`, qui la crée au premier besoin : `event`, `group`, `quantity`, `event_in`)
écrit `schéma:prose` comme n'importe quel schéma : ses rôles (`is_a`, `polarité`, `modalité`, `temps`, `aspect`, `quant`,
`valeur`, `cmp`, `contexte`, `tête`, `attribut`, `supérieur`, `inférieur`, `axe`), ses natures (`événement`, `groupe`, `quantité`,
`individu`, `motif`, `langue`, `verbe`, `nom`, `unité`), ses valeurs (`non`, `possible`, `obligatoire`, `souhaitable`, `passé`, `futur`,
`en_cours`, `tous`, `certains`, `aucun`, `la_plupart`, `=`, `>`, `<`, `~`, `>=`, `<=`), ses règles `parmi` (polarité ∈ {non},
modalité ∈ {possible, obligatoire, souhaitable}, temps ∈ {passé, futur}, aspect ∈ {en_cours}, quant ∈ {tous, certains, aucun,
la_plupart}, cmp ∈ {=, >, <, ~, >=, <=}), `par_tête` (événement ← verbe, groupe ← nom, quantité ← unité) et ses offices (négation :
polarité pour non ; hyperonyme : is_a ; supérieur, inférieur, axe ; mesure : valeur). Les noms de la prose restent dans la table du
vocabulaire (`vocabulary_id("polarité")` les trouve, comme les rôles que Cortex crée par `role("agent")` et adopte, D67) : c'est la
seule différence avec `schéma:python`, dont les noms sont dans la portée de S. `assoc` (la co-occurrence de l'étape 1) n'est ni du noyau
(aucune fonction ne le lit) ni de la prose (aucun corpus n'en a l'exclusivité) : il se crée par `role("assoc")`. Une base qui n'a jamais écrit de prose n'a pas
`schéma:prose`. Les ids changent (accepté par l'utilisateur : toutes les bases sont à reconstruire pour la V3).

## D85 — Une règle se lit, se compte, se modifie, se retire, dans la base ou dans une version ; les octets sont reproductibles `✅`

**La règle.** `rules_of(A)` rend les règles actives rangées dans A (id croissant) ; `rule(r)` rend ses parties (sorte, cible, bornes,
valeur, calque) ; `retire_rule(r)` ; `modify_rule(r, au_moins, au_plus)` écrit la règle aux nouvelles bornes et retire l'ancienne
(rend l'id neuf) ; dans une version : `version_write_rule`, `version_retire_rule`, `version_modify_rule` (la base ne voit rien,
`rewind_version` oublie, `fold_into` consolide) ; `effective_rules(A)` rend les règles qui valent pour A après l'héritage (D81), dans
l'ordre de lecture. Mêmes opérations → même fichier `.rkyv` octet pour octet (deux constructions), et la copie déterministe de l'étape 9
(`export_snapshot` / `import_snapshot`) rend une base qui vérifie les mêmes règles. La copie recrée ses ids (étape 9) ; la copie de la
copie est la copie, octet pour octet (T11.28) — corrigé en chemin : l'import redénotait les 38 réservés déjà nommés par `new`, et
leur compte doublait à chaque copie.

**Mesuré** (T11.25 à T11.29, `tests/regles.rs`, 28 octobre 2026) : `schéma:recette` a 17 règles-nœuds (3 `contient`, 4 `accepte`, 1
`vers`, 3 `parmi`, 5 offices… — `rules_of(étape).len() = 5`) ; deux constructions de la même base de recette (schéma, calques, 21
composés, une nuit) : fichiers `.rkyv` identiques, Snapshots identiques ; copie de la copie = la copie.

## D86 — Le coût : deux caches de lecture, jamais sauvés ; mesures avant / après `✅`

**Le coût sans cache, mesuré.** Une règle-nœud se lit par ses parties : là où D68 lisait une tranche (`fonction →vers→` : vingt
cibles d'une lecture), D79 lit vingt règles et leurs parties. `compare` (T5.21, nouveau : 2 000 espèces, 2 040 comparaisons lues, 1 000
appels) relisait six offices à chaque appel : 0,85 ms avant D84, 5,3 à 7,0 ms sans cache (×6) ; la traduction de poc/ (873 682
opérations) aurait relu les règles de la tête et de chaque rôle à chaque composé.

**La règle.**
1. **Le cache des règles résolues** (`schema::RuleCache`, dans la façade) : `resolve(entrée)` (D81) gardé par entrée ; vidé par toute
   écriture qui peut changer une résolution — une règle écrite, réactivée, retirée (`compound` ou `set_compound_count` d'un composé de
   tête `règle`), un héritage (`est→` depuis une entrée), une entrée rangée (`dans→` depuis une entrée), et tout remplacement de la base
   (la nuit, `fold_into`, `apply_layer`). Les vérifications de la base le lisent ; une version et l'archive résolvent sans cache.
2. **Le cache de lecture de la base** (`memory::ReadCache`) : la table des offices et des rôles fermés (`schema::OfficeTable`), dans
   une case sans verrou (`OnceLock`, une lecture atomique), et les joueurs de chaque office. `memory/` ne sait pas ce qu'ils valent ; il
   les vide à toute écriture de l'arête de tête d'une règle (famille structure, rôle `kind`, cible `layout.rule` : trois comparaisons
   d'entiers par écriture). `Read::office_table` et `Read::offices_of` : la base sert le cache, une version et l'archive calculent.
3. **Aucun des deux n'est sauvé** (`#[rkyv(with = Skip)]`) ni copié par `clone_all` : les octets du fichier n'en dépendent pas (T11.28).
4. Une base sans règle `parmi` (T1.18 : 2 M liens) ne vérifie aucune valeur fermée : `OfficeTable::closed_roles` est vide, une lecture
   atomique par écriture.

**Mesures avant / après** (28 octobre 2026, 0 h, release, ce serveur, charge 2 à 7). Le binaire d'avant = le commit 3197681 (69
réservés, règles en arêtes), dans un arbre de travail séparé ; trois passes en alternance, médianes. T5.21 existe dans les deux (le
même code, la prose par `vocabulary_id`).

| Mesure | Avant (3197681) | Après | Écart |
|---|---|---|---|
| T8.19 la nuit sur 100 000 événements | 2,105 s | 2,041 s | −3 % |
| T5.21 `compare` × 1 000 (offices) | 0,870 ms | 0,842 ms | −3 % |
| T5.21 `fill` × 200 (négation, hyperonyme) | 48,1 ms | 48,9 ms | +2 % |
| T5.7 un pas (`step`) | 32,5 µs | 25,3 µs | bruit |
| T8.7 lecture simple / pli à 3 étages | 1,87 / 3,95 ms | 1,92 / 4,01 ms | bruit |
| T8.23 ouverture de l'archive / 2 000 nœuds lus | 20,6 µs / 5,27 ms | 22,2 µs / 5,35 ms | bruit |
| T1.21 écriture / relecture (122,4 Mo dans les deux) | 263 / 482 ms | 261 / 453 ms | bruit |
| moteur seul, par ids : 2 M `accumulate` | 505 ms | 536 ms | +6 % |
| moteur seul, par ids : 100 000 `event` (base de prose) | 164 ms | 171 ms | +4 % |
| T1.18 ingestion 100 000 notions, 2 M liens (aides par chaînes) | 1,415 s | 1,504 s | +6 % |
| T10.9 ingestion 400 000 liens, PMI vivant / 1 000 lectures | 189 ms / 294 µs | 203 ms / 309 µs | +7 % / +5 % |
| T2.19 ingestion de 100 000 événements (aides par chaînes) | 174 ms | 200 ms | +15 % |
| T2.19 `matching` / `occurrences` | 232 µs / 0,71 µs | 231 µs / 0,62 µs | bruit |

**Lecture.** La nuit et la comparaison, qui lisent désormais les offices du schéma, sont dans la cible (≤ +10 %) grâce au cache de
lecture : sans lui, `compare` coûtait six fois plus. L'écriture par ids coûte +4 à +6 % (la vérification des valeurs fermées : une
lecture atomique, puis, dans une base de prose, le rôle général et `est→ calque`). T2.19 dépasse : ses aides de test (par chaînes)
demandent pour chaque partie si le rôle a des valeurs fermées (`takes_closed_values`), là où elles lisaient une liste figée de six
rôles ; le moteur seul, lui, est à +4 %. **Le traducteur de Cortex** (873 682 opérations, 1 550 règles-nœuds) : 4,7 s avant, 3,8 à 4,0 s
après (le cache des règles résolues) ; la comparaison de portée (113 175 résolutions) 0,84 → 0,80 s.

# 14. Le rendu par les règles et les écritures de structure dans une version (28 octobre 2026) — D87 à D91

> Décidé par l'utilisateur le 28 octobre 2026 (`Cortex/docs/PLAN-AGENT.md` §8.4, point 2) : **monde B** — le modèle de Cortex voit
> les nœuds (id, type, parties, nom) et écrit des **opérations** dans une version (remplacer, créer, retirer, renommer) ; **takalaya
> rend le texte**. Jusqu'ici takalaya ne savait recopier que du texte existant : un nœud neuf sans texte rendait `NoText` (D70).
> Exigences de l'utilisateur, permanentes : extensible sans Rust (les règles d'écriture d'un langage sont des données de son schéma),
> déterministe (mêmes opérations → mêmes octets), granulaire (chaque règle a son id, se lit, se modifie, se retire). Les décisions
> ci-dessous sont la réalisation de cette décision par l'assistant ; leur état est noté à chacune. Le plan, côté Cortex :
> `Cortex/docs/PLAN-AGENT.md` §11.

## D87 — La sorte de règle `rendu` (réservé 39) : un gabarit par type, en donnée `✅` (réalisation de §8.4 point 2)

**Le défaut, sur un cas réel.** Dans une version posée sur `poc/ingestion/dates.py`, Cortex crée le paramètre `strict: bool = False`
d'`est_date` : un composé `paramètre{nom: «strict», annotation: «bool», défaut: «False»}` neuf. Il n'a ni nom, ni étendue, ni texte
donné par `version_set_text` : `render_source` le refuse (`NoText`, D70). takalaya ne sait pas comment s'écrit un paramètre.

**La règle.**
1. Une dixième sorte de règle, **`rendu`**, réservée (id 39, à la suite des 38 de D84 ; le premier mot d'une base neuve reçoit 40) :
   `règle{sorte: rendu, pour: «gabarit», dans: T}`, rangée dans le calque du type T qu'elle écrit (D79). `pour` vise une notion de
   la langue des textes dont le nom est le **gabarit** : un texte court qui dit comment écrire un nœud de type T à partir de ses parties
   (D88). Pas de `cible`, pas de bornes.
2. **Un gabarit par type** : la clé de la règle est (`rendu`, rien) — la valeur ne compte pas dans la clé (D81) ; le plus proche
   ancêtre qui en a une gagne (un sous-type sans gabarit s'écrit comme son parent). Un second gabarit actif dans le même calque est
   refusé (`SchemaError::TemplateTaken { calque, rule }`) : on retire l'ancien (`retire_rule`) puis on écrit le neuf — pas de
   remplacement caché.
3. **Vérifié à l'écriture** (D82) : le gabarit se lit (sa syntaxe, D88), et chaque rôle et chaque type qu'il nomme existe dans le
   schéma du type (le calque du type, ses ancêtres de rangement, puis le schéma) ; sinon `SchemaError::BadTemplate { rule_anchor,
   message }`, sans rien écrire.
4. **Lu par la résolution** : `Resolved` gagne `template : Option<NodeId>` (la notion du gabarit) ; la base le sert par le cache des
   règles résolues (D86), une version le résout sans cache.

**Pourquoi une sorte de règle, et pas autre chose.** (a) Une valeur propre du type (`declare_value`, D80) n'a pas de rôle qui dise à
quoi elle sert : le moteur devrait la chercher par son nom. (b) Un office (D83) désigne un rôle qui joue une fonction du moteur ; un
gabarit n'est pas un rôle. (c) Un gabarit fait de nœuds (un composé par morceau) serait plus granulaire, mais un type Python a 3 à
20 morceaux : 73 types en feraient environ 700 nœuds pour un gain nul (on modifie un gabarit en entier). La règle-nœud D79 a déjà
tout le reste : un id, un compte, la lecture à travers une version, l'héritage, la copie déterministe. Le réservé suit D62 / D84 : le
moteur lit cette sorte par son id.

**Exemple.** `schéma:python`, type `renvoi` : `règle{sorte: rendu, pour: «\nreturn[ {valeur}]», dans: renvoi}` ; `resolve(renvoi)
.template` rend la notion du gabarit.

## D88 — Le langage des gabarits `✅` (réalisation) · ses choix d'écriture de Python `🔸` (proposés : calqués sur `ast.unparse`)

Un gabarit est un texte, lu morceau par morceau. Il ne contient rien de propre à un langage : les mots-clés, les séparateurs, les
priorités sont dans le texte du gabarit, écrit par le schéma (pour Python, `Cortex/poc/code_python/schema.py`).

**Les morceaux.**
- **Texte** : recopié. Échappements : `\{ \} \[ \] \\ \% \|` ; **`\n`** = un saut de ligne suivi de l'indentation courante ;
  **`\N`** = un saut de ligne seul (la ligne vide avant un `def`).
- **`{R}`** : la partie de rôle R (son rendu). **`{R1|R2}`** : la première présente. Si R a des rangs, `{R}` est son premier élément.
  Une partie qui vise une notion sans gabarit (un mot, un nombre) s'écrit par son nom : `{attribut:nom}` écrit « base ».
- **`{R*SEP}`** : la liste R (la partie R, puis R#1, R#2… par rang croissant), éléments séparés par SEP (texte). **`{R/IND}`** : la
  liste en bloc, l'indentation augmentée de IND pour chaque élément. **`{R%GAB}`** et **`{R%GAB%SEP}`** : chaque élément écrit par le
  sous-gabarit GAB, où `{.}` est l'élément et `{S#.}` la partie S de même rang (les clés d'un dictionnaire, les opérateurs d'une
  comparaison). **`{R×TEXTE}`** : TEXTE répété autant de fois que vaut le nombre visé (les points de `from .. import`).
- **Options d'une partie**, avant la forme de liste : **`»mode`** passe un mode à l'enfant (`elif`, `indice`) ; **`@N`** donne la
  priorité de contexte N à l'enfant ; `@#` sa propre priorité, `@#+K` la sienne plus K, `@N+` N plus le rang de l'élément.
- **`[ … ]`** : un groupe, écrit seulement si chaque partie qu'il nomme directement est présente : `[ -> {retour}]`.
- **`{?COND}…{:}…{;}`** : la condition (sinon facultatif ; `{.}` est l'élément courant d'un sous-gabarit, d'où `{;}` pour la fin). COND : `R` (présente), `!R`, `R=V`, `R≠V` (le nom de la cible), `R~T` (une
  seule cible, de type T), `#R=K` (K éléments), `»mode` (le mode reçu), `←TERME` / `→TERME` (le même terme sur l'élément précédent /
  suivant de la liste où le nœud est écrit), `R.S=V` (la partie S de la cible de R) ; `&` (et) lie plus fort que `|` (ou).
- **`{#N}`** ou **`{#R V1=N1 V2=N2 …}`** : la priorité du nœud (fixe, ou selon le nom de sa partie R). Un nœud est mis entre `(` et
  `)` quand la priorité de contexte que son parent lui donne dépasse la sienne — la règle de `ast.unparse` (`require_parens`).
  **`{@N}`** : la priorité de contexte par défaut des parties de ce gabarit (0 sinon : jamais de parenthèses).
- **`{$}`** : le nom du nœud lui-même (un dossier, un calque).

**Exemple, avec des valeurs réelles** (les gabarits de `schéma:python`, `poc/code_python/schema.py`) :
- `fonction` : `{@4}\N{décorateur%\n@{.}}\n{?attribut:asynchrone=True}async {;}def {nom}({paramètre*, })[ -> {retour}]:{corps/    }` ;
- `paramètre` : `{?attribut:sorte=étoile}*{;}{?attribut:sorte=double_étoile}**{;}{?attribut:sorte=mot_clé_seul&←attribut:sorte≠mot_clé_seul&←attribut:sorte≠étoile}*, {;}{nom}[: {annotation}][={défaut}]{?attribut:sorte=positionnel_seul&→attribut:sorte≠positionnel_seul}, /{;}` ;
- `opération_binaire` : `{#attribut:opérateur +=13 -=13 *=14 …}{gauche@#} {attribut:opérateur} {droite@#+1}` (`**` : à droite).

**Les parties d'un calque** sont ses liens comptés (D62) moins les projections des composés qui le contiennent : une lambda en
valeur d'une affectation reçoit `lambda →valeur→ affectation` (la projection, D44) ; une tête est un type du schéma, une partie ne
l'est jamais : le rendu saute les liens vers un type (mesuré : sans ce filtre, 94 fichiers de `poc/` sur 185 changeaient de sens).
Le paramètre neuf de D87 s'écrit `strict: bool=False` : l'espace autour du `=` est celle d'`ast.unparse` (`🔸` : PEP 8 met
`strict: bool = False` quand il y a une annotation ; changer le gabarit de `paramètre` suffit, aucune ligne de Rust).

**Ce que le moteur ne fait pas** : il ne connaît ni Python ni aucun langage ; il n'échappe aucune chaîne (le texte d'un littéral est
une donnée du nœud, `attribut:texte`) ; il ne place pas les commentaires d'un nœud neuf (un commentaire est une partie qu'aucun
gabarit Python ne nomme : un nœud écrit par les règles seules les perd — compté côté Cortex).

## D89 — Le rendu d'un nœud dans une version : le texte existant d'abord, la règle pour le neuf, la réécriture minimale pour le modifié `✅`

**La règle** (`render.rs`, appelée par `render_source`) :
1. **Un nœud existant** (une étendue dans le texte de la base) garde son texte source, octet pour octet, où chaque descendant
   modifié est réécrit (l'épissure de D70).
2. **Un nœud remplacé** (`version_replace`) s'écrit par son remplaçant : le texte donné (`version_set_text`), sinon son nom, sinon son
   étendue (du code déplacé), sinon **sa règle** (D87).
3. **Un nœud neuf** s'écrit par la règle de son type ; ses parties existantes y gardent leur texte (règle 1), ses parties neuves sont
   écrites par leur propre règle. La priorité et l'indentation du contexte viennent du parent (le gabarit du parent dit la priorité
   qu'il donne à cette partie ; l'indentation est celle de la ligne où le nœud est écrit).
4. **Un nœud existant dont les parties ont changé dans la version** — un calque dont la version a ajouté ou retiré un lien de
   structure (le paramètre#2 d'`est_date`), ou un composé remplacé par un composé de même type (un argument ajouté à un appel) — est
   **réécrit au plus près** : son gabarit, lu sur la base et sur la version, donne deux suites (texte, partie, texte, partie…) ; les
   parties communes (le même nœud, ou son remplaçant, ou son parent reconstruit par D78) servent d'ancres et gardent leur texte ;
   entre deux ancres, si rien n'a changé, le texte source est recopié (blancs et commentaires compris) ; si des parties sont
   ajoutées au bord d'une ancre, le texte source est recopié et la partie neuve écrite à côté, avec le séparateur du gabarit ; sinon
   le morceau entre les deux ancres est écrit par le gabarit (sa mise en forme d'origine est perdue, là seulement).
5. `render_rules(nœud, version)` : le nœud écrit par les **seules règles**, sans aucun texte source (la mesure de ce que les règles
   savent écrire).

**Exemple** (le cas de D87). `est_date` : `def est_date(base: str) -> bool:`. La version ajoute le lien `paramètre#2 → strict`. Les
deux suites : base `def ` NOM `(` P1 `) -> ` RET `:` …, version `def ` NOM `(` P1 `, ` P2 `) -> ` RET `:` … ; entre les ancres P1 et
RET, la version a ajouté `, ` P2 au bord de P1 : le texte source `) -> ` est recopié après : `def est_date(base: str, strict:
bool=False) -> bool:` ; le reste du fichier ne bouge pas d'un octet.

## D90 — `fold_into` donne une étendue à chaque nœud écrit : l'arbre suit le texte, pour le neuf aussi `✅`

**Le défaut.** D70 donnait une étendue au seul remplaçant, et retirait celles qui tombaient dans la zone réécrite. Avec la réécriture
au plus près (D89 point 4), la zone réécrite est la fonction entière : toutes les étendues d'`est_date` auraient été retirées, et une
seconde opération sur `est_date` n'aurait plus trouvé son texte.

**La règle.** `fold_into` rend chaque fichier touché par le même code que `render_source`, en notant (a) l'endroit du texte neuf où
chaque nœud a été écrit (existant, remplaçant, neuf, à tous les étages) et (b) chaque morceau de texte source recopié tel quel. Puis :
un nœud écrit reçoit son endroit ; un nœud qui n'a pas été écrit mais tombe dans un morceau recopié est décalé avec lui (son début
et sa fin lus dans le morceau) ; un nœud remplacé perd son étendue ; tout autre nœud du fichier la perd (il a disparu du texte) ; puis
D78 (le parent reconstruit prend l'étendue de l'ancien). Le texte neuf devient le texte source du fichier.

**Exemple.** Après `fold_into` de la version de D89 : `span(P2)` = l'endroit de `strict: bool=False`, `span(nom de strict)` = celui de
`strict`, `span(est_date)` grandit de 20 octets, la ligne suivante est décalée de 20 octets ; `render_source(dates)` = le texte neuf.

## D91 — Les nœuds neufs d'une version : `version_create_calque`, `version_occurrence_in`, `version_retire` `✅`

**Le défaut.** Une version ne pouvait créer ni calque (une fonction neuve) ni occurrence distincte : deux lectures neuves de `x`
dans `f(x, x)` écrites par `version_compound_in` sont le même composé (D42) ; et aucun composé ne pouvait y être retiré sauf une
règle (`version_retire_rule`).

**La règle.**
1. `version_create_calque(v, parent, type, nom)` : un id neuf, `est→ calque`, `type→`, `dans→ parent` dans la version (la règle
   `contient` vérifiée à travers la version) ; le nom est gardé avec la version et dénoté dans la portée du parent à `fold_into`
   (la portée n'est pas versionnée, D78) ; `rewind_version` l'oublie.
2. `version_occurrence_in(v, calque, tête, parties)` : le composé avec la partie `octet` (D74) d'un nombre **négatif**, −(un id
   neuf de l'`IdSpace`) : unique pour toujours (l'`IdSpace` est sauvé), jamais égal à l'octet d'un texte (un octet est positif). Deux
   lectures neuves de `x` sont deux nœuds ; `fold_into` leur donne leurs étendues (D90).
3. `version_retire(v, composé)` (et ses deux lectures, `version_compound_count`, `version_parts` : un fait écrit dans la version n'est
   pas dans la base) : son compte posé à 0 dans la version (un fait d'exécuteur invalidé, PLAN-AGENT §11) ; ce qui le
   visait le voit retiré ; `rewind_version` le rétablit.

**Exemple.** Le `strict` lu dans `if strict:` est `version_occurrence_in(v, est_date, nom, [(attribut:nom, «strict»),
(attribut:contexte, «lecture»)])` = `nom{…, octet: −501234}` ; le paramètre `strict` en est un autre.

**Codé et mesuré (28 octobre 2026, pas 13 de l'étape 11)** : `src/render.rs` (le moteur : gabarits lus, rendu par les règles, réécriture
au plus près, endroits notés pour `fold_into`) ; `version.rs` (`render_source` et `fold_into` par le moteur, D91) ; `schema.rs` (la
sorte `rendu`, `Resolved.template`, `BadTemplate`, `TemplateTaken`) ; réservé 39 ; pont Python (`render_rules`, `render_node`,
`version_create_calque`, `version_occurrence_in`, `version_retire`). Tests : T11.30 (JSON et XML écrits par leurs seuls gabarits),
T11.31 (priorités : `(1 + 2) * 3`, `1 + 2 * 3`, `1 + (2 + 3)` ; héritage ; refus), T11.32 (paramètre et instruction neufs dans une
version : texte exact, `rewind`, étendues après `fold_into`), T11.33 (fonction neuve nommée à `fold_into`, seconde version sur un nœud
né dans la première, remplacement réécrit au plus près) ; Python `test_rendu`. Tous les tests d'avant passent inchangés (dont T11.14,
T11.20, T11.24 : les étendues de `fold_into` lues désormais dans les morceaux recopiés, D90), sauf trois nombres de réservés (T2.1 :
39 noms ; le premier mot reçoit 40 ; la référence de T9.4, dans le dossier temporaire, supprimée).
**Sur les 186 fichiers de `poc/` et `test_takalaya.py`** (Cortex `poc/code_python/rendu_regles.py`, PLAN-AGENT §11.2) : écrits par les
seuls gabarits, **186 / 186 ont le même arbre `ast` que l'original** ; 127 / 186 ont le texte d'`ast.unparse` (littéraux de la
source) caractère pour caractère, les 59 autres ne diffèrent que dans des f-strings (deux f-strings collées écrites en une, les
expressions intérieures écrites par les règles) ; rendu des 186 fichiers : 0,63 s (1,8 µs par nœud).

**Corrigé en chemin (28 octobre 2026, le jeu des modifications de Cortex, PLAN-AGENT §11.3)** : (1) une partie existante écrite par son
texte source sous un parent écrit par sa règle recevait son texte sans le saut de ligne et l'indentation que la règle met devant (`…)assert
…` dans une fonction neuve qui reprend une instruction existante) : le rendu écrit désormais les blancs de tête de la règle devant elle ;
(2) un nœud neuf dont le texte donné (`version_set_text`) n'a pas de blancs de tête recevait aussi ceux de la règle : `prefix_of` ne prend
les blancs du texte donné que s'il en a. Sur les 100 commits de Cortex, 331 / 331 fichiers modifiés et, sur CommitPackFT Python (licences
permissives), 34 731 / 35 094 fichiers analysables se rejouent octet pour octet (Cortex `poc/code_python/jeu_operations.py`).

# 15. Le plan 1 d'optimisation (28 octobre 2026) — D92 à …

Source : `../docs/PLAN-REFLEXION.md` §4 (le plan 1 : « diviser par deux le temps de run de takalaya et du modèle ») et l'audit
`../docs/recherche/audit-optimisation.md`. Chaque décision est mesurée en alternance contre `aff246e` (le binaire d'avant, compilé dans un
second arbre avec les mêmes tests) sur la **base à moyeux** de `code/tests/moyeux.rs` (MOY.1 à MOY.4, la marche à suivre et les chiffres :
`roadmap/12-optimisation.md`). Le rapport complet : `../docs/rapports-agents/2026-10-28-plan1-optimisation-takalaya.md`.

## D92 — Les tables sont gelées à la sauvegarde : sur le disque, une table est un tableau trié `✅` · codé (28 octobre 2026)

**Le défaut.** En mémoire, une table de plus de 8 arêtes est un arbre B (`Adj::Large`). Archivé par rkyv 0.8, cet arbre ne sait pas lire une
plage : une tranche d'une grande table se lisait dans l'archive en parcourant toute la table. La tranche `origine` de `direct` (1 arête
rangée derrière 152 727) : 1,0 à 2,4 ms en archive, 0,14 à 0,43 µs sur la base chargée.

**La règle.** Les champs `out` et `in` d'un nœud s'archivent par `#[rkyv(with = Frozen)]` (`memory/adj.rs`) : une table s'écrit toujours
comme le tableau trié de ses entrées, `Small` ou `Large` en mémoire, par le même chemin (`ArchivedVec::serialize_from_iter`) ; elle se
relit en `Small`. `ArchivedAdj<V>` est désormais `ArchivedVec<(ArchivedKey, V::Archived)>` ; `memory/archived.rs` lit une tranche par deux
`partition_point`. Une grande table chargée reste un `Small` jusqu'à la première clé nouvelle, qui la repromeut en arbre B (`Adj::entry`).
Les octets du fichier ne dépendent plus que du contenu des tables, pas de leur histoire (une table promue puis vidée était un arbre B).

**Mesuré** (base à moyeux, 600 000 événements, alternance A B A B, charge 72 à 95) : la tranche `origine` en archive 1,0 à 2,4 ms → 0,11 à
0,15 µs ; la tranche `agent` de `direct` (44 903) 0,81 à 2,0 ms → 0,043 à 0,062 ms ; fichier 239,1 → 204,9 Mo (−14 %) ; `load` 0,94 à
2,1 s → 0,45 à 0,63 s ; mémoire après `load` +320 → +259 Mo. Empreinte des lectures MOY.4 (3 003 nœuds, base chargée et archive) égale
avant et après ; MOY.2 : deux constructions et un rechargement resauvé donnent trois fichiers identiques.

**Format.** Le format des tables change : un `.rkyv` V3 écrit avant D92 ne se relit plus (aucun n'est en service : la bascule de Cortex
n'est pas faite).

## D93 — La nuit ne garde que ce qu'elle écrit : les k meilleurs, les scores au seuil `✅` · codé (28 octobre 2026)

**Le défaut.** `alias` gardait la liste entière des candidats de chaque notion riche ; `similaires` coupait la liste à 50 par
`into_iter().take(50).collect()`, que Rust collecte SUR PLACE : chaque ligne gardait la capacité de la liste entière (jusqu'à 191 645
candidats). Chaque visite (source, candidat) relisait le poids du candidat dans sa table sortante. Mesuré à 200 000 événements :
`compute_aliases` pic 1,96 Go, `similaires` pic 7,4 Go ; à 600 000 événements, la nuit dépasse 36 Go (tuée par la garde).

**La règle.** `night::InboundWeights` : les poids entrants de la famille comptée, à plat, calculés une fois par passe. `similarity_ranked`
fait le calcul de `similarity` dans le même ordre d'opérations flottantes, accumule dans un tableau indexé par id (un par fil de `rayon`,
rendu en fin de passe), et ne garde que `Keep::Top(k)` (sélection puis tri, l'ordre « score décroissant puis id » est total) ou
`Keep::AtLeast(seuil)`. `alias` garde les scores ≥ seuil (un score sous le seuil ne décide rien, à l'aller comme au retour) ;
`similaires` les 50 premiers. `similarity` reste, comme forme de référence. Ce que la nuit écrit ne change pas.

**Le piège mesuré.** Un tableau de scores alloué par tâche `rayon` (1,1 Mo, donc `mmap`) fait ses défauts de page en même temps que les 79
autres fils : 8,0 s pour 1,08 × 10⁹ visites, contre 0,46 s avec les tampons réutilisés par fil.

**Mesuré** (200 000 événements, alternance) : `compute_aliases` 2,4 à 2,9 s → 0,29 s, pic 1,96 → 0,24 Go ; `similaires` 7,3 à 9,0 s →
2,4 s, pic 7,4 → 0,56 Go ; `night()` 15,0 à 17,4 s → 7,9 s, pic 7,6 → 0,84 Go. À 600 000 : 44 s, pic 2,38 Go. T8.24 : `Top(k)` = les k
premiers de `similarity` et `AtLeast(s)` = ses éléments ≥ s, au bit près, sur toutes les notions d'une base à moyeux, sur les PMI et les
comptes ; `alias` = l'ancien calcul. MOY.3 : l'empreinte de toutes les arêtes et des motifs après la nuit est la même avant et après.

## D94 — La nuit verse ses calques dérivés dans sa base, sans copie ; un calque vide n'est pas versé `✅` · codé (28 octobre 2026)

**Le défaut.** `apply_layer` appelait `consolidate_into_base`, qui commence par `clone_all` (une copie de toute la base), trois fois par
nuit, même pour un calque vide : 1,29 s et 0,99 s à 200 000 événements pour les calques des schémas et des exceptions, vides.

**La règle.** `layer::consolidate_in_place(&mut base, calques)` : les trois étapes de la consolidation écrites dans la base ;
`consolidate_into_base` = `clone_all` puis `consolidate_in_place` (`clone_all` est une copie fidèle : le contenu est le même). La nuit
(`apply_layer`) consolide en place et saute un calque vide. **Mesuré** : la nuit à 200 000 événements, 12,3 → 7,9 s ; empreinte MOY.3 égale.

## D95 — Les lectures limitées : `closests_top(k)`, `sources_all_top(limite)` `✅` · codé (28 octobre 2026)

**Le défaut.** `closests` rend tous ses candidats (191 645 pour une notion riche de la base à moyeux ; 14 555 en moyenne sur la canonique),
que la façade trie, alors que les appelants de Cortex en gardent 5 (`traces.py`, `sans_modele.py`, `plongements.py`) et que `Closest(k)`
de `walk.rs` en garde `k`. `sources_all(n)[:200]` (`compose.py`, `couverture.py`) trie 81 876 sources pour en garder 200.

**La règle.** `Memory::closests_top(n, k)`, `Memory::sources_all_top(n, famille, limite)` et leurs miroirs archivés : le même calcul
(les mêmes sommes, dans le même ordre), cumulé dans un tableau indexé par id réutilisé par fil (`memory::accumulate_scores`,
`accumulate_counts` : 4 octets par nœud de la plus grande base lue par ce fil), puis `memory::top_ranked` : les premiers selon l'ordre de
présentation, qui est total (`by_score_then_id`, `by_count_then_id`) — donc exactement le début de la liste entière triée. Façades :
`Takalaya::closests_top`, `sources_all_top`, `ArchivedView` et `Archives` de même ; `Read::closests_top` (par défaut : `closests` trié,
coupé ; la base et l'archive ont la leur), employé par `Closest(k)`. Pont Python : `closests(source, k=None)`, `sources_all(cible,
limit=None)` sur `Takalaya`, `Archive` et `Archives` (sans argument, la liste entière, comme avant). `Memory::closests` garde son ordre de
sortie : un appelant de `walk.rs` (`fill`) trie par score seul, un tri stable dont le départage dépend de l'ordre d'entrée.

**Mesuré** (base à moyeux, 600 000 événements, charge 13) : `closests` d'une notion riche, triée, 22 ms → `closests_top(…, 5)` 7,0 à
8,4 ms (base et archive) ; `sources_all(direct)` 4,7 ms → `sources_all_top(direct, 200)` 0,85 à 0,91 ms. T8.25 : pour chaque nœud d'une
base à moyeu, k = 0, 1, 5, 200, 100 000, base, archive et vue : égalité avec le début de la liste entière ; test Python de même.

## D96 — Le pli lit une plage, par fusion de deux suites triées `✅` · codé (28 octobre 2026)

**Le défaut.** `Fold::merged_out` et `merged_in` réunissaient TOUTES les clés de la table du nœud (base et calques) dans une table de
hachage, les triaient, puis pliaient chaque clé par `fold_out` (une recherche dans chaque calque et dans la base) ; `head`, `parts`,
`occurrences`, `links_typed`, `matching`, `sources_of_family` à travers une vue (une version de la V3 aussi : elle lit par `Fold`)
matérialisaient toute la table pour en filtrer une tranche. Mesuré (base à moyeux, un calque d'une seule arête ailleurs) : la tranche
`origine` de `direct` (1 arête) à travers la vue 41 à 43 ms ; `occurrences(direct, kind)` 43 ms ; la table entrante de `direct` 41 à 45 ms
contre 0,7 ms sur la base.

**La règle.** `merged_out_range(nœud, bas, haut)` et `merged_in_range` lisent une plage (famille, rôle) : la plage de la table de la base,
déjà triée, fusionnée avec les clés que les calques ont dans cette plage (triées, sans doublon, en général une poignée). Une clé qu'un
calque touche est pliée par `fold_out` ; une autre prend la valeur de la base — c'est son pli exact, aucun calque ne l'ayant. Côté entrant,
cette valeur est le compte du miroir de la base : un calque écrit toujours ses deux côtés (`link`, `set`), donc une clé absente des tables
entrantes des calques est absente de leurs tables sortantes, et la base garde ses deux côtés égaux ; vérifié en debug sur chaque clé
(`debug_assert_eq!` contre `fold_out` : toute la suite de tests passe dessus). `merged_out` / `merged_in` = la plage entière ; chaque lecture
du trait `Read` sur `Fold` ne lit que sa tranche ou sa famille (`head` : la tranche `kind` seule). L'ordre rendu est celui des clés, comme
avant ; la règle de conservation (compte positif, ou famille des structures) aussi.

**Mesuré** (base à moyeux, 600 000 événements, alternance A B A B, charge 8 à 12) : à travers la vue, tranche `origine` 41 à 43 ms → 0,15 µs ;
`occurrences(direct, kind)` 43 à 44 ms → 0,30 à 0,32 ms ; table entrante de `direct` 44 ms → 0,87 à 0,93 ms ; `merged_out` d'une notion
riche 108 à 113 µs → 5,3 à 5,8 µs ; `head` d'un événement 250 → 100 à 109 ns ; `links_typed(united states)` 150 à 155 µs → 8,7 à 9,5 µs.
T8.7 inchangé (2,1 ms, pli à 3 étages 4,2 ms). T8.26 : pour chaque nœud d'une pile de trois calques (ajouts, masques à 0, remplacements,
composé né dans un calque, arête dérivée) sur une base à moyeu, `merged_out` et `merged_in` égalent l'ancien pli recopié dans le test, et
`head`, `parts`, `occurrences`, `links_typed`, `derived`, `sources_of_family`, `closests` égalent l'ancien calcul (la table entière pliée,
puis filtrée).

## D97 — Les profils de compilation : `release` rapide, `dist` pour le module installé `✅` · codé (28 octobre 2026)

**Mesuré** (deux passages en alternance de trois configurations, tous les tests de performance et MOY.1, charge 9 à 15) : `release` par
défaut, `lto = "fat"` + `codegen-units = 1`, et les mêmes + `-C target-cpu=native`. Les écarts entre configurations sont du même ordre que
les écarts entre deux passages d'une même configuration (exemple : T1.18 2,08 puis 1,52 s par défaut ; 3,22 puis 1,76 s en LTO ; 2,47 puis
1,79 s en natif ; MOY.1 `load` 0,55 / 0,51 s, 0,50 / 0,52 s, 0,45 / 0,52 s) : le gain de 3 à 8 % du premier audit n'est pas visible sur la
machine partagée. Le second audit (`../docs/rapports-agents/2026-10-28-plan1-audit-optimisation-2.md` §1.9) mesure le coût : la LTO fait
passer la recompilation du module de 14,3 à 45 s.

**La règle.** `[profile.release]` inchangé (rapide à recompiler). `[profile.dist]` : hérite de `release`, `lto = "fat"`,
`codegen-units = 1` — le module installé avant une longue course : `cargo build --profile dist --features python` (sortie
`target/dist/libtakalaya.so`, 1 min 01 s ici). Pas de `panic = "abort"` (une panique Rust tuerait le processus Python au lieu de lever
une exception). Pas de `target-cpu=native` (aucun gain mesurable ; un binaire lié à ce processeur).

## D98 — `save` écrit dans le fichier ; `load` lit sans copie `✅` · codé (28 octobre 2026)

**Le défaut.** `save` construisait tout le fichier en mémoire (`to_bytes`, un tampon qui grandit par doublement) avant de l'écrire ; `load`
lisait le fichier dans un `Vec`, puis le recopiait dans un tampon aligné.

**La règle.** `save` : `rkyv::api::high::to_bytes_in` dans un `IoWriter` sur un `BufWriter` de 1 Mio : rkyv écrit chaque objet avant ceux
qui le désignent, le flux se fait d'un passage, avec les mêmes positions depuis 0 — donc les mêmes octets. `load` : le fichier lu
directement dans un `AlignedVec` de sa taille (`extend_from_reader`), puis `from_bytes` (la validation est gardée).

**Mesuré** (base à moyeux, 600 000 événements, fichier 204,9 Mo, alternance A B A B, charge 22 à 28) : pic de mémoire de `save` +231 à
+232 Mo → +24 à +25 Mo ; `save` 0,52 à 0,57 s → 0,54 à 0,55 s ; pic de `load` +665 à +666 Mo → +462 à +463 Mo ; `load` 0,49 s → 0,42 s.
**Octets identiques** : la base à moyeux de 100 000 événements après la nuit, sauvée par l'ancien et par le nouveau `save` : `cmp` égal
(103 789 152 octets). `export_snapshot` (la copie déterministe, étape 9) passe encore par `to_bytes` : à faire de même si une copie de
Wikipédia est un jour demandée.

## D99 — Le pont Python relâche le GIL pendant les appels longs `✅` · codé (28 octobre 2026)

**La règle.** `load`, `save`, `night`, `sleep`, `compute_aliases`, `export_snapshot`, `import_snapshot` s'exécutent sous `py.detach` (le
nom de `allow_threads` dans PyO3 0.29) : les autres fils Python tournent pendant le calcul. Le prêt de l'objet Python reste tenu pendant
l'appel : un autre fil qui voudrait écrire dans la même base reçoit l'erreur d'emprunt de PyO3, pas une course.

**Mesuré.** Un fil Python qui compte pendant `save` puis `load` d'une base de 160 000 liens avance, rapporté à ce qu'il ferait libre :
avant D99, 4 à 19 % (il ne tourne que dans les tranches de 5 ms autour de l'appel) ; après, 72 à 104 %. `test_gil_relache` (Python)
exige plus de 35 % ; il échoue avec le module d'avant (6,7 % et 3,9 %).

## D100 — `occurrence_in` vérifie une fois `✅` · codé (28 octobre 2026)

**Le défaut** (l'audit §2.7, vérifié après D79–D91) : `occurrence_in` vérifiait le calque, le fichier et les règles, puis appelait
`compound_in`, qui revérifiait le calque et les règles sur les mêmes parties plus `octet` — un rôle du noyau que `check_compound_rules`
saute (`is_kernel`) : le même verdict, une seconde fois ; et les parties étaient recopiées deux fois. Les règles, elles, sont déjà en cache
depuis D86.

**La règle.** Une vérification ; un seul tableau de parties (`octet`, puis `dans` ajoutés) ; `compound` directement.

**Mesuré** (T11.34 : 200 000 occurrences dans un calque à schéma `schéma:python`, alternance) : 3,8 → 3,4 µs, 4,4 → 4,2 µs, 9,3 → 8,2 µs
par appel selon la charge (−5 à −12 %). Le reste du coût est le travail lui-même (le nombre de l'octet interné et déclaré, le
hash-consing, la projection). Empreinte de toutes les arêtes et des étendues égale avant et après (`a7bb5274cd9b039d`).

## D101 — Les écritures par lots au pont Python : `event_batch`, `accumulate_batch` `✅` · codé (28 octobre 2026)

**Mesuré d'abord.** L'écrivain de l'ingestion de Cortex (`vers_takalaya.py::appliquer`) fait quatre traversées du pont par événement
(`allocated`, `event`, `allocated`, `add_provenance`) et une par lien. Une ingestion réelle ne peut pas tourner sur le module V3 sans
modifier Cortex (la bascule n'est pas faite) : la mesure est faite sur un flux de même forme (400 000 événements de 2 à 4 parties, une
provenance par document de 40 ; 1 000 000 de liens), un à un comme l'écrivain de Cortex, puis par lots (un appel par document, 200 liens
par appel). Événements : 7,84 → 5,36 µs puis 5,56 → 4,83 µs (−13 à −32 %) ; liens : 0,89 → 0,61 µs (−31 %). Les deux bases sont
identiques octet pour octet.

**La règle.** `event_batch([(verbe, parties, document ou None), …])` rend, par événement, `(id ou None, neuf, message du refus ou None)` :
les mêmes écritures, dans le même ordre, que `allocated` / `event` / `allocated` / `add_provenance` un à un ; un refus n'arrête pas les
suivants. `accumulate_batch([(source, rôle, cible, compte), …])` rend, par lien, rien ou le message du refus. Rien ne change pour les
appelants actuels. Gain attendu sur la passe C entière : moins que ces chiffres (78 % du temps de l'écrivain est dans la préparation
Python, l'audit §3.2). Test Python `test_ecritures_par_lots` (mêmes rendus, mêmes octets que un à un).

## D102 — `matching` ne liste que la contrainte la plus petite `✅` · codé (28 octobre 2026)

**Le défaut.** `matching` construisait, triait et dédoublonnait la liste complète de CHAQUE contrainte avant d'intersecter : la contrainte
`kind = direct` listait les 57 842 événements du verbe et cherchait les groupes de chacun. La nuit l'appelle environ 6 000 fois
(`motifs`), Cortex à chaque requête.

**La règle.** La contrainte de départ est celle dont les tranches sont les plus courtes (la tranche (famille, rôle) de la table entrante
du nœud, plus sa tranche `kind` en famille des structures) ; seule sa liste est construite (comme avant). Chaque autre contrainte se teste
sur le candidat : l'arête (famille, rôle, nœud), ou en famille des structures une arête (famille, rôle, g) vers un groupe g de tête le nœud.
C'est l'appartenance à la liste de cette contrainte, lue par le miroir. Le résultat est l'intersection triée par id, la même quelle que soit
la contrainte de départ. `Memory::matching_by_lists` garde l'ancienne forme ; en debug, chaque `matching` lui est comparé (toute la suite de
tests). L'archive fait de même (`slice_count` : une tranche comptée par deux recherches binaires).

**Mesuré** (base à moyeux, 600 000 événements ; `matching(direct, agent: notion riche)`, 129 composés) : base chargée 2,5 → 0,27 à
0,29 ms ; archive 3,1 → 0,09 ms ; T2.19 matching 215 à 290 → 81 µs ; la nuit à 200 000 événements 7,9 → 6,6 s, empreinte MOY.3 égale.
T8.25 : base chargée = archive sur la tête et chaque partie de chaque composé, avec et sans interdit.

## D103 — Un allocateur intégré au module, au choix : `--features jemalloc` ou `mimalloc` `✅` codé · le choix par défaut `🔸` proposé

**Source.** Le second audit (`../docs/rapports-agents/2026-10-28-plan1-audit-optimisation-2.md` §1.4) : jemalloc par `LD_PRELOAD` donnait
`load` −14 %, `save` −20 %.

**La règle.** `#[global_allocator]` dans `lib.rs`, derrière une feature : `mimalloc` (crate `mimalloc` 0.1) ou `jemalloc` (crate
`tikv-jemallocator` 0.6, option `disable_initial_exec_tls` : sans elle, Python refuse de charger le module, « cannot allocate memory in
static TLS block » — vérifié). Sans feature, l'allocateur du système, comme avant. Il ne sert qu'aux allocations de Rust.

**Mesuré** (deux passages en alternance des trois versions ; puis trois passages par le module Python ; charge 10 à 25) :
- les bases sont identiques octet pour octet avec les trois allocateurs (`cmp`, base à moyeux de 200 000 événements après la nuit) ;
  empreinte MOY.3 égale ;
- tests Rust : MOY.1 construction (600 000 événements) 3,47 / 2,78 s (système) ; 2,41 / 2,24 s (mimalloc) ; 2,82 / 2,29 s (jemalloc) ;
  MOY.1 `load` 0,69 / 0,41 s ; 0,30 / 0,24 s ; 0,61 / 0,26 s ; T1.21 relecture 0,20 / 0,20 s ; 0,17 / 0,10 s ; 0,24 / 0,10 s ; la nuit et les
  autres tests dans le bruit ;
- par le module Python (base de 198 Mo) : `load` 0,263 à 0,267 s (système) → 0,197 à 0,205 s (mimalloc) et 0,202 à 0,207 s (jemalloc),
  −23 % ; `save` et les lectures de moyeu inchangés ; **mémoire après `load`** : +225 Mo (système), **+456 Mo (mimalloc** : il garde le
  tampon de lecture libéré), +237 à +239 Mo (jemalloc) ; pic de la nuit (200 000 événements) 0,84 Go, 1,28 à 1,34 Go, 1,07 à 1,15 Go.

**Proposé (décision de l'utilisateur).** Construire le module installé avec `cargo build --profile dist --features python,jemalloc` :
`load` −23 %, écriture −15 à −30 % dans les tests Rust, +6 % de mémoire après `load`, +30 % au pic de la nuit. mimalloc n'est pas
recommandé (deux fois la mémoire après `load`, et 16 processus lisent chacun leur base). Rien n'est changé par défaut.

**NUMA** (le second audit §1.3 : une lecture distante coûte +27 à +34 % sur `load`, `links_typed`, `sources_all`). Rien à faire côté
Rust : un processus qui lit une base se lance lié à un nœud (`numactl --cpunodebind=N --membind=N`) ; pour une archive ouverte par
plusieurs processus, les pages du fichier sont placées par le premier qui les lit. Une API de takalaya n'y ajouterait rien.

# 16. Le chantier du code, monde B, suite (28 octobre 2026) — D106 à D108

> Suite de la partie 14 (D87 à D91), côté Cortex `docs/PLAN-AGENT.md` §11.7 à §11.9 et le rapport
> `Cortex/docs/rapports-agents/2026-10-28-chantier-code-monde-b-suite.md`. Le moteur reste sans aucun mot de Python.

## D106 — Une condition de gabarit peut lire le voisin lui-même : `{?←~T}`, `{?←}`, `{?←!}` `✅` · codé (28 octobre 2026)

**Le besoin, sur un cas réel.** Cortex range désormais les commentaires et les lignes vides comme des éléments du bloc (le corps d'une
fonction contient `x = 1`, puis `commentaire « # fin »`, puis `ligne_vide{lignes: 2}`…). Une définition (`def g`) écrite par sa règle met
une ligne vide devant elle (le style d'`ast.unparse`) — mais pas si l'élément qui la précède est déjà une `ligne_vide` (elle aurait
deux fois ses lignes vides), ni si c'est un commentaire collé au-dessus d'elle (`# aide` / `def g`), ni si elle est le premier élément
de son bloc (`class C:` / `def m`). Les conditions de D88 lisaient une partie du voisin (`←attribut:sorte≠étoile`), pas le voisin
lui-même : impossible de demander « le voisin est-il une `ligne_vide` ? » ni « y a-t-il un voisin ? ».

**La règle.** Dans un terme de condition, un chemin vide désigne le sujet lui-même : le nœud (`~T`), ou son voisin dans la liste où il
est écrit (`←~T`, `→~T`). D'où : `{?←~ligne_vide}` (le voisin précédent est une ligne vide ; un sous-type compte, D81), `{?←}` (il y a
un voisin précédent), `{?←!}` (il n'y en a pas). Rien d'autre ne change ; un gabarit qui ne s'en sert pas s'écrit comme avant.

**Exemple** (T11.40, un schéma sans Python : `déf` = `{?←~vide|←~note|←!}{:}\N{;}\ndef {attribut:texte}`) : [`x = 1`, `def f`] →
`x = 1` / ligne vide / `def f` ; [`def f`, `x = 1`] → pas de ligne vide ; [`x = 1`, `vide{lignes: 2}`, `def f`] → deux lignes vides
(celles du nœud) ; [`x = 1`, `note « aide »`, `def f`] → collé ; [`x = 1`, `vide{lignes: 0}`, `def f`] → collé (« aucune ligne vide
ici », là où la règle en mettrait une).

**Codé** : `render.rs` (`path` accepte le chemin vide ; `path_targets` rend le sujet). Test T11.40. Côté Cortex, les gabarits de
`fonction` et `classe` de `schéma:python` s'en servent (`poc/code_python/schema.py`, `STYLES`).

## D107 — Un nœud fait de blancs garde son texte ; un nœud écrit seul perd un seul saut de tête ; `version_set` est un compte exact `✅` · codé (28 octobre 2026)

**Le défaut, sur un cas réel.** Cortex range les lignes vides d'un bloc en nœuds `ligne_vide{lignes: 2}` (Cortex PLAN-AGENT §11.7). Avec
une étendue vide (le texte des sauts de ligne laissé entre les nœuds voisins), une ligne vide rangée ailleurs par une version laissait
ses sauts de ligne à l'ancienne place et en écrivait d'autres à la nouvelle : sur le commit `dcff5a6` de Cortex (une fonction
`_triplet_champs` insérée entre deux fonctions), quatre lignes vides au lieu de deux. Trois autres défauts sont venus avec :
(1) `render_rules` d'un fichier retirait TOUS les sauts de ligne de tête (`trim_start_matches('\n')`) : un fichier qui commence par
une ligne vide n'était plus le même (799 des 38 148 fichiers d'après de CommitPackFT commencent par une ligne vide, 879 des fichiers d'avant) ; (2) dans la réécriture au plus
près (D89), le morceau de gabarit qui précède une ancre porte les blancs que la règle de l'ancre met devant elle ; l'ancre faite de
blancs les écrivait une seconde fois ; (3) `version_accumulate(v, f, corps#3, w, 1)` puis `version_set(v, f, corps#3, w, 0)` dans la
même étape laissait le lien (le pli lit « remplacement + ajouts de la même étape ») : un modèle qui lie puis délie dans la même étape
voyait encore le nœud.

**La règle.**
1. **Un nœud dont le texte source commence par un blanc** (un nœud fait de blancs : des lignes vides) porte ses blancs : on ne met pas
   devant lui les blancs que sa règle écrirait (`emit`, `source_starts_blank`) ; dans la réécriture au plus près, le texte de gabarit
   qui précède une telle ancre perd ces blancs (`without_trailing`) ; `fold_into` lui donne pour étendue tout son texte (`record` ne
   coupe pas les blancs d'un texte qui n'est fait que de blancs ; un rendu de blancs ajouté sans ses blancs prend l'endroit du texte qui
   le précède, `append_trimmed`).
2. **`render_alone` retire UN saut de ligne de tête** : celui que la règle d'une instruction met devant elle (`\nreturn …`) ; les lignes
   vides d'un nœud `ligne_vide` en tête d'un fichier restent.
3. **`version_set` est un compte exact** : l'ajout que l'étape ouverte portait déjà sur l'arête est ramené à 0 (comme `version_put`, D78).

**Exemple** (T11.41) : `x = 1` / ligne vide / `y = 2`, les lignes vides `vide{lignes: 2}` d'étendue `\n\n` (octets 5 à 7) ; une version
insère `z = 3` après elles → `x = 1` / ligne vide / `z = 3` / `y = 2` ; consolidée, l'étendue des lignes vides est encore `\n\n` ; une
seconde version les range après `z` → `x = 1` / `z = 3` / ligne vide / `y = 2` ; lier `w` en corps#4 puis le délier dans la même étape :
le texte ne change pas.

**Codé** : `render.rs` (`source_starts_blank`, `without_trailing`, `record`, `append_trimmed`, `render_alone`), `version.rs`
(`version_link`). Tests T11.40 (le saut de tête) et T11.41 ; T11.32 suit le gabarit de `fonction` de Cortex (`{?←}\N{;}` : une ligne
vide seulement après un voisin). 175 tests, clippy 0 avec et sans `--features python`, Python 13/13.

## D108 — Les noms d'une version : une variable neuve dénotée, un calque déplacé, la résolution à travers la version `✅` · codé (28 octobre 2026)

**Le défaut, sur deux cas réels.** (1) En monde B, le modèle écrit `total = 1` en tête de `f` dans une version : la `variable` `total`
n'est dénotée nulle part (la portée n'est pas versionnée, D78 ; seuls les calques créés dans une version reçoivent leur nom à
`fold_into`, D91) ; `resolve_name("total", f)` rend encore le `total` du fichier, et la lecture `return total` de `f` le vise.
(2) Une méthode sortie de sa classe (le jeu de modifications de Cortex l'apparie à l'ancienne, à la GumTree) : ses liens de structure
changent (`délier C corps#1`, `lier fichier corps#3`), pas son `dans→` : `calque_parent(m)` reste la classe, et son nom y reste dénoté.

**La règle.**
1. Une version porte, étape par étape (gelées puis ouverte), des **changements de noms** : (portée, nom, nœud, écrit ou retiré) ;
   `commit_version` les gèle, `rewind_version` oublie ceux de l'étape ouverte, `fold_into` les écrit dans la portée (`denote_scoped`, ou
   `undenote_scoped` : un nom retiré de la portée d'un calque).
2. `version_denote_in_calque(v, calque, nom, nœud)` : un nom neuf dans la portée d'un calque, vu par la version. Refus : `ScopeTaken` si le
   nom y désigne déjà un autre nœud (dans la base ou la version), `NotACalque`, `OutsideVersion`.
3. `version_move_calque(v, calque, parent, nom)` : `dans→ ancien` posé à 0, `dans→ parent` ajouté (famille nature) ; le nom du calque
   retiré de l'ancien parent et écrit dans le nouveau (sous `nom` s'il est donné : une compréhension `<genexpr>` près d'une autre).
   Refus : la règle `contient` du parent, un parent qui est le calque ou l'un de ses descendants (`Reflexive`), un nom pris. À
   `fold_into`, l'arête `dans→ ancien` (à 0) est effacée : l'ancien parent ne liste plus le calque parmi ses membres.
4. `version_resolve_name(v, nom, depuis)` : la recherche de portée de la base (`resolve_scoped`, avec ses règles `invisible_depuis` et
   `puis`) sur le lecteur de la version, chaque portée lue avec les noms des calques créés dans la version (D91) puis ses changements de
   noms.

**Exemple** (T11.42) : la version dénote `total` dans `f` : `version_resolve_name(v, "total", f)` rend la variable, `resolve_name` non ;
un second `total` dans `f` est refusé ; la méthode `normaliser` déplacée de `C` au fichier : `version_resolve_name(v, "normaliser", C)`
la trouve dans le fichier ; `rewind_version` oublie le déplacement, pas la variable (une étape gelée) ; après `fold_into` :
`calque_parent(normaliser) = m.py`, `C` ne la liste plus.

**Codé** : `version.rs` (`NameChange`, `version_names`, `version_scope_candidates`, `version_resolve_name`, `version_denote_in_calque`,
`version_move_calque`, `fold_into`), `symbols.rs` (`undenote_scoped`), pont Python. Côté Cortex : `poc/code_python/portee_neuve.py` (les
liaisons et les renvois des nœuds neufs), l'opération `déplacer` du jeu (`differences.py`).

# 17. Les APIs de l'environnement de réflexion récursive (28 octobre 2026) — D109 à …

Source : `../docs/PLAN-REFLEXION.md` §10.10 (les APIs que l'environnement du plan 3 contournait : `poc/reflexion/`) et le rapport
`../docs/rapports-agents/2026-10-28-takalaya-apis-reflexion.md`. Le cas qui sert d'exemple partout : la tâche « ajouter à `double` un
paramètre `strict` et passer `strict=False` à chacun de ses appelants » ; `quadruple` contient `return double(double(x))` ; chaque appel
est une sous-tâche. Deux versions par tâche : la version du code (posée sur le projet, reçoit les opérations, un essai = son étape
ouverte) et la version de la tâche (posée sur `réflexion:tâches`, reçoit les faits : but, retours, résultats). Tests : T11.50 et suivants
(`tests/reflexion.rs`), Python `test_reflexion`.

## D109 — Un nœud se lit à travers une version comme sur la base `✅` · codé (28 octobre 2026)

**Le défaut, sur le cas.** La racine lie `double →paramètre#2→ p` dans la version du code. `links_typed(double)` (la base) ne montre pas
ce lien, et aucune lecture de version ne rendait les liens comptés d'un nœud : l'environnement gardait lui-même, étape par étape, chaque
lien qu'il avait ajouté ou retiré, pour que la vue de `double` montre `paramètre#2`. De même, `calque_type(p)` rendait rien et
`calque_path(p)` rendait `[p]` : l'environnement gardait le type et le calque de chaque nœud neuf.

**La règle.** Chaque lecture de la base dont l'environnement a besoin a sa jumelle `version_*`, qui lit le pli de la version (`Fold`,
D69) : `version_links_typed` (trié comme `links_typed` : compte décroissant, puis rôle et cible ; un lien à 0 n'est pas rendu),
`version_links_in_family`, `version_sources_in_family`, `version_head`, `version_is_compound`, `version_exists`, `version_calque_parent`,
`version_calque_path`, `version_calque_type`, `version_is_calque`, et `version_name` (le nom donné à `version_create_calque` : la base ne
le connaît qu'après `fold_into`, D91). Elles s'ajoutent à celles qui existaient (`version_parts`, `version_compound_count`,
`version_matching`, `version_calque_members`, `version_weight`, `version_span`).

**Exemple** (T11.50). La version crée la fonction `triple` dans `b.py`, la lie en `corps#3`, délie `double` de `corps#1` :
`version_links_typed(v, b.py)` contient `(corps#3, triple, 1)` et plus `(corps#1, double, 1)` ; `version_calque_type(v, triple) =
fonction`, `version_calque_path(v, triple) = [triple, b.py]`, `version_name(v, triple) = « triple »` ; la base : `calque_type(triple)` rien,
`calque_path(triple) = [triple]`, `name(triple)` rien.

## D110 — Le parent de structure : `structure_parent(n)` → (parent, rôle) `✅` · codé (28 octobre 2026)

**Le défaut.** Une opération de commit vise une partie profonde (une partie de la 30ᵉ instruction d'une fonction) ; le pilote y descend
depuis un nœud visible, et le solveur y remonte d'abord. takalaya ne disait pas « le nœud qui contient celui-ci » : l'environnement
construisait un index fichier par fichier (≈ 20 s pour `poc/`), faux pour un nœud neuf.

**La règle.** `structure_parent(n)` (la base) et `version_structure_parent(v, n)` (le pli de la version, les étendues lues par
`version_span`) rendent le parent de `n` dans l'arbre du texte et le rôle par lequel il le contient, ou rien :
1. une notion nue (ni composé ni calque : un mot, un nombre) est une valeur, pas un nœud de l'arbre : rien ;
2. les candidats sont lus dans la table entrante de `n` : (a) chaque composé vivant (compte > 0) qui a `n` en partie par un rôle autre que
   la tête, l'ancrage `dans` et l'`octet` ; (b) chaque calque qui vise `n` par un lien compté (compte > 0) ET qui est le calque où `n` est
   rangé (`calque_parent`) : un `corps#k`, un `paramètre#k`. Un renvoi (`référence`, `appelle`) part d'une occurrence, pas du calque de sa
   cible : il n'est pas retenu, sans que takalaya connaisse ces noms (D56) ;
3. un seul candidat : c'est le parent ; plusieurs : ceux dont l'étendue (même fichier) englobe celle de `n`, le plus intérieur (début le
   plus grand, puis fin la plus petite, puis id) ; sans étendue ou sans candidat qui l'englobe : rien (un composé partagé n'a pas de parent
   unique).

Dans une version, un composé retiré (compte 0 : l'ancien appel remplacé, D78) n'est le parent de rien ; le parent reconstruit l'est.

**Exemple** (T11.51), `return double(double(x))` : l'appel intérieur → (appel extérieur, `argument#1`) ; le nom `double` de l'appel
intérieur → (appel intérieur, `fonction`) ; l'appel extérieur → (`return`, `valeur`) ; le `return` → (`quadruple`, `corps#1`) ; le
paramètre `x`, que la lecture de `x` vise par `référence` → (`quadruple`, `paramètre#1`) ; `quadruple` → (`b.py`, `corps#2`) ; `b.py` et
le mot `x` → rien. L'appel intérieur remplacé dans la version par `double(y)` : l'appel neuf → (appel extérieur reconstruit,
`argument#1`) ; la lecture neuve `y` → (appel neuf, `argument#1`) ; l'ancien appel → rien.

## D111 — Revenir à une étape gardée : `rewind_to(v, étape)` `✅` · codé (28 octobre 2026)

**Le défaut.** `rewind_version` ne jette que l'étape ouverte. Une sous-tâche qui garde deux essais puis échoue ne pouvait pas défaire
ce qu'elle avait gardé : l'environnement imposait une discipline (`ouvrir_sous_tâche` et `rendre` exigent un essai vide) et ne
rembobinait que l'essai en cours.

**La règle.** `version_step_count(v)` rend le nombre d'étapes gardées (les calques gelés ; un `commit_version` d'un ouvert vide n'en
ajoute pas). `rewind_to(v, k)` tronque chaque liste des gelés à `k` (calques, remplacements, textes, parents reconstruits, nœuds touchés,
calques créés, noms) et jette l'ouvert ; `rewind_to(v, version_step_count(v))` est `rewind_version(v)`. Refus : `k` au-delà des étapes
gardées (`NoStep { version, step, steps }`). L'usage : `k = version_step_count(v)` à l'ouverture d'une sous-tâche, `rewind_to(v, k)` à
son échec.

**Exemple** (T11.52). Étape 1 : l'appel intérieur devient `double(y)` ; étape 2 : `double(z)` ; étape 3 : la fonction `triple` ; une
écriture ouverte. `rewind_to(v, 1)` : `render_source` rend `return double(double(y))`, `version_resolve_name(v, "triple", b.py)` rend
rien ; `rewind_to(v, 2)` ensuite : `NoStep { step: 2, steps: 1 }`. La version versée ensuite (`fold_into`) ne nomme pas `triple`.

## D112 — Une version à ids propres : `open_version_with(calque, true)` ; le numéro d'une version jetée est redonné `✅` · codé (28 octobre 2026)

**Le défaut, sur le cas.** L'environnement joue 1 461 tâches à la suite dans un processus ; chacune ouvre deux versions et les jette.
Les nœuds neufs d'une version prenaient leurs ids au compteur de la base : la tâche jouée seule crée `$1 = #490159`, jouée après une
autre `$1 = #490406` ; la fenêtre du pilote, qui montre ces ids, change. L'environnement rechargeait donc la base avant chaque tâche
(0,3 à 0,6 s, pour 0,2 s de tâche).

**Pourquoi « rendre les ids d'une version jetée » casse un invariant.** Pendant la tâche, la base reçoit aussi des ids : chaque mot
nouveau que l'environnement interne pour un fait (« lire #97413 → ok »), chaque nombre de l'octet de naissance d'une occurrence neuve
(D91). Ces nœuds de la base restent après la version ; remettre le compteur à sa valeur d'avant la tâche donnerait leurs ids à d'autres
nœuds (deux nœuds, un id). Et l'occurrence neuve doit rester distincte « pour toujours » (D91) : son octet est −(un id jamais redonné).

**La règle.**
1. `open_version_with(calque, own_ids)` : avec `own_ids`, la version a une PLACE (la plus petite libre parmi 127) et son propre compteur,
   qui part de 2³¹ + place·2²⁴ ; ses nœuds neufs (composés, parents reconstruits D78, calques créés, octets de naissance) prennent leurs ids
   là ; la base n'en prête aucun. La base numérote sous 2³¹ (`is_version_local`). Plus de 2²⁴ nœuds dans une version : `VersionIdsExhausted` ;
   une 128ᵉ version à ids propres : `NoIdSlot`. `open_version(calque)` reste une version ordinaire (ses nœuds ont des ids de la base et les
   gardent après `fold_into`) : Cortex relit après `fold_into` des nœuds nés dans une version (`rendu_regles.py`, `vers_v3.py`, T11.32,
   T11.33) ; rien ne change pour eux.
2. Le numéro d'une version est le plus petit libre : `drop_version(1)` puis une ouverture rend 1. Un numéro et les ids d'une version
   jetée sont redonnés à la suivante : les garder après `drop_version` n'a pas de sens. Dans une version, les ids ne sont jamais redonnés
   (`rewind_version`, `rewind_to`) : un id d'une étape jetée ne désigne plus rien (`version_exists` faux), jamais un autre nœud.
3. `fold_into` d'une version à ids propres les renumérote (`renumbering_seed`, `consolidate_in_place_with`) : chaque calque créé reçoit
   un id de la base (par id de version croissant) ; chaque nombre d'octet de naissance `−2147483651` est remplacé par `−Y`, Y un id neuf
   de la base (une occurrence versée reste distincte de celle d'une autre version qui a eu la même place) ; chaque composé neuf reçoit un
   id de la base à son insertion (ou celui du composé existant qu'il rejoint) ; toutes les arêtes, les colonnes (étendues, nombres), les
   noms et les textes passent par la même table. `fold_into_ids(v)` rend (réunions, [(id de version, id de la base)]) ; `fold_into` rend
   les réunions comme avant.
4. Ce qui fait le déterminisme : les ids d'une version à ids propres ne dépendent que de ce qu'elle écrit. Les mots que Cortex interne
   dans la base pendant la tâche y restent (leurs ids dépendent de l'histoire du processus, mais aucun n'est montré : un fait se lit par
   son gabarit), et sont retrouvés au rejeu (`allocated` ne bouge plus).

**Exemple** (T11.53). La tâche « l'appel intérieur devient `double(y)`, une fonction neuve `triple` », jouée dans une façade neuve, puis
dans une autre façade après une tâche différente : mêmes ids (2³¹ + …), même numéro de version, même texte ; rejouée encore, `allocated`
ne bouge pas. Avec une version ordinaire, les ids diffèrent. Deux versions ouvertes ensemble : places 0 et 1, aucun nœud commun.
`fold_into_ids` : l'appel neuf a l'étendue « double(d) », `resolve_name("triple", b.py)` rend l'id traduit, l'octet de naissance de la
lecture neuve est un nombre négatif au-dessus de −2³¹ ; deux versions successives de même place, même occurrence neuve : deux nœuds.

**Mesuré sur l'environnement réel** (Cortex `poc/` au commit HEAD, instantané `ae2d2a56aee0`, 490 042 ids ; 60 tâches paramètre et
renommage, sans pytest ; rapport `../docs/rapports-agents/2026-10-28-takalaya-apis-reflexion.md` §2.4) : ids propres, les 60 tâches à la
suite sans rechargement : 60 / 60 trajectoires identiques (action, retour, fenêtre, éléments) à celles des tâches jouées seules ; versions
ordinaires sans rechargement : 1 / 60. Temps, les deux modes en alternance tâche par tâche : 36,9 s → 14,5 s (÷ 2,5 ; rechargement
médian 0,356 s, tâche 0,213 s avec rechargement, 0,192 s sans).

**Le coût sur la nuit** (la consolidation est commune, D94) : la table de traduction n'est lue que si elle n'est pas vide, et le rôle
n'est traduit que pour une renumérotation. En alternance avec `8176ef2` (charge de la machine 30 à 73) : T8.19, cinq passes, médianes
893 ms (branche) contre 921 ms ; MOY.3 nuit, quatre passes dont deux dans l'ordre inverse, 38,0 / 44,7 / 33,9 / 39,0 s contre 36,1 /
38,1 / 37,1 / 64,1 s (dans le bruit ; l'écart suit l'ordre de passage) ; T8.7 et T11.34 dans le bruit ; l'empreinte de la base après
MOY.3 est la même des deux côtés (`2d7cd2ee1789a6f3`).

## D113 — Pas de version posée sur une version : une seule version du code, et `rewind_to` `✅` (décidé, 28 octobre 2026)

**Le besoin réel.** La racine d'une tâche et ses sous-tâches modifient le même code, l'une après l'autre : la sous-tâche du 3ᵉ appelant
doit voir le paramètre ajouté par la racine et les appels modifiés par les deux premières ; une sous-tâche qui échoue doit défaire tout ce
qu'elle a écrit, et seulement cela.

**Les deux mondes.** (a) Une version posée sur une version : la sous-tâche ouvre une version fille, qui lit la pile de la mère ; `rendre`
verse la fille dans la mère (ses calques poussés sur la pile de la mère), l'échec la jette. (b) Une seule version, un repère :
`k = version_step_count(v)` à l'ouverture de la sous-tâche, `rewind_to(v, k)` à son échec (D111), rien à faire à `rendre`. Verser une fille
dans sa mère, c'est exactement « garder les étapes au-dessus de `k` » : (a) et (b) donnent la même pile, étape pour étape, tant que la
mère n'écrit pas pendant que la fille est ouverte — et dans la réflexion, la tâche parente attend la sous-tâche (la récursion est une
pile). (a) demanderait un pli à deux étages de piles, la vérification « hors du sous-arbre » à travers deux points d'attache, et un
versement qui recopie remplacements, textes, parents reconstruits, noms ; (b) est déjà là.

**Posée sur deux calques** (le code et la tâche) : non plus. La version de la tâche n'est jamais rembobinée (le fait « le contrôle a
échoué sur #446043 » doit survivre au retour arrière de l'essai fautif) ; une version unique posée sur toute la base perdrait ces faits à
chaque `rewind`. Deux versions restent la bonne forme.

**Ce que ça retire à l'environnement** : la discipline « essai vide pour ouvrir ou rendre une sous-tâche » (PLAN-REFLEXION §10.2) n'est
plus nécessaire : à l'ouverture, `commit_version` puis le repère.

**Exemple** (T11.56). La racine remplace l'appel intérieur (étape 1) ; la sous-tâche 1 le remplace encore (étape 2) ; la sous-tâche 2
garde deux essais (étapes 3 et 4) puis échoue : `rewind_to(v, 2)` rend le texte d'après la sous-tâche 1 ; `rewind_to(v, 1)` celui de la
racine.

## D114 — Les règles du schéma vérifiées sur un lien écrit dans une version `✅` · codé (28 octobre 2026)

**Le défaut, sur le cas.** `lier #appel corps#1 #return` et `lier #appel mot_clé#1 #fichier` rendaient `ok` dans la version du code :
seules les parties d'un composé neuf étaient vérifiées (D68, D82), pas un lien posé ensuite sur un nœud existant. L'environnement
l'interdisait par son masque (seuls les calques reçoivent `lier`).

**Ce qui sépare une partie d'un renvoi, sans que takalaya connaisse les noms de Cortex (D56).** Un rôle de STRUCTURE est la cible d'au
moins une règle `accepte` ou `ordonné` active (« `appel` accepte `mot_clé` », « `fonction` ordonne `corps` ») ; un RENVOI (`référence`,
`appelle`, `hérite`, `attribut_de`) n'est la cible d'aucune : l'analyseur de Cortex ne déclare de règle que pour les rôles de sorte
« structure ». La lecture est le miroir de la partie `cible` des règles-nœuds (`is_part_role`) : quelques règles par rôle.

**La règle** (`check_link_rules`, appelée par `version_accumulate` et par `version_set` d'un compte positif, à travers la version : une
règle écrite dans la version y vaut, D85). Pour un lien `source →rôle→ cible` :
1. rien pour un rôle du noyau, une source sans type, un type hors de tout schéma, un rôle qui n'est pas un rôle d'un schéma que celui de
   la source admet (D115) — comme avant (un lien `assoc` sur un nœud de code passe) ;
2. les règles `vers` du rôle : le type de la cible (ou un de ses ancêtres) doit en être une (`WrongTarget`), pour tout lien de ce rôle ;
3. un renvoi : rien de plus ;
4. un rôle de structure est vérifié comme une partie du type de la source (le type du calque, ou la tête du composé) : propre à un autre
   type (`RoleOfAnotherType`), non accepté par un type qui a des règles d'acceptation (`RoleNotAccepted`), ordonné sans rang
   (`RankRequired`), borne haute : les parties et les liens vivants de ce rôle général (rangs compris), plus celui-ci s'il est neuf
   (`TooMany`). La borne basse ne se vérifie pas sur un lien (un calque se remplit lien par lien) ; délier (`version_set` à 0) ne se
   vérifie pas. Un refus n'écrit rien.

**Ce qui n'est pas vérifié : la base.** `accumulate` sur la base garde ses seules valeurs fermées (D82). La base est écrite par les
lecteurs (l'analyseur, dont l'aller-retour 181/181 contrôle la sortie) à 150 000 opérations par seconde ; le modèle écrit dans une version.

**Ce que ça laisse au rendu.** Un lien d'un rôle de structure accepté sur un composé (`appel →mot_clé#1→ argument_nommé`) passe les
règles ; qu'il soit écrit dans le texte est l'affaire du rendu (confié à un autre chantier le 28 octobre).

**Exemple** (T11.54, les règles de `schéma:python` écrites comme `vers_v3`) : `double →paramètre#2→ p` passe ; `double →paramètre→ p`
rend `RankRequired` ; `double →paramètre#2→ return` rend `WrongTarget` ; `appel →corps#1→ return` rend `RoleNotAccepted` ; un second
`appel →fonction→` rend `TooMany { at_most: 1, found: 2 }` ; `appel →mot_clé#1→ argument_nommé` passe, vers un `return` `WrongTarget` ;
`lecture →référence→ paramètre` passe ; une version posée sur toute la base qui écrit `appel ordonne corps` accepte `appel →corps#1→`,
la version de `b.py` le refuse toujours. Une recette (T11.27b) ne reçoit plus le lien `statut`, que seules les étapes acceptent.

## D115 — Un fait d'un autre schéma dans un calque : `import_schema` `✅` · codé (28 octobre 2026)

**Le défaut.** Le fait `résultat_de_test{nom_du_test, verdict, exécuteur…}` est un type de `schéma:exécution` (Cortex
`code_python/executeurs.py`). Rangé dans le calque d'une tâche (type `tâche` de `schéma:réflexion`), il était refusé : chaque partie d'un
composé doit employer un rôle du schéma du calque (`RoleNotAllowed`) ; et `adopt_in_schema` refuse un rôle déjà rangé dans un autre
schéma (`AlreadyInCalque` : un nœud a un seul `dans`). L'environnement a redéclaré les rôles et le gabarit dans `schéma:réflexion`.

**Les deux voies, et le choix.** (a) Adopter le rôle dans un second schéma : un nœud aurait deux calques, ce que l'arbre des calques
interdit (D63, D64), et ses règles (`vers`, ses valeurs propres) seraient lues depuis deux schémas. (b) **Importer** : `S →importe→ S'`,
l'arête de la portée (D65) — choisi. Un calque de `S` emploie les rôles de `S` et ceux de chaque schéma que `S` importe ; les règles du
rôle restent celles de son schéma ; les noms de `S'` se résolvent aussi depuis `S` (la portée suit l'import).

**La règle.** `import_schema(S, S')` : les deux doivent être des schémas (`NotASchema`) ; `link_fact(S, IMPORTE, S')` ; le cache des
règles vidé. `check_compound_rules` (et `check_link_rules`, D114) admettent un rôle si son schéma est celui du calque ou un schéma que
celui-ci importe (`schema_admits` : la lecture n'a lieu que si les schémas diffèrent : aucun coût sur le chemin ordinaire). L'import a un
sens (S' n'emploie pas les rôles de S) et n'est pas transitif (un schéma dit lui-même ce qu'il emploie). Une version peut importer pour
elle seule (`version_fact(v, S, IMPORTE, S')`).

**Exemple** (T11.55). Avant : `compound_in(tâche:1, résultat_de_test, [(nom_du_test, test_double), (verdict, ok)])` rend
`RoleNotAllowed { role: nom_du_test }` ; après `import_schema(réflexion, exécution)`, il passe et `render_rules` écrit « test_double :
ok » par le gabarit d'exécution ; dans une version posée sur `réflexion:tâches`, de même ; un calque de type `journal` (exécution) refuse
le rôle `but` (réflexion) ; exécution importe `schéma:autre` : la tâche refuse toujours le rôle `lointain` d'autre ;
`resolve_name_as("vocabulaire", "verdict", réflexion, ROLE)` rend le rôle d'exécution.

## D116 — Les sorties d'un nœud en un appel : `exits(n)` `✅` · codé (28 octobre 2026)

**Le besoin** (Cortex `docs/rapports-agents/2026-10-28-plan4-prototype-pilote.md`, découverte 1 ; `poc/pilote/etat.py`,
`Disponibles.calculer`). À chaque pas, le pilote du plan 4 présente au réseau les relations qu'un nœud peut vraiment suivre : « Xawery
Żuławski » a un `father`, une `occupation`, pas d'`award received`. Calculé en Python avec les lectures une par une (`links` par rôle,
`occurrences_all`, puis `head`, `parts`, `compound_count` de chaque événement), c'est ~4 ms par nœud sur `2wiki-tout`.

**La règle.** `exits(n, limit)` (la base), `version_exits(v, n, limit)` (à travers une version), `ArchivedView::exits(n, limit)`
(l'archive, sans charger) rendent :
1. `links` : pour chaque rôle de lien compté de `n`, le nombre de cibles vivantes (compte > 0) et la somme des comptes ;
2. `events` : pour chaque (tête, rôle de `n`, rôle d'une autre partie), le nombre de composés vivants où `n` tient ce rôle et une autre
   partie ce rôle-là, et la somme de leurs comptes ; l'ancrage `dans` et l'`octet` ne sont pas des rôles de sortie ; un composé où `n`
   n'a pas d'autre partie (`destroy{patient: n}` seul) n'en donne aucune ;
3. `limit` : au plus les `limit` premiers composés (par id), la borne du pilote (`OCCURRENCES_MAX`).

takalaya ne rend que la matière : quelle sortie est quelle relation (`(direct, agent, patient)` = `director` vu depuis le film) reste la
table de Cortex (D56). Le code est un seul (`exits::exits_of`, générique sur `Read`) ; chaque lecteur lui donne la liste des composés
qui contiennent `n` (`occurrences_all`, ou la table entrante du pli).

**Exemple.** `army →assoc→ dam 2`, `army →assoc→ cat 1`, `build{agent: army, patient: dam}` (compte 3), `build{agent: army, patient:
bridge}` (1), `destroy{patient: army}` (1) : `links = [(agent, 1, 4), (patient, 1, 1), (assoc, 2, 3)]` (les deux premiers : la projection
des événements, D44, des liens comptés comme les autres), `events = [(build, agent, patient, 2, 4)]`.

**Vérifié** (T11.57) : sur une base de 600 composés tirés au hasard (un composé à compte 0, un lien remis à 0), `exits` égale, pour
chacun des 60 nœuds, le calcul naïf qui lit chaque composé de la base un par un (sans le miroir) ; dans une version qui ajoute 40 faits,
en retire un, ajoute un lien et en retire un, `version_exits` égale le même calcul lu à travers la version ; l'archive rend les mêmes
sorties que la base. Le coût : rapport de l'agent, §2.8.
# 18. Le chantier du code : la vitesse et les liens de structure (28 octobre 2026) — D117 à D120

> Côté Cortex : `Cortex/docs/rapports-agents/2026-10-28-chantier-code-rendu-et-vitesse.md`. D117 à D119 ne changent pas ce qu'une
> lecture ou une écriture rend : le jeu de modifications de Cortex (331 fichiers git, 38 148 de CommitPackFT) est rejoué octet pour octet
> à l'identique avant et après.

## D117 — Le résolveur d'une version est servi par le cache de la base tant qu'elle n'a écrit aucune règle `✅` · codé (28 octobre 2026)

**Le défaut, mesuré.** Chaque écriture dans une version (`version_occurrence_in`, `version_compound_in`, la reconstruction D78,
`version_create_calque`, `version_move_calque`, `version_resolve_name`, un lien vérifié par D114) lisait les règles résolues (D81) de la tête
et de chaque rôle à travers le pli, sans cache (`uncached`) : sur 60 fichiers du jeu de modifications git de Cortex, 74 822
`version_occurrence_in` à 62 µs l'appel (4,3 µs pour `occurrence_in` sur la base), 30 % du temps du jeu ; `resolve` → `rules_in` →
`merged_out_range` du pli.

**La règle.** Une version porte `rules_written`, levé dès qu'elle écrit ce qui peut changer une résolution : l'arête de tête d'une règle
(`kind → règle` : une règle écrite, réactivée, retirée ; un composé de tête `règle` écrit ou reconstruit), ou un fait de la famille
nature depuis un nœud de la base (`est→`, `dans→` d'un calque déplacé, `type→`). Tant qu'il est baissé, les règles d'un nœud de la base
lues à travers la version sont celles de la base : le cache de la façade (D86) les sert ; un nœud né dans la version (un calque neuf) est
résolu à travers le pli. Levé, tout est résolu à travers le pli, comme avant. Il ne redescend pas (`rewind_version` compris : prudent).
Une base modifiée pendant que la version est ouverte vide son cache comme avant (D86) : la version suit. Les valeurs fermées (`parmi`)
ne sont pas lues du tout quand ni la base ni la version n'en ont.

**Pourquoi c'est exact.** `resolve` lit les règles rangées dans les ancêtres d'une entrée (`dans→`, tête `règle`, compte), son héritage
(`est→`), son chemin et son parent (`dans→`), ses natures : tout cela ne change que par les écritures qui lèvent le drapeau. Une occurrence,
un lien compté, un texte, un calque neuf (ses faits partent d'un nœud qui n'est pas dans la base) n'y touchent pas.

**Exemple** (T11.43, `schéma:recette`) : une version écrit trois temps de cuisson, un calque neuf, un lien compté (le cache de la base
sert ; quatre temps sont refusés, `au_plus: 3`) ; elle modifie la règle à 4 : la vérification suivante lit la règle de la version (quatre
passent ; la base refuse toujours) ; une autre version écrit `menu →est→ recette` : `menu` hérite de la borne, dans cette version
seulement ; la base passe la règle à 2 pendant qu'une troisième version est ouverte : la version refuse trois temps.
**Mesures** : `version_occurrence_in` sur le jeu git de Cortex 62 → 9,3 µs ; T11.44 (20 000 occurrences dans un calque à schéma) 20 µs
avec le cache, 25 µs règle écrite dans la version. **Codé** : `version.rs` (`rules_written`, `version_resolver`, `note_rule_write`,
`note_compound_write`, `version_check_value`, `version_check_link`).

## D118 — Le cache de lecture ne tombe que pour une règle `office` ou `parmi` `✅` · codé (28 octobre 2026)

**Le défaut, mesuré.** Le cache de lecture de la base (D86 : la table des offices et des rôles fermés, `offices_of`) était vidé à chaque
écriture de l'arête de tête d'une règle, quelle que soit sa sorte ; l'écriture suivante d'une règle relisait la table (`check_values`) :
déclarer `schéma:python` (3 238 règles, dans chaque base du jeu de modifications de Cortex) relisait la table 3 238 fois, 30 % du temps
d'`add_rule`.

**La règle.** Le cache ne garde que ce qui se lit dans les règles de sorte `office` et `parmi` ; l'arête de tête d'une règle ne le vide
que si sa sorte est l'une des deux, ou inconnue. La sorte : celle du squelette quand la règle est créée (`insert_compound` écrit la tête
avant les parties), sinon la partie `sorte` du composé (une règle retirée ou réactivée).
**Exemple** : `add_rule(appel, accepte, fonction)` ne vide plus la table ; `add_rule(statut, parmi, annulée)` la vide.
**Mesures** : déclarer `schéma:python` dans une base neuve 5,3–5,8 → 4,3–4,4 ms. **Codé** : `memory/mod.rs` (`link_with`,
`forget_reads_if_rule`), `memory/compound.rs` (`insert_compound`).

## D119 — Les règles d'un schéma par lots au pont Python : `add_rules` `✅` · codé (28 octobre 2026)

`add_rules([(ancre, sorte, cible, au_moins, au_plus, pour), …])` rend les ids, comme autant d'`add_rule` dans l'ordre ; au premier
refus, l'erreur (les règles d'avant sont écrites). Cortex (`vers_v3.py`, `declarer`) écrit ainsi les règles de `contient`, `partie`,
`invisible_depuis` et `puis`, le lot vidé avant chaque rôle neuf (l'ordre des ids ne change pas). Mesure : `declarer` 4,1–4,6 → 4,0 ms.

## D120 — Les liens de structure d'une version : une projection n'est pas une partie ; un composé ne reçoit pas de lien de structure `✅` · codé (28 octobre 2026)

**Deux défauts, sur des cas réels.** (1) D114 vérifie la borne haute d'un lien de structure en comptant les liens vivants du calque ;
elle comptait aussi les **projections** (D44 : un calque partie d'un composé reçoit `calque →rôle→ tête` — une lambda en valeur d'une
affectation porte `valeur→ affectation`) : le premier lien `valeur` qu'une version donne à une lambda neuve était refusé, `TooMany
{ at_most: 1, found: 2 }` (98 fichiers du jeu de modifications de CommitPackFT, des lambdas ; 10 des compréhensions). (2) L'agent du
plan 3 de Cortex : `lier #appel mot_clé#1 $2` rendait `ok`, et le texte ne changeait pas : un lien compté sur un **composé** n'est pas une
de ses parties (le rendu, le hachage du composé, `fold_into` lisent son squelette, D42), il n'était ni écrit ni refusé.

**La règle.** (1) Le compte de la borne haute saute les liens vers un type du schéma (une tête : une partie n'en est jamais une ; le rendu
les saute aussi). (2) Un lien d'un rôle de structure (`is_part_role`, D114) posé sur un composé dans une version est refusé :
`PartOfACompound { compound, rôle }` — « créer le composé neuf, puis remplacer » (`version_replace`, D78 : les parents sont reconstruits ;
le rendu au plus près, D89, n'écrit que ce qui change). Un renvoi (`référence`, `appelle`) sur un composé passe, comme avant ; la base
n'est pas vérifiée (D114).

**Pourquoi refuser plutôt qu'écrire.** Écrire ce lien voudrait dire qu'un composé a deux sortes de parties : celles de son squelette (qui
font son identité : deux appels de mêmes parties sont un seul nœud) et des liens ajoutés ensuite, que le rendu, la comparaison et
`fold_into` devraient fusionner — et l'id de l'appel ne dirait plus ce qu'il contient. Le chemin « composé neuf puis remplacer » existe déjà
et garde l'invariant « l'arbre = le texte » (D78) ; le jeu de modifications de Cortex et l'opération `copier` du plan 3 le prennent déjà.

**Exemple** (T11.54) : `lier #appel mot_clé#1 $kw` rend `PartOfACompound` ; l'appel neuf `appel{fonction, argument#1, mot_clé#1: $kw}`
mis à la place de l'ancien : `double(double(strict, strict=False))` ; `fonction` (un calque) qui reçoit `mot_clé#1` : `RoleNotAccepted` ;
un second `nom` : `TooMany`. T11.58 : une lambda neuve, valeur d'un composé (sa projection `valeur→ renvoi`), reçoit son premier lien
`valeur` (passe), puis un second (`TooMany { found: 2 }`). **Codé** : `schema.rs` (`check_link_rules`, `SchemaError::PartOfACompound`).

## D121 — La réécriture au plus près garde la forme de la source : séparateurs, bords, indentation d'un bloc `✅` · codé (28 octobre 2026)

**Les défauts, sur des cas réels** (le jeu de modifications de Cortex, rendu par les seules opérations). (1) Une liste écrite un élément
par ligne (`f(\n    a,\n    b\n)`, un dictionnaire, des paramètres) qui reçoit un élément : le séparateur écrit était celui du gabarit,
`b, c` au lieu de `b,\n    c`. (2) Un n-uplet entre parenthèses dont la première partie change (`[(f"{r(c)} …", n) for …]` →
`[(r(c), n) for …]`) : le morceau réécrit partait du gabarit, qui ne trace pas la parenthèse (elle vient de la priorité) : `[r(c), n) for
…]`, une erreur de syntaxe. (3) Une instruction existante rangée dans le `sinon` neuf d'un `si` neuf (`g = Graphe.lire_dossier(d)` de
`penser.py`) gardait l'indentation de son ancienne place : le `sinon` était écrit à 4 espaces au lieu de 8 — un autre programme.

**La règle.** Dans la réécriture au plus près (D89) :
1. chaque texte du gabarit écrit à côté d'une partie neuve prend la forme qu'il a dans la source de ce nœud : le texte source entre deux
   parties consécutives de la base dont le gabarit écrit ce même texte (le plus proche) ; sinon le texte du gabarit ;
2. dans un morceau réécrit (des parties retirées et ajoutées), un texte du gabarit égal à celui de la base au même bord garde le texte
   source de ce bord (la parenthèse du n-uplet), un texte du milieu égal à un texte de la base garde le sien ;
3. l'indentation d'un bloc se lit sur un élément existant qui commence sa ligne seulement s'il était déjà dans ce nœud dans la base (son
   étendue dans celle du nœud) ; sinon l'indentation reçue plus celle du gabarit.

**Exemple** (T11.59) : `def f(\n    a,\n    b,\n):` + `paramètre#3 c` → `def f(\n    a,\n    b,\n    c,\n):` (la virgule finale de la
source gardée) ; le `return a` de `f` rangé dans une fonction neuve `g` de `f` : `    def g():\n        return a`. **Mesures** (Cortex) :
CommitPackFT, fichiers rejoués par les seules opérations 22 987 → 25 424 sur 35 094 ; git 77 → 91 sur 331. **Codé** : `render.rs`
(`block_indent`, `hybrid` : `separators`, `emit_region`, `Written`, `write_form`).

## D122 — Un nœud existant écrit sous un parent neuf : sa priorité, son indentation ; un bord réécrit garde ce que la source y ajoute `✅` · codé (28 octobre 2026)

**Les défauts, mesurés** (le rendu par les seules opérations du jeu de modifications de Cortex, comparé à l'arbre `ast` du texte
d'après) : avant D121–D122, **2 122 fichiers de CommitPackFT sur 35 094 et 72 sur 331 de git ne se relisaient pas** (une erreur de
syntaxe), 208 et 7 avaient un autre sens. Les classes :
1. **la priorité d'une partie existante** : `int(((c == t) & r).sum())` — le `&` neuf est écrit par sa règle, la comparaison existante
   recopiée sans ses parenthèses (son étendue ne les contient pas) : `c == t & r`, un autre programme ;
2. **un bloc déplacé** : un `for` existant rangé sous un `si` neuf garde l'indentation de ses lignes intérieures (`for k in m:` à 8
   espaces, `p(k)` toujours à 8) : 1 514 « bloc indenté attendu » sur CommitPackFT ;
3. **un bord réécrit** : `(a,)` + `b` perdait la parenthèse fermante (`(a, b`), `(g,)` dans un appel aussi ; les parenthèses d'une partie
   retirée (`(c == t).sum` → `((c == t) & r).sum`) étaient gardées en plus de celles de la partie neuve.

**La règle.**
1. Un nœud existant recopié sous un parent écrit par sa règle est entouré de parenthèses si sa priorité (son gabarit, lu sur la base) est
   sous celle que le parent lui donne et que son texte n'est pas déjà entre parenthèses.
2. Un nœud existant sur plusieurs lignes écrit à une autre indentation que celle de sa ligne dans la source : chaque ligne recopiée qui
   commence par l'ancienne indentation reçoit la nouvelle, sauf à l'intérieur d'une feuille sur plusieurs lignes (une chaîne entre triples
   guillemets garde sa valeur).
3. Dans un morceau réécrit : au bord, ce que la source porte en plus du gabarit, s'il n'est fait que de blancs et de parenthèses, crochets,
   accolades, reste autour du texte écrit (une fois) ; les parenthèses qui entourent exactement une partie retirée (et que le gabarit
   n'écrit pas) ne sont pas gardées ; un bord touché par une partie retirée faite de blancs (D107) garde le texte du gabarit.
4. (D121, précisé) une forme source n'est prise pour un séparateur que si elle a les mêmes caractères hors blancs (`, *` entre `self` et
   `*args` n'est pas une forme de `, ` : l'étoile est dans la règle du paramètre, hors de son étendue).

**Exemple** (T11.59) : `f` (paramètres sur trois lignes) rangée dans une fonction neuve `h` → `def h():\n    def f(\n        a,\n
b,\n    ):\n        return a`. **Mesures** (Cortex, rendu par les seules opérations) : CommitPackFT identiques au texte d'après
22 987 → 25 839, erreurs de syntaxe 2 122 → 384, autre sens 208 → 125 ; git identiques 77 → 92, erreurs 72 → 3, autre sens 7 → 9.
**Codé** : `render.rs` (`emit`, `needs_parens`, `reindent_of`, `Out::copy`, `emit_region`).

## D123 — Renommer un calque dans une version : `version_rename_calque` `✅` · codé (28 octobre 2026)

**Le besoin, mesuré.** Le jeu de modifications de Cortex apparie une fonction renommée (`decode_bag` → `print_bag`) à l'ancienne par ses
descendants ; rien ne changeait son nom : le nom neuf `print_bag` (la définition, les appels neufs) ne désignait rien, et les noms de ses
paramètres et variables étaient rangés sous `decode_bag`. Sur CommitPackFT, ~2 000 des 3 574 occurrences neuves mal résolues.
**La règle.** `version_rename_calque(v, calque, nom)` : l'ancien nom retiré de la portée du parent, le neuf écrit (les changements de noms
de D108), marqué comme le nom du calque : `version_name` le rend, et à `fold_into` son étiquette passe en tête de ses noms
(`Symbols::make_primary` ; l'ancienne reste connue). Refus : un nœud qui n'est pas un calque, un nom vide, un nom pris dans le parent par un
autre nœud (`ScopeTaken`), hors de la version.
**Exemple** (T11.60) : `f` renommée `g` : `version_resolve_name(v, "g", fichier)` rend `f` ; la base ne voit rien ; `h` ne peut pas prendre
`g` ; après `fold_into`, `resolve_name("g", fichier)` et `name(f) = « g »`. **Codé** : `version.rs` (`version_rename_calque`,
`NameChange.primary`, `version_name`, `fold_into`), `symbols.rs` (`make_primary`), pont Python.

# 19. L'écriture (28 octobre 2026) — D124, D127 à D130, D132 (D125, D126, D131 : partie 20)

Source : PLAN-REFLEXION §4 (le plan 1 ; priorité de l'utilisateur : l'écriture), le constat de la bascule V3
(`../docs/rapports-agents/2026-10-28-plan1-bascule-v3.md` §5 : un événement ~6,5 µs par le pont, un lien ~1,2 µs ; lots de 2,4 événements
et 4,2 liens). Le rapport complet : `../docs/rapports-agents/2026-10-28-plan1-takalaya-ecriture.md`.

**La mesure.** Le flux réel : chaque appel de l'écrivain de Cortex à takalaya pendant l'ingestion de `2wiki-contextes` (les 512 parts
canoniques), enregistré avec son résultat (4 136 058 appels : 1 597 687 `accumulate`, 522 152 `event`, 522 152 `add_provenance`,
1 044 304 `allocated`, 319 254 `intern`, 54 957 `intern_in`, 37 720 `number` et `quantity`). Un banc Rust (sans Python) le rejoue sur
`Takalaya` et vérifie chaque id rendu ; la base sauvée est identique octet pour octet (`cmp`) à celle que Cortex écrit par le pont.
Avant / après en alternance, passage par passage, en temps processeur du fil (la machine est partagée : 80 fils occupés).

## D124 — Une tranche se parcourt sans allocation : `AdjIter` `✅` · codé (28 octobre 2026)

**Le défaut.** `Adj::slice`, `family`, `famrole_range` et `iter` rendaient un `Box<dyn Iterator>` : une allocation sur le tas à chaque
lecture d'une tranche. Sur le flux réel, 11,1 millions d'allocations pour 4,1 millions d'appels ; plus de la moitié venaient de ces
boîtes : `general_role` (lu pour chaque partie vérifiée par `check_values` et pour chaque `accumulate`) 25 %, `head` (chaque pas de la
projection d'un composé, `is_compound`) 20 %, `parts` 5 %.

**La règle.** Les quatre lectures rendent `AdjIter` : un itérateur du tableau trié (`Small`) ou une plage de l'arbre (`Large`), qui rend
les mêmes paires (`&Key`, `&V`) dans le même ordre. Rien ne change pour les appelants (le type rendu est un itérateur, comme avant).

**Mesuré** (rejeu du flux, 10 passages de chaque côté en alternance) : temps processeur minimum 3,31 → 3,16 s, médiane 3,74 → 3,66 s.
Base identique (`cmp`).

## D127 — L'ordre d'une clé se calcule en une comparaison de 128 bits `✅` · codé (28 octobre 2026)

**Le défaut.** `Key` (famille `u8`, rôle `u32`, cible `u32`) dérivait `Ord` : trois comparaisons enchaînées, avec leurs branchements, à
chaque pas de chaque recherche dans une table (l'arbre B d'une grande table en fait une quarantaine par écriture).

**La règle.** `Ord` et `PartialOrd` de `Key` comparent `famille << 64 | rôle << 32 | cible` (`Key::packed`) : le même ordre
lexicographique (famille, puis rôle, puis cible), en une comparaison d'entiers. La forme archivée garde son ordre dérivé (les mêmes
champs, le même ordre). **Mesuré** (rejeu, 10 passages en alternance) : médiane 3,42 → 3,01 s. Base identique (`cmp`).

## D128 — Une grande table est un tableau trié en morceaux, pas un arbre B `✅` · codé (28 octobre 2026)

**Le défaut.** Au-delà de 8 entrées (`PROMOTE_AT`), une table était un `BTreeMap` : sur le flux réel, ~40 % du temps de takalaya dans
sa recherche (six à sept étages de nœuds de 11 clés de 12 octets, chacun un défaut de cache). Les grandes tables reçoivent ~4 millions
d'écritures sur 2wiki-contextes : les tables entrantes des verbes (structure : une clé neuve par événement, toujours en fin de sa
tranche, l'id neuf étant le plus grand ; comptée : une par (rôle, partie)), la table entrante de `notion` (une par mot, en fin de table),
les tables des mots fréquents. Sur ~3,7 millions de clés neuves, 2,6 millions arrivent en fin de leur tranche.

**La règle.** Jusqu'à 512 entrées (`PROMOTE_AT` = `CHUNK_MAX`, 8 avant), une table est un seul tableau trié (`Small`) ; au-delà,
`Adj::Large(Box<Chunked>)` : la table triée coupée en morceaux contigus d'au plus `CHUNK_MAX` = 512 entrées, et l'index des
premières clés des morceaux. Une recherche : deux recherches binaires (l'index, puis le morceau) ; une clé plus grande que la dernière de
son morceau se range à la fin sans recherche (le cas des ids neufs) ; un morceau plein se coupe en deux, sauf pour une clé en tête ou en
fin de morceau, qui ouvre un morceau neuf (les ajouts en fin de tranche remplissent leurs morceaux). Les lectures (`iter`, `slice`,
`family`, `famrole_range`) rendent les mêmes paires dans le même ordre ; sur le disque, rien ne change (D92 : une table s'écrit comme le
tableau trié de ses entrées, quelle que soit sa disposition). Un tableau rechargé (un `Small` de 150 000 entrées) se recoupe en morceaux
de 384 à sa première clé neuve. Deux erreurs trouvées par la mesure et corrigées : (1) un `Chunked` d'un seul morceau coûte trois accès
dépendants (l'index, la liste des morceaux, le morceau) contre deux pour l'arbre B : T8.7 (des tables de 20) 2,5 → 3,2 à 6,4 ms ; d'où
le seuil à 512 (un tableau simple : un accès) ; (2) la variante `Large(Chunked)` faisait passer chaque `Adj` de 32 à 64 octets (deux par
nœud) : +44 Mo pour charger la canonique de 2wiki-contextes ; d'où la boîte (−15 Mo par rapport à avant D128). **Mesuré** (charge 8, 10
passages en alternance, D124, D127 et D128 ensemble) : le rejeu du flux réel 3,02 → 2,53 s en médiane (−16 %) ; par appel, `event` 3,1–3,3 →
2,5–2,7 µs, `accumulate` 0,58–0,63 → 0,48–0,54 µs ; T1.18 (2 M liens) 1,82–1,91 → 1,53–1,57 s ; MOY.1 construction 2,96–2,99 →
2,34–2,91 s, `save` 491–540 → 363–463 ms ; T8.7 2,2–3,6 → 1,6–2,4 ms ; la pointe du rejeu 672 → 612 Mo ; `load` de la canonique dans un
processus neuf +402 → +387 Mo. **Preuve** : T12.1 (`memory/tests.rs`, 60 000 écritures pseudo-aléatoires — fins de tranche, fin de
table, milieu, comptes, retraits — comparées à un `BTreeMap` sur toutes les lectures, puis le gel) ; base du flux réel identique (`cmp`) ; MOY.4 (l'empreinte des lectures) égale avant / après
(`dd87e6b598e2e5c1`) ; MOY.3 (l'empreinte de la base après la nuit) égale (`2d7cd2ee1789a6f3`), la nuit à 600 000 événements 47–57 →
36 s, pic 2,37–2,40 → 2,00–2,01 Go.

## D129 — L'écriture par lots nommés : `write_batch` `✅` · codé (28 octobre 2026)

**Le défaut.** L'écrivain de Cortex par lots (D101 : `event_batch`, `accumulate_batch`) ne passe que des ids. Un id neuf est alloué au
premier `intern` d'un mot, et deux écritures font la même base si elles font les mêmes appels dans le même ordre : le lot doit donc être
écrit avant chaque mot, rôle ou date pas encore vus. Sur 2wiki-contextes, les lots font 2,4 événements et 4,2 liens en moyenne, et
l'écriture par lots est plus lente que un à un.

**La règle.** `write_batch(ops)` (façade `src/batch.rs`, pont Python) : chaque opération donne ses nœuds par leur NOM, résolus par
takalaya au moment où elle est écrite, par l'appel un à un qui leur correspond :
- les noms : un id ; un mot (`intern`) ; un rôle (`role`) ; un nombre (`number`) ; une étiquette dans une langue (`intern_in`) ; une
  quantité (`quantity`, ses trois noms dans l'ordre) ; l'id rendu par une opération plus tôt dans le lot (`Earlier(k)`) ; un nom gardé
  dans le **cache de la session** sous une clé choisie par l'appelant (`Cached(clé, nom)` : la première rencontre de la clé fait l'appel,
  les suivantes rendent l'id gardé sans appel) ;
- les opérations : `Resolve(nom)` ; `Accumulate(source, rôle, cible, compte)` (les trois noms dans cet ordre) ; `Event(verbe, parties,
  document)` (chaque partie : son rôle puis sa valeur ; puis le verbe ; puis le document ; une paire répétée écrite une fois ; puis
  `allocated` / `event` / `allocated` / `add_provenance`) ;
- le résultat, par opération : l'id, « écrit », (l'id de l'événement, neuf ou non), ou le refus (la première étape refusée) ; le lot
  continue après un refus. En Python : `(ids, refus [(index, message)], événements neufs)` ; une forme fausse lève `ValueError` avant
  toute écriture ; l'écriture se fait GIL relâché.

**Pourquoi un cache de session.** Une quantité n'est pas un mot : `quantity` sur une quantité existante compte une lecture de plus (le
hash-consing de `compound`). L'écrivain de Cortex garde ses dates par leur TEXTE (`dates_cache`) : deux textes de même valeur appellent
`quantity` deux fois. Mesuré : sans ce cache (une quantité « retrouvée sans être recomptée »), la base de 2wiki-contextes diffère. Le
cache vit avec l'objet `Takalaya` (non sauvé : une base rechargée l'a vide ; vidé par la nuit quand elle fusionne des alias), pour que les
OUVRIERS de l'ingestion puissent écrire les opérations de lot sans connaître l'état de l'écrivain.

**Preuve.** T12.2 (`tests/batch.rs` : titre, mots neufs, deux textes de date de même valeur, partie répétée, événement nié et relu, lien
réflexif refusé, valeur fermée refusée, référence sans id refusée — base égale octet pour octet aux appels un à un) ; T12.3 (le cache
d'un lot à l'autre ; vide après `load`) ; `test_ecriture_par_lots_nommes` (Python, mêmes octets ; formes fausses refusées sans rien
écrire) ; sur le flux réel de 2wiki-contextes : la base écrite par une copie de l'écrivain de Cortex sur `write_batch` (1 ou 1 000
documents par appel) est identique (`cmp`) à la canonique, et son rapport aussi (sauf `roles`, la taille du cache de rôles de Cortex).

**Mesuré.** Par le pont, sur 2 193 452 opérations : l'écrivain de Cortex un à un 6,7 à 7,0 s ; `write_batch` avec la conversion faite par
l'écrivain lui-même, 6,7 à 6,9 s (aucun gain : la conversion en Python coûte autant que la boucle un à un) ; `write_batch` avec la
conversion faite d'avance (le travail des ouvriers), 1 000 documents par appel : l'écrivain principal **5,40 s** (dont l'extraction des
objets Python ~1,0 s, l'écriture ~4,0 s). En Rust seul (le flux rejoué par lots, ids connus) : dans le bruit du rejeu un à un.

## D130 — Les miroirs comptés mis en attente pendant un lot `❌` · essayé, mesuré, retiré (28 octobre 2026)

**L'idée.** Pendant un `write_batch`, ranger les miroirs de la famille comptée (la table entrante de la cible de chaque lien compté) dans
un tampon, puis les verser triés par (cible, clé) à la fin du lot : un passage par grande table au lieu d'un accès au hasard par écriture.
Restreint à la famille comptée parce que le cache des offices (D86) se calcule au premier besoin depuis les tables entrantes des
structures : la garde de debug posée sur toute lecture d'un miroir pendant un lot l'a attrapé au premier test.

**Mesuré.** Rejeu par lots de 1 000 opérations, 8 passages en alternance : avec l'attente min 3,30, médiane 3,95 s ; sans, 3,43 / 4,34 s ;
le rejeu un à un 3,43 / 3,84 s. Dans le bruit. **Décidé** : retiré (un état de plus dans `Memory` et des gardes, pour un gain que la
mesure ne voit pas).

## D132 — Une table de hachage s'écrit dans un ordre qui ne dépend que de ses clés `✅` · codé (28 octobre 2026)

**Le défaut (MOY.2).** Une base chargée puis resauvée ne donnait pas le même fichier (deux constructions, si). Mesuré : 5 000 mots
internés, sauvés, rechargés, resauvés : 995 304 octets des deux côtés, 10 046 différents ; sur 2wiki-contextes (264 165 208 octets), le
fichier resauvé a la même taille et d'autres octets. **La cause.** rkyv écrit un `HashMap` dans l'ordre où il l'itère, et range chaque
entrée de la table archivée (une table « suisse ») à la première case libre de sa suite de sondage : la case d'une entrée dépend des
entrées écrites avant elle, et l'ordre des valeurs hors ligne (les chaînes) suit l'itération. Or l'ordre d'itération d'une table en
mémoire dépend de son histoire : une base construite a inséré dans l'ordre de l'écriture, une base rechargée insère dans l'ordre de la
table archivée (`HashMap::with_capacity(n)` puis `insert` dans l'ordre des cases). Même contenu, deux ordres, deux fichiers. Les tables en
cause : les 7 tables de hachage de `Symbols` (`by_string`, `by_len`, `forms` par langue, `of_notion`, `scoped`, `scoped_by_label`,
`scoped_homonyms`), les 12 de `Memory` (`skeletons`, `collisions`, `numbers`, `traits` et ses histogrammes, `seen`, `provenance`,
`surface`, `motifs`, `confidence`, `spans`, `sources`, `subtree_counts`), le magasin creux `NodeStore::Sparse` et les alias du jour.

**Décidé.** Chacune est marquée `#[rkyv(with = Sorted)]` (`SortedOfSorted` pour `traits`, dont les valeurs sont des tables) : à
l'écriture, ses entrées passent à `ArchivedHashMap::serialize_from_iter` (la fonction que rkyv appelle lui-même, même facteur de charge
7/8) triées par (empreinte de la clé par `rkyv::hash::hash_value::<K, FxHasher64>`, la même que la table archivée calcule ; puis la clé
si deux empreintes sont égales). L'empreinte plutôt que la clé seule : la comparaison porte sur un entier rangé dans le tableau trié,
sans aller lire la clé (une chaîne) dans la table. Au-delà de 100 000 entrées, le tri est parallèle (rayon). La relecture ne change pas.

**Ce qui ne change pas.** Le format : le type archivé est le même (`ArchivedHashMap<K, V>`) ; un fichier écrit avant D132 se lit tel
quel par `load` et par `ArchivedView::open`. **Ce qui change** : les octets d'une base sauvée (pas sa taille) — un fichier écrit avant
D132 et le même contenu sauvé après diffèrent ; deux sauvegardes après D132 de même contenu sont identiques, qu'il ait été construit ou
rechargé. **Tests** : MOY.2 (`moyeux_deterministe`, 200 000 événements, 70 489 536 octets : trois fichiers identiques) ; T12.4
(`save_load_save_same_bytes`, une base qui remplit chaque table : deux constructions, un rechargement resauvé, un second : quatre
fichiers identiques ; échoue avant D132, 3 674 octets différents) ; T12.5 (`save_load_save_real_file`, ignoré, sur le fichier de
`TAKALAYA_BASE_REELLE`) : la base de code de Cortex (`cortex-poc.rkyv`, 191 501 072 octets) et 2wiki-contextes : rechargées et resauvées,
identiques. **Coût mesuré** : le tri, sur la base à moyeux (600 000 événements) : `skeletons` (612 031 clés) ~19 ms, `by_string`
(208 520 chaînes) ~22 ms, `of_notion` ~7,5 ms ; `save` 400–490 → 475–540 ms (minimums de 15 sauvegardes vers `/dev/shm`, trois tours
en alternance, charge 18 à 26), pic +24 → +48 Mo (le tableau trié de la plus grande table) ; `load`, l'archive, l'écriture : inchangés.

# 20. Le chantier du code : les rendus faux par les seules opérations (28 octobre 2026) — D125 à D126
# 20. Le chantier du code : les rendus faux par les seules opérations (28 octobre 2026) — D125, D126, D131

Source : le jeu de modifications de Cortex (`../poc/code_python/jeu_operations.py`, `sens_du_rendu.py`) : chaque fichier modifié d'un
commit de CommitPackFT (38 148) est rejoué par ses SEULES opérations, sans aucun texte donné, et le texte rendu est relu par `ast`.
Avant ce chantier (module `b27fd17`) : 25 879 identiques au texte d'après, 258 erreurs de syntaxe, 110 « autre sens » (le texte se relit
mais c'est un autre programme). Le rapport : `../docs/rapports-agents/2026-10-28-chantier-code-determinisme-et-fstrings.md`.

## D125 — Les blancs d'une partie retirée ou remplacée, et d'une partie existante sous un parent écrit par sa règle `✅` · codé (28 octobre 2026)

**Les défauts, sur des cas réels.** Une partie faite de blancs (une ligne vide, D107) commence juste après l'instruction qui la précède
(`x = 1` puis `\n\n`) : ses blancs de tête sont rangés dans le texte du gabarit du parent, pas dans le texte source entre les deux parties.
(1) Retirée devant une définition (dont la règle met une ligne vide quand son voisin n'en est pas une) : la réécriture recopiait le bord
source d'avant la partie retirée — vide — et écrivait `return Nonedef parse_html_value(html):` (environ 80 fichiers de CommitPackFT).
(2) Remplacée par une autre (`lignes: 2` → `1`) : les deux suites de la ligne vide, sans leurs blancs de tête, étaient vides et égales ; le
texte source de l'ancienne était recopié en plus des blancs de la neuve (trois lignes vides au lieu d'une). (3) Une instruction existante
réécrite (déplacée, modifiée) sous un parent écrit par sa règle (une méthode rangée dans une classe neuve) : `hybrid` laisse ses blancs de
tête au texte du parent, que la règle du parent n'écrivait pas : `self.costumes = []def addCostume(…)`.

**La règle.** (1) Le bord d'avant une partie retirée faite de blancs n'est pas recopié de la source : le morceau est réécrit, le texte du
gabarit y reste. (2) Une partie faite de blancs n'est pas réécrite au plus près : elle est écrite par sa règle ; une ancre faite de blancs
retire de chaque côté les blancs de SON nœud (celui de la base pour la base, celui de la version pour la version). (3) Sous un parent écrit
par sa règle, une partie existante qui n'est pas recopiée telle quelle reçoit les blancs de tête de sa règle une fois, puis son rendu sans
les siens ; ses lignes suivent sa nouvelle indentation (D122).

**Exemple** (T11.61) : `x = 1\n\n\ndef b:` sans ses lignes vides → `x = 1\n\ndef b:` ; deux lignes vides remplacées par une →
`x = 1\n\ndef b:` ; `x = 1` rangé dans une définition neuve `c` après `z = 3` → `def c:\n    z = 3\n    x = 1`. **Codé** : `render.rs`
(`emit`, `emit_region`, `hybrid`, `render_replacement`).

## D126 — Un nœud recopié dans un autre contexte que celui de la source est réécrit `✅` · codé (28 octobre 2026)

**Les défauts, sur des cas réels.** Le texte qu'un gabarit écrit pour un nœud dépend de son contexte : le mode que lui donne son parent
(`{?»elif}elif{:}if{;}`) et ses voisins (`{?←attribut:sorte≠mot_clé_seul}*, {;}`). Un nœud existant recopié par son texte source garde le
texte de son ancien contexte : (1) un `si` écrit `elif` dans le `sinon` de son parent (son étendue `ast` commence à `elif`), devenu une
instruction du corps : `elif "SUCCESSFUL" in stroutput:` sans `if` devant, une erreur de syntaxe ; rangé dans un bloc `else:` : `else:\nelif
b:` ; (2) un paramètre écrit `*, b=1` comme premier mot-clé seul, qui ne l'est plus quand `c` est ajouté devant : `def f(a, *, c, *, b=1)` ;
(3) l'indentation d'un bloc lue sur un élément existant : celle d'un `elif` est celle de son parent, pas celle du bloc ; et un bloc dont le
parent est écrit à une autre indentation garde l'ancienne.

**La règle.** (1) Un nœud existant recopié (sous un parent écrit par sa règle, une partie neuve d'une réécriture, une ancre) dont le
contexte reçu (mode, voisins) n'est pas celui que la base lui donnait (`context_of`) est tracé dans les deux contextes ; si les deux suites
diffèrent (aux blancs de tête près), il est réécrit au plus près, la base lue dans SON contexte d'origine, sinon par sa règle ; ses lignes
suivent sa nouvelle indentation (D122), les textes du gabarit aussi (`push_template`), sauf le texte d'un nœud sans partie (le contenu
d'une chaîne sur plusieurs lignes ne bouge pas). (2) `hybrid` trace toujours la base dans le contexte que la base donnait au nœud. (3)
L'indentation d'un bloc ne se lit que sur un élément qui était une partie de ce nœud dans la base (pas sur le nœud de la base qu'une
partie neuve remplace : un `if` neuf du corps qui remplace un `if` intérieur, plus indenté, décalait tout le corps — un défaut d'avant ce
chantier) et qui y était écrit dans le même mode que celui du bloc ; si le parent est écrit à une autre indentation que sa ligne source,
celle de l'élément suit (l'écart entre les deux est gardé).

**Exemple** (T11.62) : `if t:\n    a\nelif s:\n    b` dont le `elif` devient l'instruction du fichier → `if s:\n    b` ; le parent écrit
son `sinon` dans un bloc `else:` (attribut `sinon_bloc`, un choix de Cortex : `ast` ne distingue pas `else:` + `if` de `elif`) →
`else:\n    if s:\n        b` ; `def f(x, *, k)` + un mot-clé seul `j` devant `k` → `def f(x, *, j, k)`. **Codé** : `render.rs`
(`rewritten_for_context`, `same_tokens`, `hybrid`, `block_indent`, `Out::push_template`, `synthesize`).

**Mesures de D125 et D126** (Cortex, CommitPackFT rendu par les seules opérations, 38 148 fichiers ; avec les attributs que l'analyseur
de Cortex ajoute en même temps : `parenthèses` d'une classe vide, d'un `from … import (…)` et d'un n-uplet ; `sinon_bloc` ; l'étendue d'un
paramètre qui couvre son `*`, les f-strings écrites exactement) : identiques 25 879 → 26 621, erreurs de syntaxe 258 → 58, autre sens
110 → 38 ; git (331 fichiers) : identiques 92 → 94, autre sens 8 → 5, erreurs 2 → 2. **Vitesse** : `render_source` sur 120 fichiers du
jeu git, minimum de dix rendus, l'ancien et le neuf lancés en même temps sur deux cœurs (la machine est chargée) : rapport neuf / ancien
0,997, 1,025, 1,009 ; sans le cache des suites des parents de `context_of`, 1,27.

## D131 — Une liste neuve coupée à une largeur : `{?≤N}`, `{R¶PAS¶SÉP}`, `{⇤}` et `{R⇥SÉP}` `✅` · codé (28 octobre 2026)

**Le besoin.** Un nœud neuf était toujours écrit sur une ligne par son gabarit : un appel neuf de 140 colonnes restait sur une ligne,
même dans un fichier dont toutes les lignes tiennent en 79 (poc/ écrit par les seules règles : 6 292 lignes coupées dans la source,
écrites sur une seule). Le moteur ne sait rien de Python : la coupure est dans les données du gabarit.

**La règle.** Quatre morceaux de gabarit :
1. `{?≤N}…{:}…{;}` : en écrivant (pas en traçant la suite d'un nœud existant, qui garde la forme sur une ligne), la branche « alors » est
   écrite à part, à la colonne courante ; elle est gardée si chacune de ses lignes tient dans N colonnes, sinon la branche « sinon » est
   écrite. `{?≤}` : N = la largeur de la plus longue ligne du texte source du fichier (pas de limite sans texte source) ; `{?≤N+}` : la
   plus grande des deux. Le terme doit être seul dans sa condition (ailleurs il vaut vrai).
2. `{R¶PAS¶SÉP}` : un élément par ligne, indenté de PAS de plus que le nœud, SÉP après chaque élément sauf le dernier.
3. `{⇤}` : la colonne courante notée ; `{R⇥SÉP}` : les éléments à la suite, séparés par SÉP ; un élément dont la première ligne ne tient
   plus dans la largeur de la condition `{?≤…}` en cours va à la ligne, sous la colonne notée (SÉP sans ses blancs de fin).
4. Un rendu écrit à part (une partie neuve d'une réécriture au plus près) connaît sa colonne de départ ; `render_rules` lit la largeur du
   fichier du nœud.

**Exemple** (T11.63) : à 20 colonnes, `[1, 2, 3]` ; `nom_long = [\n    10, 20, 30\n]` ; `[\n    100000,\n    200000,\n    300000,\n]` ;
rempli : `[1000, 2000, 3000,\n 4000, 5000, 6000]`. Les gabarits de Python de Cortex (`schema.py`, `_coupee`) : un appel, une liste, les
paramètres d'une fonction, un `from … import` ; le style choisit la largeur et la forme (`unparse` : `≤79+`, alignée ; `pep8` : `≤79`,
alignée ; une largeur absente : jamais coupée).

**Mesures** (Cortex, rendu par les seules opérations ; style `unparse`) :

| largeur, forme | CommitPackFT identiques (38 148) | git identiques (331) | poc/ par les seules règles : lignes perdues (dont coupées) |
|---|---|---|---|
| sans coupure (avant D131) | 26 621 | 95 | 8 870 (6 292) |
| `≤` (le fichier), alignée | 25 777 | 96 | 8 390 (5 812) |
| `≤79+`, alignée | 26 447 | 96 | 8 390 (5 812) |
| `≤99+`, alignée | 26 543 | 96 | 8 390 (5 812) |
| `≤79+`, contenu puis un par ligne | 26 122 | 94 | 8 730 (6 151) |
| style `pep8` sans coupure | 26 628 | 103 | — |
| style `pep8`, `≤79`, contenu puis un par ligne | 25 790 | 63 | — |
| style `pep8`, `≤79`, alignée | 26 281 | 78 | — |

Les sources de CommitPackFT gardent souvent leurs lignes longues (`print("{}: {}/{}".format(frameset.name, …))` sur 90 colonnes) : une
coupure y fait perdre l'égalité. **Vitesse** : la branche « alors » est écrite à sa place et retirée si elle ne tient pas (pas de rendu à
part puis recopié : cette première façon coûtait 3 à 7 %) ; `render_source` sur 120 fichiers du jeu git, l'ancien module (`b27fd17`,
gabarits sans coupure) et le neuf lancés en même temps sur deux cœurs : neuf / ancien 0,986, 0,987, 0,974. **Codé** : `render.rs`
(`TermKind::Fits`, `fits_limit`, `fits_from`, `Form::Lines`, `Form::Fill`, `Piece::Align`, `Out::column`, `Out::at_column`, `Out::append`,
`Renderer::width`, `fill_width`, `render_rules`). Cortex garde un repli pour un module d'avant D131 (`schema.sans_coupure`).

# 21. Les lectures du plan 2 de Cortex (28 octobre 2026) — D133, D134

Le cas : le plan 2 de Cortex (`Cortex/docs/PLAN-REFLEXION.md` §13.7) lit une base à deux calques (`poc/data/calques/code-et-tests.rkyv`,
158 Mo, 491 044 ids : le code de `poc/` et le calque `résultats pytest`) ; il la chargeait (`Takalaya.load`, ≈ 1 s) pour la seule raison
que la ligne d'un fait n'était écrite par takalaya (`render_rules`) que sur une base chargée, et il parcourait tous ses ids pour trouver
les calques sans parent d'où part `resolve <chemin>`.

## D133 — Le rendu par les règles lu dans l'archive : `ArchivedView::render_rules`, `render_node` `✅` · codé (28 octobre 2026)

**La règle.** Le moteur de rendu (`Renderer`, `render.rs`) lit sa base par le trait `RenderBase` : le nom affiché, l'étendue et le texte
source, les sources d'un nœud dans une famille, la règle `rendu` résolue d'un type, l'entrée d'un schéma par nom et nature (D76) ; ses
autres lectures passent par le trait `Read` de la base (`RenderBase::Reader`). Deux implémentations : `Takalaya` (le cache des règles
résolues, comme avant) et `ArchivedView` (les mêmes lectures dans le fichier ; la règle `rendu` par `schema::resolve`, que le moteur garde
une fois par type et par appel). Le moteur est générique (monomorphisé), pas un objet de trait : la base chargée ne paie aucun appel
virtuel de plus. Lectures neuves : `ArchivedView::render_rules(nœud)` (la règle de `Takalaya::render_rules` sans version, la largeur
D131 lue dans le texte du fichier du nœud), `ArchivedView::render_node(nœud)` (sans version : le texte source d'un nœud qui a une étendue,
le gabarit sinon), `ArchivedView::schema_entry`, `Archives::render_rules(id global)` (dans la base de l'id, par ses gabarits).
`compile_template` devient une fonction générique ; le filtre de `schema_entry` est partagé (`schema::has_entry_nature`).

**Ce qui n'est pas fait.** Une archive n'a pas de version (elle est en lecture seule) : `render_source` d'une archive reste le texte
gardé, et le pont refuse un numéro de version (`Archive.render_rules(n, v)` lève `NoVersion`) ; la signature est celle de
`Takalaya.render_rules(n, version=None)`, pour que Cortex appelle l'une ou l'autre sans changer son code.

**Exemple** (T11.64) : le fichier `m.py` de `mini` et un calque `conversation → tour 1` de faits ; `fait{sujet: my sister, valeur:
Paule}` de gabarit `{sujet} = {valeur}` : l'archive rend `my sister = Paule` ; pour chaque id, `render_rules` et `render_node` de
l'archive rendent ce que rend la base chargée (le même texte ou la même erreur). **Sur la base réelle** (T11.66, ignoré) : les 491 043 ids
rendus par les deux, **identiques** (489 403 textes, 1 640 refus `NoText`) ; une ligne de fait (20 666 composés sans étendue rendus sur une
ligne) : 2,9 µs sur la base chargée, 4,7 µs sur l'archive. **Le chemin existant** : `render_rules` de tous les ids de la base chargée et
`render_node` d'un id sur cinq, l'ancien (8792818) et le neuf lancés en même temps sur deux cœurs, trois passes : neuf / ancien 1,011,
1,015, 1,011 et 1,006, 1,015, 1,014 ; l'ancien contre lui-même dans les mêmes conditions : 1,013 et 1,023 — dans le bruit. Par le pont
Python : une ligne de fait (les 484 du calque `résultats pytest`) 4,7 µs sur la base chargée, 6,1 µs sur l'archive ; `root_calques`
4,8 ms / 3,8 ms, contre 128 / 151 ms pour le parcours des ids en Python. Rapport : Cortex
`docs/rapports-agents/2026-10-28-takalaya-lectures-plan2.md`.

## D134 — Les calques racines : `root_calques` `✅` · codé (28 octobre 2026)

**La règle.** `root_calques()` rend les calques sans parent, triés par id, sans doublon. Les calques se lisent dans la table entrante de
`calque` (chaque calque porte `est→ calque`, D63) ; on garde ceux dont `calque::parent` ne rend rien. Le coût est le nombre de calques,
pas le nombre d'ids ; l'ordre ne dépend que des ids. Fonction générique `calque::roots` (base, archive) ; `Takalaya::root_calques`,
`ArchivedView::root_calques`, `Archives::root_calques` (l'union des bases, en ids globaux, triée).

**Ce qui n'est pas fait.** Pas d'index nom → calque : avec la liste des racines (4 sur la base réelle), un chemin
`poc/ingestion/dates.py` se résout par un `resolve_name` par morceau, sans parcourir d'id. Pas de liste rangée dans le fichier (le format
ne change pas) : elle se calcule à la demande.

**Exemple** (T11.65) : `poc`, `résultats pytest` et le schéma `schéma:essai` sont des racines ; `dates.py`, `est_date`, le type `ligne`,
une notion rangée ne le sont pas ; la liste = le parcours de tous les ids, sur la base et sur l'archive ; `résultats pytest` déplacé sous
`poc` dans une version puis `fold_into` n'en est plus une. **Sur la base réelle** (T11.66) : 4 racines (`schéma:python`, `cortex-poc`,
`schéma:exécution`, `résultats pytest`), 4,4 ms sur la base chargée, 11,2 ms sur l'archive, contre 42 ms pour le parcours des 491 044 ids
en Rust (≈ 150 ms en Python par le pont).

## D135 — Le parent de structure d'une partie qu'un calque vise, rangée au-dessus de lui `✅` · codé (28 octobre 2026)

**Le défaut, sur le cas.** `def f(x) -> int:` dans un fichier `m.py`, écrit par l'analyseur de Cortex : la fonction `f` est un calque
rangé dans `m.py` ; son nom `f`, son annotation de retour `int`, ses décorateurs et, pour une classe, ses bases sont rangés dans le
FICHIER, pas dans `f` — c'est la portée où Python les évalue (un paramètre `int` de `f` ne doit pas capter l'annotation ; `resolve_name`
depuis le calque où le nœud est rangé le dit juste). `f` les vise par un lien compté de structure (`f →nom→ f`, `f →retour→ int`,
`f →décorateur#1→ deco`, `C →base#1→ A`), écrit par `lier` dans `poc/code_python/`. D110 ne retenait un calque pour parent que s'il est le
calque où le nœud est rangé : `structure_parent(int)` rendait rien. Sur la base de `poc/` (instantané `ae2d2a5`, 490 099 ids) : 5 019
nœuds sans parent (2 898 noms de définition, 1 988 annotations de retour, 115 décorateurs, 18 bases), que l'environnement de réflexion de
Cortex complétait lui-même par une liste de noms de rôles (`nom`, `retour`, `décorateur`, `base`) écrite dans `poc/reflexion/monde.py`.

**Les deux voies.** (a) takalaya reconnaît un lien de structure d'un calque ; (b) l'analyseur range ces nœuds dans la fonction. (b) est
écarté : le rangement dit la portée (D61, D65), et ces nœuds sont évalués dans la portée englobante — les ranger dans `f` rendrait
`resolve_name` faux pour l'annotation et les décorateurs, changerait la base (tous les ids, les jeux et les modèles qui en dépendent) pour
corriger une lecture. (a) est retenu : le critère existe dans les données depuis D114 — un rôle de STRUCTURE est la cible d'au moins une
règle `accepte` ou `ordonné` ; un renvoi (`référence`, `appelle`, `hérite`) ne l'est d'aucune. takalaya ne connaît aucun des noms (D56).

**La règle** (ajoutée au point 2 de D110). Est aussi candidat : (c) chaque calque qui vise le nœud par un lien compté vivant (compte
positif) dont le rôle général est un rôle de structure (`schema::is_part_role`), même si le nœud est rangé ailleurs. Le reste de D110 ne
change pas : un candidat, c'est le parent ; plusieurs, le plus intérieur par l'étendue ; un renvoi d'un calque (`C →hérite→ A`) n'est pas
retenu ; un type du schéma visé par la projection d'un calque partie d'un composé (`calque →valeur→ tête`, D120) n'est ni composé ni
calque, le point 1 de D110 l'écarte. À travers une version, les règles et les liens sont lus dans le pli (un décorateur neuf lié en
`décorateur#2` a pour parent la fonction ; une annotation déliée n'en a plus).

**Mesuré sur la base réelle** (`poc/` à `ae2d2a5`, analyseur de Cortex `28cf6cd`) : sur les 490 099 ids, 369 448 parents avant, 374 467
après ; les 5 019 neufs sont exactement les nœuds que le complément de Cortex trouvait ; 0 parent changé. Sur les 393 725 nœuds des
fichiers, `structure_parent` seul = l'ancien `Monde.parent` de Cortex (complément compris) pour chacun, rôle compris ; le coût des 393 725
appels par le pont : 0,22 s (0,25 s avant).

**Exemple** (T11.67) : `class A:` / `@deco def f(x) -> int: return x` / `class C(A):` : `structure_parent(nom f) = (f, nom)`,
`(int) = (f, retour)`, `(deco) = (f, décorateur#1)`, `(lecture A de la base) = (C, base#1)`, `(nom C) = (C, nom)` ; `A` reste
`(m.py, corps#1)` malgré `C →hérite→ A` et sans étendue ; `param_x`, `return x`, `f` inchangés.

# 22. La sauvegarde après D132 (28 octobre 2026) — D136

Source : le défaut relevé par l'agent de l'écrivain (`../docs/rapports-agents/2026-10-28-plan1-ecrivain-et-module.md` §1 : `save` +5 à
+20 % depuis D132) ; exigence de l'utilisateur (plan 1) : retrouver au moins la vitesse d'avant, à octets identiques à D132. Le rapport
complet : `../docs/rapports-agents/2026-10-28-plan1-determinisme-et-save.md` §2.

## D136 — `save` écrit par un fil à part et trie d'avance les grandes tables `✅` · codé (28 octobre 2026)

**Ce que coûtait D132.** Mesuré par table sur 2wiki-contextes chargée (sonde dans `sorted.rs`, retirée) : les quatre grandes tables
(`by_string` 356 973 chaînes, `of_notion` 412 116, `skeletons` 498 887, `provenance` 461 141) demandent chacune 5 à 85 ms pour recueillir
les entrées et calculer leurs empreintes, puis 25 à 75 ms pour le tri parallèle (rayon), à la suite, dans le fil de la sérialisation ;
sur 2wiki-tout, une table de 1 632 219 à 2 654 574 entrées se prépare en 145 à 210 ms. Sur une machine chargée (100 à 500 de charge,
les autres agents), le tri parallèle attend ses fils : 2 à 3 fois plus lent que le `save` d'avant D132. Et l'écriture dans le fichier
(un `BufWriter` de 1 Mio) arrête la sérialisation à chaque appel au système.

**Décidé.** Trois changements, mêmes octets que D132 (l'ordre d'écriture de chaque table est le même : (empreinte, clé), un ordre total) :
1. **l'écrivain de fichier à fil** (`src/file_writer.rs`, `FileWriter`) : rkyv sérialise dans des tampons de 4 Mio ; un fil
   (`takalaya-save`) écrit les tampons pleins dans le fichier pendant que la sérialisation continue ; au plus 2 tampons attendent (16 Mio
   en tout, contre 1 Mio) ; une erreur d'écriture revient par `save` en `Err(Io)` (`/dev/full`, FW.2) ;
2. **le tri par seaux** (`sorted::bucket_sort`) : au-delà de 4 096 entrées, les entrées sont rangées dans 2^b seaux par les b bits du haut
   de leur empreinte (b = log2(n / 4), entre 10 et 22), puis chaque seau (≈ 4 entrées) est trié par (empreinte, clé) ; sur un seul fil
   (rayon n'est plus appelé par la sauvegarde) ; mesuré sur 2wiki-contextes chargée, machine à 120–170 : 15 à 47 ms par table contre 26 à
   105 ms ; SO.1 : même ordre que le tri par comparaison (100 000 entrées, empreintes uniformes puis 64 valeurs seulement) ;
3. **le plan de préparation** (`sorted::Plan`) : `Takalaya::save` liste les tables de hachage de plus de 4 096 entrées dans l'ordre où
   rkyv les écrit (`Symbols::sorted_jobs`, `Memory::sorted_jobs`, les alias) ; un fil (`takalaya-tri`) calcule leurs ordres d'avance,
   pendant que la sérialisation écrit ce qui les précède (les étiquettes, les nœuds) ; au plus 2 ordres préparés attendent ; à l'écriture
   d'une table, `entries_of` prend l'ordre préparé (en l'attendant s'il ne l'est pas encore) ou le calcule (table hors plan, fil absent,
   tout appel hors de `save`). Sur 2wiki-tout, une seule attente reste : `by_string` (1 632 219 chaînes, la première table écrite),
   86 à 127 ms.

**Ce qui ne change pas.** Le format, les octets (tous les fichiers écrits par D132 sont réécrits à l'identique : 2wiki-contextes et
2wiki-tout chargés puis resauvés = les canoniques, sha256 `77cdb015…` et `388178bf…` ; la base à moyeux, empreinte `9e5ecc4f801a710b`
avec D132 et D136), `load`, l'archive.

**Mesuré** (minimums ; alternance des trois modules dans des processus neufs : avant D132 = `5a54164`, D132 = `51bc74f`, D136) :

| base | charge | avant D132 | D132 | D136 |
|---|---|---|---|---|
| à moyeux, construite (204,9 Mo, MOY.5, `/dev/shm`) | 19–22 | 442–483 ms | 483–526 ms | 426–453 ms |
| à moyeux, rechargée | 19–22 | 296–312 ms | 404–449 ms | 355–403 ms |
| 2wiki-contextes chargée (264 Mo, pont Python, `/dev/shm`) | 2–3 | 355–365 ms | 445–459 ms | 360–365 ms |
| 2wiki-contextes chargée | 19–20 | 482–512 ms | 600–679 ms | 551–606 ms |
| 2wiki-tout chargée (1,39 Go) | 4–18 | 2,05–2,71 s | 2,51–2,69 s | 2,12–2,33 s |

Machine calme, D136 a la vitesse d'avant D132 (2wiki-contextes : 360–365 contre 355–365 ms ; base construite : plus rapide) ; à charge
20, une base rechargée reste 10 à 20 % plus lente qu'avant D132 (les deux fils de D136 se partagent la machine avec les autres
processus), 5 à 15 % plus rapide que D132. **Le prix** : la mémoire de `save` (pic au-delà de la base) : 2wiki-tout +1 Mo avant D132,
+66 Mo D132, +211 Mo D136 (jusqu'à 4 ordres de 24 octets par entrée en vie : 2 préparés, celui qu'on écrit, celui qu'on trie avec son
tableau de seaux) ; 2wiki-contextes +2 → +47 Mo. **Tests** : FW.1 (les octets du `FileWriter` en tampons de 1, 7, 4 096 octets et de
4 Mio = ceux de `rkyv::to_bytes` ; `save` aussi), FW.2, SO.1, T12.4, MOY.2 (trois fichiers identiques, 70 489 536 octets), T12.5 sur
2wiki-contextes (resauvée identique à l'original) et sur `cortex-poc.rkyv` (rechargée et resauvée identique), MOY.5 (neuf, ignoré : le
temps de `save` sur la base à moyeux, construite puis rechargée, et l'égalité des deux fichiers).


---

# 23. Les lectures de la base de connaissance de code (1er novembre 2026) — D137 à D141

Source : la commande de l'agent P2 (`../docs/rapports-agents/2026-11-01-plan-intelligence-p2-connaissance.md` §6), qui a construit sept
bases de code (`poc/data/takalaya/code-*.rkyv`, 7,9 Go, 22 M d'ids) lues en mmap par `poc/connaissance/recherche.py`, et qui contournait
cinq manques de takalaya avec un index externe (`code-*.index/`, 12 fichiers numpy) et des ids composés à la main. Le rapport complet :
`../docs/rapports-agents/2026-11-01-takalaya-lectures-archive.md`. Le code : `src/form.rs` (neuf : les fonctions génériques sur le trait
`Read`, appelées par la façade et par l'archive), `src/archive.rs` (`Archives`), `src/python.rs`. Tests : `tests/archive_lectures.rs`
(T11.68 à T11.73), `test_takalaya.py::test_lectures_archive_code`.

## D137 — `Archives` porte les lectures de calque, les rôles d'une base traduits par leur nom dans les autres `✅` · codé (1er novembre 2026)

**Le manque.** `Archives` (D60 : plusieurs bases lues comme une seule, ids `base << 40 | id`) n'avait que les lectures de l'étape 5 (liens,
composés, `matching`). Les lectures de calque de l'étape 11 (`resolve_name`, `calque_parent`, `calque_path`, `calque_type`,
`calque_members`, `span`, `span_line`, `source`, `render_node`, `denotations`, `links_in_family`, `sources_in_family`, `callers`) n'existaient
que sur `Takalaya` et `Archive`. `recherche.py` ouvrait donc une `Archive` par base et composait les ids lui-même.

**Le second manque, découvert en codant.** Le vocabulaire de D60 s'accorde par le nom à partir de la table 0 de chaque base (`denotes` de
chaque étiquette du vocabulaire). Or les rôles et les types d'un SCHÉMA (`fonction`, `appel`, `argument#1`, `attribut:contexte`) sont des
dénotations de portée dans le calque `schéma:python` (D76), absentes de `denotes` : dans `code-stdlib.rkyv` le rôle `fonction` a l'id 140,
dans `code-cortex.rkyv` un autre ; aucun n'est dans la table accordée. Un appel `links_in_family(3 << 40 | appel, structure, 0 << 40 |
fonction)` rendait `[]` : le rôle de la base 0 n'existe pas dans la base 3.

**Décidé.** Toutes les lectures de calque sur `Archives`, chacune dans la base de l'id (`home`), résultats globalisés ; et une entrée de
schéma passée en argument est traduite PAR SON NOM dans la base lue (`localize_entry`) : son nom dans le vocabulaire, sa nature (`rôle` ou
`type`), le schéma racine de son chemin (`schéma:python`) ; dans la base visée, le calque racine de même nom, puis `schema_entry(schéma,
nom, nature)`. Les lectures : `calque_parent`, `calque_path`, `calque_type`, `calque_members(calque, type)`, `is_in_calque`,
`in_calque_many`, `resolve_name`, `resolve_name_in`, `resolve_name_as`, `denotations`, `denotations_in` (l'union des bases, triée), `span`
(le fichier globalisé), `span_line`, `source`, `render_node`, `links_in_family`, `sources_in_family`, `weight_in_family`, `callers`, plus
celles de D138 à D141 (`parts_ordered`, `form_key`, `form_leaves`, `form_index`, `search_words`).

**Cas concret** (T11.72, deux bases dont le schéma est déclaré dans l'ordre inverse, donc tous les ids diffèrent) : `both.resolve_name(
"getLogger", 1 << 40 | log_py)` rend `1 << 40 | la fonction getLogger de la base 1` ; `both.links_in_family(1 << 40 | appel, structure,
0 << 40 | fonction)` rend la partie `fonction` de l'appel de la base 1, la même liste qu'avec `1 << 40 | fonction` ; `both.calque_members(
1 << 40 | log_py, Some(0 << 40 | fonction_type))` rend `[1 << 40 | getLogger]` ; une notion de la base 0 passée en rôle (`0 << 40 |
logging`, pas une entrée de schéma) rend `[]`.

**Ce qui reste tel quel.** Un type ou un rôle RENDU par `Archives` (`calque_type`, `links_typed`) garde l'id de sa base : comparer les
types de deux bases se fait par `name`. L'accord par le nom des entrées de schéma dans `Archives::open` (un seul id global pour `fonction`)
n'est pas fait : un nom de schéma porte parfois deux nœuds (le type et le rôle `paramètre`, D76), il faudrait une clé (nom, nature).
En Python : `Archives.calque_parent`, `.calque_path`, `.calque_type`, `.calque_members(calque, type_node=None)`, `.is_in_calque`,
`.in_calque_many`, `.resolve_name`, `.resolve_name_in`, `.resolve_name_as`, `.denotations`, `.denotations_in`, `.span`, `.span_line`,
`.source`, `.render_node(node, version=None)`, `.links_in_family`, `.sources_in_family`, `.weight_in_family`, `.callers`.

## D138 — La forme d'un composé : `form_key`, `form_leaves`, `FormIndex` `✅` · codé (1er novembre 2026)

**Le manque.** La « forme » d'un nœud (M1, PLAN-INTELLIGENCE) : son type, ses rôles (rangs compris) et la forme de chacune de ses parties, à
toute profondeur, SANS ses feuilles de texte ; deux nœuds de même forme ne diffèrent que par leurs feuilles (`logging.getLogger(name)` et
`os.path.join(a)` : appel d'un attribut d'un nom, un argument qui est un nom). `matching` ne sert pas : chaque occurrence est unique par
son `octet` (D74), deux appels ne partagent aucune partie au-dessus des feuilles. P2 calculait les formes hors de takalaya
(`code-*.index/places.npy`).

**Décidé.** Trois lectures génériques (`src/form.rs`, sur le trait `Read` + le trait `Names` pour les noms et les étendues, donc les mêmes
sur `Takalaya`, `Archive`, `Archives`) :
1. **`form_key(composé, rôles_fixés) -> Option<u64>`** : l'empreinte stable (FNV-1a 64 puis le mélange `fmix64`, écrite dans takalaya, jamais
   une bibliothèque : une clé se sauve) de : « compound », le NOM de la tête, le nombre de parties, puis chaque (nom du rôle, clé de la
   partie) triés par nom de rôle puis clé. Une partie qui est une notion ou un nombre vaut la constante `□` (`LEAF_KEY`), sauf si son rôle
   est dans `rôles_fixés` : alors l'empreinte de son nom (« value », « lecture »). Une partie qui est un calque (une `lambda`, une
   compréhension) vaut l'empreinte de « calque » et du nom de son type (son contenu n'est pas lu). Les parties `dans` (l'ancrage, D64) et
   `octet` (D74) ne comptent pas : elles disent où est l'occurrence, pas ce qu'elle est. Une notion ou un calque rend rien.
   **Des noms, pas des ids** : la clé est la même d'une base à l'autre (T11.69 : deux bases dont tous les ids du schéma diffèrent, même clé).
   `rôles_fixés` : les attributs à valeur fermée que l'appelant choisit (`attribut:contexte` : une lecture et une écriture de `x` sont deux
   formes ; `attribut:sorte` d'un littéral ; `attribut:résolution` d'un appel) — takalaya ne sait pas distinguer un attribut fermé d'un nom
   (les deux sont des notions ; le schéma Python n'écrit pas de règle `parmi`). Les clés calculées avec deux listes différentes ne se
   comparent pas.
2. **`form_leaves(composé, rôles_fixés) -> Vec<NodeId>`** : les feuilles libres, dans l'ordre du texte (D140), hors `dans`, `octet` et
   rôles fixés ; un calque en partie n'en donne aucune. C'est le vecteur que Cortex compare (« à au plus 2 feuilles près »).
3. **`FormIndex`** : l'index de toute une base : `form_index(rôles_fixés)` sur `Takalaya` et `Archive` (`FormIndex::build` : chaque id de 1 à
   `allocated`, un mémo par id : chaque composé calculé une fois) ; `key_of(composé)`, `nodes_of_form(clé, limite)` (par id croissant),
   `count_of_form(clé)`, `len`, `fixed_role_names` ; `save(chemin)` / `FormIndex::open(chemin)` : un fichier à côté de la base (`TKFORM01`, les
   noms des rôles fixés, puis deux tableaux triés (clé, nœud) et (nœud, clé), 24 octets par composé), déterministe (deux constructions =
   les mêmes octets ; T11.69). Sur `Archives` : `form_index` rend `FormIndexes` (un par base), `nodes_of_form` rend les composés de toutes
   les bases en ids globaux, `key_of`, `save(chemins)`, `FormIndexes::open(chemins)`. L'index n'est PAS dans le format `.rkyv` : rien à
   reconstruire ; il se construit à la demande ou se relit.

**Cas concret** (T11.69, `log.py` : `logger = logging.getLogger(__package__)` puis `y = mod.func(b)`) : `form_key(appel_1, [contexte])` =
`form_key(appel_2, [contexte])` ≠ `form_key(affectation_1, …)` ; `form_leaves(appel_1, [contexte])` = `[logging, getLogger, __package__]` ;
sans rôle fixé : `[logging, lecture, getLogger, lecture, __package__, lecture]` ; `nodes_of_form(clé)` = `[appel_1, appel_2]` ; la cible
(`écriture`) et l'objet (`lecture`) ont la même forme sans rôle fixé, deux formes avec `contexte` fixé. Sur `code-stdlib.rkyv` (T11.73,
release) : 797 859 composés indexés en **656 ms** (653 ns par id), 19,1 Mo sauvés en 26 ms, relus en 28 ms ; `nodes_of_form` 1,5 µs ;
`form_key` à la demande 4,1 µs par composé ; la forme de `logger = logging.getLogger(__package__)` a 2 207 composés dans la stdlib.
En Python : `form_key(compound, fixed_roles)`, `form_leaves`, `form_index(fixed_roles) -> FormIndex` (le GIL relâché sur l'archive),
`FormIndex.open / save / key_of / nodes_of_form(key, limit=None) / count_of_form / len() / fixed_role_names()`, `FormIndexes` pareil avec
`base_count()`.

## D139 — La recherche par mot dans les noms : `search_words` `✅` · codé (1er novembre 2026)

**Le manque.** `denotations(texte)` cherche le texte exact : « logger » ne trouve ni `getLogger` ni `setup_logging`. P2 avait son index des
mots (`mots.npy`).

**Décidé.** `words_of(nom)` (`src/form.rs`) : les mots d'un nom en minuscules — un morceau s'ouvre à chaque changement de classe (lettre /
chiffre / autre), à une majuscule après une minuscule (`getLogger` → get | Logger), à une majuscule suivie d'une minuscule après une suite
de majuscules (`HTTPServer` → HTTP | Server) ; tout ce qui n'est ni lettre ni chiffre coupe et est jeté (`_`, `.`, `/`) ; les lettres
accentuées sont des lettres (`écrire_opération` → écrire, opération) ; le nom entier en minuscules en plus. `search_words(mot, limite)` sur
`Takalaya`, `Archive`, `Archives` : les nœuds dont un nom (dans la langue des textes) a ce mot parmi ses mots : pour chaque étiquette qui le
contient, ses dénotations de portée (`scoped_by_label` : un nom lié dans un calque — une fonction, une variable, un fichier) ET ses
dénotations de la base (`denotes` : une notion, le texte d'une feuille). Résultat : `[(calque ou rien, nœud, nom)]`, trié par (longueur du
nom en caractères, nom, portée avant base, calque, nœud), sans doublon, tronqué. Un mot vide ou fait de blancs rend `[]` ; la casse de la
question ne compte pas ; un morceau n'est pas un préfixe (« logg » ne trouve rien). L'index des mots (mot → étiquettes) est construit au
premier appel : sur l'archive un `OnceLock` (l'ouverture reste à ~0 ms) ; sur la base chargée un cache refait quand la langue a reçu des
étiquettes (elles ne font que s'ajouter). Sur `Archives` : l'union des bases, globalisée, retriée.

**Cas concret** (T11.70) : `search_words("logger")` sur `log.py` rend `[(log.py, la cible « logger »), (rien, la notion « logger »), (log.py,
la fonction getLogger), (rien, la notion « getLogger »), (other.py, other_logger)]` ; `search_words("LOGGER")` la même liste ;
`search_words("getlogger")` les deux `getLogger` (le nom entier). Sur `code-stdlib.rkyv` : la première recherche **331 ms** (construit
l'index : 263 553 étiquettes), les suivantes 1,8 ms par mot (limite 50 ; des mots fréquents comme « self », « x ») ; `search_words("logger",
8)` rend `LOGGER` (`_base.py`), `Logger` (`logging/__init__.py`), `logger` (`base_events.py`…). En Python : `search_words(word, limit=None)`.

## D140 — L'ordre du texte des parties : `parts_ordered` ; `parts()` ne change pas `✅` · codé (1er novembre 2026)

**Le manque.** `parts()` rend la table de structure telle qu'elle est rangée : triée par (rôle, nœud) (D127, D128 : une table triée, pas une
liste d'écriture), donc une `affectation` rend `valeur` avant `cible#1` quand le rôle `valeur` a été créé avant le rang `cible#1`. L'ordre
d'écriture n'est gardé nulle part et ne peut pas l'être sans changer la clé (D61) ou le format ; le squelette d'un composé est son identité
(D42 : `f(a, b)` ≠ `f(b, a)` parce que les rangs sont dans les clés), pas une liste.

**Décidé.** `parts()` garde l'ordre des clés (le format et l'identité ne bougent pas). `parts_ordered(composé)` rend l'ORDRE DU TEXTE : les
parties dont l'étendue (`span`) est contenue dans celle du composé (même fichier, début ≥ son début, fin ≤ sa fin), triées par (début, fin,
rôle, nœud) ; puis les autres (l'ancrage `dans`, l'`octet`, les notions sans étendue, un calque englobant) dans l'ordre des clés. Un composé
sans étendue (la prose) rend `parts()` tel quel ; un nœud qui n'est pas un composé rend `[]`. Sur `Takalaya`, `Archive`, `Archives`.

**Cas concret** (T11.68 ; `code-stdlib.rkyv`, `logger = logging.getLogger(__package__)` dans `log.py`) : `parts(197750)` = `[dans, octet,
valeur, cible#1]` ; `parts_ordered(197750)` = `[(cible#1, 197744), (valeur, 197749), (dans, log.py), (octet, 84)]`. Coût : 3,4 µs par
composé (une lecture d'étendue par partie).

## D141 — L'appartenance à un calque sur `Archive` et `Archives`, et pour une liste : `in_calque_many` `✅` · codé (1er novembre 2026)

**Le manque.** `is_in_calque` existait sur `Takalaya` et dans `ArchivedView` (Rust) mais pas dans la classe Python `Archive`, ni sur
`Archives` ; le filtre par projet de `chercher` (`recherche.py`) reposait sur la contiguïté des ids d'un projet (une base écrite projet par
projet), ce qui casse dès qu'un projet est écrit en deux fois.

**Décidé.** `is_in_calque(nœud, calque)` sur les trois classes (transitif par `dans` : `calque::is_in_subtree`, le chemin contient le calque ;
un nœud est dans lui-même, un id inconnu n'est que dans lui-même). `in_calque_many(nœuds, calque) -> Vec<bool>` : un verdict par nœud en un
appel ; chaque chaîne de parents remontée jusqu'au calque, à un nœud déjà jugé (un mémo : deux nœuds d'un même fichier ne remontent le
dossier qu'une fois) ou à la racine. Sur `Archives` : un nœud d'une autre base que le calque est dehors.

**Cas concret** (T11.71) : `in_calque_many([appel, getLogger, log.py, stdlib, schéma, « logging », other.py], log.py)` = `[vrai, vrai, vrai,
faux, faux, faux, faux]` ; `both.in_calque_many([0 << 40 | appel, 1 << 40 | appel], 1 << 40 | log.py)` = `[faux, vrai]`. Sur
`code-stdlib.rkyv` : 10 000 nœuds en 15,7 ms (19,6 ms un à un). En Python : `is_in_calque(node, calque)`, `in_calque_many(nodes, calque)`.

---

# 24. Les lectures demandées par les agents P1 et P3 (1er novembre 2026, au soir) — D142 à D146

Source : deux besoins de l'agent P1 (génération typée, `poc/pilote/code_typee.py`) et trois de l'agent P3 (générateur de trous,
`poc/trous/`), transmis pendant le chantier de la partie 23. Code : `src/calque.rs` (`visible_stages`, `visible_names`), `src/symbols.rs`
(`scoped_by_calque`), `src/version.rs` (`version_visible_names`, `nodes_at`), `src/archive.rs`, `src/memory/archived.rs` (`all_spans`),
`src/python.rs`. Tests T11.74, T11.75 (`tests/archive_lectures.rs`), `test_lectures_archive_code` (Python).

## D142 — Les noms visibles depuis un nœud, en une lecture : `visible_names` `✅` · codé (1er novembre 2026)

**Le manque.** P1 reconstituait la portée d'un pas par 10 à 20 appels `version_calque_members(v, calque, type)` (un par calque du chemin et
par type de symbole), puis triait lui-même — sans l'ombre (un `a` de la fonction cache le `a` du fichier) ni les règles `invisible_depuis`
/ `puis` que `resolve_name` applique.

**Décidé.** `visible_names(départ, exclus) -> [(nom, nœud, calque)]` sur `Takalaya`, `Archive`, `Archives`, et `version_visible_names(v,
départ, exclus)` sur `Takalaya` : TOUS les noms que `resolve_name` trouverait depuis le départ, dans son ordre : `calque::visible_stages`
(le même parcours que `resolve_scoped` : à chaque étage non caché, le calque puis ses importés ; après un type à `puis{C}`, les C et
arrêt) ; dans un étage, les (nom, nœud) de la portée propre du calque, triés par (nom, nœud) ; un nom déjà vu à un étage plus proche cache
les suivants. La portée d'un calque se lit dans un index inverse neuf, `Symbols::scoped_by_calque` (calque → [(langue, étiquette, nœud)]),
tenu à jour par `denote_scoped`, `undenote_scoped`, `denote_scoped_homonym`, non sauvé (`Skip` : le format ne change pas), refait à `load`
(`rebuild_scoped_by_calque`, depuis `scoped_by_label`) ; sur l'archive, un `OnceLock` construit au premier appel depuis la table archivée
`scoped_by_label`. À travers une version : la portée de chaque calque est celle de la base corrigée par les changements de noms de la
version dans l'ordre (un ajout remplace les nœuds du nom, un retrait ôte le sien : la règle de `version_scope_candidates` pour tous les
noms à la fois), le chemin lu par le lecteur de la version (calques déplacés), les règles par son résolveur. Les mots de la base entière
n'y sont pas (quand la liste n'est pas fermée par `puis`, un nom absent peut encore se résoudre dans la base : `id`).

**Cas concret** (T11.74 ; `log.py` : la fonction `getLogger` lie `name` et un `logger` local ; le fichier lie `logger`, `getLogger`,
`<lambda>` ; le projet lie `log.py`, `other.py`) : `visible_names(getLogger, [])` = `[("logger", le local, getLogger), ("name", paramètre,
getLogger), ("<lambda>", lambda, log.py), ("getLogger", fonction, log.py), ("log.py", fichier, stdlib), ("other.py", fichier, stdlib)]` — le
`logger` du fichier est caché ; pour chaque (nom, nœud) rendu, `resolve_name(nom, getLogger) == nœud` ; l'archive, une base rechargée et
`Archives` rendent la même liste. Sur `code-stdlib.rkyv` (T11.73, release) : depuis la fonction `getLogger` de `logging/__init__.py`, la
première fois (construit l'index : toutes les dénotations de portée) et les suivantes : chiffres dans le rapport. En Python :
`visible_names(from_node, excluded=None)`, `version_visible_names(version, from_node, excluded=None)`.

## D143 — Un nom défini dans une version se résout quand la version le dénote ; l'inférence du nom par le type est proposée `🔸` · partiel (1er novembre 2026)

**Le cas de P1.** Dans une version, P1 crée `nom_importé{attribut:nom: «logging»}` dans une fonction (`version_occurrence_in`) puis
`version_resolve_name(v, "logging", fonction)` rend rien (avec la règle `puis` de Python la recherche se ferme sur les natifs ; sans règle
elle tomberait sur la notion « logging » de la base) ; P1 se replie sur « nom de module standard ».

**Ce qui est vrai aujourd'hui.** takalaya ne sait pas quel rôle d'un composé est « son nom » : `attribut:nom` nomme un `nom_importé`, une
`variable`, un `paramètre`, mais pas un `nom` en lecture (qui porte le même rôle et ne lie rien). La liaison d'un nom à un nœud est une
OPÉRATION de l'analyseur (`denoter`, `vers_v3.py` ligne 411), pas une conséquence du type. Dans une version, cette opération existe
depuis D108 : `version_denote_in_calque(v, calque, nom, nœud)` — `poc/code_python/portee_neuve.py` l'appelle pour chaque variable neuve
(lignes 100 et 162).

**Décidé (partiel).** (1) Codé et testé (T11.74) : un `nom_importé` créé par `version_occurrence_in` dans la fonction puis dénoté par
`version_denote_in_calque` se résout depuis la fonction (`version_resolve_name` rend le nœud neuf), figure dans `version_visible_names`
à l'étage de la fonction, cache le nom de la base de même texte, et passe dans la base à `fold_into`. **P1 doit appeler
`version_denote_in_calque` après avoir créé le `nom_importé`**, comme `portee_neuve.py`. (2) Proposé, non codé : l'inférence « un nœud
de type T créé dans un calque lie le texte de sa partie R » demande une déclaration dans le schéma (« le rôle qui nomme un type ») : un
nouvel office réservé (`office_nom`, un id après 39) — un id réservé de plus décale tous les ids des bases existantes (une bascule, comme
D61), donc à faire au prochain changement de format, pas maintenant ; l'autre voie (apprendre les couples (type, rôle) qui lient depuis
les dénotations existantes de la base) est déterministe mais heuristique.

## D144 — Un nœud par son étendue : `nodes_at(fichier, début, fin)` `✅` · codé (1er novembre 2026)

**Le manque.** P3 retrouvait le nœud d'un trou en lisant tous les membres de la fonction et en comparant type et étendue.

**Décidé.** `nodes_at(fichier, début, fin) -> [nœuds]` sur les trois classes : les nœuds dont l'étendue est EXACTEMENT (début, fin) dans ce
fichier, par id croissant (deux nœuds de même étendue — une instruction-expression et son expression — sont rendus tous les deux ; une
étendue qui contient n'est pas une égalité). Base chargée : `Memory::spans_in(fichier)` filtré ; archive : un index fichier → [(début, fin,
nœud)] trié, construit au premier appel (`OnceLock`, depuis `ArchivedMemory::all_spans`), puis deux recherches dichotomiques.

**Cas concret** (T11.75 ; `log.py`, `logger = logging.getLogger(__package__)` aux octets 15–54) : `nodes_at(log.py, 15, 54)` = `[affectation]`,
`nodes_at(log.py, 24, 54)` = `[appel]`, `nodes_at(log.py, 15, 55)` = `[]` ; un calque avec une étendue (la lambda) est trouvé aussi ; l'archive
rend la même liste pour chaque étendue de la base. En Python : `nodes_at(file_calque, start, end)`.

## D145 — Des versions posées sur une `Archive` `🔸` · proposé, non codé (1er novembre 2026)

**Le besoin de P3.** Poser un trou (une version qui retire un sous-arbre) dans une base de 1,8 Go oblige à la charger en entier
(`Takalaya::load`, ~0,7 s par 264 Mo, donc ~5 s et ~2 Go résidents par base, par processus).

**Ce que ça coûterait.** Une version est déjà une copie sur écriture : un `Layer` (deux `Memory` creuses : `adds`, `sets`) posé sur la base
par le lecteur `Fold` (`layer.rs`), qui lit la version puis la base. Le lecteur est générique sur le trait `Read` ; `ArchivedView`
l'implémente. Il manque : (a) un `Fold` dont la base est `&dyn Read` (aujourd'hui `&Memory`) — un paramètre de type, ~20 lignes ; (b) les
tables hors `Memory` que les écritures de version touchent : les ids neufs (`IdSpace` : repartir de `allocated()` de l'archive, ou les ids
propres de D112), les noms (`version_names` lit `Symbols` natif : la portée archivée se lit déjà par `scoped_candidates` archivé, à
brancher par un trait `ScopeRead`), les textes et étendues (`span`, `source` : lus dans l'archive, écrits dans la version), les règles
(`schema::uncached(&view)` existe déjà) ; (c) `fold_into` n'a pas de sens sur une archive (lecture seule) : la version reste une
surcouche, rendue par `render_node` à travers le `Fold`. Estimation : la moitié des ~60 fonctions `version_*` de `version.rs` sont à rendre
génériques sur le lecteur ; le gain : ouvrir en 30 µs au lieu de 5 s, 0 octet résident au lieu de 2 Go, et autant de processus que de
cœurs sur la même base. À décider avec l'utilisateur : c'est un chantier d'une journée, pas une lecture.

## D146 — `visible_names` avec exclusion d'un sous-arbre `✅` · codé avec D142 (1er novembre 2026)

Le paramètre `excluded` de `visible_names` et `version_visible_names` : des sous-arbres (le trou) dont les étages ne sont pas lus et dont
les nœuds ne sont pas visibles ; le nom caché par le trou est pris à l'étage suivant, dans le même ordre que `resolve_name` sans le trou.
**Cas concret** (T11.74) : `visible_names(getLogger, [getLogger])` = `[("<lambda>", …), ("logger", la cible du fichier, log.py), ("log.py", …),
("other.py", …)]` — le `logger` local et `name` ont disparu, le `logger` du fichier réapparaît ; `visible_names(fichier, [lambda])` n'a plus
`<lambda>` ; `visible_names(getLogger, [stdlib])` = `[]`.

# 25. Le plan de fusion F1 : le nœud et son vecteur comme unité d'échange (1er novembre 2026, nuit) — D147 à D149

Source : `../docs/PLAN-FUSION.md` §2.1, §2.2, §5 (l'utilisateur : « takalaya et le modèle sont très mal couplés »). Code : `src/vectors.rs`
(neuf), `src/neighbors.rs` (neuf), `src/archive_version.rs` (neuf), `src/layer.rs` (`Read::edges_out`, `edges_in`, `FoldBase`),
`src/version.rs`, `src/archive.rs`, `src/memory/archived.rs`, `src/python.rs`. Tests T11.76 à T11.80 (`tests/vecteurs_voisinage.rs`,
`tests/archive_versions.rs`), `test_vecteurs_voisinage` et `test_versions_sur_archive` (Python). Le format `.rkyv` ne change pas.

## D147 — Le vecteur d'un nœud est un attribut de takalaya : de base dans un fichier à côté, d'activation dans une version `✅` · codé (1er novembre 2026)

**Le manque.** Le réseau de Cortex (`poc/pilote/code_etat.py`) reconstruit à chaque pas, en Python, un vecteur par « élément pointable »
depuis quelques traits écrits à la main ; rien n'est gardé entre deux pas sauf un vecteur de liaison (la dégradation v1 du 1er novembre :
le vecteur du mauvais candidat). Le plan veut que le vecteur vive avec le nœud : calculé une fois, lu par lots, et pendant une tâche une
activation posée dans la version de la tâche — rembobiner la version rembobine la pensée.

**Décidé.** (a) Le **vecteur de base** : `d` nombres en demi-précision (f16, `d` fixé par fichier à la première écriture ; 1 à 4 096
acceptés, le plan prévoit 64 à 256) par nœud, dans un fichier à côté de la base, `<base>.rkyv.vecteurs`, jamais dans le `.rkyv`. Format
`TKVEC01` (7 lettres + un octet nul) : en-tête de 32 octets (magie, d, n lignes, lignes présentes, zéros), carte de présence (un bit par
ligne, arrondie à 16 octets), table dense `n × d` f16 petit-boutiens, une ligne absente à zéro ; `n` = `allocated()` de la base (une ligne
par id alloué), donc 1 M de nœuds × d = 128 = 256 Mo + 128 Ko, et deux écritures des mêmes vecteurs donnent le même fichier octet pour
octet (T11.76b : les mêmes lignes écrites dans un autre ordre, le même fichier). Lu par `Takalaya` (chargé en mémoire par `load` si le
fichier existe, sauvé par `save` s'il est là), par `Archive` (mappé, `OnceLock`-like : ouvert à la première lecture, rien à l'ouverture de
l'archive) et `Archives` (chaque id lu dans le fichier de sa base ; deux dimensions différentes → `VectorDimension`). Écrit par lots :
`vectors_set(ids, matrice)` sur les trois classes — sur l'archive, en place dans le fichier (`MmapMut`, créé dense à la première
écriture, le `.rkyv` intact) ; lu par lots : `vectors_get(ids) -> (matrice N × d, masque de présence)` ; `vector_dimension`,
`vectors_count`, `vector_has`, `vectors_remove` (base chargée), `vectors_path`, `vectors_check` (archive). Refus : un nœud inexistant
(`Memory(NENode)`), une matrice qui n'a pas `ids × d` valeurs (`VectorShape`), une autre dimension que celle du fichier
(`VectorDimension`), d hors de 1..4096 (`BadVectorDimension`) ; un fichier illisible rend `Corrupt` à `load` et est tenu pour absent par
l'archive (`vectors_check` le dit). La conversion f32 ↔ f16 est écrite dans `vectors.rs` (arrondi au plus près, pair en cas d'égalité ;
relecture par une table de 65 536 f32).

(b) Le **vecteur d'activation** d'une version : `version_vectors_set(v, ids, matrice)`, `version_vectors_get(v, ids)` (l'activation si la
version l'a écrite — l'ouvert, puis les étapes gelées de la plus récente à la plus ancienne —, sinon le vecteur de base),
`version_vector_dimension(v)` (la base, sinon la dimension fixée par le premier lot de la version). Il suit `commit_version` (gelé avec
l'étape ; une activation seule suffit à geler une étape), `rewind_version` (l'ouvert jeté), `rewind_to` (les étapes tronquées) ; `fold_into`
le jette ; `fold_into_with(v, true)` (Python : `fold_into(v, keep_vectors=True)`) l'écrit dans les vecteurs de base, les ids d'une version
à ids propres (D112) traduits par la table de la consolidation ; une base sans vecteurs en reçoit avec la dimension de la version. Sur une
`Archive`, les mêmes fonctions valent pour une version posée sur l'archive (D149) ; `fold_into` n'existe pas là.

**Cas concret** (T11.76d). La base a `army` avec le vecteur [1, 1,125, 1,25, 1,375] (d = 4). Une tâche ouvre `v`, pose
`version_vectors_set(v, [army, dam], [10…, 20…])` : `version_vectors_get(v, [army, dam])` rend 10… et 20…, `vectors_get([army, dam])` rend
toujours 1… et (zéros, faux) ; `commit_version(v)`, puis 30… sur army dans l'ouvert, `rewind_version(v)` : on relit 10… (l'étape gelée) ;
`rewind_to(v, 0)` : on relit la base. Sur une version à ids propres : un `appel` né dans la version (id 2³¹ + k) reçoit un vecteur ;
`fold_into_with(v, true)` rend sa paire (2³¹ + k, id de base) et `vectors_get([id de base])` rend ce vecteur. Mesures (T11.78, release,
machine à charge 10) : 1 M × 128 : f32 → f16 466 ms, table 100 ms, `save` 256 ms, fichier 256 125 040 octets ; `VectorsFile::write` en place
205 ms (le même fichier que `save`) ; ouverture du fichier 29 µs ; `get_many` de 2 000 lignes 71 µs, plus f16 → f32 par le calcul 1,06 ms
→ par la table ~0,1 ms (chiffre dans le rapport). En Python : `vectors_set(nodes, matrix, version=None)` (`matrix` : tout tampon
`float32` — `numpy.ndarray`, `array.array("f")` —, aplati ligne par ligne), `vectors_get(nodes, version=None) -> (bytes float32 N × d,
list[bool])`, `vector_dimension()`, `vectors_count()`, `vector_has(node)`, `vectors_remove(node)`, `version_vector_dimension(version)`,
`fold_into(version, keep_vectors=False)` ; sur `Archive` en plus `vectors_path()`, `vectors_check()` ; sur `Archives` `vectors_get` /
`vectors_set` par ids globaux.

## D148 — Le voisinage par lots : `neighbors(ids, families, limit, incoming)` sur les trois classes `✅` · codé (1er novembre 2026)

**Le manque.** Pour une fonction `f` avec 12 appelants dans 4 fichiers, `code_etat.py` pose une dizaine de questions par nœud
(`parts`, `links_typed`, `callers`, `calque_members`, `sources_in_family`…) et aplatit en traits : « l'appel n° 7 est dans la fonction
n° 3 » devient trois traits séparés, rien ne relie les appelants entre eux. Le réseau du plan (PLAN-FUSION §2.3) propage sur le graphe : il
lui faut, pour N nœuds, leurs arêtes avec le rôle et la famille, en une lecture.

**Décidé.** Deux lectures de plus dans le trait `Read` (donc sur `Memory`, le pli d'une version, `View`, `ArchivedView`) : `edges_out(n)`
et `edges_in(n)` — toute la table sortante / entrante d'un nœud, toutes familles, dans l'ordre des clés (famille, rôle, cible | source), en
(famille, rôle, nœud, compte) ; sur l'archive `ArchivedMemory::all_out` / `all_in`. Puis `neighbors::neighbors_of(lecteur, ids, familles,
limite, entrantes)` → `[(source, rôle, cible, famille)]` : pour chaque nœud, dans l'ordre donné, ses arêtes sortantes (le nœud est la
source) de compte positif, filtrées par famille (toutes si rien), au plus `limite` ; puis, si `entrantes`, ses arêtes entrantes (le nœud
est la cible), mêmes filtres, même borne — la borne vaut par nœud et par sens. Les arêtes de structure d'un composé retiré (compte 0,
`version_retire`) ne sont pas rendues, comme dans `exits` (le compte du composé est lu une fois par requête). Un nœud inconnu rend rien ;
un nœud répété est rendu deux fois. Exposé sur `Takalaya` (`neighbors`, `version_neighbors`), `Archive`, `Archives` (ids globaux : les
rôles du vocabulaire et les réservés accordés par le nom, D60 ; un rôle de SCHÉMA — `fonction`, `argument#1` — garde l'id de sa base,
comme toute lecture rendue par `Archives`, D137 : comparer par `name`). Forme compacte `pack` / `pack_global` : 16 (32) octets par
arête, quatre `uint32` (`uint64`), pour numpy.

**Cas concret** (T11.77, le cas du plan en petit : `f` définie dans `a.py`, appelée trois fois dans `a.py` et une fois dans `b.py`) :
`neighbors([f], [structure], None, incoming=True)` = `[(lecture_de_x, dans, f, structure), (appel_1, fonction, f, structure), (appel_2, …),
(appel_3, …), (appel_4, …)]` — l'occurrence ancrée dans `f` (sa partie `dans`), puis les quatre `appel{fonction: f}` par id croissant ;
`neighbors([f], [stats], None, False)` = `[(f, fonction, appel (le type), stats), (f, corps#1, lecture_de_x, stats)]` (la projection D44,
puis le corps). Sur la prose : `build{agent: army, patient: dam}` (3) et `army →assoc→ cat` (1) : `neighbors([army], None, None, True)` =
`[(army, agent, build, stats), (army, assoc, cat, stats), (army, est, notion, nature), (e, agent, army, structure)]`. L'archive rend la
même liste que la base pour chaque id (T11.77, les deux bases entières) ; à travers une version, `version_accumulate` s'y voit et
`version_retire` en retire le composé. Mesures (T11.78, release, `code-stdlib.rkyv` en lecture seule, charge 10) : 2 000 composés,
sortantes : 12 580 arêtes en 348 µs (28 ns par arête) ; sortantes + entrantes : 15 234 arêtes en 546 µs ; 2 000 FONCTIONS (40 arêtes
chacune en moyenne : leurs membres, leurs appels) sortantes + entrantes : 80 323 arêtes en 7,5 ms (93 ns par arête, le coût est le compte
de chaque composé entrant) ; `pack` ajoute ~0,2 ms pour 15 000 arêtes. La cible « < 1 ms par tour » tient pour 2 000 nœuds ordinaires, pas
pour 2 000 fonctions riches : à mesurer sur les vrais lots de F2. En Python : `neighbors(nodes, families=None, limit=None, incoming=False,
version=None) -> list[(source, role, target, family)]`, `neighbors_packed(…) -> bytes` (`numpy.frombuffer(b, dtype=numpy.uint32).reshape(-1,
4)` ; `uint64` sur `Archives`).

## D149 — Des versions posées sur une `Archive` : `Fold` générique sur sa base, l'export des opérations à la place de `fold_into` `✅` · codé, sous-ensemble (1er novembre 2026)

**Le besoin** (D145, estimé la veille). Poser un trou (P3) ou une tâche (F2) dans une base de 1,8 Go obligeait à la charger
(`Takalaya::load` : ~5 s, ~2 Go résidents par processus) ; l'archive mappée s'ouvre en quelques dizaines de microsecondes mais ne portait
aucune version.

**Décidé.** (1) Le pli devient générique sur sa base : `Fold<'a, B: FoldBase + ?Sized = Memory>` (`layer.rs`) ; le trait `FoldBase: Read`
porte les cinq accès bruts que `Fold` faisait sur `&Memory` — `base_exists`, `base_find` (le hash-consing), `base_out_get`, `base_out_range`
et `base_in_range` (une plage (famille, rôle) parcourue par rappel, sans copier la plage : `merge_with_base` fusionne la plage de la base et
les clés des calques comme avant, D96) — implémenté par `Memory` et par `ArchivedView` (`ArchivedMemory::out_range_visit`, `in_range_visit`,
`out_get`). `stack_compound` et le `Renderer` (`RenderBase::Reader: FoldBase`, `fold: Option<Fold<'t, B::Reader>>`) suivent : le même code de
pli, de création de composé et de rendu lit la base chargée ou le fichier. Le paramètre a une valeur par défaut : `Fold<'a>` reste
`Fold<'a, Memory>` partout (un seul appel de test à adapter, `&*base` pour un `Arc<Memory>`). (2) `src/archive_version.rs` : une
`ArchiveVersion` = le point d'attache, des étapes gelées (`Arc<Layer>` + remplacements, textes, noms, calques créés, nœuds touchés, noms des
nœuds neufs, journal), l'ouvert, les vecteurs d'activation (D147 b) ; rangée dans `ArchivedView` sous un verrou (`Mutex` : l'archive reste
partageable entre fils) avec un compteur d'ids commun qui repart de `allocated()` (la base ne grandit pas : aucun id n'est repris ; deux
versions de la même archive ne se donnent jamais le même id). Les mêmes noms que sur `Takalaya` : `open_version(calque)`, `open_versions`,
`version_calque`, `drop_version`, `commit_version`, `rewind_version`, `rewind_to`, `version_step_count` ; écritures `version_compound_in`,
`version_occurrence_in` (l'octet de naissance D91 est un nœud de la version, de valeur `−id`, nommé par `version_name`), `version_accumulate`,
`version_set`, `version_fact`, `version_retire`, `version_replace`, `version_set_text`, `version_create_calque`,
`version_denote_in_calque` ; lectures `version_exists`, `version_is_compound`, `version_head`, `version_parts`, `version_compound_count`,
`version_numeric`, `version_weight`, `version_links_typed`, `version_links_in_family`, `version_sources_in_family`, `version_matching`,
`version_is_calque`, `version_calque_parent`, `version_calque_path`, `version_calque_type`, `version_calque_members`, `version_name`,
`version_span`, `version_resolve_name`, `version_visible_names`, `version_exits`, `version_neighbors`, `version_render_node`,
`version_render_source`, `version_vector_dimension`, `version_vectors_set`, `version_vectors_get` ; les refus de la façade (`NotACalque`,
`OutsideVersion`, `Memory(NENode)`, `Schema(…)`, `Symbol(ScopeTaken)`, `NoStep`, `NoVersion`), les règles lues par `schema::uncached` sur le
pli, la portée de l'archive par `label_of` / `scoped_candidates` / `scope_index` corrigée par les noms de la version (la règle de D108).
(3) **`fold_into` n'existe pas sur une archive** (lecture seule) : `version_operations(v)` rend le journal des écritures, dans l'ordre
(`Operation::{CompoundIn, OccurrenceIn, Accumulate, Set, Fact, Retire, Replace, SetText, CreateCalque, DenoteInCalque}`), à rejouer sur la
base chargée par qui veut garder le travail, en traduisant les ids nés dans la version au fil des créations (T11.79 le fait et compare les
rendus). En Python : les mêmes méthodes sur `Archive`, `render_node(node, version=None)`, `render_source(file_calque, version=None)`,
`version_operations(version) -> list[dict]`.

**Non repris, consigné** : la reconstruction des parents après un remplacement (D78 : `version_replace` note le remplacement, le rendu
l'applique, les composés qui contiennent l'ancien nœud ne sont pas recréés) ; le renommage et le déplacement de calque (D108, D123) ; les
règles écrites dans une version (D85) ; les versions sur `Archives` (plusieurs bases) ; `version_structure_parent`.

**Cas concret** (T11.79 ; la fixture : `f` définie dans `a.py`, appelée trois fois dans `a.py`, une fois dans `b.py`, sauvée puis ouverte en
archive) : `open_version(Some(a.py))` → 0 ; `version_occurrence_in(0, f, nom, {attribut:nom: «y», contexte: lecture})` → un id ≥
`allocated()`, inconnu de l'archive et de la version 1 ; `version_denote_in_calque(0, f, "y", occ)` → `version_resolve_name(0, "y", f)` = occ,
`version_visible_names(0, f)[0]` = ("y", occ, f), le trou `[f]` le cache, l'archive répond toujours la notion « y » ; `version_create_calque(0,
a.py, fonction, "g")` → `version_calque_members(0, a.py, fonction)` = [f, g] ; `version_retire(0, appel_1)` → compte 0, trois appelants dans
`version_neighbors`, quatre dans l'archive ; `version_set_text(0, occ, "y")` + `version_replace(0, x_du_2ᵉ_appel, occ)` →
`version_render_node(0, appel_2)` = `f(y)`, `version_render_source(0, a.py)` = le texte avec `f(y)` à la place du second `f(x)` ;
`commit_version`, un texte « z » puis `rewind_version` → `f(y)` ; `rewind_to(0, 0)` → le texte de l'archive, octet pour octet ; une version
sur `a.py` refuse `b.py` (`OutsideVersion`) ; `version_operations` d'une version neuve (occurrence, dénotation, texte, remplacement) rejouées
par `Takalaya::load` + `version_*` donnent le même `render_source` ; le fichier `.rkyv` n'a pas changé d'un octet. Mesures (T11.80, release,
`code-stdlib.rkyv`, 1 004 502 ids) : ouverture de l'archive 21 µs, `open_version` 208 ns, première occurrence 5,7 ms puis 192 µs par
occurrence (les règles rerésolues à travers le pli), `version_visible_names` 81 ms la première fois (l'index de portée) puis 162 µs,
`version_neighbors` de 200 fonctions (4 509 arêtes) 0,9 ms, `rewind_version` 31 µs.

# 26. Les lectures du calque de travail demandées par F2 et F4 (2 novembre 2026, matin) — D150 à D154

Source : `../docs/rapports-agents/2026-11-02-plan-fusion-f2-commits.md` §8, `2026-11-01-plan-fusion-f0-f2-propagation.md` §5,
`2026-11-02-plan-fusion-f4-copie-trous.md` §7 (les agents F2 et F4 du plan de fusion). Le consommateur : `poc/pilote/code_graphe.py`
(`EtatGraphe.ligne_de_noeud`, `VoisinageTakalaya`) et `poc/pilote/code_trous.py` (`_lire`). Code : `src/lines.rs` (neuf : D150, D151, D154),
`src/neighbors.rs` (`neighbors_filtered`, `Subtree`, `incoming_counts` : D152, D153), `src/layer.rs` (`Read::exists`, `in_degree`,
`edges_in_visit`, `in_slices`, `first_source_of_family`, `span`), `src/form.rs` (`Names::notion_of`, `scoped_nodes_of`), `src/archive.rs`,
`src/memory/archived.rs` (`in_slices` par recherche dichotomique, `first_link`, `first_source`, `in_visit`), `src/calque.rs`
(`parent` sans allocation), `src/archive_version.rs`, `src/python.rs`. Tests T11.81 à T11.86 (`tests/lectures_calque.rs`),
`test_lectures_calque` (Python). Le format `.rkyv` ne change pas : `code-stdlib.rkyv` et `2wiki-contextes.rkyv` se lisent telles quelles.

## D150 — La ligne d'un nœud en un appel : `node_lines(ids, requête)` `✅` · codé (2 novembre 2026)

**Le manque.** Pour construire le calque de travail d'un pas, `code_graphe.py` relisait chaque nœud par six à douze appels Python
(`Etat.lu` : `est_calque`, `type_de`, `nombre_d_appelants`, `nom_de`, `parties`, `court`, puis `role_structurel`, `profondeur`) : 47 à 56 %
du coût d'un pas de 10 à 20 ms sur les vrais fichiers (F2 §8), 4 ms par trou dont la moitié en `type_de` / `name` (F4 §7).

**Décidé.** `node_lines(ids, &LinesQuery { structure_roles, attribute_roles, name_roles, depth_type })` rend, pour N nœuds dans l'ordre
donné, N lignes de 14 entiers `u32` (`lines`), les attributs en paires (rôle, valeur) dans `attributes` et N + 1 `offsets` ; la forme compacte
`pack()` donne trois `bytes` pour numpy (`frombuffer(...).reshape(-1, 14)`, `reshape(-1, 2)`). Les champs (`F_*`) : l'id ; le **type**
(l'entrée de schéma : `type→` direct, sinon la tête si elle est un type de schéma, sinon le type de la tête) ; les **drapeaux** (1 existe,
2 calque, 4 composé, 8 étendue, 16 profondeur ancrée, 32 retiré) ; le **parent de structure**, le **rôle général** sous lui et le **rang**
(un calque → son calque par `dans` ; sinon la première tranche entrante, familles structure puis comptée, dont le rôle est de structure, et
sa première source vivante — un composé retiré est sauté) ; la **profondeur** (le nombre de pas de `calque::parent` jusqu'au plus proche
ancêtre du type `depth_type`, 0 pour un nœud de ce type ; sans type, jusqu'à la racine) ; le **calque** (`dans`) ; le **nombre de parties**
(les arêtes sortantes de compte positif, familles structure et comptée, dont le rôle est dans `structure_roles` — rien = tout rôle non
réservé hors attributs — et dont la cible n'est pas un type de schéma : la projection D44 `nom →cible#1→ affectation` n'est pas une partie ;
un composé retiré n'a aucune partie) ; le **degré entrant** (la longueur de la table entrante, toutes familles, sans la parcourir : un natif
en a des dizaines de milliers) ; le **nœud du nom** (la valeur du premier rôle de `name_roles` par priorité — `attribut:nom`, puis
`attribut:texte` —, sinon le nœud lui-même s'il a un nom, sinon 0 ; les textes se lisent ensuite par `names(ids)` en un appel) ;
l'**étendue** (fichier, début, fin). Un id inconnu rend une ligne à 0 (l'id gardé). Les rôles de la requête sont pris tels quels ou par leur
général (`argument#2` compte pour `argument`). Sur `Takalaya` (`node_lines`, `version_node_lines`), `Archive` (`node_lines`,
`version_node_lines` sur une version D149), `Archives` (`node_lines(ids globaux, GlobalLinesQuery)` : les rôles et le type de la requête sont
globaux, traduits par le nom dans chaque base, D137 ; les champs qui sont des nœuds sont globalisés ; `u64`). Pour tenir le coût : `Read`
gagne `exists`, `in_degree` (O(1) sur la base et l'archive), `in_slices` (les tranches (famille, rôle, taille) de la table entrante — par
recherche dichotomique sur l'archive : une table de 10 000 entrées sur dix rôles se résume en dix recherches), `first_source_of_family` ;
une requête garde en mémo, par rôle, son général, son rang et ses appartenances (`RoleInfo`, un tableau indexé par id pour les petits ids),
et par nœud « est-ce un type de schéma ? », le type d'une tête, la profondeur d'un calque.

**Cas concret** (T11.81, la fixture : `f` définie dans `a.py`, appelée trois fois dans `a.py`, une fois dans `b.py`). `node_lines([f, appel_1,
argument_1, x_read, a.py, projet, 999 999, x], {structure: [fonction, argument, corps], attributs: [attribut:nom, attribut:contexte], noms:
[attribut:nom], profondeur depuis fichier})` : `f` → type `fonction`, drapeaux exists | calque | étendue | ancrée, parent `a.py` par `dans`,
profondeur 1, 1 partie (`corps#1 → x_read` ; la projection `f →fonction→ appel` ne compte pas), degré entrant 5, nom `f`, étendue (a.py, 0,
23), aucun attribut ; l'appel → type `appel`, exists | composé, parent 0 (au premier niveau du fichier), 2 parties (`fonction → f`, un calque, et
`argument#1`), nom 0 ; l'argument → type `nom`, parent l'appel par `argument` rang 1, 0 partie, nom la notion « x », attributs [(attribut:nom,
x), (attribut:contexte, lecture)] ; `x_read` → parent `f` par `corps` rang 1 (une arête COMPTÉE), profondeur 2 ; `a.py` → profondeur 0,
parent le projet ; le projet → profondeur 0 non ancrée ; 999 999 → une ligne à 0 ; la notion `x` → type 0, nom elle-même, degré entrant 5.
À travers une version : un appel neuf a sa ligne (2 parties) ; après `version_retire(appel_1)`, drapeau retiré, 0 partie, et son argument n'a
plus de parent. L'archive rend les mêmes lignes que la base pour chaque id ; deux archives traduisent la requête par le nom. Sur
`code-stdlib.rkyv` (le module dist, Python) : `main` #9439 → fonction, parent #9432 (`__init__.py`) par `dans`, profondeur 1, 2 parties (`nom`,
`corps#1`), degré entrant 8, nom « main », étendue (9432, 20, 57), attribut `asynchrone = False` ; `nom` #9436 → parent #9438 (l'affectation)
par `cible` rang 1, 0 partie, nom « initialized » (#9374), attributs nom et contexte « écriture ».

**Mesures** (T11.86, release, `code-stdlib.rkyv` en lecture seule, 1 004 502 ids, machine à charge 4 à 9 : deux agents calculent à côté).
2 000 composés : **1,67 ms au mieux** (836 ns par nœud), 3,08 ms au pire d'un tour à l'autre ; 2 000 fonctions : 1,39 à 4,46 ms ; depuis Python
avec le module dist (LTO) : **1,15 ms** pour 2 000 composés. **La cible « < 1 ms » n'est pas tenue (× 1,2 à × 1,7)** ; le bruit de la machine
partagée dépasse les gains des trois passes d'optimisation (mémo des rôles, `calque::parent` et `has_edge` sans allocation sur l'archive,
tableaux indexés). Le détail des lectures brutes pour 2 000 nœuds : `edges_out` 102 µs, `in_slices` 80 µs, `compound_count` 94 µs, `span`
45 µs, `name` 58 µs, `first_source` 38 µs, `in_degree` 8 µs, `exists` 4 µs (somme ~430 µs : le reste est dans les mémos et la logique) ;
`pack` 26 à 32 µs (143 572 octets). C'est tout de même 6 à 12 appels Python par nœud remplacés par un appel pour 2 000.

## D151 — L'arête « même nom / même texte » : `name_keys`, `same_name_edges`, `nodes_with_name` `✅` · codé (2 novembre 2026)

**Le manque.** F2 §8 : « la valeur en place » (une valeur du but — `version` — nommée aussi par un nœud du fichier), le mot-clé nommé par le
message, l'ordre des arguments : rien ne reliait, dans le calque de travail, deux nœuds qui portent le même nom ; F4 §7 : les candidats de
copie ancrés sur les feuilles connues.

**Décidé.** La **clé de nom** d'un nœud (`name_key`) : la valeur de la première partie d'un rôle de `name_roles` (par priorité : `attribut:nom`,
puis `attribut:texte` ; familles structure et comptée, compte positif ; la projection D44 d'une notion vers un type est écartée), sinon le nœud
lui-même ; la clé est l'**empreinte du TEXTE** de cette valeur (`text_key`, `StableHasher`, bit 63 à 0), donc la même pour le calque `main`, la
notion « main » et chaque occurrence `main`, et la même d'une base à l'autre (D60 : les ids diffèrent, pas les textes) ; une valeur sans nom
(un nombre sans étiquette) a pour clé son id avec le bit 63 levé ; un nœud sans nom ni texte (un appel) a la clé 0 (`NO_NAME_KEY`).
`same_name_edges(A, B, name_roles)` : pour chaque a de A dans l'ordre, les b de B de même clé non nulle, b ≠ a, sans doublon ; en Python aussi
`same_name_edges_packed` (deux `uint32` par paire). `nodes_with_name(texte, name_roles, within)` : par les tables, les sources des tranches
(structure | comptée, rôle et ses rangs) de la notion du texte (`Names::notion_of`), plus les nœuds que le texte nomme dans une portée
(`Names::scoped_nodes_of` : la fonction `main`, la variable `x`), triés sans doublon, filtrés au sous-arbre de `within` (par `Subtree`, D152).
Sur `Takalaya` (+ `version_same_name_edges`), `Archive` (+ version D149), `Archives` (clés par le texte : une valeur de la base de la tâche
s'apparie aux nœuds de la stdlib ; `nodes_with_name` base par base ; `within` : sa base seule).

**Cas concret** (T11.82). Les quatre arguments `x`, la lecture de `x` dans `f` et la notion « x » ont la même clé (`text_key("x")`) ; `f` et la
notion « f » aussi ; un appel : 0. `same_name_edges([argument_1, appel_1, f], [x_read, argument_2, appel_2, argument_1, f, argument_2])` =
`[(argument_1, x_read), (argument_1, argument_2)]`. `nodes_with_name("x", [attribut:nom], Some(a.py))` = les quatre occurrences de `a.py`,
pas celle de `b.py` ; `nodes_with_name("f", …, None)` = `[f]` (la dénotation de portée) ; sans rôle de nom, seules les dénotations. À travers
une version, un argument neuf nommé « x » entre dans les arêtes. Sur `code-stdlib.rkyv` : `same_name_edges([9441], [9455, 9436, 9439])` =
`[(9441, 9455), (9441, 9439)]` (le nom de définition de `main`, sa lecture dans l'appel, la fonction elle-même) ; `nodes_with_name("main",
within=#9432)` = `[9439, 9441, 9455]`.

**Mesures** (T11.86). `same_name_edges` 500 × 500 composés : **265 à 357 µs** (1 764 arêtes ; cible < 2 ms tenue) ; `name_keys` de 2 000 :
660 à 720 µs ; `nodes_with_name("version")` 359 nœuds en 6 µs, `("len")` 2 035 en 25 µs, `("self")` 55 004 en 1,5 ms ; filtré à une fonction :
`version` 25 µs, `len` 71 µs, `self` 6,9 ms (30 ms avant le raccourci par les étendues de D152).

## D152 — Le voisinage filtré par un sous-arbre : `neighbors_filtered(…, within)` `✅` · codé (2 novembre 2026)

**Le manque.** F2 §8 : les enfants hors du sous-arbre où la version est posée étaient offerts au `délier` et refusés après coup (1 511 refus).

**Décidé.** `neighbors_filtered(ids, familles, limite, entrantes, within, incoming_limit)` = la règle de `neighbors_of` (D148) plus deux
filtres ; `within = Some(calque)` ne garde que les arêtes dont l'AUTRE bout (la cible d'une sortante, la source d'une entrante) est dans le
sous-arbre du calque. Le test d'appartenance est `Subtree` (mémo par requête) : deux raccourcis par les étendues (`Read::span`, nouvelle
méthode, lue dans la base par le pli d'une version) — un nœud dont l'étendue est dans le FICHIER `within` est dedans ; quand `within` a
lui-même une étendue (une fonction, une classe), un nœud du même fichier est dedans si son étendue est contenue dans la sienne, un nœud d'un
autre fichier remonte depuis ce FICHIER (mémo par fichier) — sinon la remontée de `in_calque_many` (D141) avec mémo par nœud. Un `within` qui
n'est pas un calque ne contient que lui-même. `neighbors_of` = `neighbors_filtered` sans filtre (mêmes listes, T11.83 sur toute la base).
Sur `Takalaya` (+ `version_neighbors_filtered`), `Archive` (+ version D149), `Archives` (`within` global : seuls les nœuds de sa base peuvent
y être). En Python : `neighbors(…, within=, incoming_limit=)` et `neighbors_packed(…)` gagnent les deux mots-clés ; `version_neighbors` aussi.
`calque::parent` et `has_edge` sur l'archive ne construisent plus de liste (`first_link`, `has`) : toutes les remontées en profitent.

**Cas concret** (T11.83). `neighbors_filtered([f], [structure], None, true, Some(a.py), None)` = la lecture de `x` (dans `f`) et les trois appels
de `a.py`, pas celui de `b.py` ; `within = b.py` → le seul appel de `b.py` ; `within = f` → la seule lecture de `x`. Les sortantes de l'appel de
`b.py` vues depuis `a.py` : `fonction → f` seulement (l'argument est dans `b.py`, la tête est un type hors de tout fichier, l'ancrage et l'octet
sont filtrés). À travers une version, un appel retiré n'y est plus. Sur `code-stdlib.rkyv` : `main` #9439 a 14 arêtes, 11 dans son fichier.

**Mesures** (T11.86). 12 fonctions de `_asyncio.py`, sortantes + entrantes : 168 arêtes en 3,7 µs sans filtre, 120 arêtes en 6,5 à 7,3 µs dans
le fichier ; 2 000 fonctions filtrées par UN fichier (le cas défavorable : 80 000 bouts d'arêtes presque tous dehors) : 458 arêtes en 9,0 ms
(16,4 à 19,1 ms avant le raccourci par les étendues ; ce qui reste est la remontée des notions, qui n'ont pas d'étendue).

## D153 — La borne par nœud sur les arêtes entrantes : `incoming_limit`, `incoming_counts` `✅` · codé (2 novembre 2026)

**Le manque.** F4 §7 : les `référence` entrantes d'un natif (`len`, `None`) se comptent par dizaines de milliers — 14 millions d'arêtes pour
60 trous — ; F4 a dû lire les sortantes seules.

**Décidé.** `incoming_limit = Some(k)` dans `neighbors_filtered` : au plus k arêtes entrantes par nœud, les k premières dans l'ordre des clés
(famille, rôle, source croissante), lues par `Read::edges_in_visit` (nouvelle méthode : la table parcourue par rappel, arrêtée dès la borne ; la
base et l'archive parcourent en place) : les arêtes au-delà ne sont jamais construites ; `limit` et `incoming_limit` se cumulent (la plus
petite vaut) ; avec `within`, les k premières DANS le sous-arbre. `incoming_counts(ids, familles)` rend à côté le nombre d'entrées de la table
entrante de chaque nœud dans les familles demandées (toutes si rien), sans la parcourir (`Read::in_slices`) : Python compare aux arêtes
rendues et sait qu'il y a eu coupe. Les comptes à 0 et les composés retirés sont comptés (la table les garde). Sur les trois classes et à
travers une version ; en Python `incoming_counts(nodes, families=None)`.

**Cas concret** (T11.84). `neighbors_filtered([f], [structure], None, true, None, Some(2))` = la lecture ancrée (`dans`) puis le premier appel ;
`Some(0)` = rien ; `incoming_counts([f], [structure])` = `[5]`, `[stats]` = `[0]`, un inconnu = 0, la notion `x` = 5 (`attribut:nom`) ; 2 rendues
< 5 comptées : la coupe se lit. Deux nœuds : deux fois k. Dans une version, un composé retiré n'est pas rendu mais reste compté. Sur
`code-stdlib.rkyv` : le natif `NoneType` (#9365) a 10 540 entrantes ; `neighbors_packed([9365], None, None, True, incoming_limit=16)` rend
21 arêtes (5 sortantes + 16).

**Mesures** (T11.86). Le natif `NoneType` (degré entrant 10 540) : 16 entrantes en **1,3 µs** ; `incoming_counts` 210 ns ; sans borne, 10 545
arêtes en 5,5 à 5,9 ms.

## D154 — La valeur la plus fréquente à chaque place d'une forme : `form_place_values` `✅` · codé (2 novembre 2026)

**Le manque.** F4 §7 : la copie non ancrée (4,9 points de la borne, 30 % des feuilles de copie) demande « à cette place de cette forme, quelle
feuille revient le plus ? » : pour la forme `x.y(z)`, la place 0 est le plus souvent `self`.

**Décidé.** `form_place_values(index, clé, place, rôles_fixés, k, échantillon)` : les composés de la forme (`FormIndex::nodes_of_form(clé,
échantillon)` : les `échantillon` premiers par id, tous si rien), la feuille à `place` de chacun (`form_leaves` avec les mêmes rôles fixés que
l'index), comptée ; triées par compte décroissant puis id croissant, les k premières ; rend aussi le nombre de composés lus. Sur `Takalaya`
et `Archive` avec un `FormIndex` de la base (construit ou relu) ; en Python `form_place_values(index, key, place, fixed_roles, k=None,
sample=None) -> ([(valeur, compte)…], lus)`. Pas sur `Archives` (un `FormIndexes` par base : à faire si F4 en a besoin).

**Cas concret** (T11.85). La forme des quatre appels `f(x)` : place 0 → `[(x, 4)]`, 4 lus (la fonction `f` est un calque : pas une feuille ; le
contexte est fixé) ; place 1 → `[]` ; échantillon 2 → `[(x, 2)]`, 2 lus ; une clé inconnue → `[]`, 0. Sans rôle fixé, la place 1 est `lecture`.
Cinq occurrences `nom` de `x` et une de `y` : `[(x, 5), (y, 1)]`, `k = 1` → `[(x, 5)]`. Sur `code-stdlib.rkyv` : la forme la plus fréquente
parmi 2 000 composés (269 538 composés), 2 000 lus : place 0 = `self × 196`, `_fields × 124`, `_field_types × 111`, `type × 34`, `errors × 34`.

**Mesures** (T11.86). L'index des formes de la stdlib : 797 859 composés en 625 à 630 ms (D138, inchangé) ; `form_place_values` sur 2 000
composés lus : 0,83 à 0,98 ms (forme de 269 538 composés), 1,9 à 2,1 ms (forme de 58 925 : des appels plus profonds).

# 27. Les lectures demandées par F3, F2-corrections et P4 (2 novembre 2026, midi) — D155 à D159

Source : `../docs/rapports-agents/2026-11-02-plan-fusion-f3-erreurs-notes.md` §9 (les faits de P4 dans le voisinage, l'arête « même nom »
sur le texte d'une note), `2026-11-02-plan-fusion-f2-corrections.md` §6 (la colonne « entrantes par rôle », le texte court par lot, `name_keys`
d'un nœud neuf), `2026-11-01-plan-intelligence-p4-environnement.md` §8 (une version sur la tête d'une autre, une partie de fait qui suit la vie
de sa cible). Le consommateur : `poc/pilote/code_graphe.py` (`VoisinageTakalaya`, `ligne_de_noeud`), `code_graphe_erreurs.py` (`ligne_de_fait`),
`poc/reflexion/environnement.py` (`Journal`, `essais`). Code : `src/lines.rs` (D155 à D157), `src/version.rs` (`VersionNames`, les drapeaux,
`fork_version`, `version_parts_alive`), `src/archive_version.rs` (`ArchiveVersionNames`, les mêmes lectures sur une version d'archive),
`src/layer.rs` (D155 : les lectures du pli pour un nœud que la version ne touche pas ; `Layer: Clone`), `src/memory/` (`Memory: Clone`),
`src/python.rs`. Tests T11.87 à T11.92 (`tests/lectures_reflexion.rs`), `test_lectures_reflexion` (Python). Le rapport complet :
`../docs/rapports-agents/2026-11-02-takalaya-lectures-reflexion.md`. **Le format `.rkyv` ne change pas** : toutes les bases se lisent telles quelles.

**Vérification demandée (le point 4 de la commande) : `in_calque_many` (D141) et le module dist.** Le module `code/target/dist/libtakalaya.so`
construit le 2 novembre à 07 h 28 expose `in_calque_many` sur les trois classes (`Takalaya`, `Archive`, `Archives` : vérifié en chargeant le `.so`
par son chemin). Ce qui ne l'a pas, c'est le module GELÉ de la réflexion, `poc/data/reflexion/takalaya-b25387d/takalaya.so` (commit du 28 octobre,
D135), que `poc/reflexion/module.py` charge par son chemin : il n'a ni `in_calque_many`, ni `neighbors`, ni `node_lines`, ni `version_neighbors`.
Rien à rétablir côté takalaya ; le rapport F2-corrections §6 parle de ce module gelé. Le branchement passe par un changement du commit gelé
(décision Cortex, pas takalaya).

## D155 — Le voisinage et les lignes d'une version de la base chargée, faits compris, et le pli sans copie pour les nœuds non touchés `✅` · codé (2 novembre 2026)

**Le manque.** Les faits de P4 (`note{sorte, cible, valeur}`, `erreur_de_test{exception, message, cible, site, cadre}`, `cadre_d_erreur`,
`valeur_locale`) sont écrits par `Journal.ecrire` dans une version à ids propres (D112, ids ≥ 2³¹) posée sur le calque `tâches` de la base
CHARGÉE (`Takalaya`, pas une `Archive`). `VoisinageTakalaya` lit une archive mmap de la base : il ne voit pas ces faits ; le pilote les lit par
`env.parties` → 3 à 30 appels Python par fait et par pas (F3 §9). Côté takalaya, `neighbors(…, version=v)` existait (D148) mais sans le nom
qu'`Archive` lui donne (`version_neighbors`), sans `names` / `name_keys` / `nodes_with_name` / `incoming_counts` à travers une version, et —
découvert en mesurant — **le pli (`Fold`) lisait toute la table entrante d'un nœud pour `in_degree`, `in_slices`, `edges_in_visit`,
`first_source_of_family` (les défauts du trait `Read`) et recopiait la table sortante dans `merged_out` pour `edges_out`** : sur
`code-cortex.rkyv` chargée, `version_neighbors` de 64 nœuds (dont le type `appel`, 100 000 entrantes) prenait 7,0 ms et `version_node_lines`
16,9 ms, contre 48 µs pour la lecture nœud par nœud.

**Décidé.** (1) `Fold` spécialise `edges_out`, `edges_in`, `in_degree`, `edges_in_visit`, `in_slices`, `first_source_of_family` : quand AUCUN
calque de la pile n'a d'entrée pour ce nœud dans la direction lue (`Fold::out_touched`, `Fold::in_touched` : les tables `adds` / `sets` du nœud
sont absentes ou vides), la lecture est celle de la base (`FoldBase: Read`), sans copie ni pli — le cas de presque tous les nœuds d'un calque de
travail : une version n'écrit que ses faits et leurs cibles. Un nœud touché garde le pli complet (`merged_out`, `merged_in`). (2) Sur
`Takalaya` : `version_incoming_counts(v, ids, familles)`, `version_node_names(v, ids)` (les noms vus par la version, D156) ; au pont Python,
les noms d'`Archive` : `version_neighbors`, `version_neighbors_packed`, `version_node_lines`, `version_names`, `version_name_keys`,
`version_nodes_with_name`, `version_incoming_counts`, et le mot-clé `version=` sur `names`, `name_keys`, `nodes_with_name`, `incoming_counts`,
`short_texts` (sur `Takalaya` et sur `Archive`). (3) Un fait écrit dans la version est une arête ENTRANTE du nœud du code qu'il vise
(`(note, cible, appel_1, structure)`) et ses parties sont ses arêtes sortantes : UN appel `version_neighbors(v, calque, incoming=True)` rend les
parties `cible` / `site` / `cadre` / `locale` de tous les faits du calque et les faits qui visent chaque nœud du code.

**Cas concret** (T11.87 ; la fixture `f` / `a.py` + un schéma `schéma:réflexion` déclaré comme celui de Cortex : types `tâches`, `tâche`, `note`,
`erreur_de_test`, `cadre_d_erreur`, `valeur_locale`, rôles `sorte`, `cible`, `valeur`, `site`, `exception`, `message`, `fichier`, `ligne`, `niveau`,
`nom`, `cadre`, `locale` — des entrées de schéma, pas les réservés `CIBLE` / `SORTE` des règles, D76). `open_version_with(Some(tâches), true)` → la
version 0 ; `version_create_calque(0, tâches, tâche, "tâche:1")` → un calque ≥ 2³¹ ; `note = version_compound_in(0, tâche:1, note, {sorte:
«hypothèse», cible: appel_1, valeur: «x»})`. `version_neighbors(0, &[note], Some(&[structure]), None, false)` = `[(note, kind, note_type),
(note, sorte, hypothèse), (note, cible, appel_1), (note, valeur, x), (note, dans, tâche:1)]` ; `neighbors(&[note], …)` sur la base = `[]`, et la
version du code (une autre pile) = `[]`. `version_neighbors(0, &[appel_1], Some(&[structure]), None, true)` = les arêtes de la base de `appel_1`
plus `(note, cible, appel_1)` et `(erreur, site, appel_1)` ; `version_incoming_counts(0, &[appel_1], Some(&[structure]))` = celui de la base + 2.
`version_node_lines(0, &[note, cadre, locale, erreur, tâche:1, f, appel_1, 999 999 999], q)` : la note → type `note`, drapeaux
`exists | compound | new`, calque `tâche:1`, 3 parties (`sorte`, `cible`, `valeur` ; l'ancrage `dans` n'en est pas une) ; le cadre 4 parties, l'erreur
5 ; `tâche:1` → `calque | new`, nœud du nom = lui-même (D156) ; `f` → pas `new`, entrantes `[4, 1]` (D157 : 4 `appel{fonction: f}`, 1 fait `cible`) ;
l'inconnu → une ligne à 0 et `[0, 0]`. `version_node_names(0, &[tâche:1, x, note])` = `[Some("tâche:1"), Some("x"), None]`.

**Mesures** (T11.92, release, `code-cortex.rkyv` CHARGÉE — `Takalaya::load` en 0,51 à 1,13 s, 704 143 ids —, la fonction `cle` de `interface_jeu.py`
(226 appelants) et son calque de travail de 64 nœuds : la fonction, son fichier, ses membres, ses appelants, les cibles de ses membres, plus
10 faits P4 dans une version à ids propres ; machine à charge 10 à 15, deux agents calculent à côté). **`version_neighbors` (sortantes + entrantes, 16 entrantes au plus par nœud) : 2 420 arêtes en 104 à 232 µs ; `version_node_lines` : 64 lignes en 233 µs ; `version_node_names` 40 noms 2,3 µs ; `version_short_texts` 54 textes 6,5 µs — 346 µs pour les quatre lectures d'un pas.** Avant les raccourcis du pli : 7,0 ms +
16,9 ms. Le témoin nœud par nœud (`version_parts` + `version_calque_type` + `name` + `span` par nœud, `name` + `version_calque_type` par partie :
494 appels Rust) : 46 à 50 µs, pour 64 nœuds et leurs parties sans arêtes ni attributs ni drapeaux — depuis Python ce sont 494 traversées du pont au lieu de 4.

## D156 — Les noms vus par une version : `VersionNames`, `version_name_keys`, `version_nodes_with_name`, `name_key_of_text` `✅` · codé (2 novembre 2026)

**Le manque.** `name_keys` (D151) rend l'empreinte du texte de la valeur de nom d'un nœud, lue dans la base : un nœud NEUF de la version (un `nom`
créé avec `attribut:nom: «version»`, un calque créé « g ») rendait `NO_NAME_KEY` (0) ou, à travers `version_same_name_edges`, une clé calculée
avec les noms de la base seule ; `VoisinageTakalaya.memes_noms` séparait donc les nœuds de la base (clé = empreinte) des nœuds neufs (clé =
chaîne Python) et ne les reliait pas (F2 §6) ; le texte d'une note (« nom ») ou d'une valeur locale (« 1 ») n'avait pas de clé du tout (F3 §9).

**Décidé.** (1) `version::VersionNames` implémente le trait `Names` (D138) pour une version de la base chargée : `name_of` = la règle de
`version_name` (le dernier renommage D123, puis le calque créé D91, puis le nom de la base) ET À DÉFAUT le texte posé par `version_set_text` (un
littéral neuf « 1 » a « 1 » pour nom) ; `span_of` = la base ; `notion_of` = la base ; `scoped_nodes_of(texte)` = les (calque, nœud) que le texte
nomme dans la base, corrigés par les changements de noms de la version dans l'ordre (un ajout dans un calque remplace ce que le texte y nommait,
un retrait ôte le nœud). `archive_version::ArchiveVersionNames` fait de même pour une version sur une `Archive` (D149). Toutes les lectures
génériques de `lines.rs` à travers une version passent par là : `version_node_lines` (le nœud du nom d'un calque créé est lui-même),
`version_name_keys` (NEUF), `version_same_name_edges` (corrigé), `version_nodes_with_name` (NEUF : les tables entrantes de la notion lues à travers
le pli + la portée corrigée), `version_short_texts` (D157). (2) **La clé d'un texte** : `lines::text_key(texte)` est publique et exposée en
Python par la méthode statique `name_key_of_text(texte)` sur les trois classes : c'est exactement la clé que `name_keys` donne à tout nœud dont le
nom ou le texte est ce texte — le texte d'une note se relie aux nœuds du calque sans passer par un id.

**Cas concret** (T11.88 ; la fixture, une version à ids propres sur `a.py`). `neuf = version_occurrence_in(v, a.py, nom, {attribut:nom: x,
contexte: lecture})` : `version_name_keys(v, &[neuf, argument_1, notion x], &[attribut:nom])` = trois clés égales à `text_key("x")` ;
`name_keys(&[neuf], …)` (la base) = `[0]`. `g = version_create_calque(v, a.py, fonction, "g")` : `version_name_keys(v, &[g])` = `[text_key("g")]`.
Un `nom` neuf sans `attribut:nom` : clé 0 ; après `version_set_text(v, littéral, "1")` : `text_key("1")`. `version_same_name_edges(v, &[neuf],
&[argument_1, appel_1, x], …)` = `[(neuf, argument_1), (neuf, x)]`. `version_nodes_with_name(v, "x", &[attribut:nom], Some(a.py))` = les quatre
occurrences de la base + `neuf` ; `("g", …, None)` = `[g]` (la base : `[]`) ; `("f", …)` = `[f]`. Même chose sur une version sans ids propres, et
sur une version d'archive (Python : `a.names([g, y, f], version=av)` = `["g", "x", "f"]`, `a.name_keys([y, argument], version=av)`).

**Mesures** (T11.92). `text_key` 44 ns ; `version_nodes_with_name(v, "self", &noms, Some(cle))` 0 nœud (la fonction n'emploie pas `self`) en 331 à 357 µs — le filtre remonte les 8 585 porteurs du nom ; sans filtre, 8 585 nœuds en 205 à 224 µs.

## D157 — `node_lines` complété : les entrantes par rôle, les textes courts par lot, les drapeaux de version `✅` · codé (2 novembre 2026)

**Le manque** (F2-corrections §6). Pour remplacer `EtatGraphe.ligne_de_noeud` colonne pour colonne, il manquait à D150 : le nombre d'appelants
d'une fonction (`env.nombre_d_appelants` = `len(sources_in_family(f, stats, appelle))`), le texte court (`env.court` : la première ligne de
l'étendue, 60 caractères, « … » en soixantième), et trois drapeaux que seule la version connaît : « neuf » (`D_NEUF`), « remplacé »
(`D_REMPLACE`), « écrit par la version » (`D_ECRIT`).

**Décidé.** (1) `LinesQuery::incoming_roles: &[NodeId]` → `NodeLines::incoming: Vec<u32>` (N × K, K = le nombre de rôles demandés, dans leur
ordre ; `incoming_of(k)`) : le nombre d'entrées de la table entrante du nœud dont le rôle est le rôle demandé ou un de ses rangs
(`argument` compte `argument#1`, `argument#2`…), familles structure et comptée, lu dans `in_slices` SANS parcourir la table (la même lecture
que le parent de structure : une seule `in_slices` par nœud). `pack()` rend QUATRE `bytes` (lignes, attributs, offsets, entrantes) ; Python :
`node_lines(…, incoming_roles=[appelle])` → 4-uplet, `numpy.frombuffer(entrantes, uint32).reshape(-1, K)` ; vide sans rôle demandé.
`GlobalNodeLines` (`Archives`) pareil, les rôles traduits par le nom (un rôle absent d'une base garde sa colonne à 0). (2) `short_texts(ids,
largeur)` sur les trois classes, `version_short_texts` sur `Takalaya` et `Archive` (Python : `short_texts(nodes, width=60, version=None)`) :
pour un nœud qui a une étendue, la première ligne non vide de son texte dans la source du fichier (`cut_text` : coupée à `largeur` caractères,
les `largeur − 1` premiers + « … » au-delà — la règle de `env.court`) ; sinon son nom (`Names::name_of`, donc le texte posé par la version pour
un nœud neuf) ; rien sans l'un ni l'autre. (3) Trois drapeaux de plus dans `F_FLAGS`, levés seulement par `version_node_lines` (sur la base
chargée et sur l'archive) : `FLAG_NEW` 64 (le nœud existe dans le pli, pas dans la base), `FLAG_REPLACED` 128 (il est la clé d'un remplacement de
la version), `FLAG_TOUCHED` 256 (la version a écrit une de ses arêtes sortantes : D89 `touched`, ce que Cortex appelle « écrit par la version » ;
un nœud remplacé est aussi touché, `version_replace` réécrit ses arêtes). Les lectures sans version ne lèvent jamais ces bits.

**Cas concret** (T11.89 ; la fixture + `incoming_roles = [fonction, cible]`). `node_lines(&[f, argument_1, x, 999 999], q).incoming` = `[4, 0, 0, 0,
0, 0, 0, 0]` (f est la `fonction` de 4 appels) ; avec `[argument, argument#1]`, l'argument → `[1, 1]`. `short_texts(&[f, appel_1, x_read, x, a.py,
999 999], 60)` = `["def f(x):", "f(x)", "x", "x", "a.py", rien]` (le fichier de la fixture n'a pas d'étendue : son nom) ; `short_texts(&[f], 5)` =
`["def …"]` ; `cut_text("éèàçù", 3)` = `"éè…"`. Dans une version : `y` neuf avec `version_set_text(v, y, "y")` → `"y"` ; `g` créé → `"g"` ; la base
rend rien pour les deux. Après `version_replace(v, argument_2, y)` et `version_accumulate(v, f, corps#1, y)` : `y` → `new` ; `argument_2` →
`replaced` ; `f` → `touched` ; `appel_1` → aucun des trois ; après `commit_version`, pareil (les étapes gelées comptent). L'archive rend les mêmes
lignes et les mêmes textes que la base ; deux archives : `incoming = [4, 4]` pour `f` dans chaque base.

**La correspondance avec `ligne_de_noeud` de `code_graphe.py`** : au rapport §2 (colonne par colonne : type → `F_TYPE` + `names` ; `rôle:` →
`F_ROLE` ; rang → `F_RANK` ; profondeur → `F_DEPTH` avec `depth_type = fichier` ; `seau(parties)` → `F_PARTS` ; `seau(appelants)` →
`incoming[appelle]` ; `D_NEUF` / `D_CALQUE` / `D_REMPLACE` / `D_ECRIT` → `FLAG_NEW` / `FLAG_CALQUE` / `FLAG_REPLACED` / `FLAG_TOUCHED` ; nom →
`F_NAME_NODE` + `names` ; texte court → `short_texts`). Deux écarts restent : un calque a `F_ROLE = dans` là où Cortex met le rôle « vu » ; `D_CACHE`
est un état de la fenêtre, pas de takalaya.

**Mesures** (T11.92, T11.86). `short_texts` de 2 000 fonctions de `code-cortex` : 2 000 textes en 1,9 à 2,4 ms (1 µs par texte) ; `node_lines` de 2 000 fonctions avec deux colonnes
d'entrantes 5,8 à 9,5 ms (sans : 3,6 à 7,3 ms ; les fonctions sont des calques : `in_slices` n'était pas lu pour elles, la colonne le demande). A/B sur `code-stdlib.rkyv` (T11.86, l'archive, trois alternances du binaire du commit 63e1c3e et du nouveau, même charge 10 à 15) : ancien 3,43 / 3,51, 5,21 / 5,95, 5,19 / 5,85 ms (2 000 composés / 2 000 fonctions) ; nouveau 2,14 / 1,64, 2,05 / 1,55, 4,41 / 4,67 ms, et 1,99 / 1,43 ms sur une passe plus calme : la quatrième colonne ne coûte rien sans rôle demandé ; les 1,15 à 1,67 ms du rapport D150 étaient à charge 4 à 9.

## D158 — Une version se fourche : `fork_version(v)`, une version posée sur la tête d'une autre `✅` · codé (2 novembre 2026)

**Le besoin** (P4 §8, point 1). `essais(env, joueurs)` ouvre K versions sur le calque du code, chacune VIDE : un essai ne peut pas partir de ce
que la tâche a déjà écrit (D69 : deux versions sont deux piles qui ne se voient pas). Il faudrait « ouvrir une version sur la tête d'une autre »,
l'équivalent du `fork` d'un processus.

**L'estimation** (demandée avant de coder). Une version LIÉE à sa mère (le pli de la fille lit sa pile puis celle de la mère, en direct) demande :
un `parent: Option<VersionId>` dans `Version`, un `version_reader` qui concatène les piles (`Fold { base, layers }` est public : ~20 lignes), puis
les ~10 lectures qui lisent les tables de la version hors des `Layer` (`version_name`, `version_resolve_name`, `version_visible_names`,
`version_span`, `RenderData`, `version_files`, les vecteurs) chacune à faire remonter la lignée (une demi-journée), la même chose dans
`archive_version.rs` (une demi-journée), et la consolidation fille → mère (`fold_into_parent` : fusionner `adds` / `sets` de la fille dans l'ouvert
de la mère en gardant la sémantique de `fold_out`, adopter sa plage d'ids pour qu'elle ne soit pas redonnée tant que la mère vit : une
demi-journée), plus les tests : environ deux jours. Plus que la journée permise ; et le besoin de P4 n'est pas le lien vivant (voir la mère écrire
après la fourche) mais le point de départ.

**Décidé : la fourche par copie.** `fork_version(mère) -> fille` : `open_version_with(même calque, ids propres si la mère en a)` — la fille a sa
PROPRE plage d'ids (D112 : deux versions ouvertes ne se donnent jamais le même id ; les nœuds copiés gardent les ids de la mère, que la fille ne
redonne pas) — puis la copie de tout ce que la mère porte : ses étapes gelées (`Arc<Layer>` PARTAGÉES : rien n'est copié ; `commit_version` avant
de fourcher rend la fourche presque gratuite), son ouvert (`Layer: Clone` ; `Memory` gagne un `Clone` écrit à la main qui copie toutes les tables
et repart avec un cache de lecture vide ; `Node`, `NodeStore`, `Adj`, `Chunked` dérivent `Clone`), ses remplacements, textes, parents reconstruits,
nœuds touchés, calques créés, changements de noms, `rules_written`, vecteurs d'activation. Après la fourche, les deux versions divergent sans se
voir : ce que la fille écrit, la mère ne le voit pas, et ce que la mère écrit ensuite, la fille ne le voit pas (la différence avec une version
liée : à consigner si un usage la demande). `fold_into(fille)` verse tout dans la base : `renumbering_seed` renumérote tout id ≥ 2³¹ quelle que
soit sa plage. Pas sur `Archive` (consigné).

**Cas concret** (T11.90). La version 0 écrit `y` et remplace le second `f(x)` par `f(y)`, gèle (`commit_version`), crée `g` dans l'ouvert ;
`fork_version(0)` → 1, ids propres, calque `a.py`, 1 étape gelée ; `render_source(a.py, Some(1))` = celui de la version 0 ; `version_exists(1, y)`,
`version_name(1, g)` = « g », `version_resolve_name(1, "g", a.py)` = g. La version 1 retire le troisième appel et crée `z` : `z` est dans la plage de
la version 1, pas celle de `y` ; `version_compound_count(1, appel_3)` = 0 et `(0, appel_3)` = 1 ; la version 0 ne connaît pas `z`. La version 0 crée
`h` : la version 1 ne le voit pas (`version_resolve_name(1, "h", a.py)` = rien). `drop_version(1)` : la version 0 intacte ; `fork_version(0)` → une
nouvelle fille qui voit `h` ; elle retire `appel_3`, la version 0 est jetée, `fold_into(fille)` : `source(a.py)` = le rendu attendu avec `f(y)`,
`g` et `h` résolus dans `a.py`. `fork_version(77)` → `NoVersion(77)` ; la fourche d'une version sans ids propres n'en a pas non plus.

**Mesures** (T11.90, T11.92). La fourche d'une version de `code-cortex` dont l'ouvert porte 20 écritures : 14 à 20 µs ; après `commit_version` (l'étape gelée partagée, rien copié) : 2,7 à 3,6 µs ; sur la fixture (une étape gelée, un calque créé dans l'ouvert) : 11,5 µs.

## D159 — Une partie de fait suit la vie de sa cible : `version_parts_alive`, `version_dead_parts` ; une partie peut viser un nœud né dans une autre version `✅` · codé (2 novembre 2026)

**Le besoin** (P4 §8, point 3). Une note `note{cible: X}` écrite dans la version de la tâche vise un nœud `X` né dans la version du code (un appel
neuf) ; après `rewind_version` du code, `X` n'existe plus et rien ne le disait : `version_parts(tâche, note)` rend toujours `(cible, X)`.

**Ce qui était vrai.** `version_compound_in` refusait (`NENode`) toute partie que le pli de la version lue n'avait pas : un fait de la tâche ne
pouvait PAS viser un nœud de la version du code (deux piles). P4 §8 décrit donc un comportement souhaité, pas observé.

**Décidé.** (1) `version_compound_in` accepte une partie qui vise un nœud né dans une AUTRE version ouverte à ids propres, s'il y vit encore
(`node_alive`) ; un id qui n'existe nulle part reste refusé (`NENode`). (2) `version_parts_alive(v, fait) -> [(rôle, nœud, vivant)]` et
`version_dead_parts(v, faits) -> [(fait, rôle, nœud)]` : une partie VIT si : pour un id d'une plage de version (D112 : la plage dit à quelle
version il appartient), la version lue possède cette plage et son pli a le nœud, OU la version ouverte qui possède cette plage l'a encore dans
son pli ; pour un id de la base, s'il est dans le pli ou la base. **Le pli de la version lue ne fait pas foi pour un id d'une autre plage** : y
écrire `note{cible: X}` y a créé le MIROIR de `X` (sa table entrante dans le calque de la tâche), qui n'est pas `X` — la première version de
`node_alive` s'y trompait. (3) `version_parts` ne change pas (il rend la partie telle qu'écrite) : c'est la lecture D159 qui dit la vie.

**Cas concret** (T11.91). La version du code (ids propres) crée `appel_neuf`, gèle, crée `appel_ouvert` ; la tâche écrit `note_1{cible: f}` (la
base), `note_2{cible: appel_ouvert}`, `note_3{cible: appel_neuf}`. `version_parts_alive(tâche, note_k)` : tout vit. `rewind_version(code)` : `note_2`
→ `(cible, appel_ouvert, faux)`, `note_3` vit encore (l'étape gelée) ; `version_dead_parts(tâche, &[note_1, note_2, note_3])` = `[(note_2, cible,
appel_ouvert)]`. `rewind_to(code, 0)` : `note_3` meurt ; `drop_version(code)` : les deux mortes, `note_1` vit. Une nouvelle version du code reprend
la même plage (D112) mais n'a pas encore le nœud : la partie reste morte ; ses mêmes écritures redonnent les mêmes ids : ce qui est né à nouveau vit.
`version_compound_in(tâche, …, {cible: appel_ouvert})` après le rembobinage → `NENode`.

**Mesures** (T11.92). `version_dead_parts` de 10 faits : 4,2 à 4,5 µs (≈ 40 parties, deux versions à ids propres ouvertes).

# 28. Les lectures demandées par les tuteurs (3 novembre 2026) — D160 à D175

**De quoi on parle.** Un *tuteur* (Cortex, `docs/PLAN-TUTEUR.md`) est une lecture qui, à un pas du travail de Cortex (écrire du code, lire ou
écrire une phrase, réparer un test), rend une liste fermée d'options avec un score ; le réseau choisit dans la liste. Exemple réel : après
`m = re.match(...)`, la liste `group` 88 %, `groups` 7 %, `end` 4 %. Neuf groupes d'agents (C0, G1 à G8) ont construit 92 tuteurs le 2 novembre
et ont tout calculé en Python, faute de lectures takalaya ; chacun a écrit ce qui lui manquait dans la section « À takalaya » de son rapport
(`../docs/rapports-agents/2026-11-02-plan-code-c0-c1-successions-types.md`, `…-tuteurs-g1_code_regles.md` à `…-g8_reflexion_pilotage.md`). La
liste complète des demandes, avec qui demande quoi et pour quel tuteur, est au rapport `../docs/rapports-agents/2026-11-03-takalaya-lectures-tuteurs.md` §1.

Code : `src/tutors.rs` (neuf : toutes les lectures, génériques sur `Read` et `Names`, et leurs façades sur `Takalaya` et `ArchivedView`),
`src/archive_version.rs` (les mêmes à travers une version d'archive), `src/version.rs` (`version_write_key`, `born_in_version`), `src/calque.rs` et
`src/archive.rs` (`callers` passe par `tutors::callers_of`), `src/lines.rs` (`name_carrier` extrait de `name_key`), `src/form.rs`
(`calque_leaf_key` rendue `pub(crate)`), `src/python.rs`. Tests T11.93 à T11.101 et T11.103 (`tests/lectures_tuteurs.rs`), T11.102 (ignoré : les
mesures sur `code-cortex.rkyv` et `2wiki-contextes.rkyv`), `test_lectures_tuteurs` (Python, 22 / 22). **Le format `.rkyv` ne change pas.**

**La fixture des tests** (`tests/lectures_tuteurs.rs`, `tutors()`) : la base de code des tests D150 (le fichier `a.py` = « def f(x):\n    return
x\nf(x)\nf(x)\nf(x)\n », `b.py` = « f(x)\n », la fonction `f` appelée trois fois dans `a.py`, une fois dans `b.py`), plus ce que l'analyseur de
Cortex écrit : un lien compté `appel →appelle→ f` par appel ; le symbole `x` (le paramètre de `f`) renvoyé par deux occurrences — sa déclaration à
l'octet 6 (contexte « paramètre ») et sa lecture à l'octet 21 (contexte « lecture ») — ; le symbole `y` écrit à l'octet 14, jamais lu ; `g`
importé dans `b.py` (`g →importe→ x`) et lu ; un fichier `c.py` = « DEFAULT_VALUE = 'é'\ndef g(default_value):\n    return default_value\n » ;
deux tests `test_a`, `test_b` qui exécutent `gg` et `h` ; un fait de prose `parent{enfant: cleopatra iv, pere: antiochus ix}` (compté 2, provenance
`b.py`) et un lien `cleopatra iv →pays→ egypt` (compté 3).

## D160 — `callers(cible, rôle)` lit aussi les liens comptés du rôle `✅` · codé (3 novembre 2026)

**Le défaut** (G1). L'analyseur Python de Cortex écrit l'appel `cle(texte)` comme un composé `appel{fonction: nom «cle», argument#1: …}` — la partie
`fonction` est l'OCCURRENCE du nom, pas la fonction — et relie l'appel à la fonction par un lien compté `appel →appelle→ cle` (famille stats).
`callers(cible, rôle)` ne lisait que les parties des composés (`occurrences(cible, rôle)`) : sur `code-cortex.rkyv`, `callers(cle, appelle)` = `[]`
et `callers(cle, fonction)` = `[]`, alors que `sources_in_family(cle, stats, appelle)` trouve 226 appels.

**Décidé.** `callers` = les composés qui ont la cible en partie à ce rôle ou à un de ses rangs (comme avant) ∪ les sources d'un lien compté
VIVANT de ce rôle vers la cible (compte > 0, la source n'est pas un composé retiré) ; sauf quand la cible est un type du schéma : la projection
D44 (`notion →rôle→ type de l'occurrence`) n'est pas un appelant. Chacun avec son calque. Une seule règle, `tutors::callers_of`, pour la base, le
pli d'une version et l'archive.

**Cas concret** (T11.93). `callers(f, appelle)` = les 4 appels avec `a.py` / `b.py` et l'appel écrit dans `gg` avec `gg` ; `callers(f, fonction)` =
les 4 composés, comme avant ; `callers(appel_type, fonction)` = `[]` (la projection `f →fonction→ appel` est écartée) ; dans une version où l'appel
de `gg` est retiré, il n'est plus rendu.

**Mesure** (T11.102, `code-cortex.rkyv` mappée). `callers(cle, appelle)` : 226 appelants (226 sources) en 35 µs.

## D161 — Le texte d'un nœud quelconque : `source_of(nœud)` `✅` · codé (3 novembre 2026)

**Le défaut** (G1). `source(calque)` ne rend que le texte d'un FICHIER ; pour une fonction : `None`. Le tuteur prenait `span(f)` puis découpait
la chaîne Python du fichier par ces nombres : faux dès le premier caractère accentué, car les étendues sont des octets.

**Décidé.** `source_of(nœud)` : le texte propre du nœud s'il en a un (un fichier), sinon la tranche d'OCTETS de son étendue dans le texte de son
fichier (une coupe hors d'une frontière de caractère est lue en remplaçant les octets invalides) ; rien sans étendue. `source` ne change pas. Sur
`Takalaya`, `Archive`, `Archives`.

**Cas concret.** `source_of(f)` = « def f(x):\n    return x\n » ; `source_of(a.py)` = tout le fichier ; le littéral `'é'` de `c.py` (octets 16 à 20 :
`é` tient deux octets) = « 'é' » ; une notion : rien. **Mesure** : 2 000 fonctions de `code-cortex.rkyv`, 2,25 Mo de texte, 1,6 ms.

## D162 — Le calque `python:natifs` : vérifié, rien à corriger `✅` · vérifié (3 novembre 2026)

**La demande** (G1) : « le calque `python:natifs` d'une base ne contient que les natifs que le dépôt emploie ; `visible_names` laisse fuir
l'attendu ». **Vérifié faux** sur les quatre bases lues : `code-cortex`, `code-stdlib`, `code-commitpackft`, `code-tiers-4` ont chacune un calque
`python:natifs` de 159 nœuds `natif`, exactement `dir(builtins)` de Python 3.13 (ni manquant, ni en trop). `visible_names(main)` (la première
fonction de `code-cortex`) rend 196 noms, dont 157 du calque des natifs ; les deux natifs manquants, `__doc__` et `__name__`, sont rendus depuis le
fichier `bench.py`, qui les définit (l'ombre, D142). « L'attendu qui fuit » est le nom que le trou doit écrire, déjà défini ailleurs dans le
fichier : c'est le cas de l'exclusion d'un sous-arbre (D146 : `visible_names(nœud, excluded=[le trou])`), pas un défaut du calque des natifs.

## D163 — `find_in(calque, tête, parties)` `✅` · codé (3 novembre 2026)

**Le manque** (C0). Un composé rangé dans un calque (`compound_in(calque, …)`, `event_in`) a la partie d'ancrage `dans → calque` dans son
squelette : `find(tête, parties)` sans elle ne le trouve pas. **Décidé** : `find_in(calque, tête, parties)` = `find(tête, parties + (dans, calque))`,
sur `Takalaya` et `Archive`. Une occurrence (`occurrence_in`) a aussi une partie `octet` : elle se trouve par `nodes_at` (D144). **Cas concret** :
`find(parent, [(enfant, cleopatra), (pere, antiochus)])` = rien ; `find_in(projet, …)` = le fait ; `find_in(a.py, …)` = rien ; l'ordre des parties
ne compte pas.

## D164 — Les k liens les plus forts d'un nœud dans un rôle : `links_top` `✅` · codé (3 novembre 2026)

**Le manque** (C0). Le compte de succession (« après `x.strip()`, `split` 32 %, `lower` 22 % ») est rangé en liens comptés `contexte →suivi_de→
méthode` ; `links_in_family` rendait les 9 994 liens du contexte d'ordre 0, non triés, triés ensuite en Python. **Décidé** : `links_top(source,
famille, rôle, k)` : les liens de compte positif, les k premiers choisis sans trier le reste (`select_nth_unstable`), triés par compte décroissant
puis id ; `k = None` : tous, triés ; `version=` sur la base chargée. **Cas concret** (T11.94) : comptes `split` 9, `lower` 5, `upper` 1, `strip` 9 →
`k = 2` : `[(split, 9), (strip, 9)]` (à égalité, l'id le plus petit) ; dans une version qui ajoute 10 à `upper` : `[(upper, 11)]`. **Mesure** : un
contexte de 9 994 liens (base chargée, comptes pseudo-aléatoires) : 50 µs, contre 333 µs pour `links_in_family` + le tri complet — sans compter les
9 994 tuples qui traversaient le pont Python.

## D165 — Les usages d'un symbole : `name_uses` `✅` · codé (3 novembre 2026)

**De quoi on parle.** Un *symbole* est le nœud qu'un nom désigne dans une portée (le paramètre `texte` de `cle`). Une *occurrence* est un nœud
`nom` écrit à un endroit du texte ; l'analyseur la relie à son symbole par un lien compté `occurrence →référence→ symbole` et lui donne une partie
`attribut:contexte` : la notion « lecture », « écriture », « paramètre », « importation »… Un *usage* est une de ces occurrences.

**Le manque** (G1, G1b, G2, G3, G7). Les signes « lié et jamais lu » (G2 cas 6), « nom mort » (G3 cas 14, G7 cas 2 et 3), « les lectures à
renommer » (G1b cas 18) étaient recalculés par `ast` en Python ; `callers` et `resolve_name` existaient, pas l'inverse « toutes les occurrences qui
résolvent vers ce nœud ».

**Décidé.** `name_uses(symboles, requête)` rend, pour chaque symbole dans l'ordre demandé, ses usages (symbole, occurrence, contexte, fichier, octet,
ligne), triés par (fichier, octet). La requête nomme les rôles (D56 : takalaya ne connaît ni « référence » ni « contexte ») : `reference_role`,
`context_role`, `through_roles` (les rôles par lesquels un autre nom mène au symbole : `from a import x as g` → `g →importe→ x` ; la chaîne est
suivie sur 8 pas au plus et l'usage est rendu sous le symbole demandé), `within` (un sous-arbre), `excluded` (des sous-arbres ignorés : le trou
d'un exercice). Les usages vivants seulement : lien de compte positif, composé non retiré. Sur la base, à travers une version (une occurrence neuve
compte, une occurrence retirée non), sur l'archive et sur une version d'archive.

**Cas concret** (T11.95). `name_uses([x])` = `[(x, déclaration, «paramètre», a.py, 6, ligne 1), (x, lecture, «lecture», a.py, 21, ligne 2)]` ;
`within = b.py` : rien ; `excluded = [f]` : rien ; `through_roles = [importe]` : la lecture de `g` dans `b.py` en plus, rendue sous `x`.
**Mesure** (`code-cortex.rkyv`) : `name_uses` du paramètre de `cle` : 2 usages (lignes 136 et 139) en 31 µs.

## D166 — Les noms écrits et jamais lus d'un calque : `unread_names` `✅` · codé (3 novembre 2026)

**Décidé.** `unread_names(calque, requête, contextes_de_lecture)` : pour chaque nom de la portée PROPRE du calque (le premier étage de
`visible_names`, D142), ses usages (D165) ; rendu (texte, symbole, nombre d'usages) s'il a au moins un usage et qu'aucun n'est dans
`contextes_de_lecture`. Un symbole sans aucun usage n'est pas rendu (il n'est ni écrit ni lu). Sur la base, une version (`version_unread_names`),
l'archive, une version d'archive.

**Cas concret.** `unread_names(f, …, [lecture])` = `[("y", y, 1)]`. Dans une version où la seule lecture de `x` est retirée : `[("x", x, 1), ("y", y,
1)]` — `x` n'a plus que sa déclaration : le signe de « l'argument retiré » (G7). La version écrit une lecture neuve de `y` (`version_occurrence_in` +
`version_accumulate(…, référence, y)`) : `[("x", x, 1)]`. **Mesure** (`code-cortex.rkyv`, les 4 051 fonctions) : 554 noms jamais lus sur 34 871 noms
propres, 1,9 s au total (0,47 ms par fonction) ; exemples : `main` : `_` ×2, `debuts` ×1 ; `visiter_ClassDef` : `portee` ×1.

## D167 — La valeur d'une place sous conditions : `form_place_values_where` `✅` · codé (3 novembre 2026)

**Le manque** (G2 cas 7, G4 cas 15). `form_place_values` (D154) compte la feuille d'une place parmi les composés d'une forme ; la clé de forme
abstrait l'appelé (`open(p, "r")` et `print(p, "r")` ont la même forme), et rien ne restreignait à un fichier ni n'excluait les fichiers de dev /
test. **Décidé** : les mêmes paramètres plus `conditions` (des (place, nœud) : la feuille à cette place doit être ce nœud), `within`, `excluded` ;
rend aussi le nombre de composés retenus ; l'échantillon `sample` est pris AVANT les filtres. **Cas concret** (T11.96, forme `f(x)`) :
`conditions = [(0, x)]` → `([(x, 4)], 4)` ; `[(0, y)]` → `([], 0)` ; `within = b.py` → `([(x, 1)], 1)` ; `excluded = [a.py]` → `([(x, 1)], 1)`.

## D168 — La forme d'une suite d'instructions : `sequence_form_key`, `body_window_keys` `✅` · codé (3 novembre 2026)

**Le manque** (G3 cas 40, G4 cas 19). `form_key` (D138) prend un composé ; comparer deux branches sœurs (`if mode == "a": x = 1; log(x)` et
`elif mode == "b": y = 2; log(y)`) ou trouver deux blocs de même forme à factoriser demande la forme d'une SUITE. **Décidé** :
`sequence_form_key(nœuds, rôles_fixés)` = l'empreinte de « sequence », de la longueur et de la clé de chaque nœud dans l'ordre (un composé : sa
forme ; un calque : son type ; une notion : la feuille) ; `body_window_keys(parent, rôle_du_corps, largeur)` = les enfants du corps dans l'ordre des
rangs (`corps#1`, `corps#2`… : parties d'un composé, ou liens comptés d'un calque) et la clé de chaque fenêtre de `largeur` enfants consécutifs.
**Cas concret** (T11.97) : (appel 1, appel 2) et (appel 3, appel 4) ont la même clé ; (lecture de x, écriture de y) ≠ (écriture, lecture) ; le
corps de `f` = `[lecture de x, écriture de y]`. **Mesure** (`code-cortex.rkyv`) : les fenêtres de deux instructions des 4 051 fonctions : 25 186
fenêtres, 18 972 formes, 8 048 fenêtres d'une forme vue au moins deux fois, en 656 ms.

## D169 — La clé de nom souple, les noms d'un calque dans l'ordre `✅` · codé (3 novembre 2026)

**Le manque** (G4b cas 19, G2 point 3). (a) Trouver les noms d'un fichier qui reprennent la constante d'une branche : `DefaultValue`,
`default_value`, `DEFAULT_VALUE` ; `name_key` (D151) les distingue. (b) La suite des identifiants d'une fonction dans l'ordre du texte ;
`parts_ordered` (D140) ne range que les parties d'un nœud. **Décidé** : `loose_text` = le texte réduit à ses lettres et chiffres, en minuscules ;
`loose_key_of_text`, `loose_name_keys(nœuds, rôles_de_nom)` (la règle de `name_key` sur le texte réduit), `nodes_with_loose_name(texte, sous-arbre)` ;
`named_in_order(calque, rôles_de_nom)` = (nœud, porteur du nom, octet) des composés et calques nommés du sous-arbre, dans l'ordre du texte.
**Cas concret** : dans `c.py`, `nodes_with_loose_name("DefaultValue")` = la constante, le paramètre, la lecture ; dans `a.py`, rien ;
`named_in_order(c.py)` = ces trois nœuds dans l'ordre (le littéral `'é'` n'a pas de nom). **Mesure** : le plus gros fichier de `code-cortex`
(`vers_takalaya.py`, 113 573 octets) : `named_in_order` 4 203 noms en 3,6 à 5,0 ms ; `nodes_with_loose_name("ID")` 3,6 ms.

## D170 — La couverture des tests en faits : `spectrum_scores`, `reachers` `✅` · codé (3 novembre 2026)

**De quoi on parle.** La *couverture* : quels tests exécutent quel nœud. Le *score d'Ochiai* d'un nœud = rouges(n) / √(rouges au total × (rouges(n)
+ verts(n))), où rouges(n) est le nombre de tests en échec qui l'exécutent : un nœud exécuté par tous les rouges et aucun vert vaut 1.

**Le manque** (G7 cas 2, 14, 17 b, 19 ; G8 r6). La couverture était un JSON à côté ; « quels tests atteignent cette fonction » une largeur d'abord
en Python sur les liens `appelle`.

**Décidé.** (1) **Le stockage** : un lien compté `test →exécute→ nœud` (le compte : le nombre de passages), écrit par Cortex dans la base ou dans
la version de la tâche (`version_accumulate`) ; le rôle est une entrée de schéma de Cortex. Rien de neuf dans le format. (2)
`spectrum_scores(nœuds, rôle, rouges)` → (nœud, rouges, verts, Ochiai), trié par score décroissant ; à travers une version. (3) `reachers(cible,
rôle, crans, within)` : les calques qui atteignent la cible par le rôle (`callers_of` à chaque cran, la source remontée à son calque), avec leur
cran ; `within` ne filtre que la sortie (un test atteint `f` par un assistant hors des tests).

**Cas concret** (T11.98). `test_a` (rouge) exécute `gg` et `h`, `test_b` (vert) exécute `gg` : `[(h, 1, 0, 1,0), (gg, 1, 1, 0,707), (f, 0, 0, 0)]` ;
dans une version où `test_b` exécute aussi `h` : `(h, 1, 1, 0,707)`. `reachers(f, appelle, 3)` = `[(a.py, 1), (b.py, 1), (gg, 1), (test_a, 2)]` ;
`within = test_a` : `[(test_a, 2)]`. **Mesure** (`code-cortex`) : `reachers(cle, appelle, 3)` : 217 calques (101 au cran 1) en 144 µs.

## D171 — La clé des écritures d'une version : `version_write_key` `✅` · codé (3 novembre 2026)

**Le manque** (G7 cas 4, G8 r7, r21, r22). « Cet essai a déjà été testé, avec ce verdict » : P5 a mesuré 118 seconds essais identiques au premier ;
Python comparait les écritures normalisées. **Décidé** : `version_write_key(v)` → (clé, nombre d'écritures) : ce que la version a écrit — ses arêtes
(par étape : la valeur posée plus les ajouts ; d'une étape à l'autre, une valeur posée efface ce qui précède, la règle du pli), ses remplacements,
ses textes, ses calques créés, ses noms — avec les ids NEUFS remplacés par leur rang de naissance (un id est neuf s'il n'a aucune arête dans la base)
et la cible d'une partie `octet` effacée (l'octet de naissance d'une occurrence neuve est une notion propre à chaque essai ; il dit OÙ, pas QUOI).
Cortex écrit ensuite `essai{clé: «…», verdict: «échec»}` dans la version de la tâche et le retrouve par `find_in` (D163). Sur la base chargée et sur
une version d'archive. **Cas concret** (T11.99) : trois versions ouvertes ensemble ; les deux premières écrivent `appel{fonction: f, argument#1:
x}` et un littéral de texte « 1 » (la deuxième gèle entre les deux écritures) : même clé (14 écritures), ids neufs différents ; la troisième, avec
un autre argument : autre clé ; le texte « 2 » : autre clé ; une version vide : 0 écriture. **Mesure** : une version d'une écriture sur
`code-cortex.rkyv` chargée : 0,8 µs.

## D172 — Les valeurs d'une relation avec comptes et provenance : `relation_values` `✅` · codé (3 novembre 2026)

**Le manque** (G5). Le tuteur rejouait en Python la lecture du banc d'ingestion (`faits_du_role`) : les liens de profil d'un rôle, puis les
événements dont le sujet tient un rôle sujet. **Décidé** : `relation_values(sujets, rôles_de_lien, règles, limite)` ; une règle = (tête, rôles sujet,
rôles objet) — la table `RELATIONS_TAKALAYA` du banc ; rend (valeur, sujet, événement ou rien pour un lien, rôle, compte, provenance de l'événement)
; `limite` = le nombre d'événements lus par sujet (par id, l'`OCCURRENCES_MAX` du banc). **Cas concret** (T11.100) : `relation_values([cleopatra],
[pays], [(parent, [enfant], [pere])])` = `[(egypt, cleopatra, rien, pays, 3, []), (antiochus, cleopatra, le fait, pere, 2, [b.py])]`. **Mesure**
(`2wiki-contextes.rkyv`) : « cleopatra iv » et « christopher nolan », father : `[(antiochus ix cyzicenus, 1, 1 article)]` en 9 µs.

## D173 — Les valeurs rattachées par un fait : `attached_values` `✅` · codé (3 novembre 2026)

**Le manque** (G6 cas 8, variante « cohérente » : une valeur n'est admise en tête que si un fait la rattache à ce qui est déjà écrit).
**Décidé** : `attached_values(nœuds, rôles, limite)` → (depuis, via, vers, compte) : les liens comptés dans les deux sens (via = le rôle) et les
autres parties des événements qui ont le nœud en partie (via = l'id de l'événement), hors rôles réservés. **Cas concret** : depuis `[cleopatra,
egypt]` : `(cleopatra, pays, egypt, 3)`, `(cleopatra, le fait, antiochus, 2)`, `(egypt, pays, cleopatra, 3)`. **Mesure** (`2wiki-contextes`) : deux
sujets, 132 valeurs en 20 µs.

## D174 — Le parent de place par lots, sur l'archive : `structure_parents` `✅` · codé (3 novembre 2026)

**Le manque** (C0 point 2, G8 r12). `node_lines` (D150) donne pour une fonction le parent `dans` (son calque), pas sa place dans le corps
(`corps#2` du fichier) ; `structure_parent` (D110, D135) la donne, sur la base chargée seulement et nœud par nœud. **Décidé** :
`tutors::structure_parent_of`, la même règle sur tout lecteur (la table entrante lue par `edges_in_visit`) ; `structure_parents(nœuds)` sur
`Takalaya`, `Archive` et une version d'archive. Une 15ᵉ colonne de `node_lines` changerait la forme lue par Cortex (14 entiers par ligne) : non
faite. **Cas concret** (T11.101) : sur tous les ids de la fixture, l'archive rend les mêmes parents que la base ; la lecture de `x` → `(f, corps#1)`.
**Mesure** : 2 000 nœuds de `code-cortex` (1 593 avec parent) en 529 µs.

## D175 — `FLAG_NEW` d'un nœud né dans une version sans ids propres `✅` · défaut corrigé (3 novembre 2026)

**Le défaut** (trouvé en codant D171). Une version SANS ids propres prend ses ids au compteur de la base ; une occurrence neuve reçoit un octet de
naissance, une notion que la BASE apprend. Après deux `version_occurrence_in` de suite (ids 126 puis l'octet 128), le magasin dense de la base tient
pour existant tout id sous 129 : `memory.exists(126)` répondait vrai et `version_node_lines` perdait `FLAG_NEW` (64, D157) sur la première
occurrence. **Corrigé** : `born_in_version` : neuf si la base ne l'a pas, ou si la base n'a aucune arête pour lui et qu'une étape de la version lui
a écrit une arête sortante. **Cas concret** (T11.103) : les deux occurrences neuves ont `FLAG_NEW`, `f` et la notion `x` non. Les versions à ids
propres (D112) n'étaient pas touchées.

## Ce qui reste de la commande — estimé, non codé

- **Les types `None` / `MaybeNone` dans `rend`, une arête par surcharge** (G1b) : rien à changer dans takalaya ; c'est l'écriture de C1 (Cortex,
  `types.rkyv`) : un lien `rend → None` en plus, un composé `signature{arité, rend}` par surcharge.
- **Un office `rend` / `accepte` lisible par le masque** (C0, G2b : le seul signe de G2b qui gagne, +7 à +11 points à 1) : deux offices neufs
  (D83) déclarés en DONNÉES dans `schéma:python` (comme la prose, D85) et une lecture « ce candidat rend-il le type que cette place accepte ? » —
  environ une journée, sans changement de format ; en noms réservés du noyau, au prochain changement de format.
- **Rendre seulement le calque touché** (G1b : 470 s pour 233 séquences) : existe — `render_node(calque, version)` (D89, D133). Mesuré sur
  `code-cortex.rkyv` chargée, une version qui remplace un nom dans `ecrire_nommees` de `vers_takalaya.py` (113 573 octets) : `render_source` du fichier
  0,9 ms, `render_node` de la fonction 0,86 ms. Le rendu takalaya n'est donc pas ce qui coûte 2 s par séquence ; à chercher côté Cortex (l'analyse
  `ast` du fichier entier après chaque opération).
- **Vérifier l'ordre des opérations à l'écriture d'une version** (G1b cas 18) : « une lecture d'un nom que rien ne lie », « un calque montré sans
  corps », « un corps vidé » se lisent avec D165 (`name_uses` : aucun usage de liaison) et D168 (`body_window_keys` : corps vide) ; un refus à
  l'écriture demande une règle-nœud neuve (`au_moins 1` sur `corps` existe déjà comme sorte, D79 : à déclarer dans le schéma de Cortex) — une
  demi-journée côté takalaya pour un `version_check(v)` qui rend la liste, non fait.
- **Le lien `dans` des lieux, le numéro Wikidata, les faits nature / genre / sexe** (G5, G5b, G6) : rien à changer dans takalaya (un lien
  `dans`, une dénotation dans une langue « wikidata », des liens `nature` / `genre`) : ce sont des écritures de l'ingestion de Cortex.
- **La provenance des liens de profil** (G5 : 9 056 valeurs sur 21 229 sans article d'origine) : la provenance n'est gardée que pour un composé
  (`add_provenance`) ; la garder par lien = une table de plus dans l'archive : au prochain changement de format (ou l'ingestion écrit ces valeurs
  en événements).
- **La nature dans le résultat de `resolve`** (G6) : `resolve` est la requête de Cortex (`poc/intellect/requetes.py`), pas une lecture takalaya ;
  elle peut lire `calque_type` / les liens de nature quand l'ingestion les écrit.

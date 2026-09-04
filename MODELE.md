# TAKALAYA — MODÈLE : la forme du nœud, du lien, du chemin

> Le document qui **fige la forme des objets**, pour ne plus jamais se reposer la
> question « duet, triplet ou quadruplet ? ». Prévu par la roadmap (étape 0).
> Voir aussi : `SPECS-GLOBALES.md` §2 (les objets), `../SPEC-ARCHITECTURE.md` 2.4.

`✅` décidé · `🔸` proposé · `⬜` ouvert

---

## 1. L'invariant : on stocke toujours des arêtes groupées par source

- Un **nœud** = une notion (une idée), désignée par un **entier** — jamais par son texte (D8).
- Une **arête** = un lien dirigé d'un nœud **source** vers un nœud **cible**, portant un
  **poids** — qui est un **compte** entier (`u32`, D38) : le nombre de fois où le lien a
  été vu — et, en mémoire, le **cache** de son PMI (`Edge.pmi: f32`, D38.5 : recalculé
  par sommeil, jamais écrit dans le fichier canonique).

`✅` **Le stockage est TOUJOURS le même : les arêtes groupées par leur source.**

```
math = [ (science, …), (calcul, …), … ]     ← toutes les arêtes qui partent de math
```

`math[(science, 2), …]` n'est **pas** une forme différente de `(math, science, 2)` :
c'est **la même arête**, rangée sous sa source. Deux façons de la voir :

- `(math, science, 2)` = **une arête écrite à plat** — la forme d'**entrée** (ingestion, discussion) ;
- `math = [(science, 2), …]` = **la forme stockée** — sur le disque (adjacence, puis CSR).

---

## 2. Ce qui varie : ce qu'il y a DANS une arête — et ça s'enrichit par étape

### 2.1 — Duet `(source, cible, poids)` — étape 1 `✅`

Association nue, **pas de rôle**.

```
à plat  :  (math, science, 2)
stocké  :  math = [ (science, 2) ]
```

Sens : « math et science vont ensemble, vus ensemble 2 fois » (le poids est un **compte**, D38) — **sans dire comment**. C'est ce que
la brique **B2** accumule.

### 2.2 — Triplet typé `(source, rôle, cible, poids)` — étape 2 `🔸`

On ajoute un **rôle** = la place qu'une notion occupe (agent = qui fait, patient = qui
subit, identité = ce que c'est, lieu, attribut…).

```
à plat  :  (math, identité, science, 2)     « math EST une science »
stocké  :  math = [ (science, identité, 2) ]
```

Écrit à plat, ça fait **quatre éléments** (source, rôle, cible, poids), mais c'est « un
triplet sujet-relation-objet » + un poids. Ça marche pour une relation **binaire** (2 notions).

### 2.3 — Nœud-événement (réification) — étapes 3–4 `🔸`

Quand la relation a **plus de 2 participants**, elle ne tient pas dans un seul triplet.
Le **verbe devient un nœud**, et chaque participant s'y accroche par un rôle (D1,
sémantique néo-davidsonienne).

```
« le chat mange la souris dans la cuisine »
e = nœud-événement "manger"            (un nœud comme un autre)
chat    →agent→   e
souris  →patient→ e
cuisine →lieu→    e
```

Un nœud-événement **n'est pas une exception** : c'est un nœud de plus, rangé exactement
comme les autres.

### 2.4 — Ce qu'une arête peut porter en plus — étape 4 `✅`

Sans changer sa forme, une arête peut recevoir, dans une **colonne creuse** à côté du
graphe (le défaut n'est jamais stocké) :

- une **quantité** (D23) : `lynx →weight→ kg`, et à côté `(lynx, weight, kg) → 20.0`.
  La cible reste un nœud (l'unité) ; la valeur est un nombre dans la colonne ;
- une **portée** (négation, temps, modalité — sur l'événement ; quantification — sur
  l'arête, D2) ;
- une **date** et une **provenance** (étape 4).

Et un nœud-événement peut porter sa **surface** (D25) : le texte ou le code d'origine,
opaque.

---

## 3. Récapitulatif

| Ce que tu écris | Ce que c'est | Étape |
|---|---|---|
| `math[(science, 2), …]` | la **forme de stockage** (arêtes groupées par source) | toujours |
| `(math, science, 2)` | une arête d'**association** à plat (duet + poids) | 1 |
| `(math, identité, science, 2)` | une arête **typée** à plat (triplet + poids) | 2 |
| `chat→agent→e`, `souris→patient→e` | un **nœud-événement** + ses rôles (≥ 3 participants) | 3–4 |
| `lynx →weight→ kg` + `20.0` dans la colonne | une arête avec une **quantité** | 4 |
| `(≈, agent) → 0,80` | un **motif** de chemin et sa confiance (pas une arête : une règle) | 5 |

---

## 4. La règle qui rend tout ça constructible

`✅` **Chaque étape AJOUTE, ne refond jamais :**

- étape 1 : l'arête stocke `(cible, poids)` ;
- étape 2 : + une colonne `rôle` → `(cible, rôle, poids)` ;
- réification : **rien de plus dans l'arête** — juste des **nœuds** en plus (les
  événements), rangés comme les autres.

C'est pourquoi on code l'étape 1 en **duet sans se fermer aucune porte** : le rôle et les
événements viennent par-dessus, sans toucher à ce qui existe.

---

## 5. Les règles basiques qui vont avec (étape 1)

La forme ci-dessus ne dit pas ce qui se passe quand la source est vide, quand
source = cible, quand le poids est négatif, ni dans quel ordre on lit. Ces règles
sont fixées dans `SPECS-A-CADRER.md` partie 6 (**D11 à D20**) et vérifiées par
`code/tests/memory.rs`. En une ligne chacune :

- **D11** le lien est dirigé ; une table sortante **et** une table entrante, mises à jour ensemble ;
- **D12** notion vide → rejetée ; **D13** lien réflexif → rejeté ;
- **D14** remplacer un lien absent le crée ; **D15** poids négatif → rejeté, zéro accepté ;
- **D16** aucune normalisation de texte (`Math` ≠ `math`) ;
- **D17** pas de CSR à l'étape 1 ; **D18** persistance = instantané plat rkyv ;
- **D19** tri par poids décroissant puis nom ; **D20** les noms de l'API.


---

## 6. Le calque (étape 8) — la seule forme au-dessus de l'arête

Tout ce qui précède décrit **une** mémoire. L'étape 8 en empile plusieurs : un
**calque** = deux mémoires de deltas posées sur une base gelée —

```
base            :  guitare → corde 12 400        (gelée, personne n'y écrit le jour)
calque (ouvert) :  adds { guitare → corde +3 }   (s'additionne)
                   sets { guitare → luthier = 0 } (masque le dessous)
vue             :  corde 12 403 · luthier 0
```

Aucune forme nouvelle : `adds` et `sets` sont des mémoires ordinaires (§1) ; seul le
**pli** de lecture (sommer les adds, s'arrêter au premier sets) est neuf. Décisions :
D38 (le poids est un compte `u32`), D39/D40 (le système complet), SPEC 5.11.

---

## 7. L'exemple de référence, de bout en bout `🔸` (4 septembre 2026)

> Décidé avec l'utilisateur : **avant de coder l'étape 2, on théorise la forme finale**
> sur une phrase qui contient tout, et chaque étape se relit contre elle. Validé « ok »
> le 04/09 ; à confirmer en codant.

**La phrase.** *« Chrystelle voit que le chat bleu court lentement après la souris verte
depuis plus d'une heure. »*

**Ce qu'il y a sur le disque après ingestion** (`to_text`, les `#N` sont des nœuds
synthétiques — un id comme les autres) :

```
chrystelle
  agent      voir#1 1
voir#1                          ← événement de premier plan
  is_a       voir 1
  patient    courir#1 1         ← réification (étape 3) : ce qui est vu est un événement
chat bleu#1                     ← GROUPE NOMINAL = nœud synthétique (B1), dédupliqué par squelette
  tête       chat 1
  attribut   bleu 1
  agent      courir#1 1
souris verte#1
  tête       souris 1
  attribut   vert 1
  après      courir#1 1         ← la préposition nomme le rôle (A6)
courir#1                        ← PAS de premier plan : patient de voir#1
  is_a       courir 1
  durée      heure 1            ← quantité (B4.5) : la valeur est dans une colonne
lentement
  manière    courir#1 1         ← adverbe (B3)
```

**Les colonnes creuses** (étape 4 — le défaut n'est jamais stocké) :

```
aspect      [courir#1] = en cours                       ← « depuis » (C6)
tense       (rien : présent = défaut)
quantity    [(courir#1, durée, heure)] = (1.0, « > »)    ← « plus d'une heure » : valeur ET comparateur
surface     [(voir#1, fr)] = « Chrystelle voit que… »    ← le texte, opaque, PAR LANGUE (SPEC 2.6.6)
provenance  [(chrystelle, agent, voir#1)] = [doc 42]
seen        [...] = (jour 9745, jour 9745)
```

**Ce que ça donne à la lecture.** « Un chat court-il après une souris ? » = existe-t-il un
événement `courir` de premier plan avec un chat agent → **non** : `courir#1` est enchâssé
sous `voir#1`. Le système a stocké *que Chrystelle voit une poursuite*, pas *qu'il y a une
poursuite* (T3.3). La seconde lecture (B2.3, somme sur les rôles) donne l'association :
`chat bleu#1 ~ courir#1`, `chat bleu#1 ~ chat`, `chat bleu#1 ~ bleu` — ce sur quoi
`closests` et le PMI travaillent.

**La même phrase en quatre langues** (fr, en, de, ja) donne **le même nœud** `courir#1` de
compte 4 : le squelette est fait d'ids, pas de mots (SPEC 2.6.6). Seules diffèrent les
étiquettes, les traits de surface et la surface, par langue.

### 7.1 — Les trois corrections que l'exemple impose aux roadmaps 02–04

1. **Le squelette est UN mécanisme, pas deux.** Un groupe nominal (`souris verte#1` =
   squelette `(souris, [(attribut, vert)])`) se construit et se déduplique **exactement**
   comme un événement (`courir#1` = `(courir, [(agent, …), (après, …)])`). B2.2 s'écrit
   donc générique dès l'étape 2 — `compound(tête, participants)` dans `Memory`, appelé par
   `event()` et par `group()`. Les nœuds de schéma (SPEC 2.8.5) sont des `compound` dont
   les participants sont des classes : le même mécanisme une troisième fois.
   **⚠️ Corrige B3.3** : le détour (`attribut vert`) pend au **groupe**, pas à la classe
   `souris` — sinon la phrase apprend « les souris sont vertes » et perd *quelle* souris.
2. **Une quantité porte un comparateur.** B4.5 : `(valeur, comparateur)` avec comparateur
   ∈ {=, >, <, ≈, ≥, ≤} en `u8`. « Plus d'une heure », « environ 20 kg » — la valeur seule
   dirait « exactement ».
3. **La surface et les traits de surface sont par langue.** B4.2 et B4.6 : clé
   `(cible, langue)`.

### 7.2 — Ce que l'exemple confirme du noyau

Un nœud est un id → événements, groupes, schémas, étiquettes (2.6.6) sont gratuits ; la
clé `(cible, rôle)` élargit la même table ; les colonnes creuses sont des `HashMap` d'ids ;
`inbound` donne « tous les événements où `souris verte#1` joue un rôle ». **Argument pour
D18 bis en A** : en sérialisant `Takalaya` entière, chaque colonne nouvelle est persistée
par les derives — la `Snapshot` plate aurait dû être étendue à la main à chaque étape.
Deux réserves : le rôle dans la clé change toutes les signatures de `Memory` à l'étape 2
(refonte de surface, prévue) ; `Edge.depth` ne sert à rien (toujours 1) — à retirer ou à
réserver explicitement.

### 7.3 — Ce que la phrase ne dit pas au stockage (et qui est du raisonnement)

« voir que » est **factif** (si Chrystelle voit la poursuite, elle a lieu) ; « croire que »
ne l'est pas. Le stockage traite les deux pareil (enchâssé = pas de premier plan). C'est
un **motif** de l'étape 5 (`voir →factif→` remonte l'événement enchâssé au premier plan
avec une confiance), pas une colonne. Noté pour ne pas l'oublier.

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

### 2.2 — Le composé `(tête, parties)` — étapes 2 à 4 `✅` (révisé le 4 septembre 2026, D42–D45)

> **Révision du 4 septembre 2026.** Les anciens §2.2 (triplet typé), §2.3 (nœud-événement
> avec `chat →agent→ e`) et §2.4 (colonnes) sont remplacés : la réalisation complète est
> dans `REALISATION-FINALE.md`, les décisions dans `SPECS-A-CADRER.md` D42–D50.

**Un nœud porte deux tables, et tout ce qu'on en sait est une arête** (D51) :

```
nodes[courir#1].out  (trié par (famille ‖ rôle, cible))
  structure kind    courir        1     ← QUE CONTIENT-IL ? sa tête et ses parties : l'identité, immuable
  structure agent   chat{bleu}    1
  structure après   souris{verte} 1     (les parties portent 1 ; le compte du composé est sur `kind`, D52.4)
  (pas de nature : « événement » se DÉDUIT — sa tête `courir` est déclarée `verbe`, D52.3)
nodes[courir#1].in
  (vide : premier plan)                 ← OÙ EST-IL CONTENU ? / QUI L'A COMPTÉ ? — rien
nodes[chat].out
  stats     is_a    félin       900     ← QU'A-T-ON COMPTÉ ? l'évidence de corpus : comptes, PMI, closests
  stats     agent   courir      340     ← la projection : chaque occurrence nourrit la chaîne des têtes
  nature    est     nom           4 120  ← QU'A-T-ON DÉCLARÉ ? sans compte de corpus, monotone
  derived   ≈       lynx        710     ← QU'A ÉTABLI LA NUIT ? jetable, dans un calque
```

La colonne de gauche nomme la FONCTION de chaque famille, pas un numéro (D58) : celui qui remplit la base choisit, à sa
création, quel octet porte chaque fonction (`Families { structure: 0, stats: 1, nature: 2, derived: 3 }` dans les tests),
et le code le relit dans la base. Un autre octet est une famille libre, que takalaya range sans l'interpréter.

- **Une famille est une plage** du tableau trié ; un (famille, rôle) une sous-plage ; les
  cibles y sont triées. Lire = deux recherches binaires ; intersecter = une fusion.
- **L'empreinte** d'un composé = le hachage de sa tranche `structure` (hash-consing, D42).
- **Le profil** est l'étape 1 : la tranche `stats ‖ assoc`.

**Le triplet typé de l'étape 2** est le profil avec un rôle : `(math, identité, science, 2)`
= `out[math] ∋ (stats ‖ identité, science) → 2`. **Le groupe nominal, l'événement, la quantité,
le schéma** sont le même objet : un composé.

```
g1 = chat   { attribut: bleu }                  ← groupe nominal (B1)
q1 = heure  { nombre: 1, cmp: > }               ← « plus d'une heure » : les nombres sont des nœuds
e1 = courir { agent: g1, après: g2, manière: lentement, aspect: en_cours, durée: q1 }
e2 = voir   { agent: chrystelle, patient: e1 }  ← réification : e1 est une partie
S  = manger { agent: carnivore, patient: rongeur }   ← schéma (nuit) = phrase générique lue : même nœud
```

### 2.3 — Ce qui est une partie, ce qui est une colonne `✅` (D45)

**Une partie** : tout ce qui fait l'identité — les participants et leurs rôles, la
polarité (`polarité: non`), la modalité, le temps, l'aspect, la quantification (sur le
groupe-argument : `chat{quant: tous}`), les nombres (`nombre: 20.5`), l'ancrage d'un
individu (`contexte: doc42`, D46). Le défaut est **l'absence** de la partie.

**Une colonne creuse** (à côté, le défaut jamais stocké) : ce qui n'est pas l'identité —
`provenance` et `seen` par composé, `surface` et `traits` par (composé, langue), `numeric`
sur les notions-nombres, `confidence` (flottants dérivés, calques de nuit).

### 2.4 — Les symboles `✅` (D48)

Une **étiquette** est un nœud sans squelette avec un texte `(langue, chaîne)`, dédupliqué
par la chaîne dans `Symbols` ; elle **dénote** une ou plusieurs notions par une arête de
profil à compte. Les formes fléchies, les traductions, les synonymes sont des arêtes
(`de`, `traduit`, deux `dénote`). Un composé n'a jamais de chaîne ; `to_text` le rend en
relisant son squelette. Un rôle est une notion quelconque — `RoleId = NodeId`, pas de table (D51).

---

## 3. Récapitulatif

| Ce que tu écris | Ce que c'est | Étape |
|---|---|---|
| `math.outbound[assoc][science] = 2` | une arête de **profil** non typée (étape 1) | 1 |
| `math.outbound[identité][science] = 2` | une arête de **profil** typée (le rôle est la clé) | 2 |
| `e1 = courir{agent: g1, après: g2}` | un **composé** : structure hash-consée, occurrences chez ses parties | 2 |
| `g1 = chat{attribut: bleu}` | un composé aussi (groupe nominal) — même mécanisme | 2 |
| `voir{patient: e1}` | une partie qui est un composé (réification) | 3 |
| `manger{…, polarité: non}` | la portée : une partie vers une notion réservée | 4 |
| `heure{nombre: 1, cmp: >}` + `numeric[1] = 1.0` | une quantité : des nœuds, une colonne pour la valeur | 4 |
| `(fr,"chat") →dénote→ chat 12 400` | une étiquette : nœud à texte, dédupliqué par la chaîne | 2 (une langue) / 7 |
| `manger{carnivore, rongeur}` + `confidence` | un schéma (calque de nuit) — un composé comme les autres | 8 |
| `motif{tête: v, forme: M}` + `confidence` | un motif de chemin et sa confiance apprise | 5 / 8 |

---

## 4. La règle qui rend tout ça constructible

`✅` **Chaque étape AJOUTE, ne refond jamais** — ce que la révision du 04/09 précise :

- étape 1 : le profil, un seul rôle (`assoc`), `Edge { count, pmi }` — en sortie ; le miroir entrant ne porte que le compte (D57) ;
- étape 2 : le profil s'indexe par rôle ; `head`, `parts`, `count`, `occurrences`,
  `skeletons`, `roles` apparaissent ; `compound()` générique ; **⚠️ la seule vraie refonte**
  est `Symbols` (chaîne → étiquette, `IdSpace` à part) ;
- étape 3 : rien — une partie peut être un composé ;
- étape 4 : des notions réservées de plus, et des colonnes creuses ;
- étape 8 : les calques de nuit — des composés et des arêtes comme les autres, dans des
  calques jetables.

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

## 7. L'exemple de référence, de bout en bout `✅` (4 septembre 2026)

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

> Révisé le soir même : les structures exactes (`head`/`parts`/`outbound`/`occurrences`)
> sont dans `REALISATION-FINALE.md` §1.2 ; le `to_text` ci-dessus se lit avec la direction
> D43 (le composé contient ses parties).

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

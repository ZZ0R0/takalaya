# Résumé — un nœud, trois familles, six tables : tout s'obtient par une lecture

> **Statut : proposition à valider, rien n'est consigné.** Ce document résume ce que les
> discussions des 4 et 5 septembre 2026 ont fait émerger sur la forme d'un nœud. S'il te
> convient point par point (§10), il remplace D51 et s'aligne dans `REALISATION-FINALE.md`,
> `MODELE.md` et la roadmap 02. S'il ne te convient pas, on en discute ici, pas dans les specs.

---

## 1. L'idée en une phrase

**Rien n'a de type. Tout ce qu'on sait d'un nœud s'obtient en lisant une de ses tables,
dans une direction.** Un nœud *est* une table par chacune de ses tables entrantes ; ce
qu'il *est* se lit dans ses tables sortantes. Ni flag, ni enum, ni table de types hors du
graphe.

Trois questions, trois familles :

| question | famille | information |
|---|---|---|
| que **contient**-il ? / où est-il **contenu** ? | **structure** | l'identité d'un composé |
| qu'a-t-on **compté** à son sujet ? | **profil** | l'évidence de corpus (comptes, PMI) |
| qu'a-t-on **déclaré** à son sujet ? | **nature** | un fait posé par une API, sans compte |

---

## 2. Le nœud : six tables, deux par famille

```mermaid
classDiagram
    class Node {
        head : Option~NonZeroU32~        « la tête du composé — None pour une notion »
        count : u32                      « occurrences de ce composé »
        parts : Box~[(rôle, partie)]~    « STRUCTURE sortante — trié, immuable »
        occurrences : Adj~()~            « STRUCTURE entrante — (rôle, composé) »
        outbound : Adj~Edge~             « PROFIL sortant — (rôle, cible) → count, pmi »
        inbound : Adj~()~                « PROFIL entrant — (rôle, source) »
        outbound_count, inbound_count    « marges du profil (PMI) »
        natures : Adj~()~                « NATURE sortante — (nœud) »
        members : Adj~()~                « NATURE entrante — (nœud) »
    }
    class Adj~V~ {
        Small( Box~[(clé, V)]~ trié )    « recherche binaire ; une tranche par rôle = une plage »
        Large( FxHashMap~clé, V~ )       « promotion à 8 entrées ; freeze() ramène en Small »
    }
    Node --> Adj
```

- **Une seule forme d'adjacence, `Adj`**, pour les cinq tables dynamiques. Petite = un
  tableau trié (16 octets d'en-tête, pas de table de hachage) ; grande = une `HashMap`.
  Le gel de l'étape 8 ramène tout en petit-trié.
- **La clé des familles structure et profil est `(rôle, nœud)`** : un rôle est un nœud
  quelconque (`agent`, `is_a`, `après`…). Triée par rôle d'abord, **une tranche par rôle est
  une plage contiguë** — c'est ton « plusieurs outbounds classés par catégorie », et
  `outbound` entier est l'itération de ses tranches.
- **La clé de la famille nature est `(nœud)` seul** : « de quoi A est-il membre ? » n'a
  qu'une réponse par cible ; une entrée fait 4 octets.

---

## 3. Les trois familles, exactement

| | **structure** | **profil** | **nature** |
|---|---|---|---|
| sortant | `parts` : (rôle, partie) | `outbound` : (rôle, cible) → `Edge{count, pmi}` | `natures` : (nœud) |
| entrant | `occurrences` : (rôle, composé) | `inbound` : (rôle, source) | `members` : (nœud) |
| clé | rôle + nœud | rôle + nœud | nœud |
| compte, PMI, `closests` | **non** — le compte est sur le composé (`count`) | **oui** — c'est l'étape 1 | **non** |
| invariant | miroir exact ; **immuable** après création | miroir (D11) ; comptes `u32` | miroir ; **monotone** (on n'enlève jamais) |
| qui écrit | `compound()` | `accumulate`/`set`, et la **projection** (§5) | `new()`, `event()`, `group()`, `number()`, l'extracteur, la nuit |
| se lit comme | « A contient B en rôle r » / « A est partie de C en rôle r » | « A a été r de B *n* fois » | « A est un X » / « X a pour membres … » |

**La distinction qui compte** : `chat →is_a→ félin 900` est **compté** — c'est du profil
(un PMI, un poids dans `closests`). `courir →nature→ verbe` est **déclaré** — une fois, par
l'extracteur, sans compte. Même mot « appartenir », deux natures d'information, deux
familles. La nuit pourra promouvoir un `is_a` massif en nature déclarée, dans un calque,
si on le décide un jour — un mécanisme de plus, pas une structure.

---

## 4. Exemples, avec des valeurs

### 4.1 — Une notion : `chat`

```
nodes[chat]
  natures   = { notion, nom }                                   ← déclaré : intern() pose « notion », l'extracteur « nom »
  outbound  = is_a    : { félin 900, animal 300, mammifère 120 } ← compté : « j'appartiens à la catégorie de »
              agent   : { courir 340, manger 210 }               ← compté : « j'ai un rôle (agent) sur X »
              attribut: { noir 80, petit 55 }
  inbound   = is_a    : { siamois 40, chaton 70 }                ← « appartiennent à MA catégorie » : chat EST une table
  occurrences = kind  : { chat{bleu}, chat{noir}, chat{quant: tous} }   ← les groupes dont je suis la tête
                agent : { courir#1, manger#4 }                   ← les événements où je suis agent (en direct)
  members   = { }                                                 (personne n'est déclaré « un chat » — is_a est compté)
```

### 4.2 — Un composé : `courir#1` = « le chat bleu court après la souris verte »

```
nodes[courir#1]
  head  = courir        count = 1
  parts = { agent: chat{bleu}#g1, après: souris{verte}#g2, manière: lentement, aspect: en_cours, durée: heure{1,>}#q1 }
  natures = { composé, événement }                                ← déclaré par event()
  outbound = { }   inbound = { }                                  (personne ne l'a compté — il n'est partie de rien ici)
  occurrences = { }                                               ← PREMIER PLAN : contenu par personne
```

### 4.3 — Les tables « prédéfinies » sont des nœuds comme les autres

```
nodes[verbe].members      = { courir, manger, dormir, voir … }        ← « verbe » EST la table des verbes
nodes[événement].members  = { courir#1, voir#2 … }                    ← 100 M d'entrées à l'échelle : c'est la table
nodes[rôle].members       = { agent, patient, après, is_a, attribut … } ← posé à la 1re utilisation en position de rôle
nodes[nombre].members     = { 1, 20.5, 1930 … }      numbers[id] = f64  ← la table, ET la donnée riche à côté
nodes[félin].inbound.slice(is_a) = { chat, lynx, tigre }               ← une table de CORPUS, comptée
nodes[courir].occurrences.slice(kind) = { courir#1, courir#7 … }       ← une table de STRUCTURE
```

`nombre` est **à la fois** la notion « nombre » (étiquettes "nombre"/"number", liens de
corpus) et la nature de tous les nœuds-nombres : un seul nœud, deux lectures.

### 4.4 — La phrase entière, les trois familles superposées

```mermaid
graph LR
    subgraph NATURE["famille NATURE (déclaré, sans compte)"]
        EVT((événement)); GRP((groupe)); VRB((verbe)); NOM((nom))
    end
    subgraph STRUCTURE["famille STRUCTURE (parts / occurrences)"]
        E1["courir#1"]; G1["chat{bleu}"]; G2["souris{verte}"]
        E1 -- "agent" --> G1
        E1 -- "après" --> G2
        E1 -- "manière" --> LENT[lentement]
        G1 -- "kind" --> CHAT[chat]
        G1 -- "attribut" --> BLEU[bleu]
        G2 -- "kind" --> SOURIS[souris]
        G2 -- "attribut" --> VERT[vert]
        E1 -- "kind" --> COURIR[courir]
    end
    subgraph PROFIL["famille PROFIL (compté : count, pmi)"]
        CHAT2[chat] -. "agent · 340" .-> COURIR2[courir]
        G1b["chat{bleu}"] -. "agent · 1" .-> COURIR2
        SOURIS2[souris] -. "après · 12" .-> COURIR2
        CHAT2 -. "is_a · 900" .-> FELIN[félin]
    end
    E1 == "membre de" ==> EVT
    G1 == "membre de" ==> GRP
    COURIR == "membre de" ==> VRB
    CHAT == "membre de" ==> NOM
```

Trois traits, trois familles : **plein** = structure (le composé contient), **pointillé** =
profil (compté, avec un nombre), **double** = nature (déclaré). Le même nœud `chat`
apparaît dans les trois : il *est* dans une structure, il *a été compté*, il *est déclaré*
nom.

---

## 5. Comment on écrit : `compound()` et la projection

```mermaid
sequenceDiagram
    participant C as Cortex
    participant T as Takalaya (façade)
    participant M as Memory
    C->>T: event("courir", [(agent, g1), (après, g2), …])
    T->>T: interner tête, rôles, parties (Symbols) ; Skeleton::canonical (tri)
    T->>M: find(sk) — empreinte 128 bits + comparaison
    alt déjà vu
        M-->>T: Some(id) → bump(id, +1)
    else neuf
        T->>T: id = ids.next()
        T->>M: insert_compound(id, sk, 1)
        M->>M: STRUCTURE : parts ; occurrences de chaque partie (rôle, id) ; occurrences de la tête (kind, id)
        M->>M: NATURE : natures[id] += composé, événement ; members[composé] += id ; members[événement] += id
        M->>M: PROFIL (projection) : pour chaque partie p et chaque tête de sa chaîne x : x →rôle→ courir +1
    end
    M-->>T: (id, créé)
```

La **projection** : `g1 →agent→ courir +1` **et** `chat →agent→ courir +1` (la tête du
groupe). Sans elle, le profil de `chat` mourrait de faim (la plupart des mentions portent
un modificateur). Les marges du PMI ne comptent que le profil — la structure et la
nature n'y touchent pas, par construction.

---

## 6. Comment on lit : tout est une table

| question | lecture | coût |
|---|---|---|
| « chat est-il un nom ? » | `nodes[chat].natures.contains(nom)` | ≤ 5 entrées, ~5 ns |
| « tous les verbes » | `nodes[verbe].members` | O(k) — c'est la table |
| « les félins » (corpus) | `nodes[félin].inbound.slice(is_a)` | O(k) |
| « les événements *courir* » | `nodes[courir].occurrences.slice(kind)` | O(k) |
| « un chat court-il après une souris ? » | `matching(courir, [(agent, chat), (après, souris)], forbidden)` = intersection des `occurrences` (et des groupes de tête) | plus petit ensemble d'abord, < 1 ms |
| « … parmi les individus » | idem, **∩ `nodes[individu].members`** — une nature est une contrainte comme une autre | idem |
| « premier plan ? » | `occurrences` vide (hors `kind`) | O(1) |
| « les plus proches de `renard`, parmi les nœuds-`animal` » | `closests(renard)` (~400 candidats) filtré par `natures.contains(animal)` — ta D20 (pas de `k`) rend le filtre-puis-tronque exact | ~2 µs |
| « qu'est-ce que 20.5 ? » | `numbers[id]` (colonne creuse) | ~20 ns |

---

## 7. Ce qui disparaît, et pourquoi

| disparaît | remplacé par | pourquoi |
|---|---|---|
| `RoleId` u16 + table `roles` | `RoleId = NodeId` | `size_of::<(u16,u32)>() == 8` : le u16 n'économisait rien |
| `flags: u32/u64` | `natures` / `members` | un flag était une **seconde représentation** d'un fait qui a sa forme dans le graphe |
| le rôle `nature` | la famille nature (clé = nœud seul) | pas de rôle nécessaire : une appartenance n'a qu'une réponse par cible |
| `kinds: [Adj; 64]` | `X.members` | une table par type est un nœud lu à l'envers |
| un pointeur vers une struct par type | les colonnes creuses (`numbers`, `surface`, `individuals`…) | 8 octets à vide sur 99 % des nœuds + un saut de pointeur sur les chemins chauds ; la colonne coûte 0 à ceux qui n'ont rien |
| tout `enum` de type | — | un composé est *aussi* un participant ; les natures se cumulent |
| `head.is_some()` comme *définition* du composé | `composé.members` | `head` reste une donnée de structure, plus un drapeau |

Il ne reste **aucune information à deux endroits**, sauf les miroirs sortant/entrant —
le même invariant qu'à l'étape 1.

---

## 8. Le coût, chiffré

```
Node (en-têtes)      : head 4 + count 4 + parts 16 + occurrences 16 + outbound 16 + inbound 16
                       + marges 8 + natures 16 + members 16                          = 112 octets
courir#1             : 112 + 24 (3 parties) + 8 (1 occurrence côté partie) + 4 (« événement ») = 148
chat (20 liens)      : 112 + 240 (profil) + 8 (natures)                                 = 360
100 M d'événements   : ~15 Go   (contre ~13 Go avec des flags — +2 Go pour un modèle sans exception)
```

Le surcoût est **physique** (des en-têtes de tables vides), pas logique : la forme
archivée de l'étape 8 compacte une table vide à zéro sans toucher au modèle.

---

## 9. Compatibilité avec ta vision — point par point

| ce que tu as dit | où c'est dans ce modèle |
|---|---|
| « chaque nœud peut lui-même être une table » | oui : `X.members`, `X.inbound.slice(r)`, `X.occurrences.slice(r)` — trois façons d'être une table, selon la famille |
| « plusieurs outbounds classés par catégorie, l'outbound actuel = leur itération » | oui : les tranches `outbound.slice(rôle)` ; `outbound.iter()` les enchaîne |
| « plus de flag ni de type, tout par des lectures bien conçues » | oui : les trois familles, §3 |
| « chaque nœud peut être un rôle » | oui : `RoleId = NodeId` ; `rôle.members` liste ceux qui l'ont été |
| « un pointeur vers une struct dédiée, lue au besoin » | la struct existe, **à côté**, indexée par id (colonnes) — lue au besoin, sans coûter un pointeur à ceux qui n'ont rien |
| « qualifier les types par l'action réalisée sur l'objet suivant » | le profil : `chat →agent→ courir 340` = « chat, comme agent, fait courir » ; l'action est la **tête** du composé, le rôle est la **place** |
| « base hybride, sans perdre la performance » | une nature est un `Adj` trié : `matching` l'intersecte, `closests` la filtre — pas de fonction sélective par cas |

---

## 10. Ce qui reste à valider (dis oui, non, ou autre chose, point par point)

1. **Les trois familles** du §3 — noms, clés, directions, ce qui compte, invariants, qui écrit.
2. **Les natures réservées de départ** (des notions, internées après les 18 rôles) :
   `réservé, notion, composé, événement, groupe, quantité, nombre, rôle, individu, schéma, motif, langue` ;
   `verbe, nom, adjectif, adverbe, préposition` dès que l'extracteur les pose.
3. **`is_a` de corpus reste dans le profil** (compté) ; la nature est le déclaré. Promotion
   éventuelle par la nuit, dans un calque, plus tard.
4. **La clé de la nature = le nœud seul** (pas de rôle).
5. **La règle** qui remplace D51 : *rien n'a de type ; tout s'obtient par une lecture ;
   les seules données hors nœud sont les colonnes creuses de valeurs.*

Sur ton oui : D51 récrite en « D51 — les trois familles », `REALISATION-FINALE.md` §1.2
(la struct `Node` du §2), `MODELE.md` §2.2, roadmap 02 (pas 2 : les types ; pas 5 :
`insert_compound` pose aussi les natures ; T2.1 vérifie rôles **et** natures réservés).

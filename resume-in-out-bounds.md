# Résumé — tout est une arête ; un nœud, c'est deux tables ; une famille, c'est une tranche

> **Statut : VALIDÉ et consigné le 5 septembre 2026 (D51), puis D52 (six corrections
> physiques, même jour) : base dense `Vec<Node>` / calques creux ; `Small = Vec` ; la nature
> d'un composé se déduit de sa tête (jamais déclarée) ; le compte d'un composé vit sur
> `kind` ; empreinte 64 bits vérifiée ; le miroir `in` garde son `Edge`. Les exemples
> ci-dessous qui montrent `NATURE est composé/événement` sur un composé sont donc
> antérieurs à D52.3 — lire « déduit de la tête ».** Version 3 — v2 corrigée sur un
> point : `Large` est un `BTreeMap`, pas une `HashMap` (une table de hachage ne rend pas de
> plage). Version 2, du 5 septembre 2026,
> après ta remarque : *« toutes les familles doivent être composées de la même chose — une
> table d'arêtes — pour qu'on puisse les mélanger et en tirer des notions d'ensemble »*.
> Validé, et poussé au bout : il n'y a plus qu'**une** table par direction ; les familles
> sont des **tranches** de cette table. Si le §10 te convient point par point, ça remplace
> D51 et s'aligne dans `REALISATION-FINALE.md`, `MODELE.md` et la roadmap 02.

---

## 1. L'idée en une phrase

**Tout ce qu'on sait d'un nœud est une arête `(famille, rôle, cible) → { count, pmi }`.**
Un nœud, c'est deux tables : `out` (ce qui part de lui) et `in` (ce qui arrive sur lui,
le miroir). Une **famille** dit *quelle sorte d'information* porte l'arête ; un **rôle** dit
*comment* ; la **cible** dit *quoi*. Rien d'autre : ni flag, ni type, ni champ `head`, ni
champ `parts`, ni table à part. Ce qui *est* une table, c'est un nœud lu par une tranche.

```mermaid
classDiagram
    class Node {
        out : Adj~Edge~     « (famille, rôle, cible) → Edge — trié par famille, puis rôle, puis cible »
        in  : Adj~Edge~     « (famille, rôle, source) → Edge — le miroir, même clé, même valeur »
    }
    class Edge {
        count : u32         « le nombre de fois où cette arête a été affirmée »
        pmi   : f32         « le cache PMI, calculé PAR FAMILLE (0.0 tant qu'aucune nuit n'a tourné) »
    }
    class Adj~V~ {
        Small( Box~[(Key, V)]~ trié )   « recherche binaire ; une tranche = une plage contiguë »
        Large( BTreeMap~Key, V~ )       « ordonné : les plages marchent aussi ; promotion à 8 ; freeze() → Small »
    }
    Node --> Adj
    Adj --> Edge
```

**La clé, packée** : `famille` tient dans 8 bits, `rôle` dans 24 (16 M de rôles possibles) →
`famrole: u32 = (famille << 24) | rôle`, puis `cible: u32`. Une entrée = 8 octets de clé +
8 d'`Edge` = **16 octets**, quelle que soit la famille. Le tri par `famrole` donne
gratuitement : *la tranche d'une famille* = une plage ; *la tranche d'un rôle dans une
famille* = une sous-plage.

---

## 2. Les familles : des tranches, pas des champs

Une famille est un **nœud réservé** (son id tient dans les 8 bits). Quatre au départ ;
une cinquième est un id de plus, pas un champ de plus.

| famille | ce que l'arête dit | compte | PMI | invariant | qui écrit |
|---|---|---|---|---|---|
| **structure** | « je contiens X en rôle r » — l'identité d'un composé | = les occurrences du composé (toutes ses arêtes de structure portent le même) | — | **immuable** après création ; miroir exact | `compound()` |
| **profil** | « X a été r de moi n fois » — l'évidence de corpus | co-occurrences | **oui** | miroir (D11) | `accumulate`/`set`, la projection |
| **nature** | « je suis un X » — le déclaré | nombre de déclarations (« `court` : verbe 300, adjectif 50 ») | possible (par famille) | **monotone** (jamais retiré) | `new()`, `event()`, `group()`, `number()`, l'extracteur |
| **dérivé** | « la nuit a établi X » — `≈`, `instance`, `exception`, `alias` | ⌊1000·confiance⌋ | — | jetable (vit dans un calque de nuit) | la nuit (D50) |

**Ce qui les sépare n'est plus la forme — c'est le sens du compte et qui a le droit
d'écrire.** Les invariants vivent dans l'API (`compound()` ne réécrit jamais une
structure ; rien ne retire une nature), pas dans le type. C'est ce qui permet de **mélanger** :
n'importe quel ensemble de familles est un ensemble d'arêtes de même forme.

**Ce que ça remplace** : `head` → l'arête `(structure, kind, courir)` ; `count` du composé
→ le compte de cette arête ; `parts` → la tranche structure de `out` ; `occurrences` → la
tranche structure de `in` ; `natures`/`members` → la tranche nature de `out`/`in` ;
`outbound`/`inbound` → la tranche profil. La marge du PMI reste stockée (`Node.margin`, un
seul `u64`, D53) : la recalculer coûterait le degré du nœud, une milliseconde sur un hub.

---

## 3. Exemples, avec des valeurs

### 3.1 — `chat`, une notion

```
nodes[chat].out
  structure : —                                              (une notion ne contient rien)
  profil    : (is_a, félin) 900 · (is_a, animal) 300 · (agent, courir) 340 · (attribut, noir) 80
  nature    : (est, notion) 1 · (est, nom) 4 120              ← « nom » déclaré 4 120 fois par l'extracteur
  dérivé    : (≈, lynx) 710 · (≈, chien) 520                  ← la nuit : similarité 0,71 / 0,52

nodes[chat].in
  structure : (kind, chat{bleu}) 12 · (kind, chat{noir}) 7 · (agent, courir#1) 1 · (agent, manger#4) 1
              ↑ « les groupes dont je suis la tête »            ↑ « les événements où je suis agent »
  profil    : (is_a, siamois) 40 · (is_a, chaton) 70           ← chat EST la table des sous-catégories de chat
  nature    : —                                                (personne n'est déclaré « un chat » : is_a est compté)
```

### 3.2 — `courir#1`, un composé

```
nodes[courir#1].out
  structure : (kind, courir) 1 · (agent, chat{bleu}) 1 · (après, souris{verte}) 1 · (manière, lentement) 1
              (aspect, en_cours) 1 · (durée, heure{1,>}) 1     ← LE SQUELETTE : cette tranche, triée, empreinte 128 bits
  nature    : (est, composé) 1 · (est, événement) 1
  profil    : —                                                (personne ne l'a compté : il n'est partie de rien)
nodes[courir#1].in
  structure : —                                                ← PREMIER PLAN : contenu par personne
```

### 3.3 — Les « tables prédéfinies » sont des nœuds

```
nodes[verbe].in.slice(nature)       = (est, courir) 300 · (est, manger) 210 · (est, court) 300 …   ← la table des verbes
nodes[événement].in.slice(nature)   = (est, courir#1) 1 · (est, voir#2) 1 …   ← 100 M d'entrées : c'est la table
nodes[rôle].in.slice(nature)        = (est, agent) · (est, patient) · (est, is_a) …   ← posé à la 1re utilisation
nodes[nombre].in.slice(nature)      = (est, 1) · (est, 20.5) …   +  numbers[id] = f64   ← la table ET la valeur, à côté
nodes[félin].in.slice(profil, is_a) = (chat) 900 · (lynx) 400 · (tigre) 120            ← une table de CORPUS
nodes[courir].in.slice(structure, kind) = (courir#1) · (courir#7) …                     ← la table des événements courir
```

### 3.4 — La phrase, les quatre familles superposées

```mermaid
graph LR
    subgraph N["NATURE (déclaré)"]
        EVT((événement)); GRP((groupe)); VRB((verbe)); NOM((nom))
    end
    subgraph S["STRUCTURE (identité)"]
        E1["courir#1"]; G1["chat{bleu}"]; G2["souris{verte}"]
        E1 -- "kind" --> COURIR[courir]
        E1 -- "agent" --> G1
        E1 -- "après" --> G2
        E1 -- "manière" --> LENT[lentement]
        G1 -- "kind" --> CHAT[chat]
        G1 -- "attribut" --> BLEU[bleu]
        G2 -- "kind" --> SOURIS[souris]
        G2 -- "attribut" --> VERT[vert]
    end
    subgraph P["PROFIL (compté)"]
        CHAT2[chat] -. "agent · 340" .-> COURIR2[courir]
        G1b["chat{bleu}"] -. "agent · 1" .-> COURIR2
        SOURIS2[souris] -. "après · 12" .-> COURIR2
        CHAT2 -. "is_a · 900" .-> FELIN[félin]
    end
    subgraph D["DÉRIVÉ (la nuit)"]
        CHAT3[chat] -. "≈ · 710" .-> LYNX[lynx]
    end
    E1 == "est" ==> EVT
    G1 == "est" ==> GRP
    COURIR == "est" ==> VRB
    CHAT == "est" ==> NOM
```

Quatre traits, quatre familles — et **une seule forme d'arête** derrière. Le nœud `chat`
apparaît dans les quatre.

---

## 4. Comment on écrit : `compound()`

```mermaid
sequenceDiagram
    participant C as Cortex
    participant T as Takalaya (façade)
    participant M as Memory
    C->>T: event("courir", [(agent, g1), (après, g2), …])
    T->>T: interner tête, rôles, parties ; Skeleton::canonical = la tranche structure triée, kind compris
    T->>M: find(sk) — empreinte 128 bits, puis comparaison avec out.slice(structure) du candidat
    alt déjà vu
        M-->>T: Some(id) → bump(id, +1) : +1 sur chaque arête de structure (et miroirs), + la projection
    else neuf
        T->>T: id = ids.next()
        T->>M: insert_compound(id, sk, 1)
        M->>M: STRUCTURE : out[id] += (kind, courir), (agent, g1), … ; miroirs : in[courir] += (kind, id), in[g1] += (agent, id) …
        M->>M: NATURE : out[id] += (est, composé), (est, événement) ; miroirs in[composé], in[événement]
        M->>M: PROFIL (projection D44) : pour chaque partie p et chaque tête de sa chaîne x : out[x] += (agent, courir) +1, miroir in[courir]
    end
    M-->>T: (id, créé)
```

**Une seule fonction d'écriture bas niveau** : `link(src, famille, rôle, cible, +n)`, qui
écrit `out[src]` et `in[cible]` — c'est le `set` de l'étape 1 avec deux composantes de
clé en plus. `compound()`, `accumulate()`, `declare()` (nature) et la nuit l'appellent
toutes ; les invariants de famille sont vérifiés **avant** l'appel (structure : `src` est
neuf ; nature : jamais de retrait).

---

## 5. Comment on lit — et les « notions d'ensemble »

| question | lecture | coût |
|---|---|---|
| « chat est-il un nom ? » | `out[chat].get(nature, est, nom)` | recherche binaire, ~5 ns |
| « tous les verbes » | `in[verbe].slice(nature)` | O(k) — c'est la table |
| « les félins » (corpus) | `in[félin].slice(profil, is_a)` | O(k) |
| « les parties de `courir#1` » | `out[courir#1].slice(structure)` | O(k) |
| « premier plan ? » | `in[courir#1].slice(structure)` vide | O(1) |
| « un chat court-il après une souris ? » | `matching` = **intersection** de `in[chat].slice(structure, agent)` (et des groupes de tête), `in[souris].slice(structure, après)`, `in[courir].slice(structure, kind)` | plus petit ensemble d'abord, < 1 ms |
| « … parmi les individus » | ∩ `in[individu].slice(nature)` — **une tranche de plus dans l'intersection**, rien d'autre | idem |
| « qui ressemble à `renard` ? » | `closests(renard, familles = {profil})` — l'harmonique de D21 sur les voisins communs *dans le même (famille, rôle)* | ~400 candidats, µs |
| « quels événements ressemblent à `courir#1` ? » | `closests(courir#1, familles = {structure})` — **le Levenshtein des squelettes n'existe plus** : c'est le même algorithme sur une autre tranche | idem |
| « proches par le profil *et* par la nature » | `closests(x, familles = {profil, nature})` — les voisins communs se somment sur les deux tranches | idem |
| « qu'est-ce que 20.5 ? » | `numbers[id]` (colonne creuse de valeurs) | ~20 ns |

**Les notions d'ensemble** : parce que toutes les tranches ont la même clé, elles se
combinent avec trois opérations — **intersection** (`matching`, une contrainte par tranche),
**union** (le voisinage « toutes familles »), **différence** (« les notions déclarées `nom` qui
ne sont jamais agent » = `in[nom].slice(nature) ∖ {x : out[x].slice(profil, agent) ≠ ∅}`).
Un `closests` sur un ensemble de familles, c'est l'union des tranches choisies, puis
l'harmonique. Aucune de ces opérations n'a de version « spéciale » par famille.

---

## 6. Ce qui disparaît, et ce qui reste hors du graphe

| disparaît | remplacé par |
|---|---|
| `head`, `count`, `parts`, `occurrences`, `outbound`, `inbound`, `natures`, `members`, les marges | **deux tables**, `out` et `in`, et des tranches |
| `RoleId` u16, la table des rôles, les flags, `kinds[]`, le rôle `nature`, tout enum de type | un rôle = un nœud ; une nature = une arête ; une famille = un id dans la clé |
| `Occurrences`, les trois `Adj` typés différemment | **un** `Adj<Edge>` |
| le Levenshtein des squelettes (REALISATION §2.8.5) comme algorithme dédié | `closests` sur la tranche structure |

**Ce qui reste hors du graphe, et pourquoi** : `Symbols` (les chaînes — D33) ; les
**colonnes de valeurs** (`numbers: f64`, `surface: texte`, `provenance`, `seen`, `confidence`)
— ce ne sont pas des arêtes, ce sont des valeurs attachées à un id ; l'index des empreintes
`skeletons` (dérivé de la tranche structure, reconstructible).

---

## 7. Le coût, chiffré

```
Node (en-têtes)      : out 16 + in 16                                              =  32 octets
une arête            : clé (famrole u32, cible u32) 8 + Edge 8                     =  16 octets, quelle que soit la famille
courir#1             : 32 + out (kind + 5 parties + 2 natures = 8 × 16) + in (0)   = 160
                       + ses miroirs chez les autres (6 × 16 = 96, portés par eux)
chat (20 liens)      : 32 + out (20 profil + 2 natures + 2 dérivé = 24 × 16)        = 416   + ses miroirs
100 M d'événements   : ~18 Go   (contre ~15 Go avec trois familles typées, ~13 Go avec des flags)
```

+20 % par rapport à la version à familles typées. Ce que ça achète : **une seule forme, un
seul `link`, un seul `closests`, un seul `matching`**, et des familles qu'on ajoute sans
toucher au nœud. Le surcoût est physique ; la forme archivée de l'étape 8 le compacte.

---

## 8. Compatibilité avec ta vision, point par point

| ce que tu as dit | où c'est |
|---|---|
| « toutes les familles sont composées de la même chose, une table d'arêtes » | oui : une seule `Adj<Edge>` par direction ; une famille = une tranche |
| « pour les mélanger et en tirer des notions d'ensemble » | §5 : intersection, union, différence, `closests` sur un ensemble de familles |
| « il faut plus de trois familles » | quatre au départ (`dérivé` en plus), et la cinquième est un id — pas un champ |
| « chaque nœud est une table » | `in[X].slice(f)` pour toute famille f |
| « plusieurs outbounds par catégorie, l'outbound = leur itération » | les tranches de `out` ; `out.iter()` les enchaîne |
| « pas de flag ni de type, tout par lecture » | `out[x].get(nature, est, X)` |
| « chaque nœud peut être un rôle » | le rôle est 24 bits de la clé, n'importe quel id |
| « qualifier par l'action réalisée sur l'objet suivant » | profil : `(agent, courir) 340` ; l'action est la cible, le rôle la place |

---

## 9. Ce que ça change à `REALISATION-FINALE.md` (si validé)

| section | avant | après |
|---|---|---|
| §1.2 `Node` | 8 champs | `out`, `in` |
| §1.4 squelette | `head` + `parts` | la tranche structure de `out`, triée (kind compris) |
| §2.2 `matching` | intersection d'`occurrences` | intersection de tranches `in` — toute tranche est une contrainte |
| §2.8.5 (SPEC) Levenshtein des squelettes | algorithme dédié | `closests` sur la famille structure |
| §4 la nuit | écrit `≈`, `instance`, `exception` dans le profil | les écrit dans la famille **dérivé** |
| D43, D51 | trois tables / flags | **une arête, deux tables, des tranches** |

---

## 10. À valider, point par point

1. **La forme unique** : `Node { out: Adj<Edge>, in: Adj<Edge> }`, clé `(famille 8 bits ‖ rôle 24 bits, cible)`, `Edge { count, pmi }` pour toutes les familles.
2. **Les quatre familles de départ** — structure, profil, nature, dérivé — avec le sens de leur compte et leurs invariants (§2), tenus par l'API.
3. **`head`, `parts`, `count` deviennent des arêtes** de structure (`kind` compris dans le squelette).
4. **Une marge et un `z_alpha` par famille, stockés** (`Node.margins[f]`, `Memory.z_alpha[f]`, entretenus par `link`/`set` pour toute famille, D53/D54). `memory/` ne nomme aucune famille (D54) : la façade fixe `Layout` à la création et écrit les numéros dans ses appels.
5. **Les natures portent un compte** (nombre de déclarations).
6. **La règle** : *tout ce qu'on sait d'un nœud est une arête `(famille, rôle, cible) → {count, pmi}` ; les seules données hors du graphe sont les chaînes (`Symbols`) et les colonnes de valeurs.*

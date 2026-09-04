# TAKALAYA — La réalisation technique de la forme finale `🔸`

> **Seconde passe du cadrage du 4 septembre 2026.** La première passe (SPEC 2.6.6, 2.8.5,
> MODELE §7) a posé la théorie : nœuds composés, symboles multilingues, abstractions
> dérivées. Ce document dit **comment** on le réalise : les structures (types Rust), les
> algorithmes (en prose numérotée), les invariants, les mesures. Il ne modifie pas encore
> les specs existantes — c'est la troisième passe qui le fera. Tout est `🔸` proposé.
>
> Trois questions y répondent : (1) comment un composé « tient » dans le graphe ; (2)
> comment on retrouve un composé sans connaître tous ses détails ; (3) comment on dérive
> les abstractions, correctement, et comment on le mesure.

`✅` décidé · `🔸` proposé · `⬜` ouvert · **⚠️** inverse une décision consignée (à valider)

---

## 1. Le nœud composé : contenir par les arêtes, identifier par l'empreinte

### 1.1 — Le mécanisme, sur la phrase

*« Chrystelle voit que le chat bleu court lentement après la souris verte depuis plus
d'une heure. »* Cinq composés sont créés, dans cet ordre (les feuilles d'abord) :

```
g1 = chat   { attribut: bleu }                                   ← groupe nominal
g2 = souris { attribut: vert }
q1 = heure  { nombre: 1, cmp: > }                                ← quantité : « plus d'une heure »
e1 = courir { agent: g1, après: g2, manière: lentement, aspect: en_cours, durée: q1 }
e2 = voir   { agent: chrystelle, patient: e1 }                   ← réification : e1 est un participant
```

Chaque composé est un **id ordinaire** (u32). Il *contient* ses parties par ses **arêtes
sortantes** ; sa **tête** (le verbe, le nom, l'unité) est une arête de rôle réservé `kind`.
Physiquement, dans `Memory`, `e1` est une entrée de `nodes` comme les autres :

```
nodes[e1].outbound = { kind:    { courir: 1 },
                       agent:   { g1: 1 },
                       après:   { g2: 1 },
                       manière: { lentement: 1 },
                       aspect:  { en_cours: 1 },
                       durée:   { q1: 1 } }
nodes[g1].inbound  = { agent: {e1} }            nodes[courir].inbound = { kind: {e1, …tous les courir…} }
nodes[chat].inbound = { kind: {g1, …} }         nodes[bleu].inbound   = { attribut: {g1, …} }
```

**⚠️ Inverse la direction consignée** (MODELE §2.3, roadmap 02 : `chat →agent→ e`). Ici
**le composé pointe vers ses parties** (`e1 →agent→ g1`). Raison : les arêtes sortantes
d'une notion deviennent son **profil** (ce qu'elle *est* : `chat →is_a→ félin 900`,
`chat →agent→ courir 340` — des agrégats à comptes), et ses arêtes entrantes ses
**occurrences** (les composés où elle apparaît). Les deux niveaux sont séparés par la
direction, sans colonne ni marqueur. Avec l'ancienne direction, `outbound(chat)` mélangeait
340 agrégats et 100 000 événements à compte 1.

### 1.2 — Les deux niveaux : profil (agrégats) et occurrences (composés)

À l'ingestion de `e1`, on écrit **deux choses** :

1. les arêtes **structurelles** du composé (ci-dessus), toutes de compte +1 par occurrence
   de ce composé exact ;
2. les arêtes de **profil** sur chaque participant-notion : `g1 →agent→ courir +1`,
   `g2 →après→ courir +1`, `chrystelle →agent→ voir +1`. C'est ce que le noyau de
   l'étape 1 stocke déjà (co-occurrence typée) : `weight`, `links`, `closests`, PMI
   travaillent **sur le profil**.

Règle des marges (PMI, D38) : `m(x)` somme les arêtes de profil seulement — **une arête
dont la source est un composé ou une étiquette est exclue**. Sinon chaque occurrence
compterait deux fois (structurelle + agrégat).

La projection sur la tête (« que fait `chat` ? » alors que l'agent était `g1 = chat{bleu}`)
n'est **pas** matérialisée : c'est une lecture, `Follow(kind)` depuis les groupes de tête
`chat` (`inbound[kind]` de `chat`), sommée. La nuit peut la mettre en cache (§4).

### 1.3 — L'identité : hash-consing par empreinte

> **Hash-consing** : deux termes de même structure reçoivent le même id, une fois pour
> toutes. L'identité d'un composé **est** sa structure.

```rust
pub type RoleId = u16;                         // ⚠️ u8 → u16 : rôles sémantiques + prépositions + structurels

pub struct Skeleton {
    pub head:  NodeId,                          // courir / chat / heure / la classe d'un schéma
    pub parts: Vec<(RoleId, NodeId)>,           // TRIÉ par (rôle, id) ; un rôle peut se répéter (« chat et chien »)
}
impl Skeleton {
    pub fn canonical(head, parts: Vec<(RoleId, NodeId)>) -> Skeleton   // trie, dédoublonne
    pub fn fingerprint(&self) -> u128            // hachage 128 bits de (head, parts) — ex. xxh3_128
}

// dans Memory :
skeletons: FxHashMap<u128, SmallVec<[NodeId; 1]>>,   // empreinte → id(s) ; la collision (2^-64) est GÉRÉE : on vérifie
compounds: FxHashSet<NodeId>,                        // les ids qui sont des composés (colonne creuse, D36)
```

**Algorithme `find(sk)`** : 1) `fp = sk.fingerprint()` ; 2) pour chaque `id` dans
`skeletons[fp]` : relire `skeleton_of(id)` (les arêtes structurelles de `id`, triées) et
comparer à `sk` ; 3) égal → `Some(id)` ; sinon `None`. La comparaison rend l'index exact
même en cas de collision d'empreinte.

**Algorithme `compound(sk, count)`** (dans la façade, qui seule alloue les ids) :
1) `find(sk)` → trouvé : `bump(id, count)` (+count sur chaque arête structurelle) ;
2) sinon : `id = ids.next()` ; `memory.insert_compound(id, sk, count)` — pose `id →kind→ head`
et `id →rôle→ partie` pour chaque partie, insère `compounds`, insère `skeletons[fp] += id` ;
3) rendre `(id, créé: bool)`.

**Invariants** : (I1) un composé ne change jamais — modifier = créer un autre ;
(I2) une partie est toujours un id déjà existant (les feuilles d'abord — pas de cycle
possible par construction, T3.5 devient gratuit) ; (I3) `skeleton_of(find(sk)) == sk`.

`Edge.depth` **disparaît** (toujours 1). Les noms synthétiques `courir#1` disparaissent :
un composé n'a **pas de texte** ; `to_text` le rend en relisant son squelette :
`courir{agent: chat{attribut: bleu}, après: souris{attribut: vert}, …}`.

### 1.4 — Négation, modalité, temps, aspect, quantification : des parties, pas des colonnes

**⚠️ Modifie roadmap 04 B4.1** (colonnes `negated`, `tense`, `modality`, `aspect`,
`quantifier`). Avec le hash-consing, la polarité **doit** être dans le squelette : sinon
« les chats mangent des légumes » et « les chats ne mangent pas de légumes » ont la même
empreinte et fusionnent en un nœud de compte 2 — l'inversion exacte que l'étape 4 combat.

Donc : des **parties vers des notions réservées** (internées dans `new()`) :

```
manger { agent: chat, patient: légume, polarité: non }            ← C1
voler  { agent: chien{quant: aucun}, modalité: possible, polarité: non }   ← C2 « no dog can fly »
être   { agent: rome, identité: capitale, temps: passé }          ← C5
chasser{ agent: chat{quant: tous}, patient: souris }              ← C4 : « all cats » ≠ « some cats » (T4.3 tranché)
```

Le défaut (affirmatif, présent, factuel, non quantifié) est **l'absence** de la partie :
creux par absence, exactement l'esprit de la colonne creuse. D2 est respecté dans
l'esprit : la négation porte sur l'événement (partie de l'événement), la quantification sur
l'argument (partie du groupe-argument).

**Ce qui reste en colonne creuse** (ce qui n'est **pas** l'identité) : la provenance
`provenance: FxHashMap<NodeId, SmallVec<[DocId; 8]>>` et le timecode
`seen: FxHashMap<NodeId, (u32, u32)>` — **par composé**, plus par arête (les arêtes d'un
composé partagent son identité ; les agrégats de profil ne portent que des comptes) ; la
surface `surface: FxHashMap<(NodeId, LangId), Box<str>>` ; les histogrammes de traits
`traits: FxHashMap<(NodeId, LangId, TraitId), FxHashMap<u8, Count>>` ; la valeur des
nombres `numeric: FxHashMap<NodeId, f64>` (§2.3).

### 1.5 — Le rangement physique de `outbound` / `inbound`

```rust
pub struct Node {
    outbound: FxHashMap<RoleId, FxHashMap<NodeId, Edge>>,   // tranche par rôle en O(1) ; profil = itérer les rôles
    inbound:  FxHashMap<RoleId, Occurrences>,               // qui me contient, et dans quel rôle
    outbound_count: Count, inbound_count: Count,            // marges de PROFIL (§1.2)
}
pub struct Edge { count: Count, pmi: PMI }                   // `node` et `depth` retirés (la cible est la clé)
enum Occurrences { Open(FxHashSet<NodeId>), Frozen(Vec<NodeId> /*trié*/) }   // ouvert = écriture ; gelé = intersection
```

`Occurrences::Frozen` trié est ce que le gel d'un calque (D40 `freeze`) produit ; un
bitmap Roaring (cours 06) est la même chose en plus compact — décision d'étape 8. L'étape 1
est le cas `RoleId = 0` (`assoc`) partout.

`⬜` Les composés ont 2 à 6 arêtes : deux `HashMap` par nœud coûtent plus que les données.
Une disposition « petit nœud = `Vec` trié, gros nœud = `HashMap` » est une optimisation
d'étape 8, mesurée, pas un choix de structure logique.

---

## 2. Retrouver sans tout connaître : la subsomption par intersection

### 2.1 — Le problème

La question « un chat court-il après une souris ? » a le squelette
`courir{agent: chat, après: souris}`. Le corpus a stocké `e1` avec **cinq** parties et des
groupes (`chat{bleu}`) à la place des notions. L'égalité d'empreinte ne trouve rien.
Il faut la **subsomption** : les composés dont le squelette *contient* celui de la question.

### 2.2 — L'algorithme `matching(head, parts) -> Vec<NodeId>`

1. Pour chaque contrainte `(rôle, partie)` de la question, prendre l'ensemble
   `inbound[rôle]` de la partie — **et** de ses groupes de tête (`inbound[kind]` de `chat`
   → `{g1, …}`, puis leurs `inbound[agent]`) : la question « chat » accepte « chat bleu ».
2. Trier ces ensembles par taille croissante ; intersecter (listes triées : fusion
   linéaire ; le plus petit domine : `inbound[après]` de `souris` ≈ 2 000, contre 50 000
   pour `inbound[agent]` de `chat`).
3. Filtrer les survivants par `kind == head` (une lecture chacun).
4. Rendre les ids ; l'appelant somme leurs comptes (« 17 fois ») ou les lit un par un.

Coût : linéaire dans le plus petit ensemble — sous la milliseconde à 10⁵ occurrences.
**Mesure** : T — un composé à 5 parties est trouvé par une question à 2 parties, et par
la question sur sa tête (`chat` trouve `chat{bleu}`) ; un composé nié n'est **pas**
trouvé par la question affirmative (la partie `polarité: non` n'est pas demandée… donc
il *serait* trouvé : la question doit **exclure** explicitement `polarité: non` — règle :
`matching` accepte une liste de parties **interdites** ; l'étape 5 les pose par défaut).

### 2.3 — Les nombres sont des nœuds

`q1 = heure{nombre: 1, cmp: >}` : `1` est une **notion** (son étiquette est "1" dans
toutes les langues — une ancre d'alignement gratuite, SPEC 2.6.6), et la colonne
`numeric[1] = 1.0` porte sa valeur pour l'arithmétique de `Compare` (étape 5). « 20,5 kg »
= `kg{nombre: 20.5}`. L'identité reste exacte (2 heures ≠ 1 heure), la moyenne pondérée de
D23 devient une lecture (la nuit peut la mettre en cache).

---

## 3. Les symboles : dédupliqués par la chaîne, pas par le squelette

### 3.1 — Deux index, deux couches

- **`Symbols`** déduplique **par la chaîne** : `(langue, "chat")` → un nœud-étiquette, une
  fois. C'est son hash-consing à elle.
- **`Memory`** déduplique **par le squelette** (§1.3). Une étiquette n'a pas de squelette
  ; un composé n'a pas de chaîne. **Aucun nœud n'a les deux.**

```rust
pub type LangId = u16;
pub struct Symbols {
    langs:     Vec<String>,                                   // "fr", "en", "ja", "rust"… (une langue est aussi une notion)
    by_string: FxHashMap<(LangId, Box<str>), NodeId>,         // la porte : (langue, chaîne) → nœud-étiquette
    text:      FxHashMap<NodeId, (LangId, Box<str>)>,         // creux : seuls les nœuds-étiquettes ont un texte
}
pub struct IdSpace { next: NodeId }                            // L'UNIQUE allocateur (notions, composés, étiquettes)
```

`IdSpace` est partagé par toutes les couches et tous les calques — c'est « le seul point
d'écriture partagé » de D40 (5.11.7), avec `Symbols`, derrière le même `RwLock`.

### 3.2 — Les relations lexicales sont des arêtes de `Memory`

```
(fr,"chat")   →dénote→  chat        12 400        (fr,"chats") →de→ (fr,"chat")     3 100   + partie nombre: pluriel
(en,"cat")    →dénote→  chat         9 800        (en,"chat")  →dénote→ discussion    7 200
(fr,"bagnole")→dénote→  voiture        310        + trait registre: familier (colonne traits)
(fr,"chat")   →traduit→ (en,"cat")   9 800        ← compte = fois vus alignés (§4.1)
```

**Lire** `"chats"` (fr) : `by_string` → nœud-étiquette → `outbound[de]` → lemme →
`outbound[dénote]` → notions candidates (une ou plusieurs, 2.5 amendé) → la
désambiguïsation est une conductance avec le contexte de la phrase (étape 5, `Closest`).
Une chaîne **inconnue** : Levenshtein de chaînes sur `by_string` de la même langue, borné
à distance 2 sur les chaînes de longueur voisine (index par longueur) → lemmes candidats.

**Écrire** une notion en langue L : `inbound[dénote]` de la notion, filtrer sur
`text[id].0 == L` (une centaine d'étiquettes au plus — scan), prendre le compte maximal ;
fléchir = `inbound[de]` du lemme filtré par les parties de traits demandées (nombre, temps).
Sinon : la chaîne de replis 3.6.6.

**L'étape 1 devient le cas particulier** : une langue par défaut, `intern("math")` =
étiquette `(défaut, "math")` + notion neuve + arête `dénote` (1 : 1 à la création) ;
`notion_count` compte les notions atomiques (ni composé, ni étiquette).

### 3.3 — Fusion et scission (alias)

`alias: FxHashMap<NodeId, NodeId>` dans le calque `alias` (nuit). Le jour, la façade
résout `id = resolve(id)` à l'entrée de chaque lecture (chaîne suivie jusqu'au bout,
compressée à la nuit) ; les arêtes internes pointent encore vers l'ancien id jusqu'à la
nuit suivante, qui **fusionne physiquement** (somme des arêtes de profil, réécriture des
`inbound`, réempreinte des composés touchés — leurs parties ont changé d'id). La scission
est l'inverse : créer un id neuf, répartir les arêtes de profil par amas (§4.1), réempreinter.

---

## 4. La nuit : les calques dérivés, dans l'ordre

Chaque travail lit la base gelée et **écrit un calque** (D40) jetable : `adds` pour les
arêtes et composés neufs, une colonne `confidence: FxHashMap<NodeId, f32>` pour les
flottants dérivés (la seule place où un flottant dérivé est autorisé, comme `pmi`). L'ordre
compte : chaque travail suppose les précédents.

| # | calque | ce qu'il produit | entrée |
|---|---|---|---|
| 1 | `alias` | fusions (mêmes voisinages) et scissions (voisinage bipartite révélé par une autre langue) | profil, `dénote`, `traduit` |
| 2 | `pmi` | `Edge.pmi` sur le profil (D38.5, déjà spécifié) | profil |
| 3 | `similaires` | pour chaque notion, ses 50 plus proches, **par rôle**, pondérés PMI | profil + pmi |
| 4 | `schémas` | les composés abstraits, leur support, leur couverture, leurs instances | composés + `is_a` + similaires |
| 5 | `exceptions` | `x →exception→ S` | schémas + composés niés |
| 6 | `motifs` | la confiance de chaque (relation, motif) par prédiction masquée | tout ce qui précède |

Parallélisme : 3 et 4 sont indépendants par notion / par tête → `rayon` (étape 8).

### 4.1 — `similaires` et `alias`

`s(a, b)` = score harmonique (D21) calculé sur le profil avec les **PMI** à la place des
comptes, et **par rôle** : un voisin commun ne compte que dans le même rôle
(`chat →agent→ courir` et `renard →agent→ courir` : oui ; `agent` contre `patient` : non).
Normalisé par le score de `a` avec lui-même → [0, 1]. Sortie : `a →≈→ b` (compte = ⌊1000·s⌋)
dans le calque, 50 par notion.

**Fusion** : `s(a, b) ≥ 0,9` **et** `s(b, a) ≥ 0,9` **et** (même langue d'étiquette : deux
mots) ou (langues différentes : au moins une ancre commune — nombre, nom propre, lien
interlangue, code) → `alias[b] = a`. **Scission** : pour une notion `a` dont les étiquettes
dans une langue L sont ≥ 2 (`lawyer`, `avocado`) : partitionner `outbound(a)` par
l'étiquette L qui co-occurre (via `traduit`/contextes) ; si les deux amas ont
`s(amas1, amas2) ≤ 0,1` → scinder. **Mesure** : 100 fusions tirées, lues par un humain,
≥ 90 % de « même chose » ; 0 scission fausse sur 50 lues.

### 4.2 — `schémas` : l'algorithme d'abstraction

> **Schéma** : un composé dont une ou plusieurs parties sont des **classes** (des notions
> atteintes par `is_a`) au lieu d'instances. `manger{agent: [carnivore], patient: [rongeur]}`.

**Les parents d'une notion** : `parents(x)` = les cibles `is_a` de `x` dans le profil de
PMI ≥ 1,0, au plus 3, triées par PMI. (`chat` → félin, animal de compagnie, mammifère.)
Un groupe a pour parent sa **tête** (`chat{bleu}` → chat). Chaîne bornée à **L = 3**.

**Pour chaque tête `v` (verbe ou nom), en parallèle :**

1. Instances : `I = inbound[kind](v)` — tous les composés de tête `v`, avec leurs comptes.
2. Pour chaque instance `c = v{r₁: p₁, …, rₖ: pₖ}` (k ≤ 4 rôles considérés, les autres
   ignorés) : pour chaque rôle `rᵢ`, la chaîne `Aᵢ = [pᵢ, parents…]` (≤ 4 niveaux).
   Les candidats = le produit des chaînes (≤ 4⁴ = 256 ; en pratique ~16). Pour chaque
   candidat `S = v{r₁: a₁, …}` avec **au moins une classe** : `num[S] += count(c)` ;
   `support[S] += 1` (instances distinctes) ; et pour chaque `(rᵢ, aᵢ)` :
   `denom[v, rᵢ, aᵢ] += count(c)`.
3. Garder `S` si `support[S] ≥ 3` (instances distinctes) — le seuil `s_min`.
4. **Couverture** : `cov(S) = num[S] / min_i denom[v, rᵢ, aᵢ]` — la part des événements
   `v` de classe `aᵢ` qui suivent le motif entier. « Les carnivores mangent des rongeurs » :
   12 instances, 140 événements `manger` à agent carnivore → 0,086 ; « les félins
   mangent des rongeurs » : 9 / 20 → 0,45. Les deux sont gardés : ce sont deux affirmations.
5. Écrire dans le calque : `compound(S, num[S])` (le hash-consing dédoublonne les
   candidats venus d'instances différentes — c'est lui qui **compte** le support),
   `confidence[S] = cov(S)`, et `S →instance→ c` pour les 8 instances de plus fort compte
   (provenance bornée, D29).
6. **Niveau** : jamais stocké ; `level(S)` = Σ pas `is_a` montés — se relit depuis les
   `instance`.

**Complexité** : Σ_instances (candidats) ≈ 10⁸ × 16 = 1,6·10⁹ opérations de table → de
l'ordre de l'heure sur un cœur, minutes sur 16 (les têtes sont indépendantes). Incrémental
la nuit suivante : seules les instances neuves (calque du jour) s'ajoutent — `num`,
`support`, `denom` sont des sommes.

**Ce qui rend l'abstraction correcte, et comment on le vérifie :**
- *bruit des `is_a`* : PMI ≥ 1,0 et 3 parents au plus (« chat is_a problème » ne passe pas) ;
- *polysémie* : `alias` (scission) tourne **avant** (§4, ordre) ;
- *sur-généralisation* : la couverture est portée ; le raisonneur (§5) préfère le niveau
  **le plus spécifique** qui a du support ;
- *négation* : les composés niés (`polarité: non`) s'abstraient de la même façon →
  `manger{[chat], [légume], polarité: non}` est un schéma comme un autre ;
- **mesures** : (M1) corpus synthétique avec une règle plantée (12 événements
  carnivore/rongeur parmi 1 000 de bruit) → le schéma sort avec `support 12`, et **aucun**
  schéma de support ≥ 3 n'apparaît sur le bruit ; (M2) 100 schémas de couverture ≥ 0,3
  tirés sur un vrai corpus, lus (« les félins mangent des rongeurs : oui/non ») → ≥ 80 % ;
  (M3) la prédiction masquée (§4.4).

### 4.3 — `exceptions`

Pour chaque schéma `S = v{…, rᵢ: [A], …}` de couverture ≥ 0,5 : pour chaque composé
**nié** `n = v{…, rᵢ: x, …, polarité: non}` avec `x is_a A` (chaîne ≤ 3) et les autres
parties compatibles (subsomption §2.2) : `x →exception→ S` (compte = compte de `n`).
« Le pingouin ne vole pas » : `voler{agent: pingouin, polarité: non}` contre
`voler{agent: [oiseau]}` → `pingouin →exception→ voler{[oiseau]}`. Le jour, c'est une
lecture de `outbound[exception]`.

### 4.4 — `motifs` : la confiance apprise par prédiction masquée

> **Motif** (D24, 3.5.11.5) : la forme d'un chemin, écrite en rôles — `(≈, agent)` =
> « passer à un voisin similaire, puis suivre `agent` » ; `(is_a↑2, kind)` = « monter deux
> classes, puis lire le schéma ».

1. Tirer 1 000 composés `c` de premier plan, de compte ≥ 2, au hasard.
2. Pour chacun, **masquer** une partie `(r, p)` : la question devient `c` sans `(r, p)`,
   le trou est `r`.
3. Pour chaque motif `M` de la table (≤ 3 pas, ~20 motifs posés à la main) : produire les
   candidats par `M` seul (§5), classés par conductance ; noter si `p` est premier.
4. `confiance[M, kind(c)] = réussites / tentatives` — **par tête** (`mange` se transfère par
   `is_a` à 0,9 ; `s'appelle` à 0,0).
5. Écrire la table (des flottants dérivés → `confidence`, clé = un composé
   `motif{tête: v, forme: M}` — encore un composé).

**C'est la mesure du système entier** (test #24) : « sur 1 000 parties `patient` de
`manger` masquées, ≥ 60 % retrouvées au premier rang par le meilleur motif ; sinon
l'abstraction ne marche pas ». Elle se relance chaque nuit : la courbe dit si le corpus
ou les seuils ont dérivé.

---

## 5. Le jour : combler un trou, concrètement

Question : `manger{agent: renard, patient: souris}` — réponse attendue : oui/non/inconnu,
la confiance, la trace.

1. **Lecture** : `matching(manger, [(agent, renard), (patient, souris)])` (§2.2), parties
   interdites `{polarité: non}` → hit → réponse « oui, N fois », fin.
2. **Ouvrir le calque de question** (D40, 4.6) — vide ; il recevra les hypothèses.
3. **Générer les chemins**, chacun = (liste d'arêtes, conductance) :
   - *latéral* : pour chaque participant `p` : `outbound[≈](p)` (calque `similaires`, 50,
     tronqué au curseur `largeur`) ; pour chaque `(q, s)` : `matching` avec `p := q` → hit
     `c` → chemin `[p ≈ q (s), c (count)]` ;
   - *montée* : pour chaque combinaison de niveaux `(a₁, …, aₖ)` (≤ 16) : `find` du
     schéma `manger{a₁, …}` dans `schémas` → hit `S` → chemin `[p is_a… aᵢ (pmi), S (cov)]` ;
     la base elle-même peut contenir « les carnivores mangent des rongeurs » lu tel quel —
     `matching` le trouve aussi ;
   - *exceptions* : pour chaque `S` trouvé, `outbound[exception]` des participants et de
     leurs parents → si `x →exception→ S` avec `x` = un participant ou son ancêtre **plus
     proche** que `aᵢ` : le chemin par `S` est **coupé** ;
   - *négatif direct* : `matching` avec `polarité: non` à chaque niveau → un hit à un niveau
     ≤ celui du meilleur chemin positif → coupe, et compte comme preuve « non ».
4. **Agréger** : conductance totale = Σ (parallèle) des chemins non coupés, chacun =
   harmonique (série) de ses arêtes, pondéré par `confiance[motif, manger]` ; les chemins
   « non » de même. Réponse : oui / non / inconnu selon le rapport et un seuil ; la trace
   = les chemins, dans l'ordre de conductance.
5. **Jeter le calque** (rembobinage = `drop`).

Coût : 50 latéraux + 16 montées + exceptions ≈ 100 `matching` ≈ quelques ms.

---

## 6. Ce que ça change à l'existant — la liste pour la troisième passe

| Existant | Devient | Nature |
|---|---|---|
| `Edge { node, depth, count, pmi }` | `Edge { count, pmi }` (cible = clé, `depth` retiré) | simplification |
| `Node.outbound: Map<NodeId, Edge>` | `Map<RoleId, Map<NodeId, Edge>>` | élargissement (étape 2) |
| `Node.inbound: Set<NodeId>` | `Map<RoleId, Occurrences>` (ouvert = set, gelé = vec trié) | élargissement |
| `Memory` | + `skeletons` (empreinte 128 bits), `compounds`, colonnes creuses (§1.4), `numeric` | ajout |
| `Symbols { to_id, to_name }` | `{ langs, by_string: (lang, str) → id, text: id → (lang, str) }` + `IdSpace` séparé | **refonte** (§3.1) |
| roadmap 02 `event()` + `Skeleton` en `HashMap<Skeleton, NodeId>` | `compound()` générique + empreinte + vérification | **⚠️ direction inversée** (§1.1) |
| roadmap 03 B3.3 (détour sur la classe) | le détour est une partie du groupe | ⚠️ corrigé (MODELE §7.1) |
| roadmap 04 B4.1 (colonnes négation/temps/modalité/quantif) | des **parties** vers des notions réservées | **⚠️** (§1.4) |
| roadmap 04 B4.3/B4.4 (timecode, provenance **par arête**) | **par composé** | simplification |
| roadmap 04 B4.5 (quantité `f32` par arête) | `unité{nombre: N, cmp}` + `numeric` | (§2.3) |
| D20 (noms de l'API) | + `compound`, `find`, `matching`, `skeleton_of`, `resolve` | ajout |
| MODELE §2.3, §3 | direction, parties, empreinte | ⚠️ |
| SPEC 2.6.5 (`(id, langue) → nom`) | 2.6.6 monde B : étiquettes = nœuds, `dénote` | extension |
| SPEC 2.8.4 (matérialisation validée par un humain) | calque `schémas` automatique, tracé, jetable | ⚠️ |

**Ce qui ne change pas** : un nœud est un `u32` sans texte (D8) ; les comptes `u32` (D38) ;
le PMI en cache (D38.5) ; la conductance harmonique (D21) ; les couches minces (D33) ; les
calques (D39/D40) ; le fichier entier archivé (D18 bis A) — **et chaque colonne nouvelle
y est persistée par les derives**.

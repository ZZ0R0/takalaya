# TAKALAYA — La réalisation technique de la forme finale `✅`

> **Cadrage du 4 septembre 2026, trois passes.** Théorie (SPEC 2.6.6, 2.8.5, MODELE §7) →
> réalisation (ce document) → consignation dans les specs et la roadmap (faite le même
> jour, sur délégation de l'utilisateur : « si tu estimes qu'il est abouti, consigne »).
> Ce document est **la référence** : quand une roadmap et lui divergent, c'est lui qui a
> raison, et la roadmap se corrige.
>
> **Réalisé et vérifié de bout en bout le 5 septembre 2026** : une implémentation de
> référence (`cours/reference/`) a passé 118 tests + 9 perfs sur les étapes 2 à 10 ; les
> corrections qu'elle a imposées sont dans `SPECS-A-CADRER.md` partie 9 et dans chaque
> roadmap. Ce document reste la référence de la forme ; la roadmap dit comment la coder.
>
> Il répond à trois questions : (1) comment un composé « tient » dans le graphe ; (2)
> comment on retrouve un composé sans connaître tous ses détails ; (3) comment on dérive
> les abstractions, correctement, et comment on le mesure. Les décisions sont numérotées
> **D42–D50** dans `SPECS-A-CADRER.md`.

`✅` décidé · `🔸` à confirmer en codant · `⬜` ouvert · **⚠️** inverse une décision antérieure
(consignée sur délégation ; à contester explicitement si désaccord)

---

## 0. Ce que « 99 % des cas » veut dire, et ce qui reste dehors

Le crible a été passé sur le catalogue entier de `SPECS-GLOBALES.md` §3 (familles A à I :
prédicat-argument, composition, portée, récursion, coordination, référence, langues,
traits, ambiguïtés) et sur la phrase de référence (MODELE §7). **Tout ce que le catalogue
décrit se représente** avec les structures de ce document, sans cas spécial. Ce qui reste
dehors n'est pas du stockage : la résolution des anaphores (F2, F3) et de l'attachement
(I1) est le travail de l'extracteur (Cortex 3.3) — le stockage peut tenir les deux
lectures d'une ambiguïté (deux composés), c'est l'extracteur qui choisit ; la **qualité**
du raisonnement (les motifs) est empirique et se mesure chaque nuit (§4.4).

---

## 1. Le nœud composé : contenir par le squelette, identifier par l'empreinte

### 1.1 — Sur la phrase

*« Chrystelle voit que le chat bleu court lentement après la souris verte depuis plus
d'une heure. »* Cinq composés, les feuilles d'abord :

```
g1 = chat   { attribut: bleu }                                   ← groupe nominal
g2 = souris { attribut: vert }
q1 = heure  { nombre: 1, cmp: > }                                ← « plus d'une heure »
e1 = courir { agent: g1, après: g2, manière: lentement, aspect: en_cours, durée: q1 }
e2 = voir   { agent: chrystelle, patient: e1 }                   ← réification : e1 est une partie de e2
```

Un composé est un `u32` ordinaire. Il **contient** ses parties dans son squelette ; il
**s'identifie** par l'empreinte de ce squelette ; il **apparaît** dans les occurrences de
chacune de ses parties. Trois champs, une entrée de `nodes` :

```
nodes[e1] = { head: courir,
              parts: [(agent, g1), (après, g2), (aspect, en_cours), (durée, q1), (manière, lentement)],   ← trié
              count: 1,
              outbound: { patient: {voir: 1} },        ← son profil : e1 est patient de voir (§1.3)
              occurrences: { patient: {e2} } }         ← qui me contient : e2, en patient
nodes[g1].occurrences  = { agent: {e1} }
nodes[courir].occurrences = { kind: {e1, … tous les événements courir} }
nodes[chat].occurrences   = { kind: {g1, …} }          nodes[bleu].occurrences = { attribut: {g1, …} }
```

### 1.2 — Les structures (D51 — une arête, deux tables, des tranches ; 5 septembre 2026)

```rust
pub type NodeId = u32;   pub type Count = u32;   pub type PMI = f32;          // ids à partir de 1

/// La clé d'une arête : famille (8 bits) ‖ rôle (24 bits), puis la cible. Triée → plages.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key { pub famrole: u32, pub node: NodeId }
impl Key {
    pub fn new(family: u8, role: NodeId, node: NodeId) -> Key { Key { famrole: (family as u32) << 24 | role, node } }
    pub fn family(&self) -> u8 { (self.famrole >> 24) as u8 }
    pub fn role(&self) -> NodeId { self.famrole & 0x00FF_FFFF }
}
pub struct Edge { pub count: Count, pub pmi: PMI }            // la valeur d'une arête SORTANTE : le compte, et le PMI (un cache, D38)

pub enum Adj<V> { Small(Vec<(Key, V)>), Large(BTreeMap<Key, V>) }       // trié / ordonné ; promotion à 8 ; freeze() → Small + shrink (D52.2)
impl<V: Copy + Default> Adj<V> {                                           // V = Edge en sortie (16 octets l'entrée), Count en entrée (12) — D57
    pub fn slice(&self, famrole: u32) -> impl Iterator<Item = (&Key, &V)>      // Small : deux partition_point ; Large : range()
    pub fn family(&self, f: u8) -> impl Iterator<…>                           // la plage f<<24 ..< (f+1)<<24
    pub fn get(&self, key: Key) -> Option<&V>
    pub fn entry(&mut self, key: Key) -> &mut V                               // à sa place ; > 8 → Large
    pub fn freeze(&mut self)                                                  // Large → Small
}

pub struct Node { pub(crate) out: Adj<Edge>, pub(crate) r#in: Adj<Count>, pub(crate) margin: u64 }   // le miroir : le compte seul ; la marge de la famille `stats`

pub enum NodeStore { Dense(Vec<Node>), Sparse(FxHashMap<NodeId, Node>) }   // base dense (ids denses, sauvegarde déterministe) ; calque creux (D52.1)
pub struct Families { pub structure: u8, pub stats: u8, pub nature: u8, pub derived: u8 }   // CHOISIES par le remplisseur à la création (D58)
pub struct Layout { pub families: Families, pub kind: NodeId }   // la DISPOSITION : les familles, et le rôle de tête (fourni par la façade)
pub struct Memory {
    nodes:      NodeStore,
    layout:     Layout,                           // sauvegardée avec la base ; aucune valeur par défaut (D58)
    z_alpha:    f64,                              // Σ marge^α sur la famille `stats`, entretenu par différence (D53.2)
    skeletons:  FxHashMap<u64, NodeId>,           // empreinte 64 bits de la tranche `structure` → id, VÉRIFIÉE (D52.5)
    collisions: FxHashMap<u64, Vec<NodeId>>,      // les rares empreintes partagées
    numbers:    FxHashMap<NodeId, f64>,           // colonnes de VALEURS (étape 4 : + surface, seen, provenance, confidence)
}

// aucune constante de famille (D58) : les tests et Cortex choisissent, par exemple Families { structure: 0, stats: 1, nature: 2, derived: 3 }
pub const KIND: NodeId = 1;   pub const ASSOC: NodeId = 2;   pub const IS_A: NodeId = 3;   pub const EST: NodeId = 4;   // … 18
```

`in[chat]`, tel qu'il est en mémoire — **un seul tableau trié** — dans une base créée avec `structure: 0` et `stats: 1` :

```
  famrole          famille   | rôle   nœud            count
  0x00_000001      structure kind     chat{bleu}#g1     12   ┐ « les groupes dont je suis la tête »
  0x00_000001      structure kind     chat{noir}#g7      7   ┘
  0x00_000013      structure agent    courir#e1          1   ┐ « les événements où je suis agent »
  0x00_000013      structure agent    manger#e4          1   ┘
  0x01_000003      stats     is_a     chaton            70   ┐ « chat est une table : ses sous-catégories »
  0x01_000003      stats     is_a     siamois           40   ┘
```

Ce que les anciens champs deviennent : `head` = l'arête `(structure, kind, tête)` ;
`count` du composé = **le compte de cette arête `kind` seule** (les parties portent `1`,
D52.4) ; `parts` = `out.family(structure)` ; `occurrences` = `in.family(structure)` ;
`outbound`/`inbound` = la famille `stats` ; `natures`/`members` = la famille `nature` —
**jamais sur un composé : sa nature se déduit de sa tête** (`kind → verbe` = événement,
`kind → nom` = groupe, `kind → unité` = quantité, D52.3 — la déduction vit dans la FAÇADE, D54) ; UNE marge par nœud et UN `z_alpha`
(`Node.margin`, `Memory.z_alpha`), entretenus par `link`/`set` quand la famille écrite est `layout.families.stats` (D53, D57). Aucun
code ne nomme une famille (D58) : celui qui remplit la base choisit ses quatre numéros à sa création (`Takalaya::new(langue, families)`),
ils sont sauvés dans le `Layout` de la base, et `memory/`, la façade, la nuit, le raisonneur les y relisent (`self.families().stats`,
`memory.layout().families`). Toute autre valeur est une famille libre (étape 10). Le sens du compte dépend de la fonction de la famille,
et c'est `reserved.rs` qui le dit (D57) : `structure` = occurrences du composé sur la tête, 1 sur une partie ; `stats` = occurrences ;
`nature` = 1 ; `derived` = millièmes de confiance.

**Une seule écriture bas niveau** : `link(src, famille, rôle, dst, +n)` — `out[src]` et
`in[dst]`, miroir (`Reflexive`, `NENode`). `replace`/`accumulate` de la façade (profil, D56), `declare`
(nature), `insert_compound`/`bump` (structure + nature + projection), la nuit (dérivé)
l'appellent toutes ; les invariants de famille sont vérifiés avant.

**⚠️ La direction consignée est inversée** (MODELE §2.3 et roadmap 02 écrivaient
`chat →agent→ e`). Ici le composé *contient* (sa tranche `structure` sortante) et la
partie *est contenue* (sa tranche `structure` entrante) : ce n'est pas une arête de profil.
Le profil ne porte que des agrégats.

### 1.3 — Les deux niveaux, et la projection sur les têtes (D44)

À `compound(sk, count)` (création ou rappel), `Memory` écrit :

1. la **structure** : `head`, `parts`, `count += count`, et pour chaque partie `(r, p)` :
   `nodes[p].occurrences[r] += id` ; `nodes[head].occurrences[kind] += id` ;
2. le **profil**, automatiquement : pour chaque partie `(r, p)`, pour chaque nœud `x` de
   la **chaîne des têtes** de `p` (`p`, puis `head(p)` si `p` est un composé, puis
   `head(head(p))`… jusqu'à une notion atomique) : `x →r→ head(sk)` **+count** dans
   `outbound[r]` de `x` (et `inbound[r]` de `head(sk)`, et les deux marges).

Sur `e1` : `g1 →agent→ courir +1` **et** `chat →agent→ courir +1` ; `g2 →après→ courir`
et `souris →après→ courir` ; `lentement →manière→ courir`. Sur `e2` : `chrystelle →agent→ voir`,
`e1 →patient→ voir` **et** `courir →patient→ voir`. Sans la chaîne des têtes, le profil de
`chat` mourrait de faim : la plupart des mentions portent un modificateur.

**Ce qui n'est pas écrit** : l'association entre co-participants (`chat →assoc→ souris`,
le signal du POC). Elle reste disponible par `accumulate(s, ASSOC, c, n)` (D56) — c'est l'extracteur qui
décide de la poser (SPEC 5.10 : takalaya stocke, Cortex décide).

**Marges et PMI** : sur le profil seul, par construction — la structure n'est pas dans
`outbound`. La projection compte une occurrence sous chaque tête de la chaîne : c'est le
marginal voulu (« combien de fois `chat`, groupé ou non, est agent de `courir` »).

### 1.4 — L'identité : hash-consing par empreinte (D42)

> **Hash-consing** : deux termes de même structure reçoivent le même id, une fois pour
> toutes. L'identité d'un composé **est** sa structure.

```rust
pub struct Skeleton(Vec<Key>);          // la tranche `structure` sortante, triée — (kind, tête) compris
impl Skeleton {
    pub fn canonical(head: NodeId, parts: Vec<(NodeId, NodeId)>) -> Skeleton   // pousse (kind, head) + (rôle, partie), trie
    pub fn fingerprint(&self) -> u64                                           // hachage 64 bits des clés triées — VÉRIFIÉ ensuite (D52.5)
}
```

- `find(&sk) -> Option<NodeId>` : `fp = sk.fingerprint()` ; le candidat `skeletons[fp]`
  puis ceux de `collisions[fp]` : comparer `out[id].family(structure)` (déjà triée) à `sk`
  **clé à clé** ; égal → `Some(id)`. La comparaison rend l'index exact malgré une
  collision — c'est pourquoi 64 bits suffisent (D52.5).
- `insert_compound(id, sk, count)` : `link(id, structure, kind, tête, count)` puis
  `link(id, structure, rôle, partie, 1)` pour chaque partie (miroirs = les occurrences ;
  **aucune nature déclarée sur le composé**, D52.3), la projection (§1.3),
  `skeletons[fp] = id` (ou `collisions`). L'`id` vient de `IdSpace` (§3.1), alloué par la
  façade : `compound(sk, count)` = `find` → `bump(id, count)` (count + profil) ou
  `insert_compound(ids.next(), sk, count)`. Rend `(id, créé: bool)`.

**Invariants** (I1) un composé ne change jamais — modifier = créer un autre ; (I2) une
partie est un id déjà existant → les feuilles d'abord → **aucun cycle possible** (T3.5
devient gratuit) ; (I3) `skeleton_of(find(sk)) == sk` ; (I4) `pleuvoir{}` (tête sans
partie — « il pleut ») est un composé distinct de la notion `pleuvoir`.

Les noms synthétiques `courir#1` disparaissent : un composé n'a **pas de texte** ;
`to_text` le rend en relisant `head` et `parts`, récursivement :
`courir{agent: chat{attribut: bleu}, après: souris{attribut: vert}, …}`.

### 1.5 — Polarité, modalité, temps, aspect, quantification : des parties (D45)

**⚠️ Modifie roadmap 04 B4.1** (colonnes `negated`, `tense`, `modality`, `aspect`,
`quantifier`). Avec le hash-consing c'est obligatoire : sinon « les chats mangent des
légumes » et « ne mangent pas » ont la même empreinte et fusionnent en un nœud de compte 2
— l'inversion exacte que l'étape 4 combat. Donc des **parties** vers des notions réservées
(internées dans `new()`) :

```
manger { agent: chat, patient: légume, polarité: non }                           ← C1
voler  { agent: chien{quant: aucun}, modalité: possible, polarité: non }         ← C2
être   { agent: rome, identité: capitale, temps: passé }                         ← C5
chasser{ agent: chat{quant: tous}, patient: souris }  ≠  chat{quant: certains}    ← C4 (T4.3 tranché)
dire   { agent: le_monde, patient: e }                                           ← rapport, évidentialité
```

Le défaut (affirmatif, présent, factuel, non quantifié) est **l'absence** de la partie :
creux par absence. D2 est respecté dans l'esprit : la négation sur l'événement (partie de
l'événement), la quantification sur l'argument (partie du groupe-argument).

### 1.6 — Ce qui reste en colonne creuse (D45)

Ce qui n'est **pas** l'identité :

```rust
provenance: FxHashMap<NodeId, SmallVec<[DocId; 8]>>,          // par COMPOSÉ (plus par arête) — D29
seen:       FxHashMap<NodeId, (u32, u32)>,                    // premier / dernier jour — par composé — D28
surface:    FxHashMap<(NodeId, LangId), Box<str>>,            // le texte, par langue — D25 amendé
traits:     FxHashMap<(NodeId, LangId, TraitId), FxHashMap<u8, Count>>,   // histogrammes B4.2, par langue — D4
numeric:    FxHashMap<NodeId, f64>,                           // la valeur des notions-nombres (§2.3)
confidence: FxHashMap<NodeId, f32>,                           // flottants DÉRIVÉS, calques de nuit seulement (§4)
```

Les agrégats de profil ne portent que des comptes (et le cache `pmi`) : la provenance
d'un lien de profil se lit par ses occurrences.

### 1.7 — Les individus : l'ancrage (D46)

`chat{attribut: bleu}` est une **description** : tous les chats bleus du corpus s'y
comptent — c'est voulu, c'est la statistique. Un **individu** (« ce chat-là, dans cette
conversation ») est un composé avec une partie d'**ancrage** : `chat{attribut: bleu,
contexte: doc42}` où `doc42` est une notion (le document, le tour de dialogue). Deux
régimes, un mécanisme : **l'ingestion de corpus n'ancre pas** (comptes) ; **la mémoire de
dialogue ancre** (4.x : un référent par entité de la conversation). Les noms propres
(`chrystelle`) sont des notions atomiques ; deux Chrystelle se séparent par scission (§4.1)
quand leurs voisinages divergent.

---

## 2. Retrouver sans tout connaître : la subsomption (D47)

### 2.1 — Le problème

La question « un chat court-il après une souris ? » a le squelette
`courir{agent: chat, après: souris}` ; le corpus a `e1` avec cinq parties et des groupes.
L'égalité d'empreinte ne trouve rien. Il faut la **subsomption** : les composés dont le
squelette *contient* celui de la question.

### 2.2 — `matching(head, parts, forbidden) -> Vec<NodeId>`

1. Pour chaque contrainte `(r, p)` : l'ensemble `S(r, p)` = `occurrences[r]` de `p` **∪**
   `occurrences[r]` de chaque composé dont la chaîne des têtes atteint `p`
   (`occurrences.slice(KIND)` de `chat` = `{g1, …}`, puis leurs `occurrences[agent]`) — la
   question « chat » accepte « chat bleu ». Borner la descente à 2 niveaux.
2. Trier les tranches par taille ; **intersecter** — toutes sont triées par nœud : fusion
   linéaire (`Small`) ou parcours ordonné (`Large` = `BTreeMap`). Le plus petit domine : 2 000 pour `(après, souris)` contre
   50 000 pour `(agent, chat)`.
3. Filtrer par `head == head demandé` (si donné) et par **absence** de toute partie
   interdite (`forbidden`, ex. `(polarité, non)` — sinon la question affirmative
   trouverait les composés niés).
4. Rendre les ids ; l'appelant somme les `count` (« 17 fois ») ou les lit un par un.

Coût : linéaire dans le plus petit ensemble — sous la milliseconde à 10⁵ occurrences.
`Adj::Small` (trié) est ce que `freeze` (D40) produit ; Roaring (cours 06) est
la même chose en plus compact — étape 8.

### 2.3 — Les nombres sont des nœuds (D45)

`q1 = heure{nombre: 1, cmp: >}` : `1` est une notion — son étiquette est "1" dans toutes
les langues, une **ancre** d'alignement gratuite (§4.1) — et `numeric[1] = 1.0` porte sa
valeur pour `Compare` (étape 5). « 20,5 kg » = `kg{nombre: 20.5}`. L'identité reste exacte
(2 heures ≠ 1 heure) ; la moyenne pondérée de D23 devient une lecture. `⬜` Les questions
d'intervalle (« entre 10 et 20 kg ») demandent un index ordonné sur `numeric` — étape 5.

---

## 3. Les symboles : dédupliqués par la chaîne, dans `Symbols` (D48, amendée le 04/09 au soir)

> **⚠️ Amendement du soir** (trouvé en écrivant la roadmap 02 sous forme de pas) : si les
> étiquettes étaient des nœuds de `Memory` reliés par des arêtes `dénote`, ces arêtes
> compteraient dans `global_links_count` et dans `links` — les tests de l'étape 1
> casseraient, et la morphologie (une affaire de langue) entrerait dans le graphe
> sémantique. Donc : **une étiquette n'est pas un nœud.** Elle vit dans `Symbols`, par
> langue, avec la liste des notions qu'elle dénote. `Memory` reste purement sémantique
> (D33 : les chaînes d'un côté, les ids de l'autre). Le « calque lexical par langue » de
> SPEC 2.6.6 devient : **un fichier de `Symbols` par langue**, mappable à part.

### 3.1 — Les structures

```rust
pub type LangId = u16;   pub type LabelId = u32;      // un LabelId est un index DANS SA LANGUE

pub struct Label { pub text: Box<str>, pub denotes: Vec<(NodeId, Count)> }      // trié par compte ; la langue est le conteneur
pub struct Form  { pub lemma_label_id: LabelId, pub traits: Vec<(u8, u8)> }     // étape 7

pub struct Language {                                    // UNE TABLE PAR LANGUE (structure de l'utilisateur, 6 septembre)
    name:      String,                                   // "fr", "en", "ja", "rust", "phon"…
    labels:    Vec<Label>,                               // LabelId = l'index
    by_string: FxHashMap<Box<str>, LabelId>,             // la porte : dédup PAR LA CHAÎNE, lue avec un &str (sans allouer)
    by_len:    FxHashMap<usize, Vec<LabelId>>,           // l'index par longueur (mots inconnus)
    forms:     FxHashMap<Box<str>, Vec<Form>>,           // étape 7 : les formes fléchies
}
pub struct Symbols {
    langs:     Vec<Language>,                            // LangId = l'index ; 0 = "vocabulaire", 1 = la langue des textes (D55)
    of_notion: FxHashMap<NodeId, Vec<(LangId, LabelId)>>, // l'inverse, global : les étiquettes d'une notion, toutes langues
}
pub struct IdSpace { next: AtomicU32 }    // L'UNIQUE allocateur : notions, composés, tous les calques — dans ids.rs
```

**Le tampon d'unification (6 septembre 2026).** `Symbols` n'attribue jamais de numéro : elle
`bind(lang, texte, id)` une chaîne à un id **déjà créé**. L'attribution est une seule fonction
de la façade, `Takalaya::notion_in` : connue → son id ; inconnue → `ids.next()`,
`memory.touch(id)`, `symbols.bind(…)`, `memory.declare(id, notion)`. Un composé passe par le
même tampon (`ids.next()`, `touch`, `insert_compound`) sans toucher `Symbols`.

- **Deux index, deux couches** : `Symbols` déduplique par la chaîne ; `Memory` par le
  squelette. Une étiquette n'a pas de squelette ; un composé n'a pas de chaîne.
- **`IdSpace`** est partagé par toutes les couches et tous les calques — avec `Symbols`,
  « le seul point d'écriture partagé » de D40 ; `fetch_add` rend l'allocation atomique.
- **Les rôles sont des notions, sans table** (D51) : `RoleId = NodeId`. Réservés, internés
  en premier dans `new()` donc ids `1..=55` par construction (D52, roadmap 02) : rôles
  `1..=20` (`kind, assoc, is_a, est, dénote, de, traduit, ≈, instance, exception, polarité,
  modalité, temps, aspect, quant, valeur, cmp, contexte, tête, attribut`), natures `21..=35`,
  portée `36..=46`, comparateurs `47..=52`, `supérieur, inférieur, axe` `53..=55`.
- **Deux tables à la construction (D55)** : `Takalaya::new(lang_name, families)` (les familles : D58) crée la table 0,
  « vocabulaire » (les 55 réservés et les noms de rôles créés au run), puis la table 1, la
  langue des textes, gardée dans `Takalaya.lang` et sauvée avec la base. Un mot du texte égal
  à un nom du vocabulaire (« temps », « de », « non ») est une notion à part ; la valeur d'un
  rôle de portée ou de comparaison se cherche dans le vocabulaire et n'est jamais créée.

### 3.2 — Lire et écrire

```
langs[fr].labels["chat"]   → denotes [(4711, 12 400)]     langs[en].labels["cat"] → [(4711, 9 800)]   ← traduction = PARTAGE d'une notion
langs[en].labels["chat"]   → [(9034, 7 200)]                                                          ← homonymie inter-langues : autre langue, autre étiquette
langs[fr].labels["bagnole"]→ [(4802, 310)]  + trait registre                                           ← synonymie = même notion, autre étiquette
langs[fr].labels["souris"] → [(5120, 900), (5121, 140)]                                                ← polysémie (2.5 amendé) : deux notions
langs[fr].forms["chats"]   → [Form { lemma_label_id: id de "chat" dans fr, traits [(Number, plural)] }]  ← étape 7
of_notion[4711]            → [(fr, "chat"), (en, "cat")]                                               ← l'inverse, toutes langues
```

**Lire** `"chats"` en langue L : `langs[L].forms` → lemme + traits → `langs[L].labels[lemma_label_id].denotes`
→ candidats → `candidates(lang_id, texte) -> &[(NodeId, Count)]` est l'API ; Cortex désambiguïse
par le contexte (conductance, étape 5). Chaîne inconnue : Levenshtein sur `langs[L].by_len`
(longueurs voisines), distance ≤ 2.

**Écrire** une notion en langue L : `of_notion[id]` filtré par `lang_id == L`, compte
maximal ; fléchir = `form_of(L, lemma_label_id, traits)`. Sinon : SPEC 3.6.6.

**L'étape 1 est le cas particulier** : une langue (`fr`), `intern("math")` = étiquette +
notion neuve (1 : 1 à la création) ; `notion_count` = `of_notion.len()` — un composé n'y
est pas.

### 3.3 — Fusion et scission : l'alias (D49)

`alias: FxHashMap<NodeId, NodeId>` dans le calque `alias` (nuit). Le jour, la façade
résout `resolve(id)` à l'entrée de chaque lecture ; la nuit suivante fusionne
physiquement (somme des profils, réunion des occurrences, `denotes` redirigés,
**réempreinte** des composés dont une partie a changé d'id — deux composés devenus égaux
fusionnent à leur tour). La scission est l'inverse : id neuf, répartition des arêtes
par amas, `denotes` scindé, réempreinte.

## 4. La nuit : les calques dérivés, dans l'ordre (D50)

Chaque travail lit la base gelée et écrit un **calque** (D40) jetable : `adds` pour les
arêtes et composés neufs, `confidence` pour les flottants dérivés (la seule place, comme
`pmi`). **L'ordre compte** ; chaque travail suppose les précédents.

| # | calque | produit | entrée |
|---|---|---|---|
| 0 | `consolidation` | fusion des calques du jour dans la base, **hash-consing compris** : deux composés de même squelette créés dans deux calques → alias + somme | calques du jour |
| 1 | `alias` | fusions et scissions (§4.1) | profil, `dénote`, `traduit` |
| 2 | `pmi` | `Edge.pmi` sur le profil (D38.5) | profil |
| 3 | `similaires` | 50 plus proches par notion, par rôle, pondérés PMI | profil + pmi |
| 4 | `schémas` | les composés abstraits, support, couverture, instances | composés + `is_a` |
| 5 | `exceptions` | `x →exception→ S` | schémas + composés niés |
| 6 | `motifs` | la confiance de chaque (motif, tête) par prédiction masquée | tout |

3 et 4 sont indépendants par notion / par tête → `rayon` (étape 8).

### 4.1 — `similaires` et `alias`

`s(a, b)` = score harmonique (D21) sur le profil avec les **PMI** à la place des comptes
(sinon les hubs dominent), **par rôle** (`chat →agent→ courir` et `renard →agent→ courir`
comptent ; agent contre patient, non), normalisé par le score de `a` avec lui-même → [0, 1].
Écrit `a →≈→ b` (compte ⌊1000·s⌋), 50 par notion — **famille `derived`** (D51), jamais dans le profil.

**Fusion** : `s(a,b) ≥ 0,9` et `s(b,a) ≥ 0,9` et (même langue d'étiquettes) ou (langues
différentes **et** une ancre commune : nombre, nom propre, lien interlangue, identifiant
de code) → `alias[b] = a`. **Scission** : notion `a` avec ≥ 2 étiquettes dans une langue L
(`lawyer`, `avocado`) : partitionner `outbound(a)` par l'étiquette L co-occurrente ; si
`s(amas₁, amas₂) ≤ 0,1` → scinder. **Mesures** : 100 fusions lues, ≥ 90 % « même chose » ;
0 scission fausse sur 50 lues.

### 4.2 — `schémas` : l'algorithme d'abstraction

> **Schéma** : un composé dont des parties sont des **classes** (atteintes par `is_a`).
> Un schéma de niveau 0 (« les chats mangent les souris », composé `manger{chat, souris}`)
> **est le même nœud** qu'une phrase générique lue : le hash-consing les confond, et c'est
> juste — même affirmation ; les comptes se lisent par calque.

**Parents** d'une notion : ses cibles `is_a` de profil de PMI ≥ 1,0, **3 au plus** (« chat
is_a problème » ne passe pas) ; d'un groupe : sa tête ; chaîne bornée à **L = 3**.

Pour chaque tête `v`, en parallèle :

1. `I = occurrences[kind](v)`.
2. Pour chaque instance `c = v{r₁: p₁, …, rₖ: pₖ}` (les 4 rôles les plus fréquents de `v`
   considérés, les autres ignorés) : les chaînes `[pᵢ, parents…]` ; candidats = leur
   produit (≤ 256, ~16). Pour chaque candidat `S` ayant au moins une classe :
   `num[S] += count(c)` ; `support[S] += 1` ; pour chaque `(rᵢ, aᵢ)` : `denom[v, rᵢ, aᵢ] += count(c)`.
3. Garder `S` si `support ≥ 3`.
4. **Couverture** `cov(S) = num[S] / minᵢ denom[v, rᵢ, aᵢ]`. « Les carnivores mangent des
   rongeurs » : 12 / 140 → 0,086 ; « les félins mangent des rongeurs » : 9 / 20 → 0,45.
   Les deux sont gardés : deux affirmations.
5. Écrire : `compound(S, num[S])` dans le calque — **le hash-consing dédoublonne** les
   candidats venus d'instances différentes — ; `confidence[S] = cov` ; `S →instance→ c`
   (famille `derived`) pour les 8 instances les plus fortes. Sa nature « schéma » est son
   **calque** (D52.3 : on ne déclare rien sur un composé) ; `motif{…}` de même.
6. **Niveau** : jamais stocké ; Σ des pas `is_a` depuis les instances.

Complexité : 10⁸ × 16 ≈ 1,6·10⁹ opérations de table — l'heure sur un cœur, des minutes sur
16 ; incrémental ensuite (des sommes). **Correct parce que** : `is_a` filtrés ; `alias`
tourne avant (polysémie) ; la couverture est portée et le jour préfère le niveau le plus
spécifique ; les composés niés s'abstraient pareil. **Mesures** : (M1) corpus synthétique à
règle plantée — 12 carnivore/rongeur dans 1 000 de bruit → le schéma sort, aucun schéma
de support ≥ 3 sur le bruit ; (M2) 100 schémas de couverture ≥ 0,3 lus, ≥ 80 % de oui ;
(M3) §4.4.

### 4.3 — `exceptions`

Pour chaque schéma `S` de couverture ≥ 0,5, pour chaque composé **nié** `n` dont le
participant est `is_a` la classe (chaîne ≤ 3) et dont les autres parties sont compatibles
(`matching`) : `x →exception→ S` (compte = compte de `n`). « Le pingouin ne vole pas » →
`pingouin →exception→ voler{[oiseau]}`. Le jour : une lecture de `outbound[exception]`.

### 4.4 — `motifs` : la confiance apprise par prédiction masquée (test #24)

> **Motif** (D24) : la forme d'un chemin, en rôles — `(≈, agent)` = « passer à un voisin
> similaire, puis suivre agent » ; `(is_a↑2, kind)` = « monter deux classes, lire le schéma ».

1. Tirer 1 000 composés de premier plan (aucune occurrence en tant que partie) de compte ≥ 2.
2. **Masquer** une partie `(r, p)` : le trou est `r`.
3. Pour chaque motif (≤ 3 pas, ~20 posés à la main) : produire les candidats par ce motif
   seul (§5), classés par conductance ; noter si `p` est premier.
4. `confiance[motif, tête] = réussites / tentatives` — **par tête** (`manger` par `is_a` :
   0,9 ; `s'appeler` : 0,0).
5. Écrire : `confidence` sur le composé `motif{tête: v, forme: M}` — encore un composé.

**La mesure du système entier** : « ≥ 60 % des `patient` de `manger` masqués retrouvés au
premier rang par le meilleur motif, sinon l'abstraction ne marche pas ». Relancée chaque
nuit : la courbe dit si le corpus ou les seuils dérivent.

---

## 5. Le jour : combler un trou

Question `manger{agent: renard, patient: souris}` → oui / non / inconnu, confiance, trace.

1. **Lecture** : `matching(manger, [(agent, renard), (patient, souris)], forbidden =
   [(polarité, non)])` → hit → « oui, N fois ». Fin.
2. **Ouvrir le calque de question** (D40, SPEC 4.6) : il recevra les hypothèses (arêtes
   de compte 1 ; la confiance voyage dans `Partial.score`, jamais en flottant dans `Memory`).
3. **Générer les chemins** (chacun : arêtes, conductance) :
   - *latéral* : `outbound[≈](p)` (calque `similaires`, tronqué au curseur `largeur`) ; pour
     chaque `(q, s)` : `matching` avec `p := q` → hit `c` → `[p ≈ q (s), c (count)]` ;
   - *montée* : ≤ 16 combinaisons de niveaux : `find` du schéma dans `schémas` (et
     `matching` dans la base : « les carnivores mangent des rongeurs » lu tel quel) →
     `[p is_a… aᵢ (pmi), S (cov)]` ;
   - *exceptions* : `x →exception→ S` avec `x` plus proche du participant que `aᵢ` →
     chemin par `S` **coupé** ;
   - *négatif direct* : `matching` avec `(polarité, non)` **requis** à chaque niveau → hit à
     niveau ≤ le meilleur positif → coupe, et preuve « non ».
4. **Agréger** : série harmonique dans chaque chemin, parallèle somme entre chemins,
   pondéré par `confiance[motif, manger]` ; « non » de même ; réponse par rapport et seuil ;
   trace = les chemins par conductance.
5. **Jeter le calque**.

Coût : ~100 `matching` ≈ quelques ms.

---

## 6. La consignation (troisième passe, faite)

| Document | Ce qui a été fait |
|---|---|
| `SPECS-A-CADRER.md` | **D42–D50** ajoutés (D48 amendée le soir : étiquettes dans `Symbols`) |
| `MODELE.md` | §2.2–§4 réécrits (structure, direction, parties), §7 aligné |
| `roadmap/00` | graphe des étapes 2–4 et révision du 04/09 |
| `roadmap/01` | note : ce que l'étape 2 change dans `Edge`/`Node` |
| `roadmap/02`, `03`, `04` | **réécrites** contre ce document |
| `roadmap/05`, `07`, `08`, `10` | amendées : `matching`, calque de question, motifs appris ; calques lexicaux ; nuit et consolidation ; `candidates` |
| `SPECS-GLOBALES.md` §2, `tests/SPECS-TESTS.md` | pointeurs et tests d'étapes 2–4 |
| `docs/SPEC-ARCHITECTURE.md` | 2.6.6 / 2.8.5 passés `✅`, 5.10 (API), 8.1 |

**Ce qui ne bouge pas** : un nœud est un `u32` sans texte (D8) ; les comptes `u32` (D38) ;
le PMI en cache (D38.5) ; la conductance harmonique (D21) ; les couches minces (D33) ; les
calques (D39/D40) ; le fichier entier archivé (D18 bis A) — chaque champ nouveau y est
persisté par les derives.

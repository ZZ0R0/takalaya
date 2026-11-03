# ÉTAPE 11 — Les calques imbriqués (takalaya V3)

> **D'où vient cette étape.** La conception est `../V3.md` (features F1 à F12), validée en entier par l'utilisateur le 27 octobre
> 2026 au soir. Ce fichier est la marche à suivre : quoi construire, dans quel fichier, avec quelle signature, quels tests. Les
> choix de réalisation que V3.md laissait ouverts sont les décisions D61 à D73 de `../SPECS-A-CADRER.md` (partie 10), puis D74 et
> D75 (partie 11, le pas 7 : avant le branchement de l'analyseur Python). Codée par
> l'assistant (décision de l'utilisateur du 25 octobre 2026 : l'assistant finit takalaya).
>
> **Lecture des « Vert quand ».** Comme aux étapes 1 à 10 : les tests jouent Cortex — ils résolvent leurs chaînes (`intern`,
> `role`, `vocabulary_id`), puis appellent l'API par ids. Les tests de cette étape sont `code/tests/calques.rs` (T11.x, Rust) et
> `code/tests/python/test_takalaya.py` (`test_calques`, Python).

`✅` décidé · `🔸` proposé · `⬜` ouvert

---

## 0. Les deux mots, sur un cas

Le mot « calque » désignait jusqu'ici une seule chose : un **delta** posé sur la base (`layer.rs`, étape 8). La V3 sépare deux
mécanismes, montrés sur le fichier `poc/ingestion/dates.py` de Cortex, qui contient la fonction `est_date`, qui contient son
paramètre `base` :

- **contenir** : `dates.py` contient `est_date`, qui contient `base`. C'est un arbre fixe. Il dit où une chose vit et quels noms
  elle voit. Dans la V3, ce qui contient s'appelle un **calque** : c'est un **nœud de la base** (un entier), avec une arête `dans→`
  vers son parent. Exemple : `#5014 est_date` a l'arête `dans→ #5001 dates.py`.
- **changer** : « fais accepter `d:1899` à `est_date` ». On ouvre une **version** au-dessus de `dates.py`, on y remplace le motif,
  on rend le fichier, on lance les tests ; s'ils échouent, on jette la version et le fichier n'a jamais bougé. Une version est le
  `Layer` de l'étape 8, **inchangé** (deux mémoires creuses de deltas), auquel on ajoute un **point d'attache** : le calque sur
  lequel elle est posée.

Dans le code, `Layer` et `View` gardent leur nom (ce sont des versions) ; tout ce qui contient porte le mot `calque`
(`create_calque`, `calque_parent`, `calque_path`, `calque_members`).

---

## 1. Ce qui change dans le code, fichier par fichier

| Fichier | Ce qui change | Pas |
|---|---|---|
| `memory/adj.rs` | `Key { family: u8, role: u32, node: u32 }` (12 octets) au lieu de `Key { famrole: u32, node: u32 }` | 1 |
| `memory/*.rs`, `layer.rs`, `night.rs`, `archive.rs` | les tranches se désignent par la paire `(famille, rôle)` | 1 |
| `lib.rs`, `reserved.rs` | 11 noms du noyau V3 réservés à la suite des 55 (ids 56 à 66, D62) | 2 |
| `memory/mod.rs` | `Layout.anchor` : le rôle d'ancrage, dont la partie ne se projette pas (D64) ; colonnes `span`, `source`, `subtree_counts` | 2, 5, 6 |
| `calque.rs` (nouveau) | l'arbre des calques, lu par le trait `Read` : parent, chemin, membres, type, schéma, résolution des noms | 2, 3, 4 |
| `symbols.rs` | l'index de portée : `(langue, étiquette, calque) → nœud` (D65) | 3 |
| `schema.rs` (nouveau) | `SchemaError`, la vérification des règles à l'écriture (D68) | 4 |
| `layer.rs` | `Fold` : le pli sur une base empruntée, partagé par `View` et les versions de la façade ; `Read` gagne deux lectures de famille | 5 |
| `lib.rs` | `Version` : une pile de `Layer` posée sur un calque ; `open_version`, `commit_version`, `rewind_version`, `fold_into` | 5 |
| `archive.rs`, `memory/archived.rs` | les mêmes lectures de calque sur l'archive (D60) | 6 |
| `python.rs` | le pont des calques, des schémas et des versions | 6 |
| `reserved.rs`, `memory/mod.rs`, `version.rs`, `calque.rs` | `octet` (69) et `Layout.occurrence`, `occurrence_in`, `version_set_text` (D74) ; les règles de portée `invisible_depuis` (67), `puis` (68) lues par `resolve_name` (D75) | 7 |

---

## Pas 1 — F6 : la clé élargie (`memory/adj.rs`)

> **Codé le 27 octobre 2026.** T11.1, T11.2 verts ; mesures avant / après dans D61 (fichier +12 à +17 %, pli 2,0× la lecture
> simple).

**Le problème, avec des nombres.** La clé d'une arête rangeait famille et rôle dans un seul `u32` : `famrole = famille << 24 |
rôle`. Un rôle devait donc avoir un id inférieur à 2²⁴ = 16 777 216. `2wiki-tout` a déjà 4 671 784 ids ; 4 parts de Wikipédia
sur 512 en allouent 2 799 980 ; une base de 45 parts (≈ 31 M ids) ne pourrait plus créer de rôle passé le premier tiers. Or la V3
crée des rôles à tout moment (un schéma par corpus, des rangs `argument#2` à la demande).

**La forme.**

```rust
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Archive, Serialize, Deserialize)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord, Hash))]
pub struct Key {
    pub family: u8,
    pub role: NodeId,
    pub node: NodeId,
}
```

L'ordre des champs est l'ordre de tri (`derive(Ord)` compare champ par champ) : `(famille, rôle, cible)`, le même ordre qu'avant.
Une famille, puis un rôle dans une famille, restent des **plages contiguës** de la table triée. Taille : 12 octets (un `u8`, trois
octets de remplissage, deux `u32`), contre 8.

```rust
// dans impl Key
/// new — À quoi ça sert : la clé d'une arête. Exemple : `Key::new(1, 20_000_000, 57)` : famille 1, rôle 20 000 000, cible 57 — le
/// rôle n'est plus borné à 2²⁴. Ce qu'elle fait : rend `Key { family, role: role_node_id, node: node_id }`.
pub fn new(family: u8, role_node_id: NodeId, node_id: NodeId) -> Key

// dans impl Key
/// famrole — À quoi ça sert : la paire (famille, rôle) qui désigne une tranche. Exemple : `Key::famrole(1, 59)` rend `(1, 59)`.
/// Ce qu'elle fait : rend le tuple.
pub fn famrole(family: u8, role_node_id: NodeId) -> (u8, NodeId)

// dans impl Key
/// family_role — À quoi ça sert : la paire (famille, rôle) d'une clé, pour comparer deux tranches.
/// Exemple : `Key::new(1, 59, 57).family_role()` rend `(1, 59)`. Ce qu'elle fait : rend `(self.family, self.role)`.
pub fn family_role(&self) -> (u8, NodeId)

// dans impl Key
/// with_node — À quoi ça sert : la même tranche vers une autre cible (le rejeu d'une arête traduite par un alias).
/// Exemple : `Key::new(1, 59, 57).with_node(60)` rend `Key::new(1, 59, 60)`. Ce qu'elle fait : copie la clé, change `node`.
pub fn with_node(&self, node_id: NodeId) -> Key
```

`Adj::slice(famrole: (u8, NodeId))` et `Adj::family(family: u8)` gardent leur sens ; la borne haute d'une famille est
`Key { family, role: u32::MAX, node: u32::MAX }`. L'empreinte d'un squelette hache les trois champs.

**Validation.**
- **T11.1** — un rôle d'id 20 000 000 : on avance le compteur jusqu'à 20 000 000 (des notions intermédiaires ne sont pas
  nécessaires : `IdSpace::starting_at`), on crée le rôle, `accumulate(chat, rôle, souris, 3)`, `weight` rend 3, `links(chat, rôle)`
  rend `[(souris, 3)]`, un composé `manger{rôle: chat}` se retrouve par `find` et `matching` ; `save`, `load`, puis
  `ArchivedView::open` : les mêmes lectures rendent les mêmes valeurs.
- **T11.2** — le tri : dans une table de 20 arêtes, les tranches `(1, 59)` et `(1, 20 000 000)` sont contiguës et disjointes ; la
  famille 2 ne mélange aucune arête de la famille 1.
- Les tests de performance avant / après sont notés dans D61 : T1.21 (taille du fichier), T5.7, T8.7 (pli ≤ 3× la lecture
  simple), T8.12, T8.19, T8.23 (taille du fichier), T10.9.

**Piège.** `rkyv` archive `Key` dans le même ordre de champs ; la recherche binaire de `memory/archived.rs` compare le triplet
natif `(family, role, node)`, jamais une valeur empaquetée.

**Vert quand :** `cargo test` entier, `cargo clippy` 0 avec et sans `--features python`, les tests ignorés en release.

---

## Pas 2 — F1 le calque est un nœud, F8 les références entre calques (`calque.rs`)

> **Codé le 27 octobre 2026.** `src/calque.rs` (lectures génériques `parent`, `path`, `members`, `type_of`, `ranks_of`… et la façade
> `create_calque`, `put_in`, `compound_in`, `event_in`, `calque_parent`, `calque_path`, `calque_members`, `calque_type`,
> `is_in_calque`, `callers`) ; `reserved.rs` (ids 56 à 66) ; `Layout.anchor` ; `Read` gagne `links_of_family` et
> `sources_of_family` ; `Symbols` gagne l'index de portée (`denote_scoped`, `scoped_get`, `scoped_of`) ; la Snapshot porte les
> calques (T11.6b). T11.3 à T11.6b verts ; T2.1, T2.6, T8.22 mis à 66 réservés / 33 rôles.

**Ce que c'est, sur un cas.**

```
#5000  est→ calque ; type→ projet          ; nom (dans la base) « poc »
#5001  est→ calque ; dans→ #5000 ; type→ python_fichier  ; nom (dans #5000) « ingestion/dates.py »
#5014  est→ calque ; dans→ #5001 ; type→ python_fonction ; nom (dans #5001) « est_date »
```

Les trois arêtes `est→`, `dans→`, `type→` sont dans la famille `nature` (D63) : ce sont des faits posés, de compte 1, comme « army
est une notion ». La base n'est pas un nœud : un calque sans arête `dans→` est une **racine**.

**L'ancrage d'un composé (D64).** Un composé écrit dans un calque porte la partie `dans: calque` **dans son squelette**. Deux
occurrences de la même ligne de code dans deux fonctions restent deux nœuds : `retour{valeur: 0, dans: #5014}` et
`retour{valeur: 0, dans: #5020}` ont deux empreintes. La partie d'ancrage ne se projette pas : `Layout.anchor = DANS` (56), et
`project` saute ce rôle (sinon chaque article de Wikipédia recevrait une arête comptée vers chaque tête de ses phrases : ≈ 250 M
arêtes de plus).

**Les membres d'un calque** sont donc lus à deux endroits : les sources `(nature, dans)` de sa table entrante (les notions et les
sous-calques), et les sources `(structure, dans)` (les composés ancrés).

**Les signatures (façade, `lib.rs`, et lectures génériques, `calque.rs`).**

```rust
// dans impl Takalaya
/// create_calque — À quoi ça sert : créer un calque : un nœud neuf, `est→ calque`, `dans→ parent` s'il y en a un, `type→ type`, et
/// son nom écrit dans la portée du parent (une racine : dans la base).
/// Exemple : `create_calque(None, projet, "poc")` rend #5000 ; `create_calque(Some(5000), python_fichier, "ingestion/dates.py")`
/// rend #5001 ; `create_calque(Some(999_999), …)` rend `Err(Memory(NENode))` et n'alloue rien.
/// Ce qu'elle fait : 1. vérifie que le parent et le type existent ; 2. vérifie la règle « contient » du schéma du parent (pas 4) ;
/// 3. alloue l'id, `touch` ; 4. écrit `est→ CALQUE`, `type→ type`, `dans→ parent` (famille nature) ; 5. écrit le nom : dans la
/// portée du parent (pas 3) ou, pour une racine, par `bind` dans la langue des textes ; 6. rend l'id.
pub fn create_calque(&mut self, parent: Option<NodeId>, type_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError>

// dans impl Takalaya
/// put_in — À quoi ça sert : ranger une notion (une variable, une personne) dans un calque, avec son type.
/// Exemple : `put_in(b, calcul, Some(variable))` : `calque_parent(b)` rend `Some(calcul)`.
/// Ce qu'elle fait : vérifie la règle « contient » (pas 4) ; écrit `dans→ calque` et, si un type est donné, `type→ type`.
pub fn put_in(&mut self, node_id: NodeId, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Result<(), TakalayaError>

// dans impl Takalaya
/// compound_in — À quoi ça sert : un composé ancré dans un calque : sa partie `dans: calque` est dans son squelette.
/// Exemple : `compound_in(calcul, affecter, &[(cible, b), (valeur, f)], 1)` rend (#7010, vrai) ; le même appel dans `double` rend un
/// autre id.
/// Ce qu'elle fait : vérifie les règles du schéma du calque (pas 4) ; ajoute `(DANS, calque)` aux parties ; rend `compound(…)`.
pub fn compound_in(&mut self, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)], count: Count) -> Result<(NodeId, bool), TakalayaError>

// dans calque.rs, générique sur `R: Read + ?Sized` (la base, une vue, une version, l'archive)
/// parent — À quoi ça sert : le calque qui contient ce nœud. Exemple : `parent(m, #5014)` rend `Some(#5001)` ; `parent(m, #5000)`
/// rend rien (une racine). Ce qu'elle fait : la partie `dans` si c'est un composé ancré, sinon la cible `(nature, dans)`.
pub fn parent<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Option<NodeId>

/// path — Exemple : `path(m, #5014)` rend `[#5014, #5001, #5000]`. Ce qu'elle fait : le nœud, puis ses parents jusqu'à la racine,
/// avec une garde à 4 096 étages (un cycle `dans→` ne peut pas s'écrire : `put_in` le refuse).
pub fn path<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Vec<NodeId>

/// members — Exemple : `members(m, #5001, Some(python_fonction))` rend `[#5014, …]`, triés par id.
/// Ce qu'elle fait : les sources `(nature, dans)` et `(structure, dans)` ; filtrées par type si un type est demandé.
pub fn members<R: Read + ?Sized>(reader: &R, calque_node_id: NodeId, type_node_id: Option<NodeId>) -> Vec<NodeId>

/// type_of — Exemple : `type_of(m, #5014)` rend `Some(python_fonction)` ; pour un composé sans `type→`, le type de sa tête, ou la
/// tête elle-même si c'est un type d'un schéma. Ce qu'elle fait : la cible `(nature, type)`, sinon la règle du composé.
pub fn type_of<R: Read + ?Sized>(reader: &R, node_id: NodeId) -> Option<NodeId>

// dans impl Takalaya
/// callers — À quoi ça sert : F8, « qui appelle `est_date` ? » sans parcourir les fichiers : les composés qui ont `est_date` en
/// partie à ce rôle, chacun avec le calque qui le contient.
/// Exemple : `callers(#5014, fonction)` rend `[(#6200 l'appel, Some(#6120 ecrire_operation))]`.
/// Ce qu'elle fait : `occurrences(cible, rôle)`, plus les rangs du rôle (pas 3) ; pour chacune, `calque::parent`.
pub fn callers(&self, target_node_id: NodeId, role_node_id: NodeId) -> Vec<(NodeId, Option<NodeId>)>
```

**Validation.**
- **T11.3** — projet → fichier → fonction : `calque_parent(#5014) = #5001`, `calque_members(#5001, python_fonction) = [#5014, …]`,
  `calque_path(#5014) = [#5014, #5001, #5000]` ; `is(#5014, CALQUE)`.
- **T11.4** — l'ancrage : `retour{valeur: 0}` dans deux fonctions = deux ids ; `matching(retour, {valeur: 0})` rend les deux ;
  `calque_members` de chaque fonction rend le sien ; le profil `0 →valeur→ retour` vaut 2 et aucune arête comptée ne part d'un
  calque.
- **T11.5** — F8 : deux fichiers, `vers_takalaya.py` importe `est_date` de `dates.py` et l'appelle dans `ecrire_operation` ;
  `callers(est_date, fonction)` rend l'appel et `ecrire_operation`.
- **T11.6** — les refus : un parent inexistant, un type inexistant, un cycle (`put_in(#5000, #5014)`) — rien n'est alloué.

---

## Pas 3 — F2 la portée, F5 le rang (`symbols.rs`, `calque.rs`)

> **Codé le 27 octobre 2026.** `calque.rs` : `imports_of`, `resolve_scoped`, `matching_any` (générique sur `Read`),
> `expand_forbidden` ; façade : `intern_in_calque`, `denote_in_calque`, `import_calque`, `resolve_name`, `resolve_name_in`,
> `denotations`, `denotations_in`, `ranked_role`, `general_role`, `ranks_of`, `matching_any` ; `Takalaya::matching` développe un rôle
> qui a des rangs. T11.7 à T11.9 verts. Les mêmes lectures sur l'archive viennent au pas 6.

**La portée, sur un cas.** Deux fonctions ont chacune une variable `b` :

```
étiquette « b » (une seule, dédupliquée par la chaîne, D48)
  dénote #7001 dans #5020 (fonction calcul)     dénote #7002 dans #5030 (fonction double)
```

`resolve_name("b", #5020)` rend #7001 ; depuis `double`, #7002 ; depuis le module qui contient les deux, rien. Le nom de la fonction
de la façade est `resolve_name` parce que `resolve(id)` existe déjà (l'alias du jour, D49) et que Cortex l'appelle.

**L'index (D65), dans `Symbols`.**

```rust
pub(crate) scoped: FxHashMap<(LangId, LabelId, NodeId), NodeId>,             // (langue, étiquette, calque) → nœud
pub(crate) scoped_by_label: FxHashMap<(LangId, LabelId), Vec<(NodeId, NodeId)>>, // (langue, étiquette) → [(calque, nœud)]
```

Une dénotation de portée n'entre pas dans `denotes` (donc `candidates` et `id` ne la voient pas : « b » n'est pas un mot de la
base) ; elle entre dans `of_notion` (donc `name(#7001)` rend « b »).

```rust
// dans impl Takalaya
/// denote_in_calque — À quoi ça sert : écrire « dans ce calque, ce nom désigne ce nœud ».
/// Exemple : `denote_in_calque(calcul, "b", b1)` ; un second appel identique ne change rien ; `denote_in_calque(calcul, "b", b2)`
/// rend `Err(Symbol(ScopeTaken))`.
/// Ce qu'elle fait : l'étiquette dans la langue des textes (créée si besoin, sans notion) ; `Symbols::denote_scoped`.
pub fn denote_in_calque(&mut self, calque_node_id: NodeId, text: &str, node_id: NodeId) -> Result<(), TakalayaError>

// dans impl Takalaya
/// resolve_name — À quoi ça sert : la portée lexicale : le nœud qu'un nom désigne vu depuis un calque.
/// Exemple : `resolve_name("FORME_DATE", est_date)` rend la constante de `dates.py` ; un nom importé par `from dates import
/// est_date` se résout depuis `vers_takalaya.py` ; `resolve_name("inconnu", est_date)` rend rien.
/// Ce qu'elle fait : 1. l'étiquette (rien si elle n'existe pas) ; 2. pour chaque calque du chemin, du nœud vers la racine : sa
/// portée propre, puis la portée propre de chacun de ses importés (`importe→`, triés par id) ; 3. la base : `id_in`.
pub fn resolve_name(&self, text: &str, from_calque_node_id: NodeId) -> Option<NodeId>

// dans impl Takalaya
/// import_calque — Exemple : `import_calque(vers_takalaya, dates)` écrit `vers_takalaya →importe→ dates`.
pub fn import_calque(&mut self, calque_node_id: NodeId, imported_calque_node_id: NodeId) -> Result<(), TakalayaError>

// dans impl Takalaya
/// denotations — À quoi ça sert : toutes les dénotations d'un nom, tous calques : la forme « par étiquettes » de matching.
/// Exemple : `denotations("b")` rend `[(calcul, #7001), (double, #7002)]`.
pub fn denotations(&self, text: &str) -> Vec<(NodeId, NodeId)>
```

**Le rang (D66), sur un cas.** `appel{fonction: f, argument: a, argument: b}` et le même avec `b, a` étaient le même nœud : le
squelette est trié. Une partie ordonnée porte son rang dans le rôle : `argument#1`, `argument#2` sont des nœuds, rôles, liés à
`argument` par `rang→` (famille nature), et `numeric(argument#2) = 2.0`.

```rust
// dans impl Takalaya
/// ranked_role — Exemple : `ranked_role(argument, 2)` rend `argument#2`, créé au premier appel, le même ensuite.
/// Ce qu'elle fait : le nom « argument#2 » dans la portée du schéma de `argument` s'il en a un, sinon dans le vocabulaire ; un
/// nœud neuf, `est→ rôle`, `rang→ argument`, `dans→ schéma` s'il y en a un, la valeur 2.0.
pub fn ranked_role(&mut self, role_node_id: NodeId, rank: u32) -> Result<NodeId, TakalayaError>

// dans impl Takalaya
/// matching_any — À quoi ça sert : `matching` avec des alternatives : chaque partie demandée est (rôles, nœuds) — une seule doit
/// tenir ; un rôle général vaut tous ses rangs.
/// Exemple : `matching_any(&[appel], &[(vec![argument], vec![a])], &[])` rend les deux appels ; avec `argument#1`, le premier.
pub fn matching_any(&self, heads: &[NodeId], parts: &[(Vec<NodeId>, Vec<NodeId>)], forbidden: &[(NodeId, NodeId)]) -> Vec<NodeId>
```

`matching(head, parts, …)` développe aussi un rôle général en ses rangs.

**Validation.**
- **T11.7** — les deux `b` : `resolve_name` depuis `calcul` et depuis `double` ; « où b est-elle modifiée ? » posé dans `calcul`
  (`matching(affecter, {cible: resolve_name("b", calcul)})`) ne rend que la première ligne ; la forme par étiquettes (`cible` ∈
  `denotations("b")`, `valeur` ∈ les `fois` dont une partie est dénotée « a ») rend les deux.
- **T11.8** — `FORME_DATE` résolu depuis `est_date` dans `dates.py` ; un nom importé ; un nom absent rend rien ;
  `candidates("b")` ne voit pas les dénotations de portée ; `name(#7001)` rend « b ».
- **T11.9** — `f(a, b) ≠ f(b, a)` : deux ids ; `matching(appel, {argument: a})` rend les deux ; `{argument#1: a}` le premier ;
  `numeric(argument#2) = 2.0` ; `ranked_role` est idempotent.

---

## Pas 4 — F3 les schémas, F4 les règles (`schema.rs`)

> **Codé le 27 octobre 2026.** `src/schema.rs` : `SchemaError` (six variantes), `PROSE_RESERVED` (42), `is_kernel`, `is_schema`,
> `schema_of`, `check_compound_rules`, `check_contains_rule` (génériques sur `Read`) ; façade : `declare_schema`, `declare_type`,
> `declare_role`, `adopt_in_schema`, `add_rule`, `prose_schema`, `calque_schema`, `schema_members` ; `TakalayaError` gagne
> `Schema(#[from])`, `NotASchema`, `NotARule`. T11.10 à T11.12 verts.

**Le schéma, sur un cas.** Un schéma est un calque de type `schéma` (30). Ses **types** sont des nœuds `dans→ S`, `est→ type`
(le réservé 57 sert de nature « est un type ») ; ses **rôles** sont des nœuds `dans→ S`, `est→ rôle`. Leurs noms sont des
dénotations de portée dans `S`, dans la table du vocabulaire : `valeur` de `schéma:python` (la droite d'une affectation) et
`valeur` de la prose (le réservé 16) sont deux nœuds.

Le schéma d'un calque est le calque qui contient son type : `type_of(#5014) = python_fonction`, `parent(python_fonction) =
schéma:python`.

**Les règles (D68)** sont des arêtes de la famille nature entre nœuds du schéma, avec cinq rôles du noyau :

| Règle | Arête | Exemple |
|---|---|---|
| un calque de ce type peut contenir ce type | `T →contient→ U` | `python_fichier →contient→ python_fonction` |
| un composé de cette tête accepte ce rôle | `H →accepte→ R` | `appel →accepte→ fonction` |
| … au plus une fois | `H →unique→ R` | `appel →unique→ fonction` |
| … seulement avec un rang | `H →ordonné→ R` | `appel →ordonné→ argument` |
| la cible de ce rôle a ce type | `R →vers→ U` | `fonction →vers→ python_fonction` |

**La vérification**, à l'écriture (`compound_in`, `create_calque`, `put_in`), lue à travers le trait `Read` : un calque sans
schéma n'est pas vérifié ; un rôle du noyau (kind, dans, rang…) passe toujours ; sinon le rôle (ramené à son rôle général s'il a un
rang) doit être un rôle du schéma, puis les règles de la tête et de la cible s'appliquent si la tête en a.

```rust
#[derive(Debug, Error, PartialEq)]
pub enum SchemaError {
    #[error("rôle #{role} refusé dans le calque #{calque} de type #{calque_type}")]
    RoleNotAllowed { calque: NodeId, role: NodeId, calque_type: NodeId },
    #[error("le type #{head_type} n'accepte pas le rôle #{role}")]
    RoleNotAccepted { head_type: NodeId, role: NodeId },
    #[error("le type #{head_type} accepte le rôle #{role} une fois au plus")]
    RoleRepeated { head_type: NodeId, role: NodeId },
    #[error("le type #{head_type} demande un rang pour le rôle #{role}")]
    RankRequired { head_type: NodeId, role: NodeId },
    #[error("la cible #{target} du rôle #{role} n'a pas le type attendu")]
    WrongTarget { role: NodeId, target: NodeId },
    #[error("un calque de type #{container_type} ne contient pas le type #{member_type}")]
    TypeNotContained { container_type: NodeId, member_type: NodeId },
}
```

`TakalayaError::Schema(#[from] SchemaError)` (D33, D37).

```rust
// dans impl Takalaya
/// declare_schema — Exemple : `declare_schema("schéma:python")` rend S, le même au second appel. Ce qu'elle fait : le nom dans le
/// vocabulaire ; un calque racine de type `schéma`.
pub fn declare_schema(&mut self, name: &str) -> Result<NodeId, TakalayaError>
/// declare_type, declare_role — Exemple : `declare_type(S, "fonction")`, `declare_role(S, "paramètre")`. Ce qu'elles font : le nom
/// dans la portée de S (idempotent) ; un nœud neuf `dans→ S`, `est→ type` (ou `est→ rôle`).
pub fn declare_type(&mut self, schema_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError>
pub fn declare_role(&mut self, schema_node_id: NodeId, name: &str) -> Result<NodeId, TakalayaError>
/// add_rule — Exemple : `add_rule(appel, ACCEPTE, fonction)`. Ce qu'elle fait : vérifie que le rôle de règle est un des cinq ;
/// écrit l'arête (famille nature).
pub fn add_rule(&mut self, source_node_id: NodeId, rule_role_node_id: NodeId, target_node_id: NodeId) -> Result<(), TakalayaError>
/// prose_schema — À quoi ça sert : le schéma de la prose, qui adopte les réservés de la langue naturelle (polarité, modalité, temps,
/// aspect, quant, valeur, cmp, attribut…) : ils gardent leurs ids. Exemple : `prose_schema()` rend S ; `calque_members(S, None)`
/// contient POLARITE ; KIND n'y est pas.
pub fn prose_schema(&mut self) -> Result<NodeId, TakalayaError>
```

**Validation.**
- **T11.10** — `schéma:python` déclare `paramètre` ; `compound_in(fonction_calque, fonction, &[(paramètre, x)])` passe ; le même
  rôle dans un calque `prose_article` est refusé par `Schema(RoleNotAllowed { … })` et rien n'est alloué.
- **T11.11** — les règles : `appel` accepte `fonction` (unique) et `argument` (ordonné) ; un `appel` avec deux `fonction` est
  refusé (`RoleRepeated`), avec `argument` sans rang (`RankRequired`), avec `décorateur` (`RoleNotAccepted`), avec une `fonction`
  qui vise une variable (`WrongTarget`) ; `python_fichier →contient→ python_fonction` refuse un calque `prose_article` dans un
  fichier (`TypeNotContained`).
- **T11.12** — les deux `valeur` sont deux nœuds ; `prose_schema()` adopte les réservés (POLARITE membre, KIND non) ;
  `compound_in(article, …, &[(POLARITE, NON)])` passe dans un calque de prose.

---

## Pas 5 — F10 les versions posées, F7 les étendues et le rendu (`layer.rs`, `lib.rs`)

> **Codé le 27 octobre 2026.** `layer.rs` : `Fold` (le pli sur une base empruntée, `impl Read`), `View` le délègue, `stack_compound` ;
> `src/version.rs` : `Version`, `open_version`, `version_reader`, `version_accumulate`, `version_set`, `version_fact`,
> `version_compound_in`, `version_replace`, `commit_version`, `rewind_version`, `drop_version`, `fold_into` (et `apply_replacement`),
> `version_weight`, `version_matching`, `version_calque_members`, `version_is`, `set_source`, `source`, `set_span`, `span`,
> `span_line`, `render_source` ; colonnes `spans`, `sources` de `Memory` ; `absorb_columns`. T11.13 à T11.17 verts (T11.17 : 195
> fichiers, 62 567 lignes, aller-retour exact).

**Une version (D69)** est une pile de `Layer` (le type de l'étape 8, inchangé) dans la façade, avec un point d'attache :

```rust
pub struct Version {
    calque: Option<NodeId>,                   // None : toute la base
    frozen: Vec<(Arc<Layer>, FxHashMap<NodeId, NodeId>)>, // chaque calque gelé, avec ses remplacements (ancien → nouveau)
    open: Layer,
    open_replaced: FxHashMap<NodeId, NodeId>,
}
```

Les écritures d'une version posée sur `C` sont refusées hors du sous-arbre de `C` (`TakalayaError::OutsideVersion`) : un composé
doit être ancré dans `C` ou un de ses descendants ; un fait (nature, compté) doit partir d'un nœud du sous-arbre. Toutes les
lectures d'une version passent par le **pli** : `Fold { base: &Memory, layers: Vec<&Layer> }` (`layer.rs`), le même code que
`View`, qui le délègue désormais.

**Les étendues et le rendu (D70).**

```rust
// colonnes de Memory
span: FxHashMap<NodeId, (NodeId, u32, u32)>,   // nœud → (calque fichier, octet de début, octet de fin)
source: FxHashMap<NodeId, Box<str>>,           // calque fichier → son texte source
```

```rust
// dans impl Takalaya
/// render_source — À quoi ça sert : le texte d'un fichier tel qu'une version le voit : le texte source, où chaque nœud remplacé
/// dans la version est remplacé par le texte de son remplaçant ; tout le reste garde ses octets, commentaires et blancs compris.
/// Exemple : sans version, `render_source(dates, None)` rend le fichier lu, octet pour octet ; après `version_replace(v, motif1,
/// motif2)`, seuls les octets du motif changent.
/// Ce qu'elle fait : 1. le texte source du calque ; 2. les remplacements de la version (du plus récent au plus ancien, le premier
/// gagne) dont l'ancien nœud a une étendue dans ce fichier ; 3. triés par début, les étendues contenues dans une étendue déjà prise
/// sautées ; 4. l'épissure : les octets entre les étendues, puis le texte du remplaçant (son nom, sinon le texte de son étendue).
pub fn render_source(&self, file_calque_node_id: NodeId, version: Option<VersionId>) -> Result<String, TakalayaError>
```

`fold_into(v)` : `consolidate_into_base` des calques de la version, les colonnes recopiées, puis, pour chaque remplacement dans un
fichier, le texte source réécrit et les étendues décalées (celles d'après la fin gagnent la différence de longueur ; celles qui
englobent le remplacement aussi, à leur fin ; celles qui sont dedans sont retirées ; le remplaçant reçoit l'étendue neuve).

**Validation.**
- **T11.13** — l'exemple guitare (12 403 / 0 / 1) reste vert à travers une version de la façade posée sur rien.
- **T11.14** — une version posée sur `dates.py` : remplacer le motif ne change que ses octets ; la même lecture depuis une version
  posée sur `vers_takalaya.py` rend le fichier d'origine ; `rewind_version` rend le fichier identique octet pour octet ; une
  écriture hors du sous-arbre est refusée.
- **T11.15** — un schéma modifié dans une version (posée sur rien) change ce qui est accepté dans cette version seulement.
- **T11.16** — la conversation : « Actually she was called Paule » écrit `mother{of: jeunet, is: paule}` dans la version posée sur
  le calque de la conversation ; la version voit les deux mères, la base garde Paulette seule ; `fold_into` verse le fait.
- **T11.17** — l'aller-retour exact : chaque fichier de `code/src/` (et de `../Cortex/poc/` s'il est là), découpé en un nœud par
  ligne, se rend octet pour octet ; remplacer une ligne ne change que cette ligne ; `fold_into` puis `render_source` rend le texte
  modifié, et les étendues suivantes sont décalées.

---

## Pas 6 — F9 les comptes par sous-arbre, F11 l'archive et le pont

> **Codé le 27 octobre 2026.** `calque.rs` : `subtree_compounds`, `projection_of`, `subtree_profile`, `ranked_constraints` ; façade :
> `subtree_weight`, `compute_subtree_counts` (appelée par `night`, `NightReport.subtree_counts`) ; colonne `subtree_counts` ;
> `memory/archived.rs` : `span`, `source`, `subtree_count` ; `archive.rs` : les lectures de calque (`calque_parent` … `subtree_weight`,
> `matching` développe les rangs) ; `python.rs` : 48 méthodes sur `Takalaya`, 15 sur `Archive`. T11.18, T11.19, `test_calques` verts.

**F9 (D72).** Le compte d'un lien du profil dans un sous-arbre = la projection des composés du sous-arbre, sommée.

```rust
// dans impl Takalaya
/// subtree_weight — Exemple : deux articles qui ont chacun `courir{agent: chat, dans: article}` : `subtree_weight(corpus, chat,
/// agent, courir)` rend `Some(2)`, `subtree_weight(article_a, …)` rend `Some(1)`.
/// Ce qu'elle fait : le cache de la nuit pour ce calque s'il existe ; sinon les composés du sous-arbre, projetés à la volée.
pub fn subtree_weight(&self, calque_node_id: NodeId, source_node_id: NodeId, role_node_id: NodeId, target_node_id: NodeId) -> Option<Count>
```

La nuit (`night`) calcule et range le cache des calques **racines** (le corpus, le projet) : `subtree_counts`.

**F11.** L'arbre, l'index de portée, les schémas, les étendues sont dans la base : l'archive les porte sans rien de plus que les
lectures (`ArchivedView` : `calque_parent`, `calque_path`, `calque_members`, `resolve_name`, `denotations`, `span`, `source`,
`render_source`, `subtree_weight`). Le pont Python expose les mêmes noms, plus l'écriture (`create_calque`, `put_in`,
`compound_in`, `denote_in_calque`, `import_calque`, `declare_schema`, `declare_type`, `declare_role`, `add_rule`, `ranked_role`,
`set_span`, `set_source`) et les versions (`open_version`, `version_compound_in`, `version_replace`, `commit_version`,
`rewind_version`, `fold_into`). Une `SchemaError` devient une `TakalayaError` Python dont le message nomme la règle.

**Validation.**
- **T11.18** — F9 : les deux articles ; le corpus lit 2 après la nuit (cache), l'article 1.
- **T11.19** — l'archive : chaque lecture de calque de T11.3, T11.7, T11.8, T11.17, T11.18 rend la même valeur sur la base
  chargée et sur l'archive mappée.
- **`test_calques`** (Python) — créer un calque, `calque_path`, `calque_members`, `resolve_name`, `declare_schema`, une erreur de
  schéma levée, `open_version` / `version_replace` / `commit_version` / `rewind_version` / `fold_into`.

---

## Pas 7 — avant le branchement de l'analyseur Python : l'occurrence (D74), la portée réglée par le schéma (D75)

> **Codé le 27 octobre 2026 au soir.** Deux défauts trouvés par l'analyseur Python de Cortex (`Cortex/docs/PLAN-AGENT.md` §10.9) :
> `reserved.rs` : trois réservés de plus, `invisible_depuis` 67, `puis` 68 (règles), `octet` 69 (rôle) ; `memory/mod.rs` :
> `Layout.occurrence`, `Layout::projects` (lu par `project`, `head_chains`, `projection_of`) ; `version.rs` : `occurrence_in`,
> `version_set_text` (le texte d'une occurrence neuve d'une version, lu par `render_source` et `fold_into`) ; `calque.rs` :
> `resolve_scoped` lit les règles de portée du schéma et rend `Scoped::{Found, Closed, Open}` (la base n'est regardée que sur
> `Open`), pour la façade comme pour l'archive ; `python.rs` : `occurrence_in`, `version_set_text`. T11.20, T11.21 et
> `test_occurrences_et_portee` (Python) verts.

**D74, l'occurrence.** Deux lectures de `n` dans `est_annee` (octets 4180 et 4206 de `dates.py`) sont deux nœuds :

```rust
// dans impl Takalaya (version.rs)
/// occurrence_in — Exemple : `occurrence_in(est_annee, nom, &[(nom_du_nom, n), (contexte, lecture)], dates, 4180, 4181)` rend #n1 ;
/// `…, 4206, 4207)` rend #n2 ≠ #n1, chacun son étendue ; `subtree_weight(est_annee, lecture, contexte, nom) = 2`.
/// Ce qu'elle fait : les parties plus `(OCTET, number("4180"))`, `compound_in`, l'étendue d'un composé neuf.
pub fn occurrence_in(&mut self, calque_node_id: NodeId, head_node_id: NodeId, parts: &[(NodeId, NodeId)], file_calque_node_id: NodeId, start: u32, end: u32) -> Result<NodeId, TakalayaError>
/// version_set_text — Exemple : `version_set_text(v, nombre1, "nombre")` : le texte que l'occurrence neuve écrit au rendu.
pub fn version_set_text(&mut self, version_id: VersionId, node_id: NodeId, text: &str) -> Result<(), TakalayaError>
```

**D75, la portée.** `classe →invisible_depuis→ calque` (la nature : depuis tout calque contenu ; `classe → classe` serait réflexive,
D13) et `fichier →puis→ python:natifs`, écrits par `add_rule` ; `resolve_name` les lit à travers le trait `Read`. Sans règle (la
prose), rien ne change.

**Le branchement, mesuré** (`Cortex/poc/code_python/vers_v3.py`, 27 octobre 2026) : 873 682 opérations de l'analyseur (181 fichiers)
rejouées en 4,8 s ; 0 erreur de schéma ; 0 occurrence fusionnée (88 628 sans l'octet) ; aller-retour 181 / 181 ; portée 0 désaccord
sur 114 339 occurrences (15 768 sans les règles de D75) ; 300 / 300 questions par les lectures V3 ; le motif de FORME_DATE et le
renommage de `n` par une version : rendu = celui de l'analyseur, seuls les octets visés, `rewind_version` → identique, `fold_into` →
le texte et les étendues neuves.

**Validation.**
- **T11.20** — l'occurrence : sans octet, deux lectures fusionnent (le défaut) ; avec, deux nœuds, deux étendues ; le compte par
  forme vaut 2 ; l'octet ne se projette pas ; `matching` par la forme rend les occurrences ; relire = le même nœud ; `OccurrenceTaken`
  et `BadSpan` sans rien allouer ; renommer `n` en `nombre` par une version : le rendu, `rewind_version` (le fichier d'origine),
  `fold_into` (trois étendues neuves, décalées de 5 octets par renommage précédent).
- **T11.21** — la portée : sans règle, D65 ; avec, la méthode ne voit pas la classe, la classe se voit, `len` vient des natifs, ni le
  projet ni la base après le fichier, la base au bout hors d'un fichier ; un nom du fichier masque un natif ; une règle ajoutée change
  la résolution ; une classe interne et la cible `calque` (la règle réflexive refusée) ; la prose inchangée ; l'archive rend les mêmes
  résolutions.
- **`test_occurrences_et_portee`** (Python) — les deux mêmes, par le pont.

---

## Pas 8 — Après le branchement : la nature dans l'identité (D76), la règle réflexive (D77), l'arbre après `fold_into` (D78)

**D76, la nature fait partie de l'identité d'une entrée de schéma.** `declare_type(S, "paramètre")` et `declare_role(S, "paramètre")`
rendent deux nœuds, tous deux `dans→ S` ; la portée de S garde les deux sous le même nom (`Symbols::scoped_homonyms`) ; les lectures
par nom disent la nature (`schema_type`, `schema_role`, `resolve_name_as`) ; sans nature, deux candidats rendent `AmbiguousName`.

```rust
/// schema_type — Exemple : `schema_type(python, "paramètre")` rend le type ; `schema_role(python, "paramètre")` le rôle.
pub fn schema_type(&self, schema_node_id: NodeId, name: &str) -> Option<NodeId>
pub fn schema_role(&self, schema_node_id: NodeId, name: &str) -> Option<NodeId>
/// resolve_name_as — la remontée de la portée, chaque étage filtré par la nature cherchée.
pub fn resolve_name_as(&self, lang_name: &str, text: &str, from_node_id: NodeId, nature_node_id: NodeId) -> Option<NodeId>
/// resolve_name_in — désormais `Result` : deux homonymes sans nature → `Err(AmbiguousName { text, calque, candidates })`.
pub fn resolve_name_in(&self, lang_name: &str, text: &str, from_node_id: NodeId) -> Result<Option<NodeId>, TakalayaError>
```

**D77** : abandonné (l'utilisateur conçoit des règles et des réservés propres à chaque type d'objet) ; rien dans le code.

**D78, l'arbre suit le texte.** `version_replace` reconstruit les composés qui contenaient l'ancien nœud (ceux dont l'étendue
l'entoure), jusqu'au calque : composés neufs de même tête, mêmes parties, même octet ; les anciens sont retirés (projection hors du
profil, compte 0, liens entrants re-pointés, sortants suivis ou retirés) ; `fold_into` donne au parent neuf l'étendue de l'ancien et
efface les arêtes à 0 des anciens. La consolidation applique les remplacements d'un calque avant ses ajouts (comme le pli).

```rust
/// version_span — l'étendue d'un parent reconstruit ou d'un remplaçant, vue par la version (celle de l'ancien).
pub fn version_span(&self, version_id: VersionId, node_id: NodeId) -> Result<Option<(NodeId, u32, u32)>, TakalayaError>
```

**Validation.**
- **T11.24** — le texte réel d'`est_annee`, ses trois `n` renommés : dans la version, le texte refait depuis les feuilles est le texte
  renommé, aucun ancien `n` atteint ; `rewind_version` rend l'arbre d'origine ; après `fold_into`, texte refait = texte du fichier,
  `corps#k` et `référence` visent les neufs, le profil compte `nombre` 3 et `n` 0, les anciens à compte 0 et sans étendue.
- **`test_occurrences_et_portee`** (Python) — la comparaison reconstruite, l'ancienne à compte 0.
- **Cortex** `test_les_modifications_par_une_version` — l'arbre après les deux `fold_into`, la portée lue sur l'arbre, les questions.
- **T11.22** — le type et le rôle `paramètre` : deux nœuds, chacun retrouvé par sa nature, `AmbiguousName` sans nature ; `def
  est_date(base: str)` (`base` typé par le type, visé par le rôle `paramètre#1`) ; la règle du type et celle du rôle ne se mélangent
  pas ; un rôle écrit à la main sous le nom d'un rang le prend ; la copie déterministe, `save`/`load` et l'archive gardent les deux.
- **`test_calques`** (Python) — les deux entrées et l'erreur levée.
- **Cortex** `test_un_type_et_un_role_de_meme_nom` — les six noms de `schéma:python`, `rôle:` retiré de `vers_v3.py`.

## Pas 9 — Les règles et les réservés propres à chaque type d'objet (D79 à D85)

> Décidé par l'utilisateur le 27 octobre 2026 au soir (remplace D77, abandonné). Les décisions, avec leurs exemples :
> `SPECS-A-CADRER.md` partie 13. **Codé le 28 octobre 2026 dans la nuit** (commit a397151) : T11.25 à T11.29 (`tests/regles.rs`) et
> T5.21 verts ; 166 tests ; clippy 0 avec et sans `--features python`.

**Ce qui change, fichier par fichier.**
- `reserved.rs` : 38 réservés (D84) au lieu de 69 ; `is_rule_role` et `takes_vocabulary_value` disparaissent ; `is_rule_sort`,
  `is_office` les remplacent.
- `memory/mod.rs` : `Layout.rule` — un composé de tête `règle` ne se projette pas (`Layout::projects_head`), lu par
  `Memory::project`, `stack_compound` et `calque::projection_of`.
- `schema.rs` : la règle-nœud (`RuleSpec`, `write_rule`, `rules_of`, `rule`, `retire_rule`, `modify_rule`, `effective_rules`),
  l'héritage (`inherit`, `ancestors`), la résolution (`TypeRules`, `RoleRules`), les vérifications (`check_compound_rules`,
  `check_contains_rule`, `check_closed_value`, `missing_members`), les entrées-calques (`declare_value`, un rôle propre à un type),
  les offices (`offices`, `negation_pairs`, `office_roles`), la nature déduite (`is_nature`), la prose en données (`prose_schema`,
  `prose`, `prose_ids`, la struct `Prose`).
- `calque.rs` : `resolve_scoped` lit `invisible_depuis` et `puis` comme des règles-nœuds, héritage compris.
- `night.rs`, `walk.rs` : la négation, l'hyperonyme, la comparaison et la mesure par les offices ; la nuit saute les règles.
- `lib.rs`, `archive.rs` : `is`, `is_negated`, `quantities`, `detours`, les lecteurs de portée par les données ; `event`, `group`,
  `quantity` créent `schéma:prose` au premier besoin.
- `version.rs` : les règles écrites, retirées, modifiées dans une version ; les valeurs fermées lues à travers la version.

```rust
/// write_rule — À quoi ça sert (D79) : écrire une règle comme un nœud, rangé dans le calque du type ou du rôle qu'elle règle.
/// Exemple : `write_rule(fonction, &RuleSpec::new(CONTIENT).target(fonction))` rend #950, `règle{sorte: contient, cible: fonction,
/// dans: fonction}` ; le même appel rend #950 encore.
pub fn write_rule(&mut self, anchor_node_id: NodeId, spec: &RuleSpec) -> Result<NodeId, TakalayaError>
/// rules_of — Exemple : `rules_of(fonction)` rend `[#950, …]`, les règles actives rangées dans le calque, par id.
pub fn rules_of(&self, anchor_node_id: NodeId) -> Vec<NodeId>
/// inherit — Exemple : `inherit(méthode, fonction)` : méthode reçoit les règles de fonction, plus les siennes (D81).
pub fn inherit(&mut self, entry_node_id: NodeId, parent_node_id: NodeId) -> Result<(), TakalayaError>
/// offices — Exemple : `offices(&memory, OFFICE_NEGATION)` rend `[(règle, polarité, Some(non)), (règle, statut, Some(annulée))]`.
pub fn offices<R: Read + ?Sized>(reader: &R, office_node_id: NodeId) -> Vec<(NodeId, NodeId, Option<NodeId>)>
```

**Validation (pas 9).**
- **T11.25** — la règle-nœud : `fonction` contient `fonction` (aucune arête réflexive), le même nœud écrit deux fois, la règle ne se
  projette pas, retirée / réactivée, un dossier dans une fonction refusé.
- **T11.26** — le corpus inconnu du code, `schéma:recette`, écrit par l'API seule : une étape contient des étapes, au plus 3 temps de
  cuisson, `cuisson ∈ {four, poêle}`, sa propre négation par un office ; chaque refus.
- **T11.27** — les cas de figure : cardinalité min / max, ordre, type de cible, valeurs fermées, héritage et conflits, rôle propre à un
  type, portée, offices, règles modifiées dans une version (rewind, fold_into), deux schémas dans une base, un calque qui change de
  schéma, `missing_members`.
- **T11.28** — le déterminisme : deux constructions → mêmes octets ; la copie déterministe vérifie les mêmes règles.
- **T11.29** — la prose rejouée (polarité, comparaison, nuit) : les mêmes résultats qu'avant D84, rendus par les noms.

## Pas 10 — Le pont Python des règles

> **Codé le 28 octobre 2026** (commit a397151) : `test_regles_recette` vert, `test_takalaya.py` 10/10.

`python.rs` : `write_rule` / `add_rule` (bornes et valeur en arguments nommés), `rules_of`, `rule`, `retire_rule`, `modify_rule`,
`effective_rules`, `declare_value`, `inherit`, `offices`, `missing_members`, `set_calque_type`, `prose`, les écritures de règle d'une
version ; `Archive` : `rules_of`, `rule`, `effective_rules`. **Validation** : `test_regles_recette` (Python), le test T11.26 par le pont.

## Pas 11 — `vers_v3.py` réécrit avec les règles-nœuds (Cortex)

> **Fait le 28 octobre 2026** (Cortex, commit f1c6f0c) : 873 682 opérations, 0 violation, 1 550 règles-nœuds ; aller-retour 181 / 181 ;
> portée 0 désaccord sur 114 339 occurrences ; 300 / 300 ; après les deux modifications, 181 / 181, 0 désaccord, 300 / 300 ; un dossier,
> un fichier mis dans une fonction refusés (`TypeNotContained`) ; une famille ne se développe qu'en ses types de sorte `nœud` (la famille
> `structure` de l'analyseur contenait `dossier`, `fichier`, `projet`) ; `poc/tests -k code_python` 35 verts.

Les règles de `schéma:python` complètes, `fonction` contient `fonction` et `dossier` contient `dossier` compris ; « une au plus » →
`accepte{au_plus: 1}`. **Validation** : aller-retour 181 / 181, portée 0 désaccord, 300 / 300 questions, 0 violation, un dossier mis
dans une fonction refusé ; `poc/tests -k code_python` vert.

## Pas 12 — Les mesures avant / après

> **Fait le 28 octobre 2026** : D86 (deux caches de lecture, non sauvés ; le tableau des mesures en alternance). La nuit −3 %,
> `compare` −3 %, `fill` +2 % ; l'écriture par ids +4 à +6 %.

Les tests de performance en alternance (binaire d'avant le pas 9, binaire d'après), trois passes, médianes ; la nuit (T8.19) et la
comparaison (T5.21, nouveau : `compare` et `fill` sur une base de prose) lisent désormais les offices : cible ≤ +10 %, sinon un cache
déterministe. Les chiffres dans D86.

---

## Pas 13 — Le rendu par les règles (D87 à D91)

> **Fait le 28 octobre 2026** (décision de l'utilisateur, `Cortex/docs/PLAN-AGENT.md` §8.4 point 2 : monde B, takalaya rend le texte).

`src/render.rs` : la sorte de règle `rendu` (réservé 39) range dans le calque d'un type le gabarit qui écrit un nœud de ce type
(D87, D88) ; `render_source` et `fold_into` passent par le moteur : un nœud existant garde son texte, un neuf est écrit par sa règle, un
modifié est réécrit au plus près (D89) ; `fold_into` donne une étendue à chaque nœud écrit (D90) ; une version crée des calques et des
occurrences distinctes, et retire un composé (D91). Tests T11.30 à T11.33 (`tests/rendu.rs`), Python `test_rendu`.

## Pas 14 — Les commentaires et les lignes vides, les noms d'une version (D106 à D108)

> **Fait le 28 octobre 2026** (le chantier du code de Cortex, `Cortex/docs/PLAN-AGENT.md` §11.7 à §11.9).

Cortex range les commentaires et les lignes vides comme nœuds des blocs. `src/render.rs` : une condition de gabarit lit le voisin
lui-même (`{?←~T}`, `{?←}`, `{?←!}`, D106) ; un nœud fait de blancs garde son texte et son étendue (rendu, réécriture au plus près,
`fold_into`), `render_alone` ne retire qu'un saut de tête (D107). `src/version.rs` : `version_set` est un compte exact (D107) ; les noms
d'une version — `version_denote_in_calque`, `version_move_calque`, `version_resolve_name` (D108). Tests T11.40 à T11.42.

## Pas 15 — Les APIs de l'environnement de réflexion récursive (D109 à D116)

> **Fait le 28 octobre 2026** (Cortex `docs/PLAN-REFLEXION.md` §10.10 ; rapport `docs/rapports-agents/2026-10-28-takalaya-apis-reflexion.md`).

`src/version.rs` : les lectures à travers une version (`version_links_typed`, `version_head`, `version_calque_path`, `version_calque_type`,
`version_name`…, D109) ; le parent de structure (`structure_parent`, `version_structure_parent`, D110) ; revenir à une étape gardée
(`rewind_to`, `version_step_count`, D111) ; les versions à ids propres, renumérotées à `fold_into` (`open_version_with`, `fold_into_ids` ;
le numéro d'une version jetée est redonné, D112) ; pas de version posée sur une version (D113) ; les règles du schéma sur un lien écrit
dans une version (D114). `src/schema.rs` : `check_link_rules`, `is_part_role`, `import_schema`, `schema_admits` (D114, D115).
`src/layer.rs` : `consolidate_in_place_with` (la consolidation qui renumérote, D112). `src/exits.rs` : les sorties d'un nœud en un appel
(`exits`, `version_exits`, `ArchivedView::exits`, D116). Tests T11.50 à T11.57 (`tests/reflexion.rs`), T11.27b adapté (D114) ; Python
`test_reflexion`.

## Pas 16 — La vitesse des versions et du schéma, les liens de structure, la forme de la source, le renommage (D117 à D123)

> **Fait le 28 octobre 2026** (le chantier du code de Cortex : rendu et vitesse).

`src/version.rs` : le résolveur d'une version servi par le cache de la base tant qu'elle n'a écrit aucune règle (D117) ; `src/memory` :
le cache de lecture ne tombe que pour une règle `office` ou `parmi` (D118) ; `src/python.rs` : `add_rules` (D119). `src/schema.rs` : une projection n'est pas
une partie, un composé ne reçoit pas de lien de structure (D120). `src/render.rs` : la réécriture au plus près garde la forme de la source (séparateurs,
bords, indentation d'un bloc, D121) ; un nœud existant sous un parent neuf garde sa priorité et suit sa nouvelle
indentation (D122) ; `version_rename_calque` (D123). Tests T11.43,
T11.44 (perf), T11.54 (suit D120), T11.58, T11.59, T11.60 ; le jeu de modifications de Cortex identique octet pour octet.


## Pas 17 — Les rendus faux par les seules opérations (D125, D126)

Les blancs d'une partie retirée ou remplacée et d'une partie existante sous un parent écrit par sa règle (D125) ; un nœud recopié dans un
autre contexte que celui de la source — mode, voisins, indentation du bloc — est réécrit (D126). Tests T11.61, T11.62 ; Cortex :
CommitPackFT rendu par les seules opérations, erreurs de syntaxe 258 → 72, autre sens 110 → 38.


## Pas 18 — Une liste neuve coupée à une largeur (D131)

`{?≤N}`, `{R¶PAS¶SÉP}`, `{⇤}`, `{R⇥SÉP}` : la coupure d'une liste neuve est dans les données du gabarit (le moteur ne connaît pas Python).
Test T11.63 ; Cortex : les gabarits de Python coupent un appel, une liste, des paramètres, un import neufs selon le style.

## Pas 19 — Les lectures du plan 2 de Cortex (D133, D134)

`render_rules` et `render_node` lus dans l'archive (le moteur de rendu générique sur sa base, `RenderBase`) ; `root_calques` (les calques
sans parent, par la table entrante de `calque`). Tests T11.64 (pour chaque id, l'archive rend ce que rend la base chargée), T11.65 (les
racines), T11.66 (ignoré : les deux sur la base à deux calques de Cortex). Pont : `Archive.render_rules`, `Archive.render_node`,
`Archives.render_rules`, `root_calques` sur `Takalaya`, `Archive`, `Archives`.

## Pas 20 — Le parent de structure d'une partie rangée au-dessus du calque qui la vise (D135)

`structure_parent` retient aussi un calque qui vise le nœud par un rôle de structure (la cible d'une règle `accepte` ou `ordonné`, D114) :
le nom, l'annotation de retour, les décorateurs d'une fonction, les bases d'une classe, rangés dans le calque au-dessus. Test T11.67 ;
Cortex : le complément de `poc/reflexion/monde.py` retiré.

## Pas 21 — Les lectures de la base de connaissance de code (D137 à D141, 1er novembre 2026)

La commande de l'agent P2 de Cortex (`../docs/rapports-agents/2026-11-01-plan-intelligence-p2-connaissance.md` §6) : cinq manques
contournés par un index externe. `src/form.rs` (neuf, générique sur `Read` + `Names`) : la forme d'un composé (`form_key`, `form_leaves`,
`FormIndex` sauvé à côté de la base, 24 octets par composé), les mots d'un nom (`words_of`, `search_words`), l'ordre du texte des parties
(`parts_ordered`), l'appartenance d'une liste (`in_calque_many`) ; `Archives` reçoit toutes les lectures de calque, une entrée de schéma
(rôle, type, rang) d'une base est traduite par son nom dans les autres (`localize_entry`). Tests T11.68 à T11.72 ; T11.73 (ignoré,
release) sur `code-stdlib.rkyv` : index des formes 797 859 composés en 656 ms, première `search_words` 331 ms puis 1,8 ms, ouverture 31 µs.
Pont : `Takalaya` / `Archive` / `Archives` + classes `FormIndex`, `FormIndexes` ; `test_lectures_archive_code`. Le format `.rkyv` ne change
pas : toutes les archives existantes se lisent telles quelles.

## Pas 22 — Les lectures des agents P1 et P3 (D142 à D146, 1er novembre 2026, au soir)

`visible_names` (tous les noms visibles depuis un nœud, dans l'ordre de `resolve_name`, avec l'ombre et les règles ; `excluded` : un
sous-arbre ignoré, D146), `version_visible_names` (à travers une version), l'index `Symbols::scoped_by_calque` (non sauvé, refait à `load`),
`nodes_at(fichier, début, fin)` (D144 ; l'archive : un index par fichier au premier appel). D143 partiel : un nom créé dans une version se
résout dès que la version le dénote (`version_denote_in_calque`, D108) — testé ; l'inférence par le type demande un office réservé (une
bascule), proposée. D145 (versions sur une `Archive`) : estimé, non codé. Tests T11.74, T11.75 ; T11.73 complété.

## Pas 23 — Le plan de fusion F1 : vecteurs, voisinage par lots, versions sur une archive (D147 à D149, 1er novembre 2026, nuit)

La commande de `../docs/PLAN-FUSION.md` (§2.1, §2.2, §5). `src/vectors.rs` (neuf) : le vecteur d'un nœud en f16, dans un fichier
`TKVEC01` à côté de la base (`<base>.rkyv.vecteurs`, dense : une ligne par id alloué, déterministe), lu en mmap par `Archive(s)`, chargé par
`Takalaya::load`, écrit par lots (`vectors_set`, en place sur l'archive), lu par lots (`vectors_get` → matrice + masque) ; les vecteurs
d'activation d'une version (`version_vectors_*`), qui suivent `commit` / `rewind` / `rewind_to`, jetés au `fold_into` sauf
`fold_into_with(v, true)`. `src/neighbors.rs` (neuf) : `neighbors(ids, familles, limite, entrantes)` sur les trois classes et à travers une
version, par `Read::edges_out` / `edges_in` (nouvelles méthodes du trait) ; `pack` pour numpy. D149 : `Fold<'a, B: FoldBase = Memory>`
(le pli générique sur sa base, `ArchivedView` l'implémente), `src/archive_version.rs` (neuf) : les versions posées sur une `Archive` (ouvrir,
écrire une occurrence, un fait, un calque, dénoter, retirer, remplacer, rendre, geler, rembobiner, les vecteurs d'activation),
`version_operations` à la place de `fold_into` (l'archive est en lecture seule : le journal se rejoue sur la base chargée).
Tests T11.76 à T11.78 (`tests/vecteurs_voisinage.rs`), T11.79, T11.80 (`tests/archive_versions.rs`) ; Python `test_vecteurs_voisinage`,
`test_versions_sur_archive`. Le format `.rkyv` ne change pas : les archives existantes se lisent telles quelles, avec ou sans fichier de vecteurs.

## Pas 24 — Les lectures du calque de travail demandées par F2 et F4 (D150 à D154, 2 novembre 2026, matin)

La commande des rapports F2 (§8) et F4 (§7) du plan de fusion de Cortex. `src/lines.rs` (neuf) : **D150** `node_lines(ids, requête)` — la
ligne de chaque nœud (type, drapeaux, parent de structure, rôle général et rang, profondeur depuis un type, calque, nombre de parties, degré
entrant, nœud du nom, étendue, attributs) en tableaux plats pour numpy, sur les trois classes et à travers une version ; **D151** la clé
« même nom / même texte » (l'empreinte du texte de la valeur de nom), `same_name_edges(A, B)`, `nodes_with_name(texte, within)` ; **D154**
`form_place_values` (la feuille la plus fréquente à une place d'une forme, par le `FormIndex`). `src/neighbors.rs` : **D152**
`neighbors_filtered(…, within)` (le sous-arbre, `Subtree` avec les étendues en raccourci), **D153** `incoming_limit` (les k premières entrantes
par `Read::edges_in_visit`, arrêté) et `incoming_counts` (`Read::in_slices`, par recherche dichotomique sur l'archive). Le trait `Read` gagne
`exists`, `in_degree`, `edges_in_visit`, `in_slices`, `first_source_of_family`, `span` ; `Names` gagne `notion_of`, `scoped_nodes_of` ;
`calque::parent` et `has_edge` sur l'archive n'allouent plus. Tests T11.81 à T11.86 (`tests/lectures_calque.rs`), Python `test_lectures_calque`.
Mesures sur `code-stdlib.rkyv` : `node_lines` 2 000 nœuds 1,15 ms (dist) à 1,67 ms (release, machine chargée ; cible < 1 ms non tenue),
`same_name_edges` 500 × 500 0,27 ms, 16 entrantes d'un natif à 10 540 entrantes 1,3 µs. Le format `.rkyv` ne change pas.

---

## Pas 25 — Les lectures demandées par F3, F2-corrections et P4 (D155 à D159, 2 novembre 2026, midi)

La commande des rapports F3 (§9), F2-corrections (§6) et P4 (§8) de Cortex. **D155** le voisinage et les lignes d'une version de la base CHARGÉE,
faits de P4 compris (`version_neighbors`, `version_node_lines`, `version_names`, `version_incoming_counts` nommés au pont Python, `version=` sur
`names` / `name_keys` / `nodes_with_name` / `incoming_counts` / `short_texts`), et le pli (`Fold`) qui lit la base sans copie pour un nœud que la
version ne touche pas (`out_touched`, `in_touched` : `edges_out`, `edges_in`, `in_degree`, `in_slices`, `edges_in_visit`, `first_source_of_family`) ;
**D156** les noms vus par une version (`VersionNames`, `ArchiveVersionNames` : calque créé, renommage, texte posé, portée corrigée) dans toutes les
lectures de `lines.rs`, `version_name_keys`, `version_nodes_with_name`, la clé d'un texte `name_key_of_text` ; **D157** `node_lines` complété :
`incoming_roles` → un quatrième tableau N × K (le nombre d'appelants = la tranche `appelle`), `short_texts(ids, largeur)` (la règle de `env.court`),
les drapeaux `FLAG_NEW` 64 / `FLAG_REPLACED` 128 / `FLAG_TOUCHED` 256 levés par `version_node_lines` ; **D158** `fork_version(v)` : une version
posée sur la tête d'une autre, par copie (étapes gelées partagées, ouvert copié : `Layer` et `Memory` clonables, plage d'ids propre) — la version
liée, estimée à deux jours, est consignée ; **D159** `version_parts_alive` / `version_dead_parts` (une partie de fait suit la vie de sa cible, la
plage d'ids dit à quelle version elle appartient) et `version_compound_in` accepte une partie née dans une autre version ouverte. Le point 4 de la
commande (`in_calque_many` absent du module dist) : vérifié faux — le dist l'a ; c'est le module gelé `takalaya-b25387d` de la réflexion qui ne
l'a pas. Tests T11.87 à T11.92 (`tests/lectures_reflexion.rs`), Python `test_lectures_reflexion` (21 / 21). Mesures sur `code-cortex.rkyv` chargée :
dans `SPECS-A-CADRER.md` partie 27 et le rapport Cortex `2026-11-02-takalaya-lectures-reflexion.md`. Le format `.rkyv` ne change pas.

---

## Pas 26 — Les lectures demandées par les tuteurs (D160 à D175, 3 novembre 2026)

La commande des sections « À takalaya » des rapports des tuteurs de Cortex (C0, G1 à G8, 2 novembre). `src/tutors.rs` (neuf), générique sur `Read`
et `Names`, avec ses façades sur `Takalaya`, `ArchivedView` et les versions d'archive. Les défauts : **D160** `callers(cible, rôle)` lit aussi les
liens comptés du rôle (`appel →appelle→ fonction` : 226 appelants de `cle` au lieu de 0) ; **D161** `source_of(nœud)` (le texte d'une fonction
tranché en octets) ; **D162** le calque `python:natifs` vérifié complet (159 = `dir(builtins)` sur quatre bases) ; **D163** `find_in(calque, tête,
parties)` ; **D175** `FLAG_NEW` d'un nœud né dans une version sans ids propres. Les lectures : **D164** `links_top` ; **D165** `name_uses` (usages d'un
symbole avec contexte et ligne, à travers `importe`, sous-arbres, versions) ; **D166** `unread_names` ; **D167** `form_place_values_where` ;
**D168** `sequence_form_key`, `body_window_keys` ; **D169** la clé de nom souple, `named_in_order` ; **D170** `spectrum_scores` (la couverture en
liens `test →exécute→ nœud`), `reachers` ; **D171** `version_write_key` ; **D172** `relation_values` ; **D173** `attached_values` ; **D174**
`structure_parents` sur l'archive. Tests T11.93 à T11.103 (`tests/lectures_tuteurs.rs`), Python `test_lectures_tuteurs` (22 / 22). Mesures sur
`code-cortex.rkyv` et `2wiki-contextes.rkyv` : dans `SPECS-A-CADRER.md` partie 28 et le rapport Cortex `2026-11-03-takalaya-lectures-tuteurs.md`.
Le format `.rkyv` ne change pas.

---

## Fin d'étape

- [x] `cargo test` entier : 155 verts, 10 ignorés (les tests de performance, verts en release) ; `cargo clippy` 0 avec et sans
      `--features python` ; `test_takalaya.py` 8/8 — le 27 octobre 2026.
- [x] Pas 7 (D74, D75) : `cargo test` 157 verts, 10 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py` 9/9 ;
      tests de performance refaits en alternance avec le binaire d'avant le pas 7 (même charge, trois passes, médianes : T1.18 1,70 s
      avant / 1,80 s après, T8.19 2,43 / 2,48 s, T10.9 211 / 217 ms, T8.7 pli 2,1× / 2,1×, T5.7 44 / 35 µs — dans le bruit de ±10 %,
      charge 9 à 13) — le 27 octobre 2026 au soir.
- [x] Pas 8 (D76, D78 ; D77 abandonné) : `cargo test` 159 verts, 10 ignorés ; clippy 0 avec et sans `--features python` ;
      `test_takalaya.py` 9/9 ; tests de performance dans le bruit (T2.19 matching 195–211 µs contre 218–223 µs pour le binaire d'avant,
      trois passes chacun) ; `poc/tests` `-k code_python` 34 verts — le 27 octobre 2026 dans la nuit.
- [x] Pas 9 à 12 (D79 à D86 ; D77 remplacé) : `cargo test` 166 verts, 11 ignorés (les tests de performance, dont T5.21, verts en
      release) ; clippy 0 avec et sans `--features python` ; `test_takalaya.py` 10/10 ; `poc/tests -k code_python` 35 verts ; mesures
      en alternance avec le binaire d'avant le pas 9 dans D86 — le 28 octobre 2026 dans la nuit.
- [x] Pas 13 (D87 à D91) : `cargo test` 170 verts, 11 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py`
      11/11 ; `poc/tests -k code_python` 38 verts — le 28 octobre 2026.
- [x] Pas 14 (D106 à D108) : `cargo test` 176 verts, 16 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py`
      13/13 ; T11.34 (`occurrence_in`) et T8.7 (le pli) en alternance avec `cb20779` dans le bruit (charge 40 à 47) — le 28 octobre 2026.
- [x] Pas 15 (D109 à D116) : `cargo test` 184 verts, 16 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py`
      14/14 ; Cortex `poc/tests -k "code_python or reflexion or pilote"` (au commit HEAD, `.so` de la branche) : mêmes résultats qu'avec le
      `.so` installé — le 28 octobre 2026.
- [x] Pas 19 (D133, D134) : `cargo test` 197 verts, 19 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py`
      16/16 ; T11.34, T11.44, T2.19, T8.7, T5.7 en alternance avec `8792818`, trois passes : dans le bruit ; T11.66 sur la base à deux
      calques de Cortex : 491 043 ids rendus identiques par l'archive et la base chargée — le 28 octobre 2026.
- [x] Pas 21 (D137 à D141) : `cargo test` 206 verts, 21 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py`
      17/17 ; T11.73 en release sur `code-stdlib.rkyv` (chiffres dans D138 à D141) ; `2wiki-contextes.rkyv` rechargée puis resauvée identique
      (sha256 `77cdb015…`), `code-*.rkyv` ouverts sans reconstruction — le 1er novembre 2026 au soir ; module NON installé dans le `.venv`.
- [x] Pas 22 (D142 à D146) : `cargo test` 208 verts, 21 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py` 17/17
      (le test D137–D141 étendu) — le 1er novembre 2026 au soir ; module NON installé dans le `.venv`.
- [x] Pas 23 (D147 à D149) : `cargo test` 214 verts, 23 ignorés ; clippy 0 avec et sans `--features python` (et `--tests`) ;
      `test_takalaya.py` 19/19 ; T11.78 et T11.80 en release (chiffres dans D147 à D149) ; `2wiki-contextes.rkyv` rechargée puis resauvée
      identique (sha256 `77cdb015…`), `code-stdlib`, `code-cortex`, `2wiki-contextes` ouvertes sans reconstruction — le 1er novembre 2026,
      nuit ; module NON installé dans le `.venv`.
- [x] Pas 26 (D160 à D175) : `cargo test` 234 verts, 26 ignorés ; clippy 0 avec et sans `--features python` ; `test_takalaya.py` 22/22 ;
      T11.102 en release sur `code-cortex.rkyv` et `2wiki-contextes.rkyv` (chiffres dans la partie 28) — le 3 novembre 2026 ; module dist
      construit, NON installé dans le `.venv`.
- [x] D61 à D73 dans `SPECS-A-CADRER.md`, avec les mesures avant / après de D61 (trois binaires en alternance).
- [ ] La bascule de Cortex (les `.rkyv` d'avant le pas 1 ne se relisent plus ; le module V3 n'est pas installé dans `Cortex/.venv`) :
      à faire au moment convenu avec l'utilisateur — un entraînement tournait sur les bases actuelles le 27 octobre au soir.
- [x] **commit + push** après chaque pas vert (six commits, `41f1097` → la fin de l'étape).

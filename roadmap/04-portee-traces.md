# ÉTAPE 4 — La portée (des parties), les nombres, la surface, le temps, la source

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`code/tests/scope.rs`
> 13/13). Les colonnes `negated`/`tense`/… de l'ancienne version sont remplacées par des
> **parties** (D45) ; les notions de portée et les comparateurs sont **réservés depuis
> l'étape 2** (ids 36..=52) : cette étape n'ajoute aucun réservé. **D55, D56** : ces valeurs vivent
> dans la table du vocabulaire ; Cortex les résout par `vocabulary_id("non")` (ou la constante `NON`), et takalaya refuse
> une valeur de rôle fermé qui n'en est pas une (`check_value`, 02 §3.4.4).

**Objectif :** le graphe cesse d'apprendre **le contraire** de ce qu'il lit. La thèse en
miniature : *« No dog can fly » est stocké, et « les chiens volent-ils ? » répond non.*
Puis les nombres (« plus d'une heure », « 20 kg »), les traits de surface, le texte
d'origine, la date et la provenance.

**Le contrat, c'est les tests** : `code/tests/scope.rs` (T4.1–T4.13). Étapes 1–3 vertes.

| Commande | Quoi |
|---|---|
| `cargo test --test scope` | les 14 tests de l'étape (T4.14 : D55) |
| `cargo test` | tout |

---

## L'architecture — ce qui fait l'identité, ce qui ne la fait pas

```
  PARTIE (dans le squelette, D45)          COLONNE DE VALEURS (à côté, le défaut jamais stocké)
  polarité: non · modalité: possible        numbers[notion-nombre] = f64
  temps: passé · aspect: en_cours           seen[composé] = (premier jour, dernier jour)
  quant: tous  (sur le GROUPE-argument)     provenance[composé] = [doc ; 8]      (un document est une notion)
  valeur: 20.5 · cmp: >  (sur la quantité)  surface[(composé, langue)] = texte
  contexte: doc42  (un individu, D46)       traits[(cible, langue, trait)] = histogramme
```

- **Le défaut est l'absence** : un événement affirmatif, présent, factuel n'a **aucune**
  partie de portée. Creux par absence.
- **D2 respecté** : la négation est une partie de l'**événement**, la quantification une
  partie du **groupe-argument** (`chat{quant: tous}`).
- **Les nombres sont des nœuds** : `1` est une notion (étiquette "1" dans toutes les
  langues — une ancre) ; sa valeur est dans `numbers`. Une quantité = `unité{valeur: n,
  cmp: c}`, un composé dont la tête (l'unité) est déclarée `unité`.
- **PIÈGE vérifié** : les parties sont triées par rôle — `valeur` (16) avant `cmp` (17) :
  `render` donne `heure{valeur: 1, cmp: >}`.

## L'objet en mémoire, avec des valeurs

Après *« No dog can fly »* — `fly{agent: dog{quant: aucun}, modalité: possible, polarité: non}` :

```
g = 60 : structure kind dog 1 · structure quant aucun 1
e = 61 : structure kind fly 1 · structure agent 60 1 · structure modalité possible 1 · structure polarité non 1
in[non] : structure polarité 61                       ← « tous les événements niés » = une tranche
out[dog] : stats agent fly 1                           ← la projection passe par le groupe (stats : la famille comptée)
```

Et *« plus d'une heure »* — `q = heure{valeur: 1, cmp: >}` : `numbers[id("1")] = 1.0` ;
`heure{1}`, `heure{1, >}` et `heure{2}` sont trois ids.

---

## Pas 1 — `lib.rs` : les lecteurs de portée

Rien dans `Memory` (elle a `has_part` et `part` depuis l'étape 3). Dans la façade :

```rust
pub fn is_negated(&self, compound_node_id: NodeId) -> bool          { self.memory.has_part(compound_node_id, POLARITE, NON) }
pub fn modality(&self, compound_node_id: NodeId) -> Option<NodeId>  { self.memory.part(compound_node_id, MODALITE) }   // un id (D56)
pub fn tense(&self, compound_node_id: NodeId) -> Option<NodeId>     // TEMPS
pub fn aspect(&self, compound_node_id: NodeId) -> Option<NodeId>    // ASPECT
pub fn quantifier(&self, group_node_id: NodeId) -> Option<NodeId>   // QUANT
```

**Ce que chaque fonction réalise.** Rien n'est stocké : la portée **se lit** dans les parties. L'exemple : `e = fly{agent: dog{quant: aucun}, modalité: possible, polarité: non}`
(« No dog can fly »), `g` = son groupe `dog{quant: aucun}`.

```rust
/// À quoi ça sert : « cette phrase dit-elle le contraire ? » `fill` (étape 5) exclut les niés de la lecture et les
/// compte comme des « non ».
///
/// Exemple : `e` donne vrai ; un `fly{agent: bird}` donne faux.
///
/// Ce qu'elle fait : `has_part` de `Memory` avec le rôle polarité et la partie `non`.
pub fn is_negated(&self, compound_node_id: NodeId) -> bool {
    todo!()
}
```
Les quatre lecteurs rendent un **id** (D56) : la valeur est un réservé, que Cortex compare à une constante (`POSSIBLE`, `PASSE`) ou affiche par `name`.

```rust
/// À quoi ça sert : « possible, obligatoire, souhaitable, ou rien ».
///
/// Exemple : `e` donne `Some(POSSIBLE)` (37).
///
/// Ce qu'elle fait : `part` de `Memory` avec le rôle modalité (rien s'il n'y a pas de partie à ce rôle).
pub fn modality(&self, compound_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

/// Exemple : `e` donne rien : le présent est l'absence.
///
/// Ce qu'elle fait : `part` avec le rôle temps.
pub fn tense(&self, compound_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

/// Ce qu'elle fait : `part` avec le rôle aspect.
pub fn aspect(&self, compound_node_id: NodeId) -> Option<NodeId> {
    todo!()
}

/// À quoi ça sert : « tous, certains, aucun ». Sur le groupe, pas sur l'événement (D2).
///
/// Exemple : `g` donne `Some(AUCUN)`.
///
/// Ce qu'elle fait : `part` avec le rôle quant.
pub fn quantifier(&self, group_node_id: NodeId) -> Option<NodeId> {
    todo!()
}
```

**Vert quand :** `cargo test --test scope t4_01 t4_02 t4_03 t4_04 t4_05` — T4.1 (*No dog can
fly* : `is_negated`, `modality_s == Some("possible")`, `quantifier_s(g) == Some("aucun")`,
`tense == None` ; `matching_s(Some("fly"), [("agent","dog")], forbidden = [("polarité","non")])`
→ **vide** — et **sans** l'interdit, la subsomption le trouverait : c'est pour ça que
`forbidden` existe) ; T4.2 ; T4.3 (*All* ≠ *Some* : deux groupes, deux événements ; la classe
`cat` reçoit les deux projections) ; T4.4 (`tense_s == Some("passé")` ; le neutre n'a que 2
parties) ; T4.5 (persistance : rien à faire).

---

## Pas 2 — `memory/columns.rs` + `lib.rs` : les nombres et les quantités

- `Memory` (`columns.rs`) : `numbers: FxHashMap<NodeId, f64>` ; `set_numeric(&mut self, node_id: NodeId, value: f64)`,
  `numeric(&self, node_id: NodeId) -> Option<f64>`.
- `TakalayaError::NotANumber(String)` (une erreur de **traduction** : la façade, D33).
- `Memory::set_numeric` et `numeric` — *À quoi ça sert* : la valeur d'une notion-nombre, rangée à côté du graphe (une colonne, pas une arête).
  *Exemple* : `set_numeric` sur l'id de « 20 » avec 20.0 ; puis `numeric` sur cet id donne 20.0 ; sur l'id de « chat », rien.
  *Ce qu'elles font* : une insertion dans la table `numbers` ; une lecture dans cette table, copiée.
- `number(&mut self, text: &str) -> Result<NodeId, TakalayaError>` — *À quoi ça sert* : interner un nombre comme une notion (son étiquette est sa chaîne : « 20 », « 20.5 ») et poser sa valeur.
  C'est une fonction de la couche **résoudre** (D56) : elle prend une chaîne. *Exemple* : « 20 » donne 71 ; `numeric(71)` donne 20.0. « abc » est refusé
  avec `NotANumber("abc")` et rien n'est interné.
  *Ce qu'elle fait* : d'abord convertir le texte, sans ses espaces, en `f64` ; si la conversion échoue, refuser avec `NotANumber` **avant** d'avoir interné quoi que ce soit.
  Puis interner le texte par `intern`. Si la notion n'a pas encore de valeur numérique, poser la valeur par `set_numeric` et la déclarer `nombre`. Rendre l'id.
- `quantity(&mut self, unit_node_id: NodeId, number_node_id: NodeId, cmp_node_id: Option<NodeId>) -> Result<NodeId, TakalayaError>` — *À quoi ça sert* :
  « 20 kg », « plus d'une heure » : un composé `unité{valeur: n, cmp: c}`. Sa tête est l'unité, donc sa nature `quantité` se déduit.
  *Exemple* (`kg` = `intern("kg")`, `n20` = `number("20")`) : (kg, n20, rien) donne 72, `kg{valeur: 20}` ; le même appel donne 72 encore (hash-consing) ;
  (heure, n1, `Some(SUP)`) donne `heure{valeur: 1, cmp: >}`, un autre id ; (heure, n1, `Some(un mot)`) est refusé par `NotInVocabulary` (02 §3.4.4).
  *Ce qu'elle fait* : construit les parties (VALEUR, nombre) et, si un comparateur est donné, (CMP, comparateur) ; appelle `head_of_nature(unité, UNITE, parties)`
  (02 pas 7) : la tête est déclarée `unité`, `compound` vérifie le comparateur et crée ; rend l'id.
- Un lien vers une quantité, « le lynx pèse 20 kg », est un `accumulate(lynx, weight, q, 1)` ordinaire (D56) : il n'y a plus de fonction à part.
- `numeric(&self, node_id: NodeId) -> Option<f64>` — *Ce qu'elle fait* : `numeric` de `Memory`.
- `quantities(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(f64, NodeId, Option<NodeId>, Count)>` — *À quoi ça sert* : « qu'a-t-on lu comme
  poids du lynx ? » : chaque quantité atteinte par ce rôle, avec sa valeur, son unité, son comparateur éventuel et le nombre de fois où on l'a lue.
  *Exemple* : (lynx, weight) après trois lectures de 20 kg et une de 25 kg donne (20.0, kg, rien, 3) et (25.0, kg, rien, 1).
  *Ce qu'elle fait* : pour chaque (cible, compte) de `links` de `Memory` (la famille comptée, `self.families().stats`) : la cible doit avoir une tête (l'unité) et une partie au rôle
  valeur qui a une valeur numérique ; sinon on la saute (ce n'est pas une quantité). Le comparateur est la partie au rôle cmp, s'il y en a une.
  Rend (valeur, unité, comparateur ou rien, compte).
- `mean_quantity(&self, source_node_id: NodeId, role_node_id: NodeId) -> Option<(f64, NodeId)>` — *À quoi ça sert* : la moyenne pondérée par les comptes,
  sur la première unité rencontrée. D23 : c'est une **lecture**, rien n'est stocké. *Exemple* : sur l'exemple ci-dessus, (20 × 3 + 25 × 1) / 4, soit
  (21.25, kg) ; (lynx, height) donne rien.
  *Ce qu'elle fait* : prend `quantities` ; l'unité de référence est celle de la première quantité (rien s'il n'y en a aucune) ; sur les quantités de cette
  unité, cumule la somme des valeurs multipliées par leurs comptes, et la somme des comptes ; si la somme des comptes est nulle, rien ; sinon le quotient, avec l'unité.
- Les comparatifs (C7) : un composé `compare{supérieur: dog, inférieur: cat, axe: speed}` —
  rôles réservés `supérieur` (53), `inférieur` (54), `axe` (55). Rien de neuf.

**Vert quand :** `t4_06` (`quantity_s("kg","20",None)` deux fois → même id ;
`numeric_s("20") == Some(20.0)` ; `is_s("20","nombre")`, `is_s("kg","unité")`, `is_id(q,
"quantité")` — déduite ; `number("abc")` → `Err(NotANumber)` ; `render(q) == "kg{valeur:
20}"`), `t4_07` (trois ids ; `render(a) == "heure{valeur: 1, cmp: >}"`), `t4_08` (`kg{20}`
×3 et `kg{25}` ×1 → `mean_quantity_s == (21.25, "kg")` ; `height` → `None`), `t4_09`
(`to_text` montre `  --weight--> kg{valeur: 20} 1` ; `numbers` survit à `save`/`load`).

---

## Pas 3 — `memory/columns.rs` : les traits de surface, par langue (D4)

`traits: FxHashMap<(NodeId, u16, u8), FxHashMap<u8, Count>>` ; `add_trait(&mut self, node_id: NodeId, lang_id: u16,
trait_id: u8, category: u8)` — *À quoi ça sert* : compter, pour une notion, dans une langue, combien de fois chaque valeur d'un trait a été vue (« chat » : le trait
nombre, vu 10 fois au pluriel et 3 fois au singulier). *Ce qu'elle fait* : prend l'histogramme de la clé (notion, langue, trait), créé vide s'il manque ; y ajoute 1 à la catégorie donnée, créée à 0 si elle manque.
`traits(&self, node_id: NodeId, lang_id: u16, trait_id: u8) -> Option<&FxHashMap<u8, Count>>` — *Ce qu'elle fait* : rend l'histogramme de cette clé, ou rien.
Façade : les deux mêmes signatures, déléguées. La langue est celle des textes, dont le numéro se lit par `lang("fr")` : 1, parce que la table 0 est le vocabulaire (D55) ; l'étape 7 en ajoute sans toucher à la clé.

**Vert quand :** `t4_10` (10× pluriel, 3× singulier → `{1: 10, 0: 3}` ; un composé neutre → `None`).

---

## Pas 4 — `memory/columns.rs` : le timecode et la provenance, par composé (D28, D29)

`seen: FxHashMap<NodeId, (u32, u32)>` ; `mark_seen(&mut self, compound_node_id: NodeId, day: u32)` — *À quoi ça sert* : noter le premier et le dernier jour où un composé a été lu ;
le jour est un nombre fourni par l'appelant, jamais une horloge. *Ce qu'elle fait* : prend l'entrée du composé, créée à (jour, jour) si elle manque ; abaisse le premier jour
au minimum, élève le dernier au maximum. `seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)>` — *Ce qu'elle fait* : rend la paire, copiée, ou rien.
`provenance: FxHashMap<NodeId, Vec<u32>>` bornée à 8 (`Memory::add_provenance(&mut self, compound_node_id: NodeId, doc_node_id: u32)`) ;
**un document est une notion** (son chemin est son étiquette) : façade
`add_provenance(&mut self, compound_node_id: NodeId, doc_node_id: NodeId)` — *À quoi ça sert* : « dans quel document a-t-on lu ça ? », huit documents au plus.
*Ce qu'elle fait* : côté façade, appelle `Memory::add_provenance` avec l'id du document (Cortex l'a résolu par `intern(chemin)`, D56) ; côté `Memory`, prend la liste du composé,
créée vide si elle manque ; si elle a moins de huit entrées et ne contient pas déjà ce document, l'ajoute.
`Memory::provenance(&self, compound_node_id: NodeId) -> &[u32]` — rend la liste en tranche, ou la tranche vide. Façade `provenance(&self, compound_node_id: NodeId) -> &[NodeId]` — la même tranche (l'affichage par `name` est à l'appelant).
`weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32>` — *À quoi ça sert* : un poids qui décroît avec le temps : « pluto is_a planet » lu
50 000 fois au jour 1000 pèse moins, au jour 9100 avec une demi-vie d'un an, que sa négation lue 200 fois au jour 9000. *Ce qu'elle fait* : prend le compte du composé et son dernier
jour (rien si l'un manque) ; rend le compte multiplié par 2 à la puissance moins (l'écart de jours entre maintenant et le dernier jour, borné à 0) divisé par la demi-vie.
**Jamais d'horloge** dans le stockage.

**Vert quand :** `t4_11` (*pluto is_a planet* ×50 000 au jour 1000 ; le **nié** ×200 au
jour 9000 — deux composés ; `weight_recent` au jour 9100, demi-vie 365 : le nié gagne ;
`seen(old) == Some((1000, 1000))`), `t4_12` (20 documents → 8).

---

## Pas 5 — `memory/columns.rs` + `symbols.rs` : la surface, par langue (D25)

`surface: FxHashMap<(NodeId, u16), Box<str>>` ; `set_surface(&mut self, compound_node_id: NodeId, lang_id: u16, text: &str)` — *À quoi ça sert* : garder la phrase d'origine
d'un composé, par langue. *Ce qu'elle fait* : insère le texte sous la clé (composé, langue) seulement si elle est absente : la première surface gagne, la suivante est ignorée.
`surface(&self, compound_node_id: NodeId, lang_id: u16) -> Option<&str>` — *Ce qu'elle fait* : rend le texte de cette clé, ou rien. Côté façade la
langue est une chaîne (`set_surface(&mut self, compound_node_id: NodeId, lang_name: &str, text: &str)`,
`surface(&self, compound_node_id: NodeId, lang_name: &str) -> Option<&str>`) via
`Symbols::lang_id_or_create(&mut self, lang_name: &str) -> LangId` / `lang_id(&self, lang_name: &str) -> Option<LangId>`
(déjà là depuis l'étape 2 : `langs.push(Language { name, ..Default::default() })`).

**Vert quand :** `t4_13` (`set_surface(e, "rust", …)` deux fois → la première ; `surface(e,
"python") == None` ; survit à `save`/`load`), et **`t4_14`** (D55 : dans `être{agent: temps, attribut: beau}`, le mot « temps » n'est pas le
rôle `TEMPS` ; dans `partir{agent: il, temps: passé}`, « passé » vient du vocabulaire — `tense` le lit, `id("passé")` rend rien ; `find` et `matching`
appliquent la même règle en lecture ; `("polarité", "nn")` est refusé). **L'étape 4 est finie.**

---

## Fin d'étape

- [ ] `scope` 14/14 · étapes 1–3 vertes · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : ex-D27 tranché (quantification = partie), D28/D29 « par composé »,
      D23 « moyenne = lecture », D25 « par langue »
- [ ] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Ce qu'elle lit d'ici |
|---|---|
| **5** | `numeric`/`part(VALEUR)` pour `compare` ; `matching(…, forbidden = [(polarité, non)])` ; les composés `compare{…}` |
| **7** | `traits` et `surface` déjà par langue |
| **8** | `seen`/`provenance` copiés par la consolidation ; les composés niés pour `exceptions` |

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

**Le contrat, c'est les tests** : `code/tests/scope.rs` (T4.1–T4.14). Étapes 1–3 vertes.

> **Codée et verte le 25 octobre 2026** (`cargo test --test scope` 14/14, `cargo clippy` 0).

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

Rien dans `Memory` : elle a `has_part` et `part` depuis l'étape 3. Rien n'est stocké non plus : la portée **se lit** dans les parties. Les
quatre lecteurs qui rendent une valeur rendent un **id** (D56) : la valeur est un réservé, que Cortex compare à une constante (`POSSIBLE`,
`PASSE`) ou affiche par `name`. L'exemple : `e = fly{agent: dog{quant: aucun}, modalité: possible, polarité: non}` (« No dog can fly »),
`g` = son groupe `dog{quant: aucun}`.

```rust
impl Takalaya {
    /// is_negated — À quoi ça sert : « cette phrase dit-elle le contraire ? ». `fill` (étape 5) exclut les niés de la lecture
    /// et les compte comme des « non ».
    /// Exemple : `is_negated(e)` rend vrai ; sur `fly{agent: bird}`, faux.
    /// Ce qu'elle fait : rend `self.memory.has_part(compound_node_id, POLARITE, NON)`.
    pub fn is_negated(&self, compound_node_id: NodeId) -> bool {
        todo!()
    }

    /// modality — À quoi ça sert : « possible, obligatoire, souhaitable, ou rien ».
    /// Exemple : `modality(e)` rend `Some(POSSIBLE)` (37) ; sur `fly{agent: bird}`, rien.
    /// Ce qu'elle fait : rend `self.memory.part(compound_node_id, MODALITE)` (rien s'il n'y a pas de partie à ce rôle).
    pub fn modality(&self, compound_node_id: NodeId) -> Option<NodeId> {
        todo!()
    }

    /// tense — À quoi ça sert : le temps de la phrase : passé, futur, ou rien pour le présent.
    /// Exemple : `tense(e)` rend rien : le présent est l'absence de partie ; sur `fly{agent: bird, temps: passé}`, `Some(PASSE)` (40).
    /// Ce qu'elle fait : rend `self.memory.part(compound_node_id, TEMPS)`.
    pub fn tense(&self, compound_node_id: NodeId) -> Option<NodeId> {
        todo!()
    }

    /// aspect — À quoi ça sert : l'aspect de la phrase : en cours, ou rien.
    /// Exemple : sur `warm{agent: earth, aspect: en_cours}`, `Some(EN_COURS)` (42) ; `aspect(e)` rend rien.
    /// Ce qu'elle fait : rend `self.memory.part(compound_node_id, ASPECT)`.
    pub fn aspect(&self, compound_node_id: NodeId) -> Option<NodeId> {
        todo!()
    }

    /// quantifier — À quoi ça sert : « tous, certains, aucun ». Il est porté par le groupe, pas par l'événement (D2).
    /// Exemple : `quantifier(g)` rend `Some(AUCUN)` (45) ; `quantifier(e)` rend rien : l'événement n'a pas de partie `quant`.
    /// Ce qu'elle fait : rend `self.memory.part(group_node_id, QUANT)`.
    pub fn quantifier(&self, group_node_id: NodeId) -> Option<NodeId> {
        todo!()
    }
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

**Une colonne, c'est quoi.** Une table à côté du graphe, indexée par id, où l'on range une valeur qui n'est pas une arête : la valeur 20.0 de
la notion « 20 ». Le défaut n'est jamais stocké : une notion sans valeur n'a pas d'entrée.

**Dans `memory/mod.rs`** : déclare `mod columns;` ; ajoute le champ `numbers: FxHashMap<NodeId, f64>` à `Memory`, et `numbers:
FxHashMap::default(),` dans `with_nodes` (D58 : `Memory` n'a pas de `Default`, le compilateur réclame chaque champ). Puis, dans le nouveau
fichier `memory/columns.rs` (`use super::*;` en tête) :

```rust
// dans impl Memory
/// set_numeric — À quoi ça sert : ranger la valeur d'une notion-nombre, à côté du graphe.
/// Exemple : `set_numeric(71, 20.0)`, où 71 est la notion « 20 » ; puis `numeric(71)` rend `Some(20.0)`.
/// Ce qu'elle fait : `self.numbers.insert(node_id, value);` — une seconde valeur remplace la première.
pub fn set_numeric(&mut self, node_id: NodeId, value: f64) {
    todo!()
}

// dans impl Memory
/// numeric — À quoi ça sert : relire la valeur d'une notion-nombre.
/// Exemple : `numeric(71)` rend `Some(20.0)` ; sur l'id de « chat », rien.
/// Ce qu'elle fait : rend `self.numbers.get(&node_id).copied()` (`copied` : un `f64` se copie, on ne rend pas de référence).
pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
    todo!()
}
```

**Dans `lib.rs`**, une variante de plus dans `TakalayaError` : une erreur de **traduction** de chaîne, donc de la façade (D33).

```rust
    #[error("pas un nombre : {0}")]
    NotANumber(String),
```

Puis les fonctions de la façade. L'exemple : `kg` = `intern("kg")`, `n20` = `number("20")` = 71 ; le lynx a été lu trois fois à 20 kg et une
fois à 25 kg, par `accumulate(lynx, weight, q, …)` (un lien vers une quantité est un lien ordinaire, D56).

```rust
impl Takalaya {
    /// number — À quoi ça sert : interner un nombre comme une notion, son étiquette étant sa chaîne (« 20 », « 20.5 »), et poser
    /// sa valeur. C'est une fonction de la couche « résoudre » (D56) : elle prend une chaîne.
    /// Exemple : `number("20")` rend 71 et `numeric(71)` vaut 20.0 ; un second `number("20")` rend 71 sans rien changer ;
    /// `number("abc")` rend `Err(NotANumber("abc"))`, et rien n'est interné.
    /// Ce qu'elle fait : 1. convertit `text.trim()` en `f64` par `parse` ; en cas d'échec, rend `NotANumber(text.to_string())`
    ///    AVANT d'interner quoi que ce soit ; 2. `let node_id = self.intern(text)?;` ; 3. si `self.memory.numeric(node_id)` est
    ///    rien : `self.memory.set_numeric(node_id, value)` et `self.declare(node_id, NOMBRE)?` ; 4. rend `Ok(node_id)`.
    pub fn number(&mut self, text: &str) -> Result<NodeId, TakalayaError> {
        todo!()
    }

    /// quantity — À quoi ça sert : « 20 kg », « plus d'une heure » : le composé `unité{valeur: n, cmp: c}`. Sa tête est l'unité,
    /// donc sa nature `quantité` se déduit (D52.3).
    /// Exemple : `quantity(kg, n20, None)` rend 72, `kg{valeur: 20}` ; le même appel rend 72 encore (hash-consing) ;
    /// `quantity(heure, n1, Some(SUP))` rend un autre id, `heure{valeur: 1, cmp: >}` ; `quantity(heure, n1, Some(un mot du
    /// texte))` est refusé par `NotInVocabulary` (02 §3.4.4).
    /// Ce qu'elle fait : 1. `let mut parts = vec![(VALEUR, number_node_id)];` ; 2. si un comparateur est donné, ajoute
    ///    `(CMP, comparateur)` ; 3. rend `self.head_of_nature(unit_node_id, UNITE, &parts)` (02 pas 7) : la tête est déclarée
    ///    `unité`, et `compound` vérifie le comparateur avant de créer.
    pub fn quantity(&mut self, unit_node_id: NodeId, number_node_id: NodeId, cmp_node_id: Option<NodeId>) -> Result<NodeId, TakalayaError> {
        todo!()
    }

    /// numeric — À quoi ça sert : la valeur d'une notion-nombre, pour Cortex.
    /// Exemple : `numeric(71)` rend `Some(20.0)`.
    /// Ce qu'elle fait : rend `self.memory.numeric(node_id)`.
    pub fn numeric(&self, node_id: NodeId) -> Option<f64> {
        todo!()
    }

    /// quantities — À quoi ça sert : « qu'a-t-on lu comme poids du lynx ? » : chaque quantité atteinte par ce rôle, avec sa
    /// valeur, son unité, son comparateur éventuel et le nombre de fois où on l'a lue.
    /// Exemple : `quantities(lynx, weight)` rend `[(20.0, kg, None, 3), (25.0, kg, None, 1)]`.
    /// Ce qu'elle fait : chaque cible du lien `lynx →weight→ …` est censée être une quantité, c'est-à-dire un composé
    /// `unité{valeur: nombre, cmp: comparateur}` posé par `quantity` : 72 = `kg{valeur: 71}` où 71 est la notion « 20 ».
    /// « Sa partie au rôle R » veut dire : le nœud rangé dans ce composé sous le rôle R, lu par `self.memory.part(composé, R)`
    /// (03 pas 1, la tranche (structure, R) de sa table sortante). Pour 72 : la partie au rôle `VALEUR` est 71, la partie au
    /// rôle `CMP` n'existe pas (`None`).
    /// Pour chaque (cible, compte) de `self.memory.links(source_node_id, self.families().stats, role_node_id)` :
    ///    1. l'unité est la tête de la cible, `self.memory.head(cible)` (kg pour 72) ;
    ///    2. la valeur est le nombre rangé sous le rôle `VALEUR`, relu dans la colonne des nombres :
    ///       `self.memory.numeric(self.memory.part(cible, VALEUR)?)?` (71 → 20.0) ;
    ///    3. si l'un des deux manque, la cible n'est pas une quantité (un `weight` vers une notion ordinaire) : on la saute.
    ///       Idiome : `filter_map(|(cible, compte)| { … ; Some((…)) })` — dans la fermeture, `?` rend `None`, et `filter_map`
    ///       écarte ce `None` ; dans une boucle `for`, `?` ne compile pas (la fonction rend un `Vec`), il faudrait
    ///       `let Some(unité) = … else { continue };` ;
    ///    4. le comparateur est `self.memory.part(cible, CMP)`, un `Option` gardé tel quel ;
    ///    5. rend (valeur, unité, comparateur, compte).
    pub fn quantities(&self, source_node_id: NodeId, role_node_id: NodeId) -> Vec<(f64, NodeId, Option<NodeId>, Count)> {
        todo!()
    }

    /// mean_quantity — À quoi ça sert : la moyenne pondérée par les comptes, sur la première unité rencontrée. D23 : c'est une
    /// lecture, rien n'est stocké.
    /// Exemple : `mean_quantity(lynx, weight)` rend `Some((21.25, kg))`, c'est-à-dire (20 × 3 + 25 × 1) / 4 ;
    /// `mean_quantity(lynx, height)` rend rien.
    /// Ce qu'elle fait : 1. prend `quantities` ; 2. l'unité de référence est celle de la première (rien s'il n'y en a aucune) ;
    ///    3. sur les quantités de cette unité, cumule la somme des valeurs multipliées par leurs comptes, et la somme des comptes
    ///    (un `fold` sur une paire) ; 4. si la somme des comptes est nulle, rien ; sinon `Some((somme / comptes, unité))`.
    pub fn mean_quantity(&self, source_node_id: NodeId, role_node_id: NodeId) -> Option<(f64, NodeId)> {
        todo!()
    }
}
```

Les comparatifs (C7) n'ont pas de fonction : `compare{supérieur: dog, inférieur: cat, axe: speed}` est un composé ordinaire, avec les rôles
réservés `supérieur` (53), `inférieur` (54) et `axe` (55).

**Vert quand :** `t4_06` (`quantity_s("kg","20",None)` deux fois → même id ;
`numeric_s("20") == Some(20.0)` ; `is_s("20","nombre")`, `is_s("kg","unité")`, `is_id(q,
"quantité")` — déduite ; `number("abc")` → `Err(NotANumber)` ; `render(q) == "kg{valeur:
20}"`), `t4_07` (trois ids ; `render(a) == "heure{valeur: 1, cmp: >}"`), `t4_08` (`kg{20}`
×3 et `kg{25}` ×1 → `mean_quantity_s == (21.25, "kg")` ; `height` → `None`), `t4_09`
(`to_text` montre `  --weight--> kg{valeur: 20} 1` ; `numbers` survit à `save`/`load`).

---

## Pas 3 — `memory/columns.rs` + `lib.rs` : les traits de surface, par langue (D4)

**Un trait de surface, c'est quoi.** Une propriété grammaticale observée sur un mot, dans une langue : le trait « nombre » de « chat » vaut
singulier ou pluriel selon la phrase. On ne stocke pas la valeur d'une phrase : on compte, pour chaque valeur, combien de fois elle a été
vue. Les traits et leurs catégories sont des petits entiers choisis par Cortex (le trait 3 = « nombre », la catégorie 1 = pluriel, par
exemple). La langue est celle des textes, dont le numéro est 1, parce que la table 0 est le vocabulaire (D55).

**Dans `memory/mod.rs`** : le champ `traits: FxHashMap<(NodeId, u16, u8), FxHashMap<u8, Count>>`, et `traits: FxHashMap::default(),`
dans `with_nodes`.

```rust
// dans impl Memory
/// add_trait — À quoi ça sert : compter une observation de plus d'un trait, pour une notion, dans une langue.
/// Exemple : « chat » (56), langue 1, trait 3 : dix fois la catégorie 1 (pluriel), trois fois la catégorie 0 (singulier) ;
/// `traits(56, 1, 3)` rend alors `{1: 10, 0: 3}`.
/// Ce qu'elle fait : prend l'histogramme de la clé (notion, langue, trait), créé vide s'il manque (`entry(…).or_default()`) ;
/// y ajoute 1 à la catégorie, créée à 0 si elle manque (`entry(category).or_insert(0)`, puis `+= 1`).
pub fn add_trait(&mut self, node_id: NodeId, lang_id: u16, trait_id: u8, category: u8) {
    todo!()
}

// dans impl Memory
/// traits — À quoi ça sert : relire l'histogramme d'un trait.
/// Exemple : `traits(56, 1, 3)` rend `Some({1: 10, 0: 3})` ; `traits(56, 1, 4)` rend rien (jamais observé).
/// Ce qu'elle fait : rend `self.traits.get(&(node_id, lang_id, trait_id))`.
pub fn traits(&self, node_id: NodeId, lang_id: u16, trait_id: u8) -> Option<&FxHashMap<u8, Count>> {
    todo!()
}
```

Dans `lib.rs`, les deux mêmes, déléguées (ajoute `use rustc_hash::FxHashMap;` en tête du fichier) :

```rust
impl Takalaya {
    /// add_trait — À quoi ça sert : la même observation, depuis Cortex.
    /// Exemple : `add_trait(56, 1, 3, 1)` dix fois, puis `add_trait(56, 1, 3, 0)` trois fois.
    /// Ce qu'elle fait : appelle `self.memory.add_trait(node_id, lang_id, trait_id, category)`.
    pub fn add_trait(&mut self, node_id: NodeId, lang_id: LangId, trait_id: u8, category: u8) {
        todo!()
    }

    /// traits — À quoi ça sert : l'histogramme, pour Cortex.
    /// Exemple : `traits(56, 1, 3)` rend `Some({1: 10, 0: 3})`.
    /// Ce qu'elle fait : rend `self.memory.traits(node_id, lang_id, trait_id)`.
    pub fn traits(&self, node_id: NodeId, lang_id: LangId, trait_id: u8) -> Option<&FxHashMap<u8, Count>> {
        todo!()
    }
}
```

L'étape 7 ajoute des langues sans toucher à la clé : elle contient déjà la langue.

**Vert quand :** `t4_10` (10× pluriel, 3× singulier → `{1: 10, 0: 3}` ; un composé neutre → `None`).

---

## Pas 4 — `memory/columns.rs` + `lib.rs` : le timecode et la provenance, par composé (D28, D29)

**Ce qu'on garde, et pourquoi.** Deux colonnes par composé : le premier et le dernier jour où il a été lu, et les documents où il l'a été
(huit au plus). Le jour est un nombre fourni par l'appelant (un numéro de jour), **jamais une horloge** lue dans le stockage : une base
rejouée donne les mêmes jours. Un document est une notion : son chemin est son étiquette, résolu par `intern(chemin)` (D56).

**Dans `memory/mod.rs`** : les champs `seen: FxHashMap<NodeId, (u32, u32)>` et `provenance: FxHashMap<NodeId, Vec<u32>>`, et
`seen: FxHashMap::default(), provenance: FxHashMap::default(),` dans `with_nodes`.

L'exemple : `old` = « pluto is_a planet », lu 50 000 fois au jour 1000 ; `neg` = sa négation, lue 200 fois au jour 9000.

```rust
// dans impl Memory
/// mark_seen — À quoi ça sert : noter qu'un composé a été lu ce jour-là.
/// Exemple : `mark_seen(old, 1000)` puis `seen(old)` rend `Some((1000, 1000))` ; après `mark_seen(old, 1200)` puis
/// `mark_seen(old, 900)`, `Some((900, 1200))`.
/// Ce qu'elle fait : prend l'entrée du composé, créée à `(day, day)` si elle manque (`or_insert`) ; abaisse le premier jour
/// au minimum des deux (`min`), élève le dernier au maximum (`max`).
pub fn mark_seen(&mut self, compound_node_id: NodeId, day: u32) {
    todo!()
}

// dans impl Memory
/// seen — À quoi ça sert : relire (premier jour, dernier jour).
/// Exemple : `seen(old)` rend `Some((1000, 1000))` ; un composé jamais marqué rend rien.
/// Ce qu'elle fait : rend `self.seen.get(&compound_node_id).copied()`.
pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
    todo!()
}

// dans impl Memory
/// add_provenance — À quoi ça sert : « dans quel document a-t-on lu ça ? », huit documents au plus par composé.
/// Exemple : vingt documents différents ajoutés à `old` : `provenance(old)` en garde les huit premiers ; ajouter deux fois le
/// même document ne l'inscrit qu'une fois.
/// Ce qu'elle fait : prend la liste du composé, créée vide si elle manque ; si elle a moins de huit entrées et ne contient pas
/// déjà ce document (`contains`), l'ajoute (`push`).
pub fn add_provenance(&mut self, compound_node_id: NodeId, doc_node_id: u32) {
    todo!()
}

// dans impl Memory
/// provenance — À quoi ça sert : relire les documents d'un composé.
/// Exemple : `provenance(old)` rend les huit ids ; un composé sans document rend la tranche vide `&[]`.
/// Ce qu'elle fait : rend la liste en tranche (`as_slice`), ou `&[]` si le composé n'a pas d'entrée.
pub fn provenance(&self, compound_node_id: NodeId) -> &[u32] {
    todo!()
}

// dans impl Memory
/// weight_recent — À quoi ça sert : un poids qui décroît avec le temps. Le compte reste entier ; ceci est un score calculé à la
/// lecture.
/// Exemple : au jour 9100, avec une demi-vie de 365 jours : `old` vaut 50 000 × 2^(−8100 / 365) ≈ 0,01 ; `neg` vaut
/// 200 × 2^(−100 / 365) ≈ 165. La négation récente gagne (T4.11).
/// Ce qu'elle fait : 1. le compte du composé, `self.compound_count(id)?`, converti en `f32` ; 2. son dernier jour, par
/// `self.seen(id)?` ; 3. rend `compte × 2^(−(now_day − dernier jour) / half_life_days)`, l'écart borné à 0 par
/// `saturating_sub` (un « maintenant » antérieur au dernier jour ne donne pas un poids plus grand que le compte).
pub fn weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32> {
    todo!()
}
```

Dans `lib.rs`, les mêmes, déléguées :

```rust
impl Takalaya {
    /// mark_seen — À quoi ça sert : Cortex note le jour de lecture d'un composé.
    /// Exemple : `mark_seen(old, 1000)`.
    /// Ce qu'elle fait : appelle `self.memory.mark_seen(compound_node_id, day)`.
    pub fn mark_seen(&mut self, compound_node_id: NodeId, day: u32) {
        todo!()
    }

    /// seen — À quoi ça sert : (premier jour, dernier jour), pour Cortex.
    /// Exemple : `seen(old)` rend `Some((1000, 1000))`.
    /// Ce qu'elle fait : rend `self.memory.seen(compound_node_id)`.
    pub fn seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)> {
        todo!()
    }

    /// weight_recent — À quoi ça sert : le poids décru, pour Cortex.
    /// Exemple : `weight_recent(neg, 9100, 365)` rend environ 165.
    /// Ce qu'elle fait : rend `self.memory.weight_recent(compound_node_id, now_day, half_life_days)`.
    pub fn weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32> {
        todo!()
    }

    /// add_provenance — À quoi ça sert : rattacher un composé au document où Cortex l'a lu. Le document est une notion, résolue
    /// par `intern(chemin)` (D56).
    /// Exemple : `add_provenance(old, intern("corpus/astro.txt")?)`.
    /// Ce qu'elle fait : appelle `self.memory.add_provenance(compound_node_id, doc_node_id)`.
    pub fn add_provenance(&mut self, compound_node_id: NodeId, doc_node_id: NodeId) {
        todo!()
    }

    /// provenance — À quoi ça sert : les documents d'un composé, par ids (l'affichage par `name` est à l'appelant).
    /// Exemple : `provenance(old)` rend les huit ids.
    /// Ce qu'elle fait : rend `self.memory.provenance(compound_node_id)`.
    pub fn provenance(&self, compound_node_id: NodeId) -> &[NodeId] {
        todo!()
    }
}
```

**Vert quand :** `t4_11` (*pluto is_a planet* ×50 000 au jour 1000 ; le **nié** ×200 au
jour 9000 — deux composés ; `weight_recent` au jour 9100, demi-vie 365 : le nié gagne ;
`seen(old) == Some((1000, 1000))`), `t4_12` (20 documents → 8).

---

## Pas 5 — `memory/columns.rs` + `lib.rs` : la surface, par langue (D25)

**La surface, c'est quoi.** La phrase d'origine d'un composé, telle qu'elle a été lue, dans une langue : « Rust is fast » pour
`be{agent: rust, attribut: fast}`. La première lue est gardée ; les suivantes sont ignorées (la provenance garde les autres documents).

**Dans `memory/mod.rs`** : le champ `surface: FxHashMap<(NodeId, u16), Box<str>>`, et `surface: FxHashMap::default(),` dans
`with_nodes`.

```rust
// dans impl Memory
/// set_surface — À quoi ça sert : garder le texte d'origine d'un composé, par langue.
/// Exemple : `set_surface(e, 1, "Rust is fast")` puis `set_surface(e, 1, "Rust is quick")` : `surface(e, 1)` rend « Rust is fast ».
/// Ce qu'elle fait : insère `Box::from(text)` sous la clé (composé, langue) seulement si elle est absente
/// (`entry(…).or_insert_with(…)`) : la première surface gagne.
pub fn set_surface(&mut self, compound_node_id: NodeId, lang_id: u16, text: &str) {
    todo!()
}

// dans impl Memory
/// surface — À quoi ça sert : relire le texte d'origine.
/// Exemple : `surface(e, 1)` rend « Rust is fast » ; `surface(e, 2)` rend rien.
/// Ce qu'elle fait : rend le texte de la clé (composé, langue), en `&str` (`map(|text| &**text)`), ou rien.
pub fn surface(&self, compound_node_id: NodeId, lang_id: u16) -> Option<&str> {
    todo!()
}
```

Côté façade, la langue est donnée par son nom ; `Symbols::lang_id_or_create` et `lang_id` existent depuis l'étape 2.

```rust
impl Takalaya {
    /// set_surface — À quoi ça sert : Cortex range la phrase d'origine, dans la langue qu'il nomme.
    /// Exemple : `set_surface(e, "rust", "Rust is fast")` crée la langue « rust » si elle manque.
    /// Ce qu'elle fait : `let lang_id = self.symbols.lang_id_or_create(lang_name);` puis
    /// `self.memory.set_surface(compound_node_id, lang_id, text)`.
    pub fn set_surface(&mut self, compound_node_id: NodeId, lang_name: &str, text: &str) {
        todo!()
    }

    /// surface — À quoi ça sert : la phrase d'origine, dans la langue nommée.
    /// Exemple : `surface(e, "rust")` rend « Rust is fast » ; `surface(e, "python")` rend rien (langue inconnue : rien n'est créé).
    /// Ce qu'elle fait : rend `self.memory.surface(compound_node_id, self.symbols.lang_id(lang_name)?)`.
    pub fn surface(&self, compound_node_id: NodeId, lang_name: &str) -> Option<&str> {
        todo!()
    }
}
```

**Vert quand :** `t4_13` (`set_surface(e, "rust", …)` deux fois → la première ; `surface(e,
"python") == None` ; survit à `save`/`load`), et **`t4_14`** (D55 : dans `être{agent: temps, attribut: beau}`, le mot « temps » n'est pas le
rôle `TEMPS` ; dans `partir{agent: il, temps: passé}`, « passé » vient du vocabulaire — `tense` le lit, `id("passé")` rend rien ; `find` et `matching`
appliquent la même règle en lecture ; `("polarité", "nn")` est refusé). **L'étape 4 est finie.**

---

## Fin d'étape

- [x] `scope` 14/14 · étapes 1–3 vertes · `cargo clippy` 0 — le 25 octobre 2026
- [x] `SPECS-A-CADRER.md` : ex-D27 tranché (quantification = partie), D28/D29 « par composé »,
      D23 « moyenne = lecture », D25 « par langue » — amendements datés du 25 octobre 2026 sous D23 et D25
- [x] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

| Étape | Ce qu'elle lit d'ici |
|---|---|
| **5** | `numeric`/`part(VALEUR)` pour `compare` ; `matching(…, forbidden = [(polarité, non)])` ; les composés `compare{…}` |
| **7** | `traits` et `surface` déjà par langue |
| **8** | `seen`/`provenance` copiés par la consolidation ; les composés niés pour `exceptions` |

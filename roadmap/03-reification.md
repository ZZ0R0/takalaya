# ÉTAPE 3 — La réification : une partie est un composé

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`cours/reference/`,
> `code/tests/reification.rs` 7/7). Rien à stocker : trois lecteurs, et un test qui prouve
> qu'un cycle ne peut pas s'écrire.

**Objectif :** une partie d'un composé peut être un composé (« Chrystelle voit que [le chat
court] »). Les propositions enchâssées cessent de s'échapper comme des faits ; la récursion
n'a pas de borne ; les détours sont des parties du groupe. La thèse en miniature : *« la
terre se réchauffe-t-elle ? » → non — le graphe a stocké que des scientifiques le croient,
pas que c'est vrai.*

**Le contrat, c'est les tests** : `code/tests/reification.rs` (T3.1–T3.7), **écrits et
vérifiés**. Les tests des étapes 1 et 2 restent verts, inchangés.

| Commande | Quoi |
|---|---|
| `cargo test --test takalaya` · `--test roles` · `--test compounds` | les étapes 1–2, à chaque pas |
| `cargo test --test reification` | les 7 tests de l'étape |

---

## L'architecture — rien de neuf, une propriété de plus

À l'étape 2, `insert_compound` exige que chaque partie **existe déjà** (I2), et `event_ids`
prend des ids. Un composé est un id ; donc un composé peut être une partie — c'était vrai
dès le pas 6 de l'étape 2. Ce que ça donne :

```
w = warm    { agent: earth, aspect: en_cours }           ← créé d'abord (feuille)
b = believe { agent: scientists, patient: w }            ← w est une PARTIE

in[w]  : STRUCTURE patient b                             ← w apparaît dans b
in[b]  : (rien)                                          ← b n'apparaît nulle part : PREMIER PLAN
out[w] : PROFIL patient believe 1                        ← w a un PROFIL : il est patient de believe (projection)
out[warm] : PROFIL patient believe 1                     ← et sa tête aussi (chaîne des têtes)
```

- **Le premier plan se lit dans la tranche STRUCTURE entrante** : vide = contenu par personne.
- **Un cycle est impossible par construction** : pour que `a` contienne `b`, `b` doit
  exister avant ; pour que `b` contienne `a`, `a` doit exister avant `b`. Et un composé ne
  se modifie jamais (I1) — il n'existe pas de `add_part`. `MemoryError::Cycle` (ex-D35)
  **n'existe pas**.
- **PIÈGE vérifié** : `event_ids` exige des ids **existants** — et `0` n'est jamais un nœud
  (la case 0 du `Vec<Node>` est un trou : `get(0)` rend `None`, D52.1). Un `unwrap_or(0)`
  dans un test crée un composé fantôme si `get(0)` ne garde pas cette règle.

---

## Pas 1 — `memory/compound.rs` : `depth`, `detours`, `has_part`, `part`

```rust
/// 0 = premier plan ; sinon 1 + le minimum sur les contenants. Termine : un contenant a un id plus grand.
pub fn depth(&self, compound_node_id: NodeId) -> Option<usize> {
    if !self.is_compound(compound_node_id) { return None; }
    let container_node_ids: Vec<NodeId> = self.r#in(compound_node_id)?.family(STRUCTURE).map(|(key, _)| key.node).collect();
    if container_node_ids.is_empty() { return Some(0); }
    container_node_ids.iter().filter_map(|&container_node_id| self.depth(container_node_id)).min().map(|depth| depth + 1)
}
pub fn detours(&self, compound_node_id: NodeId, qualifier_role_node_ids: &[NodeId]) -> Vec<(NodeId, NodeId)>   // les parties dont le rôle est dans l'ensemble
pub fn has_part(&self, compound_node_id: NodeId, role_node_id: NodeId, part_node_id: NodeId) -> bool   // out.get(Key::new(STRUCTURE, role, part))
pub fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId>   // la première partie d'un rôle
```

**Ce que chaque fonction réalise.** L'exemple : `g = mouse{attribut: blue}` (id 70), `e = eat{agent: cat, patient: g}` (id 71).

- **`depth`** — *sert à* : « à quelle profondeur ce composé est-il enchâssé ? » — 0 = un fait de premier plan ; 1 = une partie d'un fait ; etc. C'est ce qui
  distingue « la terre se réchauffe » (profondeur 0) de « des scientifiques croient que [la terre se réchauffe] » (la proposition intérieure : profondeur 1).
  *Exemple* : `depth(71) == Some(0)`, `depth(70) == Some(1)`, `depth(cat) == None` (pas un composé). Le corps ci-dessus : les contenants sont la tranche STRUCTURE **entrante** ;
  `1 + le minimum` sur eux ; termine parce qu'un contenant a toujours un id plus grand que ses parties.
- **`detours`** — *sert à* : séparer, dans les parties, les **qualificatifs** (attribut, quantité, valeur, comparateur, contexte) des **participants**.
  *Exemple* : `detours(70, &QUALIFIERS) == [(attribut, blue)]` ; `detours(71, &QUALIFIERS) == []`.
  *Étapes* : `self.parts(compound_node_id).into_iter().filter(|(role_node_id, _)| qualifier_role_node_ids.contains(role_node_id)).collect()`.
- **`has_part`** — *sert à* : « ce composé contient-il exactement cette (rôle, partie) ? » — `is_negated` (étape 4) = `has_part(e, POLARITE, NON)`.
  *Exemple* : `has_part(70, attribut, blue) == true` ; `has_part(70, attribut, red) == false`.
  *Étapes* : `self.out(compound_node_id).map(|adjacency| adjacency.get(Key::new(STRUCTURE, role_node_id, part_node_id)).is_some()).unwrap_or(false)`.
- **`part`** — *sert à* : « la partie à ce rôle ? » — `modality(e)` = `part(e, MODALITE)`, la valeur d'une quantité = `part(q, VALEUR)`. La première s'il y en a plusieurs.
  *Exemple* : `part(71, agent) == Some(cat)` ; `part(71, lieu) == None`.
  *Étapes* : `self.out(compound_node_id)?.slice(Key::famrole(STRUCTURE, role_node_id)).next().map(|(key, _)| key.node)`.

`is_top_level` existe depuis l'étape 2 (`in[compound_node_id].family(STRUCTURE)` vide).

**Vert quand :** `cargo test --lib` → 15 (14 + le mini-test ci-dessous, dans `memory/tests.rs`) :

```rust
    #[test]
    fn nesting_is_read_from_in_structure() {
        let mut m = base(41);                                 // 31=warm 32=earth 33=believe 34=scientists 36=agent 37=patient (des nœuds touchés)
        m.insert_compound(40, Skeleton::canonical(31, &[(36, 32)]), 1).unwrap();          // warm{agent: earth}
        m.insert_compound(41, Skeleton::canonical(33, &[(36, 34), (37, 40)]), 1).unwrap(); // believe{…, patient: warm{…}}
        assert!(!m.is_top_level(40) && m.is_top_level(41));
        assert_eq!((m.depth(40), m.depth(41), m.depth(32)), (Some(1), Some(0), None));
    }
```

---

## Pas 2 — `lib.rs` : `top_level`, `depth`, `detours`, et la question qui teste l'absence

- `top_level(&self, verb_symbol: &str) -> Vec<NodeId>` : `verb_node_id = self.symbols.id(verb_symbol)` sinon vide ;
  `results = self.memory.occurrences(verb_node_id, KIND)` filtré par `self.memory.is_top_level(compound_node_id)` ;
  `results.sort_by_key(|&compound_node_id| std::cmp::Reverse(self.memory.compound_count(compound_node_id).unwrap_or(0)))`.
- `depth(&self, compound_node_id: NodeId) -> Option<usize>` → `self.memory.depth(compound_node_id)` ;
  `detours(&self, compound_node_id: NodeId) -> Vec<(&str, String)>` → `self.memory.detours(compound_node_id, &QUALIFIERS)` traduit en
  `(self.role_name(role_node_id), self.render(part_node_id))`, avec la constante de `lib.rs`
  **`pub const QUALIFIERS: [NodeId; 5] = [ATTRIBUT, QUANT, VALEUR, CMP, CONTEXTE]`** (des réservés : `attribut`
  est le rôle 20 depuis l'étape 2).
- La question « la terre se réchauffe-t-elle ? » n'est pas une fonction de plus :
  `matching(Some("warm"), &[("agent","earth")], &[], &[])` **filtré** par `is_top_level`.
  Écris-la dans le test, pas dans la façade — la politique est à Cortex.

**Vert quand :** `cargo test --test reification t3_01 t3_02 t3_03` — T3.1 (`w` enchâssé,
`b` premier plan, les deux déduits `événement`), T3.2 (`participants(b)` rend
`(patient, warm{agent: earth})` ; `render(b)` = `believe{agent: scientists, patient:
warm{agent: earth}}`), **T3.3** (la question → vide ; `top_level("warm")` vide ;
**relire la même phrase enchâssée ne la met pas au premier plan** — c'est le compte qui
monte, pas le plan).

---

## Pas 3 — Trois niveaux, et la preuve qu'un cycle ne s'écrit pas

*« I think that she knows that he lied »* : `lie{agent: he}` d'abord, puis
`know{agent: she, patient: lie}`, puis `think{agent: i, patient: know}`.

**T3.5 ne teste pas un `Err` mais une impossibilité** : `event_ids("b", [(patient,
id_non_alloué)])` → `Err(Memory(NENode))`, **et `allocated()` n'a pas bougé** (la façade
vérifie les parties **avant** `ids.next()`, étape 2 pas 7) ; puis le composé valide prend
exactement le premier id libre. Il n'existe aucune fonction pour ajouter une partie après
coup : `depth` ne boucle jamais.

**Vert quand :** `t3_04` (`depth(lie) == Some(2)`, `know == Some(1)`, `think == Some(0)`,
`depth(i) == None`), `t3_05`.

---

## Pas 4 — Les détours sont des parties du groupe

*« The cat eats the blue mouse »* → `eat{agent: cat, patient: mouse{attribut: blue}}`.
Le détour est une partie du **groupe** — **⚠️ pas** une arête de la classe `mouse`
(sinon la phrase apprend « les souris sont bleues » et perd *quelle* souris). La classe
reçoit la projection : `mouse →patient→ eat +1`.

La **relative** (D4) : *« the cat that sleeps »* = `cat{attribut: sleep{agent: cat}}` — un
groupe dont une partie est un événement dont une partie est la **classe** `cat` : aucun
cycle (la classe n'est pas le groupe). `matching(Some("eat"), [("agent","cat")])` trouve
l'événement dont l'agent est ce groupe — via `occurrences(cat, KIND)` (les groupes de
tête `cat`), déjà dans `matching` depuis l'étape 2.

**Vert quand :** `t3_06` (`detours(g) == [("attribut", "blue")]` ; `participants(eat)`
contient `mouse{attribut: blue}`, pas `blue` ; `weight_role("mouse","patient","eat") ==
Some(1)` ; `weight_role("blue","patient","eat") == None` ; **`weight_role("mouse",
"attribut","blue") == None`** — la classe n'apprend pas l'attribut), `t3_07` (la relative ;
`depth(sleep) == Some(2)` : sleep ⊂ groupe ⊂ eat). **L'étape 3 est finie.**

---

## Fin d'étape

- [ ] `reification` 7/7 · étapes 1–2 vertes · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : ex-D35 (cycles) rayé — impossible par construction ; ex-D36 rayé
- [ ] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

Tout ce que l'étape 4 ajoute est **une partie de plus** (`polarité: non`) ou **une colonne
de plus** (`numbers`). Tout ce que l'étape 5 lit (`is_top_level`, `depth`, `matching`,
`part`, `has_part`) existe. Le vocabulaire : *enchâssé* = a au moins une occurrence comme
partie ; *premier plan* = n'en a aucune ; *détour* = une partie dont le rôle est un
qualificatif.

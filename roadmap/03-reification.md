# ÉTAPE 3 — La réification : une partie est un composé

> **Lecture des « Vert quand » (D56).** Les tests citent les aides `*_s` de `code/tests/common/` (`assoc_s`, `accumulate_s`, `event_s`, `weight_s`…), un fichier par étape :
> elles jouent Cortex — résolvent les chaînes (`intern`, `role`, `vocabulary_id`), puis appellent l'API par ids. takalaya n'a pas d'API par chaînes.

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

À l'étape 2, `insert_compound` exige que chaque partie **existe déjà** (I2), et `event`
prend des ids (D56). Un composé est un id ; donc un composé peut être une partie — c'était vrai
dès le pas 6 de l'étape 2. Ce que ça donne :

```
w = warm    { agent: earth, aspect: en_cours }           ← créé d'abord (feuille)
b = believe { agent: scientists, patient: w }            ← w est une PARTIE

in[w]  : structure patient b                             ← w apparaît dans b
in[b]  : (rien)                                          ← b n'apparaît nulle part : PREMIER PLAN
out[w] : stats patient believe 1                         ← w a un profil : il est patient de believe (projection)
out[warm] : stats patient believe 1                      ← et sa tête aussi (chaîne des têtes)
```

(`structure` et `stats` nomment la fonction de la famille ; son numéro est celui que la base a reçu à sa création, D58.)

- **Le premier plan se lit dans la tranche `structure` entrante** : vide = contenu par personne.
- **Un cycle est impossible par construction** : pour que `a` contienne `b`, `b` doit
  exister avant ; pour que `b` contienne `a`, `a` doit exister avant `b`. Et un composé ne
  se modifie jamais (I1) — il n'existe pas de `add_part`. `MemoryError::Cycle` (ex-D35)
  **n'existe pas**.
- **PIÈGE vérifié** : `event` exige des ids **existants** — et `0` n'est jamais un nœud
  (la case 0 du `Vec<Node>` est un trou : `get(0)` rend `None`, D52.1). Un `unwrap_or(0)`
  dans un test crée un composé fantôme si `get(0)` ne garde pas cette règle.

---

## Pas 1 — `memory/compound.rs` : `depth`, `detours`, `has_part`, `part`

Quatre lectures de `Memory`, à ajouter dans l'`impl Memory` de `compound.rs`. **Ce que chaque fonction réalise.** L'exemple : `g = mouse{attribut: blue}` (id 70), `e = eat{agent: cat, patient: g}` (id 71).

```rust
// dans impl Memory
/// À quoi ça sert : « à quelle profondeur ce composé est-il enchâssé ? » 0 : un fait de premier plan ; 1 : une partie
/// d'un fait ; et ainsi de suite. C'est ce qui distingue « la terre se réchauffe » (profondeur 0) de « des
/// scientifiques croient que [la terre se réchauffe] » (la proposition intérieure : profondeur 1).
///
/// Exemple : 71 donne 0 ; 70 donne 1 ; cat donne rien, ce n'est pas un composé.
///
/// Ce qu'elle fait :
///   1. si le nœud n'est pas un composé (`is_compound`), rend rien ;
///   2. les contenants : les nœuds de la plage `family(self.layout.families.structure)` de sa table entrante (`r#in`),
///      c'est-à-dire les composés dont ce nœud est une partie, copiés dans un `Vec` ;
///   3. s'il n'y en a aucun, rend `Some(0)` : premier plan ;
///   4. sinon, rend 1 plus la plus petite profondeur parmi les contenants, par un appel récursif sur chacun (`filter_map`,
///      `min`). La récursion termine toujours : un contenant a été créé après ses parties, donc il a un id plus grand.
pub fn depth(&self, compound_node_id: NodeId) -> Option<usize> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : séparer, parmi les parties, les qualificatifs (attribut, quantité, valeur, comparateur, contexte)
/// des participants.
///
/// Exemple : (70, les qualificatifs) donne (attribut, blue) ; (71, les qualificatifs) donne une liste vide.
///
/// Ce qu'elle fait : prend `parts` et ne garde que les paires dont le rôle est dans la liste des rôles qualificatifs
/// donnée.
pub fn detours(&self, compound_node_id: NodeId, qualifier_role_node_ids: &[NodeId]) -> Vec<(NodeId, NodeId)> {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « ce composé contient-il exactement cette paire (rôle, partie) ? » `is_negated` (étape 4) est
/// `has_part` avec (polarité, non).
///
/// Exemple : (70, attribut, blue) donne vrai ; (70, attribut, red) donne faux.
///
/// Ce qu'elle fait : prend la table sortante ; vrai si `get` sur la clé (`families.structure`, rôle, partie) rend une arête ; faux
/// si le nœud n'existe pas.
pub fn has_part(&self, compound_node_id: NodeId, role_node_id: NodeId, part_node_id: NodeId) -> bool {
    todo!()
}

// dans impl Memory
/// À quoi ça sert : « la partie à ce rôle ? » : `modality(e)` est `part` avec le rôle modalité, la valeur d'une
/// quantité est `part` avec le rôle valeur. La première s'il y en a plusieurs.
///
/// Exemple : (71, agent) donne cat ; (71, lieu) donne rien.
///
/// Ce qu'elle fait : prend la table sortante ; prend la tranche (`families.structure`, rôle) ; rend le nœud de sa première arête.
/// Idiome : la tranche se désigne par son `famrole`, `Key::famrole(self.layout.families.structure, role_node_id)` (adj.rs, étape 2) —
/// le même calcul que `kind_famrole` (pas 5), avec un autre rôle.
pub fn part(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<NodeId> {
    todo!()
}
```

`is_top_level` existe depuis l'étape 2 (`in[compound_node_id].family(self.layout.families.structure)` vide).

**Vert quand :** `cargo test --lib` → 18 (les 17 de l'étape 2 + le mini-test ci-dessous, dans `memory/tests.rs`) :

```rust
    #[test]
    fn nesting_is_read_from_in_structure() {
        let mut m = base(41);                                 // 31=warm 32=earth 33=believe 34=scientists 36=agent 37=patient (des nœuds touchés)
        m.insert_compound(40, Skeleton::canonical(&TEST_LAYOUT, 31, &[(36, 32)]), 1).unwrap();          // warm{agent: earth}
        m.insert_compound(41, Skeleton::canonical(&TEST_LAYOUT, 33, &[(36, 34), (37, 40)]), 1).unwrap(); // believe{…, patient: warm{…}}
        assert!(!m.is_top_level(40) && m.is_top_level(41));
        assert_eq!((m.depth(40), m.depth(41), m.depth(32)), (Some(1), Some(0), None));
    }
```

---

## Pas 2 — `lib.rs` : `top_level`, `depth`, `detours`, et la question qui teste l'absence

**Une constante d'abord**, au niveau du fichier, sous `RESERVED` : la liste des rôles « qualificatifs ». Leurs parties sont des détours
(une précision sur un participant), pas des participants. Ce sont des réservés : `attribut` est le rôle 20 depuis l'étape 2.

```rust
/// Les rôles « de qualification » : leurs parties sont des détours (étape 3), pas des participants.
pub const QUALIFIERS: [NodeId; 5] = [ATTRIBUT, QUANT, VALEUR, CMP, CONTEXTE];
```

Puis les trois fonctions, dans ton `impl Takalaya`. L'exemple : `w = warm{agent: earth}` est enchâssé dans `b = believe{agent: scientists,
patient: w}` ; `g = mouse{attribut: blue}`.

```rust
impl Takalaya {
    /// top_level — À quoi ça sert : les phrases de premier plan dont ce verbe est la tête, les plus lues d'abord. C'est ce qui
    /// sépare « des scientifiques croient que la terre se réchauffe » (un fait de premier plan) de « la terre se réchauffe »
    /// (une proposition enchâssée, qui n'est pas affirmée).
    /// Exemple : `top_level(believe)` rend `[b]` ; `top_level(warm)` rend `[]` : `w` existe, mais seulement comme partie de `b`.
    /// Relire la phrase enchâssée fait monter le compte de `w`, pas son plan : `top_level(warm)` reste vide (T3.3).
    /// Ce qu'elle fait : 1. prend `self.memory.occurrences(verb_node_id, KIND)` : tous les composés dont ce verbe est la tête ;
    /// 2. ne garde que ceux pour lesquels `self.memory.is_top_level(id)` est vrai ; 3. les trie par compte décroissant
    /// (`sort_by_key` avec `std::cmp::Reverse(self.memory.compound_count(id).unwrap_or(0))`) ; 4. rend la liste.
    pub fn top_level(&self, verb_node_id: NodeId) -> Vec<NodeId> {
        todo!()
    }

    /// depth — À quoi ça sert : la profondeur d'enchâssement d'un composé, pour Cortex (0 : premier plan).
    /// Exemple : `depth(b)` rend `Some(0)` ; `depth(w)` rend `Some(1)` ; `depth(earth)` rend `None` (une notion, pas un composé).
    /// Ce qu'elle fait : rend `self.memory.depth(compound_node_id)`.
    pub fn depth(&self, compound_node_id: NodeId) -> Option<usize> {
        todo!()
    }

    /// detours — À quoi ça sert : les qualificatifs d'un composé (« bleue » dans « la souris bleue »), séparés de ses
    /// participants. Par ids (D56) : l'affichage est à l'appelant, par `render`.
    /// Exemple : `detours(g)` rend `[(ATTRIBUT, blue)]` ; `detours(b)` rend `[]` (agent et patient sont des participants).
    /// Ce qu'elle fait : rend `self.memory.detours(compound_node_id, &QUALIFIERS)`.
    pub fn detours(&self, compound_node_id: NodeId) -> Vec<(NodeId, NodeId)> {
        todo!()
    }
}
```

- La question « la terre se réchauffe-t-elle ? » n'est pas une fonction de plus :
  `matching_s(Some("warm"), &[("agent","earth")], &[], &[])` **filtré** par `is_top_level`.
  Écris-la dans le test, pas dans la façade — la politique est à Cortex.

**Vert quand :** `cargo test --test reification t3_01 t3_02 t3_03` — T3.1 (`w` enchâssé,
`b` premier plan, les deux déduits `événement`), T3.2 (`participants_s(b)` rend
`(patient, warm{agent: earth})` ; `render(b)` = `believe{agent: scientists, patient:
warm{agent: earth}}`), **T3.3** (la question → vide ; `top_level_s("warm")` vide ;
**relire la même phrase enchâssée ne la met pas au premier plan** — c'est le compte qui
monte, pas le plan).

---

## Pas 3 — Trois niveaux, et la preuve qu'un cycle ne s'écrit pas

*« I think that she knows that he lied »* : `lie{agent: he}` d'abord, puis
`know{agent: she, patient: lie}`, puis `think{agent: i, patient: know}`.

**T3.5 ne teste pas un `Err` mais une impossibilité** : `event_ids_s("b", [(patient,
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
cycle (la classe n'est pas le groupe). `matching_s(Some("eat"), [("agent","cat")])` trouve
l'événement dont l'agent est ce groupe — via `occurrences(cat, KIND)` (les groupes de
tête `cat`), déjà dans `matching` depuis l'étape 2.

**Vert quand :** `t3_06` (`detours_s(g) == [("attribut", "blue")]` ; `participants_s(eat)`
contient `mouse{attribut: blue}`, pas `blue` ; `weight_s("mouse","patient","eat") ==
Some(1)` ; `weight_s("blue","patient","eat") == None` ; **`weight_s("mouse",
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

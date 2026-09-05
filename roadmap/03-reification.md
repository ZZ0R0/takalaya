# ÉTAPE 3 — La réification : une partie est un composé

> **Réécrite le 4 septembre 2026** contre `../REALISATION-FINALE.md` (D42, D43, D47).
> L'étape la plus courte de la roadmap : rien à stocker, deux lecteurs à écrire, et un
> test qui prouve qu'un cycle **ne peut pas** s'écrire.

**Objectif :** une partie d'un composé peut être un composé (« Chrystelle voit que [le
chat court] »). Les propositions enchâssées cessent de s'échapper comme des faits ; la
récursion n'a pas de borne ; les détours sont des parties du groupe. La thèse en
miniature : *« la terre se réchauffe-t-elle ? » → non — le graphe a stocké que des
scientifiques le croient, pas que c'est vrai.*

**Le contrat, c'est les tests** : `code/tests/reification.rs` (T3.1–T3.7), écrits par
l'assistant au démarrage de l'étape. Les tests des étapes 1 et 2 restent verts, inchangés.

| Commande | Quoi |
|---|---|
| `cargo test --test takalaya` · `--test roles` · `--test compounds` | les étapes 1–2, à chaque pas |
| `cargo test --test reification` | les 7 tests de l'étape |

---

## L'architecture — rien de neuf, une propriété de plus

À l'étape 2, `insert_compound` exige que chaque partie **existe déjà** (invariant I2).
Un composé est un id ; donc un composé peut être une partie — c'était vrai dès le pas 5
de l'étape 2, sans qu'on l'ait utilisé. Ce que ça donne :

```
w = warm    { agent: earth, aspect: en_cours }           ← créé d'abord (feuille)
b = believe { agent: scientists, patient: w }            ← w est une PARTIE

nodes[w].occurrences = { patient: Open{b} }              ← w apparaît dans b
nodes[b].occurrences = {}                                 ← b n'apparaît nulle part : PREMIER PLAN
nodes[earth].outbound = { agent: { warm → 1 } }           ← la projection (D44), comme avant
nodes[w].outbound     = { patient: { believe → 1 } }      ← w a un PROFIL : il est patient de believe
nodes[warm].outbound  = { patient: { believe → 1 } }      ← et sa tête aussi (chaîne des têtes)
```

Deux conséquences :

- **Le premier plan se lit dans `occurrences`** : un composé de premier plan n'est la
  partie de personne (hors `kind`, qui dit seulement « je suis un `believe` »).
- **Un cycle est impossible par construction** : pour que `a` contienne `b`, `b` doit
  avoir un id **avant** l'appel ; pour que `b` contienne `a`, `a` doit exister avant
  `b`. Les deux ne peuvent pas être vrais. Et un composé ne se modifie jamais (I1) — il
  n'existe pas de `add_part`. `MemoryError::Cycle` (ex-D35) **n'existe pas** : le type
  fait le travail.

---

## Pas 1 — `memory.rs` : `is_top_level` et `depth`

```rust
pub fn is_top_level(&self, id: NodeId) -> bool {
    match self.nodes.get(&id) {
        Some(n) if n.head.is_some() => n.r#in.family(STRUCTURE).next().is_none(),
        _ => false,
    }
}
```

(Un composé peut être **tête** d'un autre ? Non — la tête est une notion ; `KIND` dans
`occurrences` d'un composé n'arrive donc jamais, mais l'exclure coûte un test et rend la
règle lisible.)

`depth(&self, id) -> Option<usize>` : `None` si ce n'est pas un composé ; `Some(0)` si
premier plan ; sinon `1 + min` des `depth` de ses contenants — les composés de
`in[p].slice(STRUCTURE ‖ r)` pour tout `r ≠ KIND`. Récursif, **et ça termine** : un contenant a été
créé après lui, donc un id **strictement plus grand** (I2 + `IdSpace` croissant) — pas
de cycle possible ; pas de `HashSet` de visités nécessaire. Un événement cité par deux
phrases prend la profondeur la plus courte.

**Piège :** ne pas confondre « n'a pas de profil » et « premier plan ». Un composé de
premier plan **a** un profil vide, mais c'est `occurrences` qui décide, pas `outbound`.

**Vert quand :**

```rust
    #[test]
    fn nesting_is_read_from_occurrences() {
        let mut m = Memory::new();                              // 0=warm 1=earth 2=believe 3=scientists
        for i in 0..4 { m.touch(i); }
        m.insert_compound(10, Skeleton::canonical(0, vec![(18, 1)]), 1).unwrap();          // warm{agent: earth}
        m.insert_compound(11, Skeleton::canonical(2, vec![(18, 3), (19, 10)]), 1).unwrap(); // believe{…, patient: warm{…}}
        assert!(!m.is_top_level(10));
        assert!(m.is_top_level(11));
        assert_eq!(m.depth(10), Some(1));
        assert_eq!(m.depth(11), Some(0));
        assert_eq!(m.depth(1), None);                            // earth n'est pas un composé
    }
```

---

## Pas 2 — `lib.rs` : `top_level`, et la question qui teste l'absence

- `top_level(&self, verb: &str) -> Vec<NodeId>` : `in[x].slice(STRUCTURE ‖ kind)` de la notion du
  verbe, filtré par `is_top_level`, trié par `count` décroissant.
- La question « la terre se réchauffe-t-elle ? » n'est pas une fonction de plus : c'est
  `matching(Some("warm"), &[("agent","earth")], &[])` **intersecté** avec `top_level("warm")`.
  Écris-la dans le test, pas dans la façade — la politique est à Cortex (étape 5).

**Vert quand :** `cargo test --test reification t3_01 t3_02 t3_03` — T3.1 (`w` enchâssé,
`b` premier plan), T3.2 (`participants(b)` rend `(patient, warm{agent: earth})` rendu ;
en suivant `w` on lit `(agent, earth)`), **T3.3** (la question → vide — *teste
explicitement l'absence*).

---

## Pas 3 — `lib.rs` : trois niveaux, et la preuve qu'un cycle ne s'écrit pas

*« I think that she knows that he lied »* : `lie{agent: he}` d'abord, puis
`know{agent: she, patient: lie}`, puis `think{agent: i, patient: know}`.

**T3.5, le test qui ne teste pas un `Err` mais une impossibilité** : il montre que pour
faire `a` contenant `b` contenant `a`, il faudrait passer à `compound_ids` un id **non
alloué** — ce que `insert_compound` refuse (`Err(Memory(NENode))`), sans rien avoir
écrit — ou modifier un composé après coup, ce qu'aucune fonction ne permet. Le test
appelle `compound_ids` avec `ids.allocated() + 1` comme partie et vérifie `NENode` et
`skeletons.len()` inchangé.

**Vert quand :** `t3_04` (`depth(lie) == 2`, `know == 1`, `think == 0` ; seul `think`
est premier plan), `t3_05`.

---

## Pas 4 — Les détours sont des parties du groupe

*« The cat eats the blue mouse »* → `eat{agent: cat, patient: mouse{attribut: blue}}`.
Le détour `attribut: blue` est une partie du **groupe**, pas une arête de la classe
`mouse` (⚠️ corrige l'ancienne B3.3 — sinon la phrase apprend « les souris sont bleues »
et perd *quelle* souris). La classe reçoit la projection, comme d'habitude :
`mouse →patient→ eat +1`.

- `Memory::detours(&self, id, qualifier_roles: &FxHashSet<NodeId>) -> Vec<(NodeId, NodeId)>` :
  les clés de `out[id].family(STRUCTURE)` dont le rôle est dans l'ensemble ;
- `Takalaya` construit l'ensemble des rôles « de qualification » à `new()` (`attribut`,
  `quant`, `nombre`, `cmp`, `contexte`) et expose `detours(&self, id) -> Vec<(&str, String)>` ;
- la **relative** (D4) : *« the cat that sleeps »* = `cat{attribut: sleep{agent: cat}}` —
  un groupe dont une partie est un événement dont une partie est la **classe** `cat`.
  Aucun cycle : la classe `cat` (une notion) n'est pas le groupe `cat{…}` (un composé).

**Vert quand :** `t3_06` (`detours(g) == [(attribut, blue)]` ; `participants(eat)`
contient `g`, pas `blue` ; `weight_role("mouse","patient","eat") == Some(1)` ;
`weight_role("blue","patient","eat") == None`), `t3_07` (la relative : `matching` via la
tête `cat` trouve le groupe ; deux niveaux de descente dans `matching`, D47 — c'est le
seul changement de code de `matching` à cette étape : la boucle « groupes de la tête »
descend une fois de plus). **L'étape 3 est finie.**

---

## Fin d'étape

- [ ] `reification` 7/7 · étapes 1–2 vertes · `cargo clippy`
- [ ] `SPECS-A-CADRER.md` : ex-D35 (cycles) rayé — impossible par construction ; ex-D36
      (`HashSet` d'événements) rayé — `is_compound = head.is_some()`
- [ ] **commit + push, deux dépôts.**

---

## Ce que la découpe prépare

Tout ce que l'étape 4 ajoute est **une partie de plus** (`polarité: non`) ou **une
colonne de plus** (`numeric`). Tout ce que l'étape 5 lit (`is_top_level`, `depth`,
`matching`) existe déjà. Le vocabulaire : *enchâssé* = a au moins une occurrence comme
partie ; *premier plan* = n'en a aucune ; *détour* = une partie d'un groupe dont le
rôle est un rôle de qualification.

# ÉTAPE 4 — La portée (des parties), les nombres, la surface, le temps, la source

> **Vérifiée sur l'implémentation de référence le 5 septembre 2026** (`code/tests/scope.rs`
> 13/13). Les colonnes `negated`/`tense`/… de l'ancienne version sont remplacées par des
> **parties** (D45) ; les notions de portée et les comparateurs sont **réservés depuis
> l'étape 2** (ids 36..=52) : cette étape n'ajoute aucun réservé.

**Objectif :** le graphe cesse d'apprendre **le contraire** de ce qu'il lit. La thèse en
miniature : *« No dog can fly » est stocké, et « les chiens volent-ils ? » répond non.*
Puis les nombres (« plus d'une heure », « 20 kg »), les traits de surface, le texte
d'origine, la date et la provenance.

**Le contrat, c'est les tests** : `code/tests/scope.rs` (T4.1–T4.13). Étapes 1–3 vertes.

| Commande | Quoi |
|---|---|
| `cargo test --test scope` | les 13 tests de l'étape |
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
g = 60 : STRUCTURE kind dog 1 · STRUCTURE quant aucun 1
e = 61 : STRUCTURE kind fly 1 · STRUCTURE agent 60 1 · STRUCTURE modalité possible 1 · STRUCTURE polarité non 1
in[non] : STRUCTURE polarité 61                       ← « tous les événements niés » = une tranche
out[dog] : PROFIL agent fly 1                          ← la projection passe par le groupe
```

Et *« plus d'une heure »* — `q = heure{valeur: 1, cmp: >}` : `numbers[id("1")] = 1.0` ;
`heure{1}`, `heure{1, >}` et `heure{2}` sont trois ids.

---

## Pas 1 — `lib.rs` : les lecteurs de portée

Rien dans `Memory` (elle a `has_part` et `part` depuis l'étape 3). Dans la façade :

```rust
pub fn is_negated(&self, id) -> bool           { self.memory.has_part(id, POLARITE, NON) }
pub fn modality(&self, id) -> Option<&str>     { self.symbols.name(self.memory.part(id, MODALITE)?) }
pub fn tense(&self, id) / aspect(&self, id)    // idem, TEMPS / ASPECT
pub fn quantifier(&self, group) -> Option<&str> // QUANT
```

**Vert quand :** `cargo test --test scope t4_01 t4_02 t4_03 t4_04 t4_05` — T4.1 (*No dog can
fly* : `is_negated`, `modality == Some("possible")`, `quantifier(g) == Some("aucun")`,
`tense == None` ; `matching(Some("fly"), [("agent","dog")], forbidden = [("polarité","non")])`
→ **vide** — et **sans** l'interdit, la subsomption le trouverait : c'est pour ça que
`forbidden` existe) ; T4.2 ; T4.3 (*All* ≠ *Some* : deux groupes, deux événements ; la classe
`cat` reçoit les deux projections) ; T4.4 (`tense == Some("passé")` ; le neutre n'a que 2
parties) ; T4.5 (persistance : rien à faire).

---

## Pas 2 — `memory.rs` + `lib.rs` : les nombres et les quantités

- `Memory` : `numbers: FxHashMap<NodeId, f64>` ; `set_numeric`, `numeric`.
- `TakalayaError::NotANumber(String)` (une erreur de **traduction** : la façade, D33).
- `number(&mut self, text) -> Result<NodeId>` : `text.trim().parse::<f64>()` sinon
  `NotANumber` ; interner ; si `numeric` est absent : `set_numeric` + `declare(id, NOMBRE)`.
- `quantity(&mut self, unit, value, cmp: Option<&str>) -> Result<NodeId>` : la tête `unit`
  déclarée `UNITE` ; `number(value)` ; `compound_ids(u, [(VALEUR, n), (CMP, c)?], 1)`.
- `accumulate_quantity(s, role, q: NodeId, count)` : un lien de profil **vers le composé-quantité**.
- `quantities_of(s, role) -> Vec<(f64, &str, Option<&str>, Count)>` : les cibles de
  `links(s, role)` qui ont une tête et une partie `VALEUR` numérique.
- `mean_quantity(s, role) -> Option<(f64, &str)>` : la moyenne pondérée par les comptes,
  sur la première unité rencontrée (D23 : une **lecture**).
- Les comparatifs (C7) : un composé `compare{supérieur: dog, inférieur: cat, axe: speed}` —
  rôles réservés `supérieur` (53), `inférieur` (54), `axe` (55). Rien de neuf.

**Vert quand :** `t4_06` (`quantity("kg","20",None)` deux fois → même id ;
`numeric("20") == Some(20.0)` ; `is("20","nombre")`, `is("kg","unité")`, `is_id(q,
"quantité")` — déduite ; `number("abc")` → `Err(NotANumber)` ; `render(q) == "kg{valeur:
20}"`), `t4_07` (trois ids ; `render(a) == "heure{valeur: 1, cmp: >}"`), `t4_08` (`kg{20}`
×3 et `kg{25}` ×1 → `mean_quantity == (21.25, "kg")` ; `height` → `None`), `t4_09`
(`to_text` montre `  --weight--> kg{valeur: 20} 1` ; `numbers` survit à `save`/`load`).

---

## Pas 3 — `memory.rs` : les traits de surface, par langue (D4)

`traits: FxHashMap<(NodeId, u16, u8), FxHashMap<u8, Count>>` ; `add_trait(id, lang, t,
category)` (+1) ; `traits(id, lang, t) -> Option<&FxHashMap<u8, Count>>`. La langue est `0`
ici ; l'étape 7 en ajoute sans toucher à la clé.

**Vert quand :** `t4_10` (10× pluriel, 3× singulier → `{1: 10, 0: 3}` ; un composé neutre → `None`).

---

## Pas 4 — `memory.rs` : le timecode et la provenance, par composé (D28, D29)

`seen: FxHashMap<NodeId, (u32, u32)>` ; `mark_seen(id, day)` (min/max) ; `seen(id)`.
`provenance: FxHashMap<NodeId, Vec<u32>>` bornée à 8 ; **un document est une notion**
(son chemin est son étiquette) : `add_provenance(id, "doc.txt")` interne et pousse ;
`provenance(id) -> Vec<&str>`. `weight_recent(id, now, half_life) -> Option<f32>` =
`count × 2^(−(now − dernier)/demi-vie)`. **Jamais d'horloge** dans le stockage.

**Vert quand :** `t4_11` (*pluto is_a planet* ×50 000 au jour 1000 ; le **nié** ×200 au
jour 9000 — deux composés ; `weight_recent` au jour 9100, demi-vie 365 : le nié gagne ;
`seen(old) == Some((1000, 1000))`), `t4_12` (20 documents → 8).

---

## Pas 5 — `memory.rs` + `symbols.rs` : la surface, par langue (D25)

`surface: FxHashMap<(NodeId, u16), Box<str>>` ; `set_surface(id, lang, text)` ne remplace
**pas** (la première gagne) ; `surface(id, lang)`. Côté façade, la langue est une chaîne :
`Symbols::lang_id_or_create(name)` / `lang_id(name)` (`"rust"`, `"python"` sont des langues).

**Vert quand :** `t4_13` (`set_surface(e, "rust", …)` deux fois → la première ; `surface(e,
"python") == None` ; survit à `save`/`load`). **L'étape 4 est finie.**

---

## Fin d'étape

- [ ] `scope` 13/13 · étapes 1–3 vertes · `cargo clippy`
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

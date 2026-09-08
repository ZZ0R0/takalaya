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
pub fn is_negated(&self, compound_node_id: NodeId) -> bool          { self.memory.has_part(compound_node_id, POLARITE, NON) }
pub fn modality(&self, compound_node_id: NodeId) -> Option<&str>    { self.symbols.name(self.memory.part(compound_node_id, MODALITE)?) }
pub fn tense(&self, compound_node_id: NodeId) -> Option<&str>       // TEMPS
pub fn aspect(&self, compound_node_id: NodeId) -> Option<&str>      // ASPECT
pub fn quantifier(&self, group_node_id: NodeId) -> Option<&str>     // QUANT
```

**Ce que chaque fonction réalise.** Rien n'est stocké : la portée **se lit** dans les parties. L'exemple : `e = fly{agent: dog{quant: aucun}, modalité: possible, polarité: non}`
(« No dog can fly »), `g` = son groupe `dog{quant: aucun}`.

- **`is_negated`** — *sert à* : « cette phrase dit-elle le contraire ? » — `fill` (étape 5) exclut les niés de la lecture et les compte comme « non ».
  *Exemple* : `is_negated(e) == true` ; sur un `fly{agent: bird}` → `false`. *Étapes* : `self.memory.has_part(compound_node_id, POLARITE, NON)`.
- **`part_name(&self, compound_node_id: NodeId, role_node_id: NodeId) -> Option<&str>`** (privée) — *sert à* : la partie d'un rôle, rendue par son nom.
  *Étapes* : `self.symbols.name(self.memory.part(compound_node_id, role_node_id)?)`.
- **`modality`** — *sert à* : « possible / obligatoire / souhaitable, ou rien ». *Exemple* : `modality(e) == Some("possible")`. *Étapes* : `part_name(compound_node_id, MODALITE)`.
- **`tense`** — *Exemple* : `tense(e) == None` (le présent est l'absence). *Étapes* : `part_name(compound_node_id, TEMPS)`.
- **`aspect`** — *Étapes* : `part_name(compound_node_id, ASPECT)`.
- **`quantifier`** — *sert à* : « tous / certains / aucun » — sur le **groupe**, pas sur l'événement (D2). *Exemple* : `quantifier(g) == Some("aucun")`. *Étapes* : `part_name(group_node_id, QUANT)`.

**Vert quand :** `cargo test --test scope t4_01 t4_02 t4_03 t4_04 t4_05` — T4.1 (*No dog can
fly* : `is_negated`, `modality == Some("possible")`, `quantifier(g) == Some("aucun")`,
`tense == None` ; `matching(Some("fly"), [("agent","dog")], forbidden = [("polarité","non")])`
→ **vide** — et **sans** l'interdit, la subsomption le trouverait : c'est pour ça que
`forbidden` existe) ; T4.2 ; T4.3 (*All* ≠ *Some* : deux groupes, deux événements ; la classe
`cat` reçoit les deux projections) ; T4.4 (`tense == Some("passé")` ; le neutre n'a que 2
parties) ; T4.5 (persistance : rien à faire).

---

## Pas 2 — `memory/columns.rs` + `lib.rs` : les nombres et les quantités

- `Memory` (`columns.rs`) : `numbers: FxHashMap<NodeId, f64>` ; `set_numeric(&mut self, node_id: NodeId, value: f64)`,
  `numeric(&self, node_id: NodeId) -> Option<f64>`.
- `TakalayaError::NotANumber(String)` (une erreur de **traduction** : la façade, D33).
- `Memory::set_numeric` / `numeric` — *sert à* : la valeur d'une notion-nombre, à côté du graphe (une colonne, pas une arête). *Exemple* : `set_numeric(id("20"), 20.0)` ; `numeric(id("20")) == Some(20.0)` ; `numeric(id("chat")) == None`.
  *Étapes* : `self.numbers.insert(node_id, value)` ; `self.numbers.get(&node_id).copied()`.
- `number(&mut self, text: &str) -> Result<NodeId, TakalayaError>` — *sert à* : interner un nombre comme une notion (son étiquette est sa chaîne : `"20"`, `"20.5"`) et poser sa valeur.
  *Exemple* : `number("20")` → 71, `is("20", "nombre")`, `numeric("20") == Some(20.0)` ; `number("abc")` → `Err(NotANumber("abc"))` et rien n'est interné.
  *Étapes* : `let value: f64 = text.trim().parse().map_err(|_| TakalayaError::NotANumber(text.to_string()))?` **avant** d'interner ; `let node_id = self.notion(text)?` ;
  si `self.memory.numeric(node_id).is_none()` : `set_numeric(node_id, value)` + `declare(node_id, NOMBRE)?`.
- `quantity(&mut self, unit_symbol: &str, value_text: &str, cmp_symbol: Option<&str>) -> Result<NodeId, TakalayaError>` — *sert à* : « 20 kg », « plus d'une heure » : un composé
  `unité{valeur: n, cmp: c}` — la tête est l'unité, donc `is_id(q, "quantité")` se déduit.
  *Exemple* : `quantity("kg", "20", None)` → 72 = `kg{valeur: 20}` ; le même appel → 72 encore (hash-consing) ; `quantity("heure", "1", Some(">"))` → `heure{valeur: 1, cmp: >}`, un autre id.
  *Étapes* : `unit_node_id = self.notion(unit_symbol)?`, déclaré `UNITE` s'il ne l'est pas ; `number_node_id = self.number(value_text)?` ; `parts = vec![(VALEUR, number_node_id)]`,
  plus `(CMP, self.notion(cmp_symbol)?)` s'il y en a un ; `self.compound_ids(unit_node_id, parts, 1)` → l'id.
- `accumulate_quantity(&mut self, source_symbol: &str, role_symbol: &str, quantity_node_id: NodeId, count: Count) -> Result<(), TakalayaError>` :
  `source_node_id = self.notion(source_symbol)?`, `role_node_id = self.role(role_symbol)?`,
  `self.memory.accumulate(source_node_id, role_node_id, quantity_node_id, count)?` — un lien de profil **vers le composé-quantité**.
- `numeric(&self, text: &str) -> Option<f64>` : `self.memory.numeric(self.symbols.id(text)?)`.
- `quantities_of(&self, source_symbol: &str, role_symbol: &str) -> Vec<(f64, &str, Option<&str>, Count)>` : pour chaque
  `(quantity_node_id, count)` de `self.memory.links(source_node_id, role_node_id)`, un `filter_map` :
  `unit_name = self.symbols.name(self.memory.head(quantity_node_id)?)?` ; `value = self.memory.numeric(self.memory.part(quantity_node_id, VALEUR)?)?` ;
  `cmp_name = self.memory.part(quantity_node_id, CMP).and_then(|cmp_node_id| self.symbols.name(cmp_node_id))` ; `Some((value, unit_name, cmp_name, count))`.
- `mean_quantity(&self, source_symbol: &str, role_symbol: &str) -> Option<(f64, &str)>` : `quantities = self.quantities_of(…)` ;
  `unit_name = quantities.first()?.1` ; sur les quantités de cette unité, `fold` de `(weighted_sum += value × count, total_count += count)` ;
  `total_count == 0` → `None`, sinon `Some((weighted_sum / total_count as f64, unit_name))` (D23 : une **lecture**, rien n'est stocké).
- Les comparatifs (C7) : un composé `compare{supérieur: dog, inférieur: cat, axe: speed}` —
  rôles réservés `supérieur` (53), `inférieur` (54), `axe` (55). Rien de neuf.

**Vert quand :** `t4_06` (`quantity("kg","20",None)` deux fois → même id ;
`numeric("20") == Some(20.0)` ; `is("20","nombre")`, `is("kg","unité")`, `is_id(q,
"quantité")` — déduite ; `number("abc")` → `Err(NotANumber)` ; `render(q) == "kg{valeur:
20}"`), `t4_07` (trois ids ; `render(a) == "heure{valeur: 1, cmp: >}"`), `t4_08` (`kg{20}`
×3 et `kg{25}` ×1 → `mean_quantity == (21.25, "kg")` ; `height` → `None`), `t4_09`
(`to_text` montre `  --weight--> kg{valeur: 20} 1` ; `numbers` survit à `save`/`load`).

---

## Pas 3 — `memory/columns.rs` : les traits de surface, par langue (D4)

`traits: FxHashMap<(NodeId, u16, u8), FxHashMap<u8, Count>>` ; `add_trait(&mut self, node_id: NodeId, lang_id: u16,
trait_id: u8, category: u8)` → `*self.traits.entry((node_id, lang_id, trait_id)).or_default().entry(category).or_insert(0) += 1` ;
`traits(&self, node_id: NodeId, lang_id: u16, trait_id: u8) -> Option<&FxHashMap<u8, Count>>` → `self.traits.get(&(node_id, lang_id, trait_id))`.
Façade : les deux mêmes signatures, déléguées. La langue est `0` ici ; l'étape 7 en ajoute sans toucher à la clé.

**Vert quand :** `t4_10` (10× pluriel, 3× singulier → `{1: 10, 0: 3}` ; un composé neutre → `None`).

---

## Pas 4 — `memory/columns.rs` : le timecode et la provenance, par composé (D28, D29)

`seen: FxHashMap<NodeId, (u32, u32)>` ; `mark_seen(&mut self, compound_node_id: NodeId, day: u32)` →
`let seen_entry = self.seen.entry(compound_node_id).or_insert((day, day)); seen_entry.0 = seen_entry.0.min(day); seen_entry.1 = seen_entry.1.max(day)` ;
`seen(&self, compound_node_id: NodeId) -> Option<(u32, u32)>` → `self.seen.get(&compound_node_id).copied()`.
`provenance: FxHashMap<NodeId, Vec<u32>>` bornée à 8 (`Memory::add_provenance(&mut self, compound_node_id: NodeId, doc_node_id: u32)`) ;
**un document est une notion** (son chemin est son étiquette) : façade
`add_provenance(&mut self, compound_node_id: NodeId, doc_path: &str) -> Result<(), TakalayaError>` : `doc_node_id = self.notion(doc_path)?` puis
`self.memory.add_provenance(compound_node_id, doc_node_id)` — côté `Memory` : `let doc_node_ids = self.provenance.entry(compound_node_id).or_default();
if doc_node_ids.len() < 8 && !doc_node_ids.contains(&doc_node_id) { doc_node_ids.push(doc_node_id) }` ;
`Memory::provenance(&self, compound_node_id: NodeId) -> &[u32]` → la tranche ou `&[]` ; façade `provenance(&self, compound_node_id: NodeId) -> Vec<&str>` →
`filter_map(symbols.name)`.
`weight_recent(&self, compound_node_id: NodeId, now_day: u32, half_life_days: u32) -> Option<f32>` → `count = self.compound_count(compound_node_id)? as f32` ;
`(_, last_day) = self.seen(compound_node_id)?` ; `Some(count * 2f32.powf(-((now_day.saturating_sub(last_day)) as f32) / half_life_days as f32))`.
**Jamais d'horloge** dans le stockage.

**Vert quand :** `t4_11` (*pluto is_a planet* ×50 000 au jour 1000 ; le **nié** ×200 au
jour 9000 — deux composés ; `weight_recent` au jour 9100, demi-vie 365 : le nié gagne ;
`seen(old) == Some((1000, 1000))`), `t4_12` (20 documents → 8).

---

## Pas 5 — `memory/columns.rs` + `symbols.rs` : la surface, par langue (D25)

`surface: FxHashMap<(NodeId, u16), Box<str>>` ; `set_surface(&mut self, compound_node_id: NodeId, lang_id: u16, text: &str)` →
`self.surface.entry((compound_node_id, lang_id)).or_insert_with(|| Box::from(text))` — ne remplace **pas** (la première gagne) ;
`surface(&self, compound_node_id: NodeId, lang_id: u16) -> Option<&str>` → `self.surface.get(&(compound_node_id, lang_id)).map(|text| &**text)`. Côté façade la
langue est une chaîne (`set_surface(&mut self, compound_node_id: NodeId, lang_name: &str, text: &str)`,
`surface(&self, compound_node_id: NodeId, lang_name: &str) -> Option<&str>`) via
`Symbols::lang_id_or_create(&mut self, lang_name: &str) -> LangId` / `lang_id(&self, lang_name: &str) -> Option<LangId>`
(déjà là depuis l'étape 2 : `langs.push(Language { name, ..Default::default() })`).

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

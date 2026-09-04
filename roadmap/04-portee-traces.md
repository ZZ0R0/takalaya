# ÉTAPE 4 — La portée (des parties), les nombres, la surface, le temps, la source

> **Réécrite le 4 septembre 2026** contre `REALISATION-FINALE.md` (D45, D46). **⚠️ Les
> colonnes `negated`/`tense`/`modality`/`aspect`/`quantifier` de l'ancienne B4.1 sont
> remplacées par des parties** : avec le hash-consing, « mange » et « ne mange pas »
> doivent avoir deux empreintes.

**Objectif :** le graphe cesse d'apprendre **le contraire** de ce qu'il lit. Négation,
modalité, temps, aspect, quantification (D2) ; les nombres et les comparateurs ; les
traits de surface (D4) ; la surface ; le timecode ; la provenance.

**Prérequis :** étape 3 verte.

**Exercice de l'étape — les six inversions :** *No dog can fly*, *Robert can swim*,
*All cats hunt* ≠ *Some cats hunt*, *Rome was the capital*, *dogs are faster than cats*,
*the highest mountain* — chacune un composé **distinct**.

**Où ça s'écrit (D33) :** les notions réservées et l'orchestration dans `Takalaya` ; les
colonnes creuses (ids → valeurs) dans `Memory`.

---

## B4.1 — La portée : des parties vers des notions réservées (D45)

**Ce que c'est.** Six notions réservées de plus, internées dans `Takalaya::new()` :
`non`, `possible`, `obligatoire`, `souhaitable`, `passé`, `futur`, `en_cours`, `tous`,
`certains`, `aucun`, `la_plupart`. Elles servent de **parties** :

```
fly   { agent: dog{quant: aucun}, modalité: possible, polarité: non }     ← No dog can fly
swim  { agent: robert, modalité: possible }                               ← Robert can swim
hunt  { agent: cat{quant: tous}, patient: mice }                          ← All cats hunt
hunt  { agent: cat{quant: certains}, patient: mice }                      ← Some cats hunt  (autre empreinte)
être  { agent: rome, identité: capital, temps: passé }                    ← Rome was the capital
```

Le défaut (affirmatif, présent, factuel, non quantifié) est **l'absence** de la partie.

**Ce que ça change dans le code.** Rien dans `Memory`. Dans `Takalaya` : les réservés,
et des aides de lecture : `is_negated(id)` = `parts` contient `(polarité, non)` ;
`modality(id) -> Option<&str>`, `tense(id)`, `aspect(id)` — lisent la partie, rendent le
nom de la notion réservée ou `None` (le défaut) ; `quantifier(group_id)`.

**Validation — `tests/scope.rs` :**
- **T4.1** *No dog can fly* : `is_negated`, `modality == Some("possible")`, `quantifier
  (dog_group) == Some("aucun")` ; et « les chiens volent-ils ? » = `matching(Some("fly"),
  [("agent","dog")], forbidden = [("polarité","non")])` → **vide** (le composé nié est
  exclu ; `dog{aucun}` est trouvé par `occurrences[kind]` de `dog` mais rejeté par
  `forbidden`).
- **T4.2** *Robert can swim* : `modality == Some("possible")`, `!is_negated` ; sans la
  modalité, `matching(…, forbidden = [("modalité","possible")])` ne le trouve pas.
- **T4.3** *All* ≠ *Some* : deux ids, chacun `count` 1 ; **tranché** (ex-D27) : la
  quantification est une partie du groupe-argument, donc dans l'empreinte.
- **T4.4** *Rome was* : `tense == Some("passé")` ; l'événement neutre rend `None` et
  **n'a pas** de partie `temps` (`parts.len()` le montre).
- **T4.5** persistance : `save`/`load` conservent tout (les parties sont dans le squelette).

**Piège.** Négation sur l'**événement**, quantification sur l'**argument** (D2) : ne mets
pas `quant` sur l'événement, ni `polarité` sur le groupe.

---

## B4.2 — Les nombres et les comparateurs (D45, D23 amendé)

**Ce que c'est.** Un nombre est une **notion** dont l'étiquette est sa chaîne ("1",
"20.5") — la même dans toutes les langues (ancre d'alignement, SPEC 2.6.6) — et dont la
valeur est dans la colonne `numeric: FxHashMap<NodeId, f64>`. Une quantité est un
composé dont la tête est l'**unité** : `kg{nombre: 20.5}`, `heure{nombre: 1, cmp: >}`.

```
lynx    →weight→ q1      q1 = kg{nombre: 20}        numeric[20] = 20.0
cheetah →weight→ q2      q2 = kg{nombre: 50}
run     { agent: cat, durée: heure{nombre: 1, cmp: >} }
```

**Ce que ça change dans le code.**
- `Memory.numeric: FxHashMap<NodeId, f64>` ; `set_numeric(id, f64)`, `numeric(id)` ;
- `Takalaya::number(&mut self, text: &str) -> Result<NodeId, TakalayaError>` : interne
  l'étiquette, crée la notion si neuve, pose `numeric` (parse `f64`, `TakalayaError::
  NotANumber` sinon) ;
- `Takalaya::quantity(&mut self, unit: &str, value: &str, cmp: Option<&str>) -> Result<NodeId, …>`
  = `compound(unit, [("nombre", value), ("cmp", ">")?], 1)` ; réservés `=`, `>`, `<`, `≈`, `≥`, `≤` ;
- `Takalaya::quantity_of(&self, source: &str, role: &str) -> Vec<(f64, &str, Option<&str>)>`
  : suit le profil `source →role→ ?` vers les composés-quantités (via `occurrences[kind]`
  de l'unité ∩ les cibles) — la moyenne pondérée (D23) est une lecture : `mean_quantity`.
- Les comparatifs (C7) : un composé `compare{is_a: faster, greater: dog, lesser: cat,
  axis: speed}` — rôles réservés `greater`, `lesser`, `axis` — rien de neuf.

**Validation :**
- **T4.6** `quantity("kg", "20", None)` deux fois → même id ; `numeric(number("20"))` = 20.0 ;
  `number("abc")` → `Err(NotANumber)`.
- **T4.7** `heure{1, >}` ≠ `heure{1}` ≠ `heure{2}` (trois ids).
- **T4.8** `accumulate_role("lynx", "weight", …)` vers `kg{20}` (3 fois) et `kg{25}` (1 fois)
  → `mean_quantity("lynx", "weight")` = `(21.25, "kg")`.
- **T4.9** `to_text` montre `--weight--> kg{nombre: 20}` ; `save`/`load` conservent `numeric`.

**Piège.** Ne range pas la valeur dans le squelette autrement que par la notion-nombre :
c'est elle qui rend `kg{20}` unique et partageable entre langues.

---

## B4.3 — Les traits de surface, par langue (D4, B4.2 d'origine)

`traits: FxHashMap<(NodeId, LangId, TraitId), FxHashMap<u8, Count>>` — clé (composé ou
notion, langue, trait), histogramme. `enum Trait { Number, Definite, Inflection, Degree,
Register, Case }` en `u8`. `add_trait(id, lang, trait, catégorie)`, `traits(id, lang, trait)`.
À l'étape 4 la langue est la langue par défaut (une seule) ; l'étape 7 en ajoute.

- **T4.10** 10× *cats run* et 3× *cat runs* sur le même composé → `traits(e, fr, Number)` =
  `{plural: 10, singular: 3}` ; un composé neutre → `None`.

---

## B4.4 — Le timecode et la provenance, par composé (D28, D29 amendés)

`seen: FxHashMap<NodeId, (u32, u32)>` (premier, dernier jour depuis 2000-01-01) ;
`provenance: FxHashMap<NodeId, SmallVec<[DocId; 8]>>` avec `sources: Symbols`-like pour
les ids de documents. **Par composé** : les arêtes de profil n'en portent pas — la
provenance d'un lien se lit par les occurrences qui l'ont produit.

- `compound_at(…, day: u32)`, `compound_from(…, doc: &str)` (variantes de `compound`) ;
  jamais d'horloge dans le stockage ;
- `weight_recent(id, now, half_life) -> f32` = `count × 2^(−(now − dernier)/demi-vie)`.
- **T4.11** *pluto is_a planet* (jour 1000, compte 50 000) et le même **nié** (jour 9000,
  compte 200) → deux composés (polarité) ; `weight_recent` au jour 9100, demi-vie 365,
  classe le nié au-dessus ; l'ancien reste lisible avec sa date.
- **T4.12** 20 documents pour le même composé → 8 conservés.

---

## B4.5 — La surface, par langue (D25 amendé)

`surface: FxHashMap<(NodeId, LangId), Box<str>>` : le texte ou le fragment de code d'un
composé, opaque, **une par langue** (`fr`, `rust`, `python` sont des langues, SPEC 2.6.6).
`set_surface(id, lang, &str)`, `surface(id, lang)`. Deux phrases de même squelette : la
**première** surface est gardée (la provenance garde les documents).

- **T4.13** `set_surface(e, "rust", "let f = File::open(path)?;")` → relu identique après
  `save`/`load` ; `surface(e, "python")` = `None` ; un composé sans surface n'a rien.

---

## Fin d'étape

- [ ] `scope` vert ; 1–3 toujours verts ; commit + push.
- [ ] `SPECS-A-CADRER.md` : ex-D27 tranché (quantification = partie), D28/D29 « par
      composé », D23 « moyenne = lecture », D25 « par langue ».
